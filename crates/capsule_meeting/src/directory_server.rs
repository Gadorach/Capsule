use std::collections::BTreeMap;
use std::io::{self, BufReader, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use tracing::debug;

use crate::request::Request;

/// Name of the threads of the directory.
const THREAD: &str = "directory";
/// Longest time a game takes to ask something.
const PATIENCE: Duration = Duration::from_secs(5);

/// The records by their keys.
type Records = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

/// Remembers what the games of this computer tell it, under the key they choose.
#[derive(Debug)]
pub struct DirectoryServer {
    address: SocketAddr,
    is_stopped: Arc<AtomicBool>,
}

impl DirectoryServer {
    /// Listens to this computer only.
    ///
    /// # Errors
    /// Fails when the system refuses the address or the thread.
    pub fn open() -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        let is_stopped = Arc::new(AtomicBool::new(false));
        let stops = Arc::clone(&is_stopped);
        let records = Records::default();
        let thread = thread::Builder::new().name(THREAD.to_owned());
        thread.spawn(move || {
            for stream in listener.incoming() {
                if stops.load(Ordering::Relaxed) {
                    return;
                }
                let records = Arc::clone(&records);
                let answering = thread::Builder::new().name(THREAD.to_owned());
                let answering = answering.spawn(move || {
                    if let Err(error) = stream.and_then(|stream| answer(&stream, &records)) {
                        debug!(%error, "a request is not answered");
                    }
                });
                if let Err(error) = answering {
                    debug!(%error, "a request has no thread");
                }
            }
        })?;
        Ok(Self { address, is_stopped })
    }

    /// Where the games find it.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for DirectoryServer {
    fn drop(&mut self) {
        self.is_stopped.store(true, Ordering::Relaxed);
        // The thread only looks at whether it has to stop when somebody comes.
        let _ = TcpStream::connect(self.address);
    }
}

/// Answers a single request.
fn answer(stream: &TcpStream, records: &Records) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    let request = Request::read(&mut BufReader::new(stream))?;
    let mut records = records.lock().unwrap_or_else(PoisonError::into_inner);
    let (status, content) = match request {
        Some(Request::Read(key)) => match records.get(&key) {
            Some(record) => ("200 OK", record.clone()),
            None => ("404 Not Found", Vec::new()),
        },
        Some(Request::Write(key, record)) => {
            records.insert(key, record);
            ("204 No Content", Vec::new())
        }
        None => ("400 Bad Request", Vec::new()),
    };
    drop(records);
    let mut output = stream;
    write!(
        output,
        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        content.len()
    )?;
    output.write_all(&content)?;
    output.flush()
}
