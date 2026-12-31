use std::io::{self, BufRead};

/// Most bytes of a record.
const LONGEST_RECORD: usize = 4096;
/// Most lines before the content of a request.
const MOST_LINES: usize = 64;
/// The line that tells how many bytes the content has.
const LENGTH_NAME: &str = "content-length";

/// What a game asks of the directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// What a key leads to.
    Read(String),
    /// Remember what a key leads to.
    Write(String, Vec<u8>),
}

impl Request {
    /// Reads a request, which is nothing when it asks for something else.
    ///
    /// # Errors
    /// Fails when nothing comes any more.
    pub fn read(input: &mut impl BufRead) -> io::Result<Option<Self>> {
        let mut first = String::new();
        input.read_line(&mut first)?;
        let mut length = 0;
        for _ in 0..MOST_LINES {
            let mut line = String::new();
            input.read_line(&mut line)?;
            let Some((name, value)) = line.split_once(':') else {
                break;
            };
            if name.eq_ignore_ascii_case(LENGTH_NAME) {
                length = value.trim().parse().unwrap_or(usize::MAX);
            }
        }
        let mut words = first.split_whitespace();
        let (Some(verb), Some(path)) = (words.next(), words.next()) else {
            return Ok(None);
        };
        let key = path.rsplit('/').next().unwrap_or_default().to_owned();
        match verb {
            "GET" => Ok(Some(Self::Read(key))),
            "PUT" if length <= LONGEST_RECORD => {
                let mut record = vec![0; length];
                input.read_exact(&mut record)?;
                Ok(Some(Self::Write(key, record)))
            }
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<Request> {
        Request::read(&mut text.as_bytes()).expect("a request")
    }

    #[test]
    fn a_record_is_read_and_written() {
        assert_eq!(
            read("GET /pkarr/abc HTTP/1.1\r\nhost: here\r\n\r\n"),
            Some(Request::Read("abc".to_owned()))
        );
        assert_eq!(
            read("PUT /pkarr/abc HTTP/1.1\r\nContent-Length: 3\r\n\r\nxyz"),
            Some(Request::Write("abc".to_owned(), b"xyz".to_vec()))
        );
        assert_eq!(
            read("PUT /pkarr/abc HTTP/1.1\r\ncontent-length: 5000\r\n\r\n"),
            None
        );
        assert_eq!(read("POST /pkarr/abc HTTP/1.1\r\n\r\n"), None);
        assert_eq!(read(""), None);
    }
}
