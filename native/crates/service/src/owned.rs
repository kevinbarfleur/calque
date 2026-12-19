//! A service the application starts itself and owns.
//!
//! When no service answers, the application runs the core's server as its
//! child: `python -X utf8 -B <project>\experiences\levelsmith\atelier\serveur.py
//! --port <a free local port>` ([`Launch::core`]).
//!
//! - No console window opens: the child is created without one.
//! - On Windows the child runs inside a job object that kills what it holds
//!   once its last handle closes. The application holds that handle, so the
//!   service ends with the application however it ends, a crash included.
//!   Elsewhere the child is killed when [`OwnedService`] is dropped.
//! - What the child writes is forwarded to the application's log, one line
//!   at a time, and its last lines are kept to explain a failed start.
//! - [`OwnedService::start`] returns once the service answers, or fails
//!   with why: the script is missing, Python is missing, the child stopped,
//!   or it did not answer in time.

use crate::client::{Client, Config};
use crate::error::ServiceError;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt as _, AsyncRead, BufReader};
use tokio::process::{Child, Command};

/// The core's server, under the game repository.
pub const SERVER_SCRIPT: [&str; 4] = ["experiences", "levelsmith", "atelier", "serveur.py"];
/// How many of the child's last lines are kept.
const KEPT_LINES: usize = 20;
/// The pause between two looks at whether the child answers.
const POLL: Duration = Duration::from_millis(150);

/// How to start a service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Where it runs.
    pub directory: Option<PathBuf>,
    /// The local port it is told to listen on.
    pub port: u16,
    /// Variables added to its environment.
    pub env: Vec<(String, String)>,
}

impl Launch {
    /// The core's server in the game repository at `project`, run by
    /// `python` on `port`.
    pub fn core(project: &Path, python: &Path, port: u16) -> Self {
        let script = Self::script(project);
        Self {
            program: python.to_path_buf(),
            args: vec![
                "-X".into(),
                "utf8".into(),
                "-B".into(),
                script.to_string_lossy().into_owned(),
                "--port".into(),
                port.to_string(),
            ],
            directory: Some(project.to_path_buf()),
            port,
            env: Vec::new(),
        }
    }

    /// The same launch, with the variable `name` set to `value`.
    pub fn env(mut self, name: &str, value: &str) -> Self {
        self.env.push((name.to_string(), value.to_string()));
        self
    }

    /// Where the core's server is in the game repository at `project`.
    pub fn script(project: &Path) -> PathBuf {
        SERVER_SCRIPT
            .iter()
            .fold(project.to_path_buf(), |path, part| path.join(part))
    }

    /// The address the service answers on once started.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

/// A local port nothing listens on now.
pub fn free_port() -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    Ok(listener.local_addr()?.port())
}

/// The child's last lines, shared with the tasks that read its output.
type Lines = Arc<Mutex<VecDeque<String>>>;

/// A running service the application started and owns.
pub struct OwnedService {
    child: Child,
    pid: u32,
    address: String,
    lines: Lines,
    #[cfg(windows)]
    _job: job::Job,
}

