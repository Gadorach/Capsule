//! ADX, the format of the music and of the voices of the disc.

mod adx_decoder;
mod adx_error;
mod adx_feed;
mod adx_filter;
mod adx_header;
mod adx_stream;

pub use adx_error::AdxError;
pub use adx_feed::AdxFeed;
pub use adx_header::AdxHeader;
pub use adx_stream::AdxStream;
