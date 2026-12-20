//! Zonary Interpreter - Made by Kacefier - Version 2.2 - Virtual Machine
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
use std::io::{self, Write};

use anyhow::{anyhow, Result};
use num_bigint::BigUint;
use num_traits::{One, ToPrimitive, Zero};

pub const DEFAULT_DATA_WIDTH: u8 = 8;
pub const DEFAULT_ADDR_WIDTH: u8 = 8;

#[derive(Debug, Clone)]
pub enum Instruction {
    Set {
        reg: BigUint,
        param: BigUint,
        mode: u8,
    },
    Add {
        reg_a: BigUint,
        param: BigUint,
        mode: u8,
    },
    Sub {
        reg_a: BigUint,
        param: BigUint,
        mode: u8,
    },
    Jmp {
        param: BigUint,
        def: bool,
        use_register: bool,
    },
    Ifz {
        reg: BigUint,
        param: BigUint,
        mode: u8,
    },
    Out {
        param: BigUint,
        mode1: u8,
        mode2: u8,
    },
    Inp {
        reg: BigUint,
        mode: u8,
    },
    Sys {
        param: BigUint,
        mode1: u8,
        mode2: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StepAction {
    Next,
    Jump,
    Exit,
}

pub struct VM {
    data_width: u8,
    registers: HashMap<BigUint, BigUint>,
    pc: usize,
    return_code: i32,
}

impl VM {
    pub fn new(data_width: u8) -> Self {
        Self {
            data_width,
            registers: HashMap::new(),
            pc: 0,
            return_code: 0,
        }
    }

    pub fn execute(
        &mut self,
        instructions: &[Instruction],
        labels: &HashMap<BigUint, usize>,
    ) -> Result<()> {
        self.pc = 0;
        let mut exited = false;

        while self.pc < instructions.len() {
            let action = self.execute_instruction(&instructions[self.pc], labels)?;

            match action {
                StepAction::Next => self.pc += 1,
                StepAction::Jump => {
                }
                StepAction::Exit => {
                    exited = true;
                    break;
                }
            }
        }

        if !exited {
            let zeros = self.format_binary(&BigUint::zero());
            println!("\n---\n[Return Code: {}]", zeros);
        }

        Ok(())
    }

    fn execute_instruction(
        &mut self,
        instruction: &Instruction,
        labels: &HashMap<BigUint, usize>,
    ) -> Result<StepAction> {
        match instruction {
            Instruction::Set { reg, param, mode } => {
                let value = if *mode == 0 {
                    param.clone()
                } else {
                    self.get_register(param)
                };
                self.set_register(reg.clone(), value);
                Ok(StepAction::Next)
            }

            Instruction::Add { reg_a, param, mode } => {
                let a = self.get_register(reg_a);
                let b = if *mode == 0 {
                    param.clone()
                } else {
                    self.get_register(param)
                };
                self.set_register(reg_a.clone(), a + b);
                Ok(StepAction::Next)
            }

            Instruction::Sub { reg_a, param, mode } => {
                let a = self.get_register(reg_a);
                let b = if *mode == 0 {
                    param.clone()
                } else {
                    self.get_register(param)
                };

                let modulus = BigUint::one() << (self.data_width as u32);
                let result = if a >= b { a - b } else { a + modulus - b };

                self.set_register(reg_a.clone(), result);
                Ok(StepAction::Next)
            }

            Instruction::Jmp {
                param,
                def,
                use_register,
            } => {
                let label_num = if *use_register {
                    self.get_register(param)
                } else {
                    param.clone()
                };

                if *def {
                    // 标签定义指令：解析期已登记，运行时不跳转
                    Ok(StepAction::Next)
                } else if let Some(&target_pc) = labels.get(&label_num) {
                    self.pc = target_pc;
                    Ok(StepAction::Jump)
                } else {
                    eprintln!("Warning: Label {} not found, jump ignored", label_num);
                    Ok(StepAction::Next)
                }
            }

            Instruction::Ifz { reg, param, mode } => {
                let value = self.get_register(reg);
                if value.is_zero() {
                    let label_num = if *mode == 0 {
                        param.clone()
                    } else {
                        self.get_register(param)
                    };

                    if let Some(&target_pc) = labels.get(&label_num) {
                        self.pc = target_pc;
                        return Ok(StepAction::Jump);
                    } else {
                        eprintln!("Warning: Label {} not found, jump ignored", label_num);
                    }
                }
                Ok(StepAction::Next)
            }

            Instruction::Out {
                param,
                mode1,
                mode2,
            } => {
                let value = if *mode2 == 0 {
                    param.clone()
                } else {
                    self.get_register(param)
                };
                self.output_value(&value, *mode1)?;
                Ok(StepAction::Next)
            }

            Instruction::Inp { reg, mode } => {
                let value = self.read_input(*mode)?;
                self.set_register(reg.clone(), value);
                Ok(StepAction::Next)
            }

            Instruction::Sys {
                param,
                mode1,
                mode2,
            } => {
                let value = if *mode2 == 0 {
                    param.clone()
                } else {
                    self.get_register(param)
                };

                if *mode1 == 0 {
                    self.return_code = value.to_u64().unwrap_or(0) as i32;
                    println!("\n---\n[Return Code: {}]", self.format_binary(&value));
                    Ok(StepAction::Exit)
                } else {
                    let ms = value.to_u64().unwrap_or(u64::MAX);
                    if ms > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(ms));
                    }
                    Ok(StepAction::Next)
                }
            }
        }
    }

