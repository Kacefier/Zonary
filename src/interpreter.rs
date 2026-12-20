//! Zonary Interpreter - Made by Kacefier - Version 2.2 - Core interpreter logic
//!
//! Copyright (C) 2026 Kacefier
//!
//! This program is free software: you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation, either version 3 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program.  If not, see <https://www.gnu.org/licenses/>.

use std::collections::HashMap;

use anyhow::{anyhow, Result};
use num_bigint::BigUint;
use num_traits::{One, Zero};

use crate::preprocessor::PreprocessorDirective;
use crate::vm::{Instruction, VM, DEFAULT_ADDR_WIDTH, DEFAULT_DATA_WIDTH};

pub struct Interpreter {
    data_width: u8,
    addr_width: u8,
    char_zero: char,
    char_one: char,
    labels: HashMap<BigUint, usize>,
    instructions: Vec<Instruction>,
}

impl Interpreter {
    pub fn new() -> Self {
        Self {
            data_width: DEFAULT_DATA_WIDTH,
            addr_width: DEFAULT_ADDR_WIDTH,
            char_zero: '0',
            char_one: '1',
            labels: HashMap::new(),
            instructions: Vec::new(),
        }
    }

    pub fn run(&mut self, source: &str) -> Result<i32> {
        self.data_width = DEFAULT_DATA_WIDTH;
        self.addr_width = DEFAULT_ADDR_WIDTH;
        self.char_zero = '0';
        self.char_one = '1';
        self.labels.clear();
        self.instructions.clear();

        let (source_without_directives, directives) = self.extract_directives(source)?;

        for directive in &directives {
            self.execute_directive(directive)?;
        }

        let cleaned_source = self.clean_source(&source_without_directives)?;

        let (instructions, label_defs) = self.parse_binary(&cleaned_source)?;
        self.instructions = instructions;
        self.labels = label_defs;

        let mut vm = VM::new(self.data_width);
        vm.execute(&self.instructions, &self.labels)?;

        Ok(vm.get_return_code())
    }

    fn extract_directives(
        &self,
        source: &str,
    ) -> Result<(String, Vec<PreprocessorDirective>)> {
        let chars: Vec<char> = source.chars().collect();
        let mut result = String::new();
        let mut directives = Vec::new();
        let mut i = 0usize;
        let mut seen_code = false;

        while i < chars.len() {
            let ch = chars[i];

            if ch == '<' {
                let mut depth = 1usize;
                i += 1;
                while i < chars.len() && depth > 0 {
                    if chars[i] == '<' {
                        depth += 1;
                    } else if chars[i] == '>' {
                        depth -= 1;
                    }
                    i += 1;
                }
                continue;
            }

            if ch == '/' {
                let looks_like_directive = i + 2 < chars.len()
                && (chars[i + 1] == '0' || chars[i + 1] == '1')
                && (chars[i + 2] == '0' || chars[i + 2] == '1');

                if looks_like_directive {
                    let (dir, end) = self.parse_directive_at(&chars, i)?;

                    match &dir {
                        PreprocessorDirective::SetDataWidth(_)
                        | PreprocessorDirective::SetAddrWidth(_) => {
                            if seen_code {
                                return Err(anyhow!(
                                    "Width directive must appear before any instruction that depends on the new width"
                                ));
                            }
                        }
                        _ => {}
                    }

                    directives.push(dir);
                    i = end;
                    continue;
                }

                result.push(ch);
                seen_code = true;
                i += 1;
                continue;
            }

            if ch.is_whitespace() {
                result.push(ch);
                i += 1;
                continue;
            }

            result.push(ch);
            seen_code = true;
            i += 1;
        }

        Ok((result, directives))
    }

    fn parse_directive_at(
        &self,
        chars: &[char],
        start: usize,
    ) -> Result<(PreprocessorDirective, usize)> {
        let kind = format!("{}{}{}", chars[start], chars[start + 1], chars[start + 2]);

        match kind.as_str() {
            "/00" => {
                let (bits, end) = Self::read_bits_ignoring_spaces(chars, start + 3, 16)
                .ok_or_else(|| anyhow!("Invalid /00 directive parameters"))?;

                let c0 = Self::bits_to_u8(&bits[0..8])?;
                let c1 = Self::bits_to_u8(&bits[8..16])?;
                let ch0 = Self::u8_to_ascii_char(c0)?;
                let ch1 = Self::u8_to_ascii_char(c1)?;

                if ch0 == ch1 {
                    return Err(anyhow!("Custom characters cannot be identical"));
                }

                let reserved = ['<', '>', '/', '0', '1'];
                if reserved.contains(&ch0) || reserved.contains(&ch1) {
                    return Err(anyhow!(
                        "Custom characters cannot be <, >, /, 0, or 1"
                    ));
                }

                if ch0.is_whitespace() || ch1.is_whitespace() {
                    return Err(anyhow!("Custom characters cannot be whitespace"));
                }

                Ok((PreprocessorDirective::ReplaceChars(ch0, ch1), end))
            }
            "/01" => {
                let (bits, end) = Self::read_bits_ignoring_spaces(chars, start + 3, 8)
                .ok_or_else(|| anyhow!("Invalid /01 directive parameter"))?;
                let width = Self::bits_to_u8(&bits)?;
                if width < 2 {
                    return Err(anyhow!("data-width must be at least 2"));
                }
                Ok((PreprocessorDirective::SetDataWidth(width), end))
            }
            "/10" => {
                let (bits, end) = Self::read_bits_ignoring_spaces(chars, start + 3, 8)
                .ok_or_else(|| anyhow!("Invalid /10 directive parameter"))?;
                let width = Self::bits_to_u8(&bits)?;
                if width < 1 {
                    return Err(anyhow!("addr-width must be at least 1"));
                }
                Ok((PreprocessorDirective::SetAddrWidth(width), end))
            }
            "/11" => Ok((PreprocessorDirective::Reserved, start + 3)),
            _ => Err(anyhow!("Unknown preprocessor directive: {}", kind)),
        }
    }

