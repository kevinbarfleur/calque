//! The Windows endpoint: a named pipe only the current user can open.

use super::{BoxStream, ConnectError};
use crate::discovery::random_hex;
use std::ffi::{OsStr, c_void};
use std::fs::File;
use std::io::{self, Write as _};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::path::Path;
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{
    ERROR_PIPE_BUSY, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    CopySid, EqualSid, GetLengthSid, GetTokenInformation, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Every pipe name starts with this, followed by the process id and a
/// random suffix.
const PIPE_PREFIX: &str = r"\\.\pipe\levelsmith-control-";

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

/// Reads a string the system allocated, and frees it.
///
/// # Safety
///
/// `pointer` is a null-terminated UTF-16 string allocated with `LocalAlloc`.
unsafe fn take_local_string(pointer: *mut u16) -> String {
    let mut length = 0;
    // SAFETY: the string ends with a null code unit.
    while unsafe { *pointer.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: `length` code units were just read.
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(pointer, length) });
    // SAFETY: the caller guarantees `LocalAlloc`.
    unsafe { LocalFree(pointer.cast()) };
    text
}

/// The security identifier of the account this process runs as.
pub(crate) struct UserSid {
    /// The SID's bytes, in words so the structure is aligned.
    words: Vec<u32>,
}

impl UserSid {
    pub(crate) fn current() -> io::Result<Self> {
        let mut token: HANDLE = null_mut();
        // SAFETY: the pseudo handle of the current process needs no closing;
        // `token` receives a handle we own.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle was just opened for us.
        let token = unsafe { OwnedHandle::from_raw_handle(token as RawHandle) };
        let mut size = 0u32;
        // SAFETY: a null buffer asks for the size only; the call fails by design.
        unsafe {
            GetTokenInformation(
                token.as_raw_handle() as HANDLE,
                TokenUser,
                null_mut(),
                0,
                &mut size,
            )
        };
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        // `TOKEN_USER` holds a pointer, so the buffer is pointer aligned.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        // SAFETY: the buffer has `size` bytes.
        if unsafe {
            GetTokenInformation(
                token.as_raw_handle() as HANDLE,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                size,
                &mut size,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the call filled a `TOKEN_USER` at the start of the buffer.
        let sid = unsafe { (*(buffer.as_ptr() as *const TOKEN_USER)).User.Sid };
        // SAFETY: `sid` points into `buffer`, which is alive.
        let length = unsafe { GetLengthSid(sid) };
        let mut words = vec![0u32; (length as usize).div_ceil(4)];
        // SAFETY: `words` has at least `length` bytes.
        if unsafe { CopySid(length, words.as_mut_ptr().cast(), sid) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { words })
    }

    pub(crate) fn as_psid(&self) -> PSID {
        self.words.as_ptr() as PSID
    }

    /// The SID's text form, such as `S-1-5-21-…`.
    pub(crate) fn text(&self) -> io::Result<String> {
        sid_text(self.as_psid())
    }

    pub(crate) fn equals(&self, other: PSID) -> bool {
        // SAFETY: both point at valid SIDs.
        unsafe { EqualSid(self.as_psid(), other) != 0 }
    }
}

/// The text form of a SID.
pub(crate) fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text: *mut u16 = null_mut();
    // SAFETY: `sid` is valid; the system allocates `text`.
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: allocated with `LocalAlloc` by the call above.
    Ok(unsafe { take_local_string(text) })
}

/// A security descriptor that lets the current user alone in: owned by the
/// user, with a protected DACL that denies network logons and allows the
/// user. Nothing is inherited from the parent directory.
pub(crate) struct Security {
    descriptor: PSECURITY_DESCRIPTOR,
    attributes: SECURITY_ATTRIBUTES,
}

// SAFETY: the descriptor is never written after it is built, and it is freed
// only on drop.
unsafe impl Send for Security {}
// SAFETY: as above; concurrent readers only.
unsafe impl Sync for Security {}

impl Security {
    pub(crate) fn current_user_only() -> io::Result<Self> {
        let sid = UserSid::current()?.text()?;
        // GA is generic all; NU is the network logon group.
        let sddl = format!("O:{sid}D:P(D;;GA;;;NU)(A;;GA;;;{sid})");
        let sddl = wide(OsStr::new(&sddl));
        let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: `sddl` is null-terminated; the system allocates `descriptor`.
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            descriptor,
            attributes: SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor,
                bInheritHandle: 0,
            },
        })
    }

    fn attributes(&self) -> *const SECURITY_ATTRIBUTES {
        &self.attributes
    }
}

impl Drop for Security {
    fn drop(&mut self) {
        // SAFETY: allocated with `LocalAlloc` by the conversion call.
        unsafe { LocalFree(self.descriptor) };
    }
}

fn create_instance(
    endpoint: &str,
    security: &Security,
    first: bool,
) -> io::Result<NamedPipeServer> {
    let mut options = ServerOptions::new();
    options
        .first_pipe_instance(first)
        .reject_remote_clients(true)
        .access_inbound(true)
        .access_outbound(true);
    // SAFETY: the attributes point at a valid descriptor for the whole call.
    unsafe {
        options.create_with_security_attributes_raw(endpoint, security.attributes() as *mut c_void)
    }
}

