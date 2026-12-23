use meow_core::{check_shell_command, SafetyDecision};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ShellOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub used_root: bool,
    pub duration_ms: u64,
}

impl ShellOutput {
    pub fn ok(&self) -> bool {
        self.exit_code == 0
    }

    pub fn combined(&self) -> String {
        let out = self.stdout.trim();
        let err = self.stderr.trim();
        match (out.is_empty(), err.is_empty()) {
            (false, true) => out.to_string(),
            (true, false) => err.to_string(),
            (false, false) => format!("{out}\n{err}"),
            (true, true) => String::new(),
        }
    }
}

/// Checks if running as root or Magisk/su grants root to this shell.
pub fn has_root() -> bool {
    let probe = run_raw_exec("su", &["-c", "id"], Duration::from_secs(3));
    match probe {
        Ok(out) => out.exit_code == 0 && out.stdout.contains("uid=0"),
        Err(_) => false,
    }
}

/// Runs a shell command guarded by the hard anti-brick filter.
/// Uses `su -c` when `prefer_root` is true and root is available; otherwise falls back to `sh -c`.
pub fn run_shell_command(
    command: &str,
    prefer_root: bool,
    timeout_ms: u64,
) -> Result<ShellOutput, String> {
    if let SafetyDecision::Block(reason) = check_shell_command(command) {
        return Err(reason);
    }

    let timeout = Duration::from_millis(timeout_ms.max(500));
    if prefer_root && has_root() {
        let mut out = run_raw_exec("su", &["-c", command], timeout)?;
        out.used_root = true;
        return Ok(out);
    }

    #[cfg(windows)]
    {
        run_raw_exec("cmd", &["/C", command], timeout)
    }
    #[cfg(not(windows))]
    {
        run_raw_exec("sh", &["-c", command], timeout)
    }
}

/// Executes a binary directly with argv vector (no shell interpolation).
pub fn run_direct(program: &str, args: &[&str], timeout_ms: u64) -> Result<ShellOutput, String> {
    run_raw_exec(program, args, Duration::from_millis(timeout_ms.max(500)))
}

fn run_raw_exec(program: &str, args: &[&str], timeout: Duration) -> Result<ShellOutput, String> {
    let start = Instant::now();
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn '{program}': {e}"))?;

    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let output = child
                    .wait_with_output()
                    .map_err(|e| format!("Failed to read output from '{program}': {e}"))?;
                return Ok(ShellOutput {
                    exit_code: output.status.code().unwrap_or(-1),
                    stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                    stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
                    used_root: false,
                    duration_ms: start.elapsed().as_millis() as u64,
                });
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "Command '{program}' timed out after {}ms.",
                        timeout.as_millis()
                    ));
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(e) => return Err(format!("Failed waiting for '{program}': {e}")),
        }
    }
}

/// Escapes a string strictly for passing as a single POSIX argument when a tool needs it.
pub fn escape_android_input_text(text: &str) -> String {
    text.replace(' ', "%s")
}
