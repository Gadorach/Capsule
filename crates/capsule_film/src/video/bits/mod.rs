//! Reads numbers and codes that are not made of whole bytes.

mod bit_reader;
mod code_table;

pub(super) use bit_reader::BitReader;
pub(super) use code_table::{Code, CodeTable};