pub(crate) struct Listener {
    endpoint: String,
    security: Security,
    /// The instance waiting for the next client.
    next: NamedPipeServer,
}

impl Listener {
    pub(crate) fn bind() -> io::Result<Self> {
        let security = Security::current_user_only()?;
        let endpoint = format!("{PIPE_PREFIX}{}-{}", std::process::id(), random_hex(16)?);
        // The first instance fails if anyone created this name already.
        let next = create_instance(&endpoint, &security, true)?;
        Ok(Self {
            endpoint,
            security,
            next,
        })
    }

    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub(crate) async fn accept(&mut self) -> io::Result<BoxStream> {
        let connected = self.next.connect().await;
        // A new instance waits for the next client before this one is handed out.
        let fresh = create_instance(&self.endpoint, &self.security, false)?;
        let instance = std::mem::replace(&mut self.next, fresh);
        connected?;
        Ok(Box::new(instance))
    }
}

/// Why a pipe cannot be trusted with the token, if it cannot.
fn check_server(handle: HANDLE, pid: Option<u32>) -> Result<(), String> {
    let user = UserSid::current().map_err(|error| error.to_string())?;
    let mut owner: PSID = null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: the handle is an open pipe with read access, which includes
    // reading its owner; the system allocates `descriptor`.
    let status = unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        )
    };
    if status != 0 {
        return Err(format!(
            "its owner could not be read: {}",
            io::Error::from_raw_os_error(status as i32)
        ));
    }
    let owned_by_user = user.equals(owner);
    // SAFETY: allocated by `GetSecurityInfo`; `owner` points into it and is not used after.
    unsafe { LocalFree(descriptor) };
    if !owned_by_user {
        return Err("it belongs to another account".into());
    }
    if let Some(expected) = pid {
        let mut server = 0u32;
        // SAFETY: the handle is the client end of a pipe.
        if unsafe { GetNamedPipeServerProcessId(handle, &mut server) } == 0 {
            return Err(format!(
                "its process could not be read: {}",
                io::Error::last_os_error()
            ));
        }
        if server != expected {
            return Err(format!(
                "process {server} serves it, not process {expected}"
            ));
        }
    }
    Ok(())
}

pub(crate) async fn connect(
    endpoint: &str,
    pid: Option<u32>,
    patience: Duration,
) -> Result<BoxStream, ConnectError> {
    if !endpoint.starts_with(r"\\.\pipe\") {
        return Err(ConnectError::Identity {
            endpoint: endpoint.into(),
            reason: r"a control endpoint is a local named pipe, \\.\pipe\…".into(),
        });
    }
    let deadline = Instant::now() + patience;
    let client = loop {
        match ClientOptions::new().open(endpoint) {
            Ok(client) => break client,
            Err(error)
                if error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                    && Instant::now() < deadline =>
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(ConnectError::NotRunning {
                    endpoint: endpoint.into(),
                });
            }
            Err(source) => {
                return Err(ConnectError::Io {
                    endpoint: endpoint.into(),
                    source,
                });
            }
        }
    };
    check_server(client.as_raw_handle() as HANDLE, pid).map_err(|reason| {
        ConnectError::Identity {
            endpoint: endpoint.into(),
            reason,
        }
    })?;
    Ok(Box::new(client))
}

pub(crate) fn is_live(endpoint: &str) -> bool {
    match ClientOptions::new().open(endpoint) {
        Ok(_) => true,
        Err(error) => error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32),
    }
}

