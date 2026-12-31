use std::io::{self, BufRead as _};
use std::thread;

use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tracing::warn;

use super::ConsoleOrder;

/// Name of the thread that waits for the owner.
const THREAD: &str = "console";

/// Listens to what the owner of the server writes, until nothing can be written any more.
///
/// # Errors
/// Fails when the system refuses the thread.
pub fn listen() -> io::Result<UnboundedReceiver<ConsoleOrder>> {
    let (told, orders) = unbounded_channel();
    thread::Builder::new().name(THREAD.to_owned()).spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if line.trim().is_empty() {
                continue;
            }
            match line.parse() {
                Ok(order) => {
                    if told.send(order).is_err() {
                        return;
                    }
                }
                Err(error) => warn!("{error}"),
            }
        }
    })?;
    Ok(orders)
}
