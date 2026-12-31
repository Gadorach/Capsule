//! The banks of the disc, which hold the short sounds as DSP-ADPCM.

mod bank_error;
mod sample_bank;
mod sample_information;
mod sample_stream;

pub use bank_error::BankError;
pub use sample_bank::SampleBank;
pub use sample_stream::SampleStream;
