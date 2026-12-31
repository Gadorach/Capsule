//! The controllers of the original, through the adapter that gives them a USB plug.

mod adapter_link;
mod adapter_news;
mod adapter_pads;
mod adapter_port;
mod adapter_report;
mod adapter_trouble;
mod adapter_watch;

use adapter_link::AdapterLink;
use adapter_news::AdapterNews;
pub use adapter_pads::AdapterPads;
use adapter_port::AdapterPort;
use adapter_report::{AdapterReport, ControllerReport, SLOT_COUNT, Trigger};
pub use adapter_trouble::AdapterTrouble;
use adapter_watch::AdapterWatch;