    fn get_register(&self, reg: &BigUint) -> BigUint {
        self.registers
        .get(reg)
        .cloned()
        .unwrap_or_else(BigUint::zero)
    }

    fn set_register(&mut self, reg: BigUint, value: BigUint) {
        let masked = self.truncate(value);
        if masked.is_zero() {
            self.registers.remove(&reg);
        } else {
            self.registers.insert(reg, masked);
        }
    }

    fn get_max_value(&self) -> BigUint {
        (BigUint::one() << (self.data_width as u32)) - BigUint::one()
    }

    fn truncate(&self, value: BigUint) -> BigUint {
        value & self.get_max_value()
    }

    fn format_binary(&self, value: &BigUint) -> String {
        let bits = self.data_width as usize;
        let val = self.truncate(value.clone());
        let bin_str = val.to_str_radix(2);

        if bin_str.len() < bits {
            format!("{:0>width$}", bin_str, width = bits)
        } else {
            bin_str
        }
    }

    fn output_value(&self, value: &BigUint, mode: u8) -> Result<()> {
        let val = self.truncate(value.clone());

        match mode {
            0 => {
                print!("{}", self.format_binary(&val));
            }
            1 => {
                print!("{}", val);
            }
            2 => {
                let digits = (self.data_width as usize + 3) / 4;
                let hex_str = val.to_str_radix(16).to_uppercase();

                if hex_str.len() < digits {
                    print!("{:0>width$}", hex_str, width = digits);
                } else {
                    print!("{}", hex_str);
                }
            }
            3 => {
                let in_range = val
                .to_u64()
                .map(|u| (32..=126).contains(&u))
                .unwrap_or(false);

                if in_range {
                    let u = val.to_u64().unwrap();
                    print!("{}", u as u8 as char);
                } else {
                    let low = val
                    .to_u64_digits()
                    .first()
                    .copied()
                    .unwrap_or(0) as u8;
                    print!("\\x{:02X}", low);
                }
            }
            _ => return Err(anyhow!("Invalid output mode: {}", mode)),
        }

        io::stdout().flush()?;
        Ok(())
    }

    fn read_input(&self, mode: u8) -> Result<BigUint> {
        let mut buffer = String::new();
        io::stdin().read_line(&mut buffer)?;
        let buffer = buffer.trim();

        if buffer.is_empty() {
            return Ok(BigUint::zero());
        }

        let max = self.get_max_value();

        let result = match mode {
            0 => {
                let bits = self.data_width as usize;
                if buffer.len() == bits && buffer.chars().all(|c| c == '0' || c == '1')
                {
                    BigUint::parse_bytes(buffer.as_bytes(), 2)
                    .unwrap_or_else(BigUint::zero)
                } else {
                    BigUint::zero()
                }
            }
            1 => {
                if buffer.chars().all(|c| c.is_ascii_digit()) {
                    let v = BigUint::parse_bytes(buffer.as_bytes(), 10)
                    .unwrap_or_else(BigUint::zero);
                    if v <= max {
                        v
                    } else {
                        BigUint::zero()
                    }
                } else {
                    BigUint::zero()
                }
            }
            2 => {
                let expected = (self.data_width as usize + 3) / 4;

                if !buffer.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Ok(BigUint::zero());
                }

                let mut s = buffer.to_string();

                if s.len() > expected {
                    eprintln!(
                        "Warning: Hex input exceeds expected {} digits, excess high bits discarded",
                        expected
                    );
                    s = s[s.len() - expected..].to_string();
                } else if s.len() < expected {
                    s = format!("{:0>width$}", s, width = expected);
                }

                let v = BigUint::parse_bytes(s.as_bytes(), 16)
                .unwrap_or_else(BigUint::zero);

                if v > max {
                    eprintln!(
                        "Warning: Hex input exceeds data-width, excess high bits discarded"
                    );
                    v & self.get_max_value()
                } else {
                    v
                }
            }
            3 => {
                if let Some(c) = buffer.chars().next() {
                    BigUint::from(c as u32)
                } else {
                    BigUint::zero()
                }
            }
            _ => return Err(anyhow!("Invalid input mode: {}", mode)),
        };

        Ok(self.truncate(result))
    }

    pub fn get_return_code(&self) -> i32 {
        self.return_code
    }
}