pub(crate) fn write_private_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    let security = Security::current_user_only()?;
    let name = wide(path.as_os_str());
    // SAFETY: `name` is null-terminated and the attributes are valid for the call.
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_WRITE,
            0,
            security.attributes(),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just created for us.
    let mut file = unsafe { File::from_raw_handle(handle as RawHandle) };
    file.write_all(contents)?;
    file.sync_all()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, ACL_SIZE_INFORMATION, AclSizeInformation,
        DACL_SECURITY_INFORMATION, GetAce, GetAclInformation, GetSecurityDescriptorControl,
        SE_DACL_PROTECTED,
    };

    const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
    const ACCESS_DENIED_ACE_TYPE: u8 = 1;
    /// The network logon group.
    const NETWORK_SID: &str = "S-1-5-2";

    /// What a security descriptor says, read back from the system.
    #[derive(Debug)]
    pub(crate) struct Report {
        pub owner: String,
        pub protected: bool,
        /// Each entry of the DACL: allowed or not, and for whom.
        pub entries: Vec<(bool, String)>,
    }

    /// # Safety
    ///
    /// `descriptor` comes from `GetSecurityInfo` or `GetNamedSecurityInfoW`
    /// with the owner and the DACL requested; it is freed here.
    unsafe fn report(descriptor: PSECURITY_DESCRIPTOR, owner: PSID, dacl: *mut ACL) -> Report {
        let mut control = 0u16;
        let mut revision = 0u32;
        unsafe { GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) };
        let mut size = ACL_SIZE_INFORMATION {
            AceCount: 0,
            AclBytesInUse: 0,
            AclBytesFree: 0,
        };
        assert!(
            !dacl.is_null(),
            "the object has no DACL, so anyone may open it"
        );
        assert_ne!(
            unsafe {
                GetAclInformation(
                    dacl,
                    (&mut size as *mut ACL_SIZE_INFORMATION).cast(),
                    std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
                    AclSizeInformation,
                )
            },
            0
        );
        let mut entries = Vec::new();
        for index in 0..size.AceCount {
            let mut ace: *mut c_void = null_mut();
            assert_ne!(unsafe { GetAce(dacl, index, &mut ace) }, 0);
            let header = unsafe { &*(ace as *const ACE_HEADER) };
            assert!(
                header.AceType == ACCESS_ALLOWED_ACE_TYPE
                    || header.AceType == ACCESS_DENIED_ACE_TYPE,
                "unexpected entry type {}",
                header.AceType
            );
            // Allowed and denied entries share one layout.
            let sid = unsafe { &(*(ace as *const ACCESS_ALLOWED_ACE)).SidStart } as *const u32;
            entries.push((
                header.AceType == ACCESS_ALLOWED_ACE_TYPE,
                sid_text(sid as PSID).unwrap(),
            ));
        }
        let owner = sid_text(owner).unwrap();
        unsafe { LocalFree(descriptor) };
        Report {
            owner,
            protected: control & SE_DACL_PROTECTED != 0,
            entries,
        }
    }

    pub(crate) fn report_handle(handle: HANDLE) -> Report {
        let (mut owner, mut dacl, mut descriptor) = (null_mut(), null_mut(), null_mut());
        let status = unsafe {
            GetSecurityInfo(
                handle,
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut owner,
                null_mut(),
                &mut dacl,
                null_mut(),
                &mut descriptor,
            )
        };
        assert_eq!(status, 0);
        unsafe { report(descriptor, owner, dacl) }
    }

    pub(crate) fn report_file(path: &Path) -> Report {
        let name = wide(path.as_os_str());
        let (mut owner, mut dacl, mut descriptor) = (null_mut(), null_mut(), null_mut());
        let status = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut owner,
                null_mut(),
                &mut dacl,
                null_mut(),
                &mut descriptor,
            )
        };
        assert_eq!(status, 0);
        unsafe { report(descriptor, owner, dacl) }
    }

    /// The object is owned by the current user, its DACL is protected, it
    /// allows the current user alone and denies nothing but network logons.
    pub(crate) fn assert_current_user_only(report: &Report) {
        let user = UserSid::current().unwrap().text().unwrap();
        assert_eq!(report.owner, user, "{report:?}");
        assert!(report.protected, "the DACL inherits entries: {report:?}");
        let allowed: Vec<_> = report
            .entries
            .iter()
            .filter(|(allowed, _)| *allowed)
            .map(|(_, sid)| sid.as_str())
            .collect();
        assert_eq!(allowed, [user.as_str()], "{report:?}");
        for (allowed, sid) in &report.entries {
            assert!(*allowed || sid == NETWORK_SID, "{report:?}");
        }
    }

    #[tokio::test]
    async fn the_pipe_grants_access_to_the_current_user_only() {
        let listener = Listener::bind().unwrap();
        assert!(listener.endpoint().starts_with(PIPE_PREFIX));
        let client = ClientOptions::new().open(listener.endpoint()).unwrap();
        let report = report_handle(client.as_raw_handle() as HANDLE);
        assert_current_user_only(&report);
    }

    #[test]
    fn a_private_file_grants_access_to_the_current_user_only() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("private.json");
        write_private_file(&path, b"{}").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{}");
        assert_current_user_only(&report_file(&path));
        // An existing file is never reused.
        assert!(write_private_file(&path, b"{}").is_err());
    }

    #[tokio::test]
    async fn nobody_can_create_the_name_first_or_squat_it() {
        let listener = Listener::bind().unwrap();
        let mut options = ServerOptions::new();
        options.first_pipe_instance(true);
        assert!(
            options.create(listener.endpoint()).is_err(),
            "a second first instance must fail"
        );
    }

    #[tokio::test]
    async fn a_client_checks_the_serving_process() {
        let mut listener = Listener::bind().unwrap();
        let endpoint = listener.endpoint().to_string();
        let accepting = tokio::spawn(async move {
            let first = listener.accept().await.unwrap();
            let second = listener.accept().await.unwrap();
            (first, second, listener)
        });
        let patience = Duration::from_secs(5);
        connect(&endpoint, Some(std::process::id()), patience)
            .await
            .unwrap();
        let refused = connect(&endpoint, Some(std::process::id() + 1), patience).await;
        assert!(
            matches!(refused, Err(ConnectError::Identity { .. })),
            "{:?}",
            refused.err()
        );
        let _ = accepting.await.unwrap();
        assert!(matches!(
            connect(r"C:\Windows\win.ini", None, patience).await,
            Err(ConnectError::Identity { .. })
        ));
        assert!(matches!(
            connect(r"\\.\pipe\levelsmith-control-none", None, patience).await,
            Err(ConnectError::NotRunning { .. })
        ));
    }
}
