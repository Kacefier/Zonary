//! Zonary Interpreter - Made by Kacefier - Version 2.2 - Preprocessor directive handling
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

use std::fmt;

#[derive(Debug, Clone)]
pub enum PreprocessorDirective {
    ReplaceChars(char, char), // /00
    SetDataWidth(u8),         // /01
    SetAddrWidth(u8),         // /10
    Reserved,                 // /11
}

impl fmt::Display for PreprocessorDirective {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PreprocessorDirective::ReplaceChars(zero, one) => {
                write!(f, "/00 {:08b} {:08b}", *zero as u8, *one as u8)
            }
            PreprocessorDirective::SetDataWidth(width) => {
                write!(f, "/01 {:08b}", width)
            }
            PreprocessorDirective::SetAddrWidth(width) => {
                write!(f, "/10 {:08b}", width)
            }
            PreprocessorDirective::Reserved => write!(f, "/11"),
        }
    }
}
