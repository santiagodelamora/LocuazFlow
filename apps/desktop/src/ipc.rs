//! Single instance and `--toggle` from the command line.
//!
//! The first instance listens on a Unix socket only the user can open. A
//! second launch sends it a message and exits, so binding a desktop
//! shortcut to `locuazflow-desktop --toggle` works where global shortcuts
//! do not (Wayland). Nothing here touches the network.

/// Message that starts or stops a dictation.
pub const TOGGLE: &str = "toggle";
/// Message that brings the window back.
pub const SHOW: &str = "show";

#[cfg(unix)]
mod imp {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    fn socket_path() -> PathBuf {
        match std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
            Some(dir) => PathBuf::from(dir).join("locuazflow.sock"),
            None => {
                let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
                std::env::temp_dir().join(format!("locuazflow-{user}.sock"))
            }
        }
    }

    pub fn send(message: &str) -> std::io::Result<()> {
        let mut stream = UnixStream::connect(socket_path())?;
        writeln!(stream, "{message}")
    }

    pub fn listen(on_message: impl Fn(String) + Send + 'static) -> std::io::Result<()> {
        let path = socket_path();
        // Only reached when no instance answered, so the file is stale.
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        std::thread::Builder::new()
            .name("locuazflow-ipc".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut line = String::new();
                    if BufReader::new(stream).read_line(&mut line).is_ok() {
                        on_message(line.trim().to_owned());
                    }
                }
            })?;
        Ok(())
    }
}

#[cfg(not(unix))]
mod imp {
    pub fn send(_message: &str) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    pub fn listen(_on_message: impl Fn(String) + Send + 'static) -> std::io::Result<()> {
        Ok(())
    }
}

pub use imp::{listen, send};
