//! Lets several games of this computer find each other until it is stopped.

use std::io::{self, Write as _};
use std::thread;

use capsule_meeting::LocalMeeting;

fn main() -> anyhow::Result<()> {
    let meeting = LocalMeeting::open()?;
    let mut output = io::stdout();
    writeln!(output, "{}", meeting.relay())?;
    writeln!(output, "{}", meeting.directory())?;
    output.flush()?;
    loop {
        thread::park();
    }
}
