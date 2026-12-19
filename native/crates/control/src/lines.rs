//! Reading newline-delimited messages with a size limit.

use std::io;
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

#[derive(Debug)]
pub(crate) enum ReadError {
    /// The line grew past the limit before its end arrived.
    TooLarge,
    Io(io::Error),
}

/// Reads one line without its line ending (`\n` or `\r\n`). `None` at the
/// end of the stream; a last line without a newline is still returned. The
/// limit applies before the whole line is buffered, so a peer cannot make
/// the reader allocate more than `limit` bytes.
pub(crate) async fn read_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    limit: usize,
) -> Result<Option<Vec<u8>>, ReadError> {
    let mut line = Vec::new();
    loop {
        let available = reader.fill_buf().await.map_err(ReadError::Io)?;
        if available.is_empty() {
            return Ok((!line.is_empty()).then_some(line));
        }
        let (chunk, complete) = match available.iter().position(|byte| *byte == b'\n') {
            Some(end) => (&available[..end], true),
            None => (available, false),
        };
        if line.len() + chunk.len() > limit {
            return Err(ReadError::TooLarge);
        }
        line.extend_from_slice(chunk);
        let used = chunk.len() + usize::from(complete);
        reader.consume(used);
        if complete {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(Some(line));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ReadError, read_line};
    use tokio::io::BufReader;

    #[tokio::test]
    async fn splits_lines_and_enforces_the_limit() {
        let input: &[u8] = b"first\r\nsecond\n\nlast";
        let mut reader = BufReader::with_capacity(4, input);
        let mut lines = Vec::new();
        while let Some(line) = read_line(&mut reader, 16).await.unwrap() {
            lines.push(String::from_utf8(line).unwrap());
        }
        assert_eq!(lines, ["first", "second", "", "last"]);

        let long = [b'x'; 100];
        let mut reader = BufReader::with_capacity(8, &long[..]);
        assert!(matches!(
            read_line(&mut reader, 50).await,
            Err(ReadError::TooLarge)
        ));
    }
}