impl std::fmt::Debug for OwnedService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OwnedService")
            .field("pid", &self.pid)
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl OwnedService {
    /// Starts the service and waits up to `wait` for it to answer.
    pub async fn start(launch: &Launch, wait: Duration) -> Result<Self, ServiceError> {
        let mut command = Command::new(&launch.program);
        command
            .args(&launch.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(directory) = &launch.directory {
            command.current_dir(directory);
        }
        command.envs(launch.env.iter().map(|(name, value)| (name, value)));
        #[cfg(windows)]
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        let mut child = command.spawn().map_err(|error| {
            ServiceError::Discovery(match error.kind() {
                std::io::ErrorKind::NotFound => format!(
                    "{} was not found: install Python or put it on PATH",
                    launch.program.display()
                ),
                _ => format!("{} did not start: {error}", launch.program.display()),
            })
        })?;
        let pid = child.id().unwrap_or_default();

        // In the job before anything else, so it cannot outlive the
        // application even if the wait below fails.
        #[cfg(windows)]
        let job = job::Job::new()
            .and_then(|job| job.assign(&child).map(|()| job))
            .map_err(|error| {
                let _ = child.start_kill();
                ServiceError::Discovery(format!(
                    "the service could not be tied to the application: {error}"
                ))
            })?;

        let lines: Lines = Arc::default();
        if let Some(stdout) = child.stdout.take() {
            tokio::spawn(forward(stdout, pid, false, lines.clone()));
        }
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(forward(stderr, pid, true, lines.clone()));
        }
        let address = launch.address();
        log::info!("started the service as process {pid}, on {address}");

        let mut owned = Self {
            child,
            pid,
            address,
            lines,
            #[cfg(windows)]
            _job: job,
        };
        owned.wait_until_it_answers(wait).await?;
        Ok(owned)
    }

    async fn wait_until_it_answers(&mut self, wait: Duration) -> Result<(), ServiceError> {
        let probe = Client::new(&self.address, &Config::probe())?;
        let started = Instant::now();
        loop {
            if let Ok(Some(status)) = self.child.try_wait() {
                // Its last words arrive with its end: give the readers a moment.
                tokio::time::sleep(POLL).await;
                return Err(ServiceError::Discovery(format!(
                    "the service stopped as it started ({status}){}",
                    self.last_words()
                )));
            }
            if probe.probe().await.is_ok() {
                log::info!(
                    "the service answers on {} after {} ms",
                    self.address,
                    started.elapsed().as_millis()
                );
                return Ok(());
            }
            if started.elapsed() >= wait {
                let _ = self.child.start_kill();
                return Err(ServiceError::Discovery(format!(
                    "the service did not answer within {} s{}",
                    wait.as_secs(),
                    self.last_words()
                )));
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// The child's process id.
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Where it answers.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Whether the child has ended.
    pub fn has_ended(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    /// The child's last lines, oldest first.
    pub fn last_lines(&self) -> Vec<String> {
        self.lines
            .lock()
            .map(|lines| lines.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn last_words(&self) -> String {
        let lines = self.last_lines();
        match lines.last() {
            Some(last) => format!(": {last}"),
            None => String::new(),
        }
    }
}

impl Drop for OwnedService {
    fn drop(&mut self) {
        // The job's handle closes after this and ends anything left.
        let _ = self.child.start_kill();
        log::info!("stopped the service, process {}", self.pid);
    }
}

/// Logs each line the child writes, and keeps the last ones.
async fn forward(stream: impl AsyncRead + Unpin, pid: u32, errors: bool, lines: Lines) {
    let mut reader = BufReader::new(stream).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        let line = line.trim_end().to_string();
        if line.is_empty() {
            continue;
        }
        if errors {
            log::warn!(target: "service", "[{pid}] {line}");
        } else {
            log::info!(target: "service", "[{pid}] {line}");
        }
        if let Ok(mut kept) = lines.lock() {
            if kept.len() == KEPT_LINES {
                kept.pop_front();
            }
            kept.push_back(line);
        }
    }
}

#[cfg(windows)]
mod job {
    //! A job object that kills its processes when its last handle closes.

    use std::io;
    use tokio::process::Child;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    pub struct Job(HANDLE);

    // SAFETY: a job handle is a kernel handle, usable from any thread.
    unsafe impl Send for Job {}
    // SAFETY: the handle is only read after creation.
    unsafe impl Sync for Job {}

    impl Job {
        pub fn new() -> io::Result<Self> {
            // SAFETY: no security attributes and no name: an anonymous job.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(handle);
            // SAFETY: a plain structure of integers, valid when zeroed.
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: the pointer and the size describe `limits`, alive for the call.
            let set = unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&limits).cast(),
                    u32::try_from(std::mem::size_of_val(&limits)).unwrap_or(u32::MAX),
                )
            };
            if set == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }

        pub fn assign(&self, child: &Child) -> io::Result<()> {
            let Some(process) = child.raw_handle() else {
                return Err(io::Error::other("the process has already ended"));
            };
            // SAFETY: both handles are open: the job's is ours, the
            // process's belongs to `child`, borrowed for the call.
            if unsafe { AssignProcessToJobObject(self.0, process as HANDLE) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is ours and closed once. Closing the last
            // handle kills the processes in the job.
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_runs_from_the_project_on_its_port() {
        let project = Path::new("C:/game");
        let launch = Launch::core(project, Path::new("python"), 51234);
        assert_eq!(launch.program, PathBuf::from("python"));
        assert_eq!(launch.args[..3], ["-X", "utf8", "-B"]);
        assert!(launch.args[3].ends_with("serveur.py"));
        assert!(Path::new(&launch.args[3]).starts_with(project));
        assert_eq!(launch.args[4..], ["--port", "51234"]);
        assert_eq!(launch.directory.as_deref(), Some(project));
        assert_eq!(launch.address(), "http://127.0.0.1:51234");
    }

    #[test]
    fn a_free_port_can_be_listened_on() {
        let port = free_port().unwrap();
        assert_ne!(port, 0);
        std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    }

    #[tokio::test]
    async fn a_missing_program_says_what_to_install() {
        let launch = Launch {
            program: PathBuf::from("levelsmith-no-such-program"),
            args: Vec::new(),
            directory: None,
            port: free_port().unwrap(),
            env: Vec::new(),
        };
        let error = OwnedService::start(&launch, Duration::from_secs(1))
            .await
            .unwrap_err();
        assert!(
            matches!(&error, ServiceError::Discovery(text) if text.contains("was not found")),
            "{error}"
        );
    }
}
