use std::io;
use std::path::Path;

use windows_registry::Key;

/// Folder of the kinds of addresses that the player opens with their programs.
const ADDRESSES: &str = r"Software\Classes";
/// Where the program of an address is, in its own folder.
const COMMAND: &str = r"shell\open\command";
/// What marks an address, whatever it holds.
const MARK: &str = "URL Protocol";
/// The value of a folder itself.
const OWN_VALUE: &str = "";

/// Lets Discord start this program for whoever goes to a friend while the game is closed, as it asks for.
///
/// # Errors
/// Fails when the system refuses it.
pub(super) fn register(root: &Key, application: &str, program: &Path) -> io::Result<()> {
    let folder = format!(r"{ADDRESSES}\discord-{application}");
    let command = format!("\"{}\"", program.display());
    let is_there = root
        .open(format!(r"{folder}\{COMMAND}"))
        .and_then(|known| known.get_string(OWN_VALUE))
        .is_ok_and(|known| known == command);
    if is_there {
        return Ok(());
    }
    let address = root.create(&folder)?;
    address.set_string(OWN_VALUE, format!("URL:Run game {application} protocol"))?;
    address.set_string(MARK, "")?;
    address.create(COMMAND)?.set_string(OWN_VALUE, command)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process;

    use windows_registry::CURRENT_USER;

    use super::*;

    #[test]
    fn discord_starts_the_last_program_that_was_there() {
        let folder = format!(r"Software\CapsuleTests{}", process::id());
        let root = CURRENT_USER.create(&folder).expect("a folder of the tests");
        for program in [r"C:\Games\Capsule 1\capsule.exe", r"D:\capsule.exe"] {
            for _ in 0..2 {
                register(&root, "7", Path::new(program)).expect("a folder that can be written");
            }
            let address = root.open(r"Software\Classes\discord-7").expect("an address");
            assert_eq!(address.get_string(MARK).as_deref(), Ok(""));
            let command = address.open(COMMAND).expect("a command");
            assert_eq!(command.get_string(OWN_VALUE), Ok(format!("\"{program}\"")));
        }
        CURRENT_USER.remove_tree(&folder).expect("a folder of the tests");
    }
}
