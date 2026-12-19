//! The game's remote: the small HTTP API a running game serves on
//! 127.0.0.1 when it is launched with `--levelsmith-remote=<port>`
//! (`godot/levelsmith/remote/remote.gd` in the game repository).
//!
//! The host uses it for what the game's window cannot be asked from
//! outside: pause, the clock's speed, a measure of the frame's cost. Agents
//! reach the same routes through the game repository's command line
//! (`levelsmith.py game ...`). Every answer is one JSON object, `ok` true or
//! false; this module returns its text and leaves reading it to the caller.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

/// A running game's remote, by its port on 127.0.0.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Remote {
    pub port: u16,
}

/// Why a call got no answer from the game.
#[derive(Debug)]
pub enum RemoteError {
    /// Nothing listens, the game did not answer in time, or the connection broke.
    Io(io::Error),
    /// What came back is not an HTTP answer.
    Malformed(String),
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "the game does not answer: {error}"),
            Self::Malformed(why) => write!(f, "the game's answer is not readable: {why}"),
        }
    }
}

impl std::error::Error for RemoteError {}

impl From<io::Error> for RemoteError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// A port nothing listens on now, for the next game's remote.
pub fn free_port() -> io::Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

impl Remote {
    /// `GET path`: the answer's status and body.
    pub fn get(&self, path: &str, timeout: Duration) -> Result<(u16, String), RemoteError> {
        self.call("GET", path, None, timeout)
    }

    /// `POST path` with a JSON body: the answer's status and body.
    pub fn post(
        &self,
        path: &str,
        body: &str,
        timeout: Duration,
    ) -> Result<(u16, String), RemoteError> {
        self.call("POST", path, Some(body), timeout)
    }

    fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
        timeout: Duration,
    ) -> Result<(u16, String), RemoteError> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let mut stream = TcpStream::connect_timeout(&address, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        stream.set_nodelay(true)?;
        let body = body.unwrap_or("");
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.port,
            body.len()
        );
        stream.write_all(request.as_bytes())?;
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer)?;
        parse(&answer)
    }
}

/// The status and body of an HTTP/1.1 answer read to its end.
fn parse(answer: &[u8]) -> Result<(u16, String), RemoteError> {
    let text = String::from_utf8_lossy(answer);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| RemoteError::Malformed("no end of headers".into()))?;
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| RemoteError::Malformed(format!("no status in `{head}`")))?;
    let length = head.lines().skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse::<usize>().ok())
            .flatten()
    });
    let body = match length {
        Some(length) if length <= body.len() => body[..length].to_string(),
        Some(length) => {
            return Err(RemoteError::Malformed(format!(
                "{} bytes of a body of {length}",
                body.len()
            )));
        }
        None => body.to_string(),
    };
    Ok((status, body))
}

/// A remote that answers each path with a fixed body, for tests of what
/// calls it: one thread, one answer per connection.
pub mod fake {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::thread;

    /// What the fake game was asked, newest last: `METHOD path body`.
    pub type Asked = Arc<Mutex<Vec<String>>>;

    /// Serves `answers` (path without query, body) on a free port until the
    /// process ends; unknown paths answer 404.
    pub fn serve(answers: Vec<(&'static str, String)>) -> (Remote, Asked) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a local port");
        let remote = Remote {
            port: listener.local_addr().unwrap().port(),
        };
        let asked: Asked = Arc::default();
        let log = asked.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buffer = Vec::new();
                let mut chunk = [0u8; 4096];
                let request = loop {
                    let Ok(read) = stream.read(&mut chunk) else {
                        break None;
                    };
                    if read == 0 {
                        break None;
                    }
                    buffer.extend_from_slice(&chunk[..read]);
                    if let Some(request) = complete(&buffer) {
                        break Some(request);
                    }
                };
                let Some((method, path, body)) = request else {
                    continue;
                };
                log.lock().unwrap().push(format!("{method} {path} {body}"));
                let route = path.split('?').next().unwrap_or_default().to_string();
                let (status, text) = answers
                    .iter()
                    .find(|(known, _)| *known == route)
                    .map(|(_, text)| (200, text.clone()))
                    .unwrap_or((404, r#"{"ok":false,"error":"NO_ROUTE"}"#.to_string()));
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            }
        });
        (remote, asked)
    }

    fn complete(buffer: &[u8]) -> Option<(String, String, String)> {
        let text = String::from_utf8_lossy(buffer);
        let (head, body) = text.split_once("\r\n\r\n")?;
        let length = head
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.trim()
                    .eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        if body.len() < length {
            return None;
        }
        let mut first = head.lines().next()?.split_whitespace();
        Some((
            first.next()?.to_string(),
            first.next()?.to_string(),
            body[..length].to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn a_call_reads_the_status_and_the_body() {
        let (remote, asked) = fake::serve(vec![
            ("/state", r#"{"ok":true,"paused":false}"#.into()),
            ("/pause", r#"{"ok":true,"paused":true}"#.into()),
        ]);
        assert_eq!(
            remote.get("/state", WAIT).unwrap(),
            (200, r#"{"ok":true,"paused":false}"#.to_string())
        );
        assert_eq!(
            remote.post("/pause", r#"{"paused":true}"#, WAIT).unwrap(),
            (200, r#"{"ok":true,"paused":true}"#.to_string())
        );
        assert_eq!(remote.get("/nope", WAIT).unwrap().0, 404);
        assert_eq!(
            asked.lock().unwrap().as_slice(),
            [
                "GET /state ",
                r#"POST /pause {"paused":true}"#,
                "GET /nope "
            ]
        );
    }

    #[test]
    fn nothing_listening_is_an_error_not_a_hang() {
        let port = free_port().unwrap();
        let error = Remote { port }
            .get("/state", Duration::from_millis(300))
            .unwrap_err();
        assert!(matches!(error, RemoteError::Io(_)), "{error}");
    }

    #[test]
    fn a_body_is_cut_at_its_length_and_a_short_one_is_refused() {
        let answer = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}tail";
        assert_eq!(parse(answer).unwrap(), (200, "{}".to_string()));
        let short = b"HTTP/1.1 200 OK\r\nContent-Length: 20\r\n\r\n{}";
        assert!(matches!(parse(short), Err(RemoteError::Malformed(_))));
        assert!(matches!(parse(b"garbage"), Err(RemoteError::Malformed(_))));
    }
}