    fn read_bits_ignoring_spaces(
        chars: &[char],
        start: usize,
        count: usize,
    ) -> Option<(Vec<u8>, usize)> {
        let mut bits = Vec::with_capacity(count);
        let mut i = start;

        while bits.len() < count && i < chars.len() {
            let ch = chars[i];
            if ch.is_whitespace() {
                i += 1;
                continue;
            }
            if ch == '0' || ch == '1' {
                bits.push(if ch == '1' { 1 } else { 0 });
                i += 1;
            } else {
                return None;
            }
        }

        if bits.len() == count {
            Some((bits, i))
        } else {
            None
        }
    }

    fn bits_to_u8(bits: &[u8]) -> Result<u8> {
        if bits.len() != 8 {
            return Err(anyhow!("Expected exactly 8 bits"));
        }
        let mut v = 0u8;
        for &b in bits {
            v = (v << 1) | b;
        }
        Ok(v)
    }

    fn u8_to_ascii_char(v: u8) -> Result<char> {
        if (32..=126).contains(&v) {
            Ok(v as char)
        } else {
            Err(anyhow!("ASCII character code must be between 32 and 126"))
        }
    }

    fn execute_directive(&mut self, directive: &PreprocessorDirective) -> Result<()> {
        match directive {
            PreprocessorDirective::ReplaceChars(zero, one) => {
                self.char_zero = *zero;
                self.char_one = *one;
                Ok(())
            }
            PreprocessorDirective::SetDataWidth(width) => {
                if *width < 2 {
                    return Err(anyhow!("data-width must be at least 2"));
                }
                self.data_width = *width;
                Ok(())
            }
            PreprocessorDirective::SetAddrWidth(width) => {
                if *width < 1 {
                    return Err(anyhow!("addr-width must be at least 1"));
                }
                self.addr_width = *width;
                Ok(())
            }
            PreprocessorDirective::Reserved => Ok(()),
        }
    }

    fn clean_source(&self, source: &str) -> Result<String> {
        let mut result = String::new();

        for ch in source.chars() {
            if ch.is_whitespace() {
                continue;
            }
            if ch == self.char_zero {
                result.push('0');
            } else if ch == self.char_one {
                result.push('1');
            } else {
                return Err(anyhow!("Invalid character '{}' in source", ch));
            }
        }

        Ok(result)
    }

