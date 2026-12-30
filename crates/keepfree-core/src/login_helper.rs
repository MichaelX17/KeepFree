use serde::Deserialize;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Exit code `keepfree-login` returns when the user closes the login window.
pub const EXIT_CLOSED: i32 = 4;
/// Exit code `keepfree-login` returns on Windows when WebView2 Runtime is missing.
pub const EXIT_NO_WEBVIEW: i32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginStore {
    Gog,
    Steam,
}

impl LoginStore {
    pub fn as_arg(&self) -> &'static str {
        match self {
            Self::Gog => "gog",
            Self::Steam => "steam",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamHelperPayload {
    pub steam_id: Option<String>,
    pub cookies: String,
}

#[derive(Debug, Clone)]
pub enum LoginHelperOutcome {
    GogCode(String),
    SteamSession(SteamHelperPayload),
    Cancelled,
    MissingHelper,
    MissingWebView(String),
    Failed(String),
}

/// Locate the `keepfree-login` helper binary next to our executable, in `helpers/`, or on `PATH`.
pub fn find_login_helper() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "keepfree-login.exe"
    } else {
        "keepfree-login"
    };

    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    {
        let candidates = [dir.join("helpers").join(name), dir.join(name)];
        if let Some(found) = candidates.into_iter().find(|c| c.is_file()) {
            return Some(found);
        }
    }

    #[cfg(debug_assertions)]
    {
        std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|d| d.join(name))
                .find(|p| p.is_file())
        })
    }

    #[cfg(not(debug_assertions))]
    None
}

/// Guard the child process so it terminates if KeepFree exits unexpectedly.
fn guard_command(cmd: &mut Command) {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = cmd;
    }
}

/// Run `keepfree-login --store <store>` blocking on a background thread and parse its stdout/exit code.
pub fn run_login_helper(store: LoginStore) -> LoginHelperOutcome {
    let Some(helper) = find_login_helper() else {
        return LoginHelperOutcome::MissingHelper;
    };

    let mut cmd = Command::new(&helper);
    cmd.arg("--store")
        .arg(store.as_arg())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    guard_command(&mut cmd);

    let output = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            return LoginHelperOutcome::Failed(format!(
                "Could not launch login helper ({}): {}",
                helper.display(),
                e
            ));
        }
    };

    match output.status.code() {
        Some(0) => {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if stdout.is_empty() {
                return LoginHelperOutcome::Failed(
                    "The login window closed without returning credentials.".to_string(),
                );
            }
            match store {
                LoginStore::Gog => LoginHelperOutcome::GogCode(stdout),
                LoginStore::Steam => match serde_json::from_str::<SteamHelperPayload>(&stdout) {
                    Ok(payload) if !payload.cookies.trim().is_empty() => {
                        LoginHelperOutcome::SteamSession(payload)
                    }
                    Ok(_) => LoginHelperOutcome::Failed(
                        "Steam login window returned empty session cookies.".to_string(),
                    ),
                    Err(e) => LoginHelperOutcome::Failed(format!(
                        "Could not parse Steam login helper output: {}",
                        e
                    )),
                },
            }
        }
        Some(EXIT_CLOSED) => LoginHelperOutcome::Cancelled,
        Some(127) if !cfg!(windows) => LoginHelperOutcome::MissingWebView(
            "The login window needs WebKitGTK 4.1, which is not installed. Use the browser paste method below."
                .to_string(),
        ),
        Some(EXIT_NO_WEBVIEW) if cfg!(windows) => LoginHelperOutcome::MissingWebView(
            "The login window needs the Microsoft Edge WebView2 Runtime, which is not installed. Use the browser paste method below."
                .to_string(),
        ),
        other => {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let detail = if stderr.is_empty() {
                format!("exit code {:?}", other)
            } else {
                stderr
            };
            LoginHelperOutcome::Failed(format!("Login window exited unexpectedly: {}", detail))
        }
    }
}