    fn parse_binary(
        &mut self,
        binary: &str,
    ) -> Result<(Vec<Instruction>, HashMap<BigUint, usize>)> {
        let mut instructions = Vec::new();
        let mut labels = HashMap::new();
        let chars: Vec<char> = binary.chars().collect();
        let mut i = 0usize;

        let a = self.addr_width as usize;
        let d = self.data_width as usize;
        let m = a.max(d);

        while i < chars.len() {
            if i + 3 > chars.len() {
                if i < chars.len() {
                    eprintln!("Warning: {} leftover bits ignored", chars.len() - i);
                }
                break;
            }

            let opcode = self.read_bits_small(&chars, &mut i, 3)?;

            match opcode {
                // SET: 000 <register:A> <parameter:M> <mode:1>
                0 => {
                    let reg = self.read_bits_big(&chars, &mut i, a)?;
                    let param_raw = self.read_bits_big(&chars, &mut i, m)?;
                    let mode = self.read_bits_small(&chars, &mut i, 1)?;
                    let param = if mode == 0 {
                        mask_low(param_raw, d)
                    } else {
                        mask_low(param_raw, a)
                    };
                    instructions.push(Instruction::Set { reg, param, mode });
                }

                // ADD: 001 <registerA:A> <parameter:M> <mode:1>
                1 => {
                    let reg_a = self.read_bits_big(&chars, &mut i, a)?;
                    let param_raw = self.read_bits_big(&chars, &mut i, m)?;
                    let mode = self.read_bits_small(&chars, &mut i, 1)?;
                    let param = if mode == 0 {
                        mask_low(param_raw, d)
                    } else {
                        mask_low(param_raw, a)
                    };
                    instructions.push(Instruction::Add {
                        reg_a,
                        param,
                        mode,
                    });
                }

                // SUB: 010 <registerA:A> <parameter:M> <mode:1>
                2 => {
                    let reg_a = self.read_bits_big(&chars, &mut i, a)?;
                    let param_raw = self.read_bits_big(&chars, &mut i, m)?;
                    let mode = self.read_bits_small(&chars, &mut i, 1)?;
                    let param = if mode == 0 {
                        mask_low(param_raw, d)
                    } else {
                        mask_low(param_raw, a)
                    };
                    instructions.push(Instruction::Sub {
                        reg_a,
                        param,
                        mode,
                    });
                }

                // JMP: 011 <parameter:M> <mode1:1> <mode2:1>
                3 => {
                    let param_raw = self.read_bits_big(&chars, &mut i, m)?;
                    let mode1 = self.read_bits_small(&chars, &mut i, 1)?;
                    let mode2 = self.read_bits_small(&chars, &mut i, 1)?;

                    let def = mode1 == 1;
                    let use_register = mode2 == 1;

                    if def && use_register {
                        return Err(anyhow!(
                            "Cannot define a label with a register parameter"
                        ));
                    }

                    let param = if use_register {
                        mask_low(param_raw, a)
                    } else {
                        mask_low(param_raw, d)
                    };

                    if def {
                        if labels.contains_key(&param) {
                            return Err(anyhow!("Label {} already defined", param));
                        }
                        labels.insert(param.clone(), instructions.len() + 1);
                    }

                    instructions.push(Instruction::Jmp {
                        param,
                        def,
                        use_register,
                    });
                }

                // IFZ: 100 <register:A> <parameter:M> <mode:1>
                4 => {
                    let reg = self.read_bits_big(&chars, &mut i, a)?;
                    let param_raw = self.read_bits_big(&chars, &mut i, m)?;
                    let mode = self.read_bits_small(&chars, &mut i, 1)?;
                    let param = if mode == 0 {
                        mask_low(param_raw, d)
                    } else {
                        mask_low(param_raw, a)
                    };
                    instructions.push(Instruction::Ifz { reg, param, mode });
                }

                // OUT: 101 <parameter:M> <mode1:2> <mode2:1>
                5 => {
                    let param_raw = self.read_bits_big(&chars, &mut i, m)?;
                    let mode1 = self.read_bits_small(&chars, &mut i, 2)?;
                    let mode2 = self.read_bits_small(&chars, &mut i, 1)?;
                    let param = if mode2 == 0 {
                        mask_low(param_raw, d)
                    } else {
                        mask_low(param_raw, a)
                    };
                    instructions.push(Instruction::Out {
                        param,
                        mode1,
                        mode2,
                    });
                }

                // INP: 110 <register:A> <mode:2>
                6 => {
                    let reg = self.read_bits_big(&chars, &mut i, a)?;
                    let mode = self.read_bits_small(&chars, &mut i, 2)?;
                    instructions.push(Instruction::Inp { reg, mode });
                }

                // SYS: 111 <parameter:M> <mode1:1> <mode2:1>
                7 => {
                    let param_raw = self.read_bits_big(&chars, &mut i, m)?;
                    let mode1 = self.read_bits_small(&chars, &mut i, 1)?;
                    let mode2 = self.read_bits_small(&chars, &mut i, 1)?;
                    let param = if mode2 == 0 {
                        mask_low(param_raw, d)
                    } else {
                        mask_low(param_raw, a)
                    };
                    instructions.push(Instruction::Sys {
                        param,
                        mode1,
                        mode2,
                    });
                }

                _ => unreachable!(),
            }
        }

        Ok((instructions, labels))
    }

    fn read_bits_small(
        &self,
        chars: &[char],
        pos: &mut usize,
        count: usize,
    ) -> Result<u8> {
        if *pos + count > chars.len() {
            return Err(anyhow!(
                "Not enough bits remaining at position {}",
                *pos
            ));
        }

        let mut value = 0u8;
        for _ in 0..count {
            let ch = chars[*pos];
            value <<= 1;
            if ch == '1' {
                value |= 1;
            } else if ch != '0' {
                return Err(anyhow!(
                    "Invalid binary character: '{}' at position {}",
                    ch,
                    *pos
                ));
            }
            *pos += 1;
        }

        Ok(value)
    }

    fn read_bits_big(
        &self,
        chars: &[char],
        pos: &mut usize,
        count: usize,
    ) -> Result<BigUint> {
        if *pos + count > chars.len() {
            return Err(anyhow!(
                "Not enough bits remaining at position {}",
                *pos
            ));
        }

        let mut value = BigUint::zero();
        for _ in 0..count {
            let ch = chars[*pos];
            value <<= 1u32;
            if ch == '1' {
                value += 1u32;
            } else if ch != '0' {
                return Err(anyhow!(
                    "Invalid binary character: '{}' at position {}",
                    ch,
                    *pos
                ));
            }
            *pos += 1;
        }

        Ok(value)
    }
}

fn mask_low(value: BigUint, bits: usize) -> BigUint {
    if bits == 0 {
        BigUint::zero()
    } else {
        let mask = (BigUint::one() << (bits as u32)) - BigUint::one();
        value & mask
    }
}
