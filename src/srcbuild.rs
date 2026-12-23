//! Builds the newest commit of a project from source (git clone + cargo), then installs the result
//! next to the downloaded release builds.

use std::{
    fs,
    io::{BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use crate::{
    cfg::data_dir,
    net::{self, RepoDef},
};

use crate::repos::Host;

#[derive(Clone)]
pub struct Head {
    pub sha: String,
    pub date: String,
    pub msg: String,
}

/// Newest commit on the default branch.
pub fn fetch_head(repo: &RepoDef) -> Result<Head, String> {
    let (host, owner) = crate::repos::split_owner(&repo.owner);
    let url = match host {
        Host::GitHub => format!("https://api.github.com/repos/{owner}/{}/commits?per_page=1", repo.repo),
        Host::GitLab => format!("https://gitlab.com/api/v4/projects/{owner}%2F{}/repository/commits?per_page=1", repo.repo),
        Host::Codeberg => format!("https://codeberg.org/api/v1/repos/{owner}/{}/commits?limit=1", repo.repo),
    };
    let v = net::api_json(host, &format!("head-{}", repo.id), 600, &url)?;
    let c = v.get(0).ok_or("No commits found")?;
    if host == Host::GitLab {
        return Ok(Head {
            sha: c["id"].as_str().unwrap_or("").chars().take(7).collect(),
            date: c["committed_date"].as_str().unwrap_or("").chars().take(10).collect(),
            msg: c["title"].as_str().unwrap_or("").to_string(),
        });
    }
    Ok(Head {
        sha: c["sha"].as_str().unwrap_or("").chars().take(7).collect(),
        date: c["commit"]["committer"]["date"].as_str().unwrap_or("").chars().take(10).collect(),
        msg: c["commit"]["message"].as_str().unwrap_or("").lines().next().unwrap_or("").to_string(),
    })
}

fn pump<R: Read + Send + 'static>(r: R, tx: mpsc::Sender<String>) {
    std::thread::spawn(move || {
        for line in BufReader::new(r).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
}

/// Runs a command, streaming its output lines. Ok(true) when it exited with success.
fn run(mut cmd: Command, cancel: &AtomicBool, log: &mut dyn FnMut(String)) -> Result<bool, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(0x0800_0000);
    let mut child = cmd.spawn().map_err(|e| format!("Could not start {:?}: {e}", cmd.get_program()))?;
    let (tx, rx) = mpsc::channel::<String>();
    if let Some(o) = child.stdout.take() {
        pump(o, tx.clone());
    }
    if let Some(e) = child.stderr.take() {
        pump(e, tx.clone());
    }
    drop(tx);
    loop {
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(l) => log(l),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cancelled".into());
        }
    }
    Ok(child.wait().map_err(|e| e.to_string())?.success())
}

fn tool_ok(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// Clones or updates the repository, compiles the newest commit and installs it as `src-<sha>`.
/// Returns the tag the build was installed under.
pub fn build_newest(
    repo: &RepoDef,
    cancel: &AtomicBool,
    mut step: impl FnMut(&str, f32),
    mut log: impl FnMut(String),
) -> Result<String, String> {
    step("Checking tools", 0.01);
    for (tool, hint) in [("git", "winget install Git.Git"), ("cargo", "winget install Rustlang.Rustup")] {
        if !tool_ok(tool) {
            return Err(format!(
                "{tool} was not found. Install it ({hint}), restart your terminal session, then try again."
            ));
        }
    }

    let src = data_dir().join("src").join(&repo.id);
    fs::create_dir_all(src.parent().unwrap_or(&src)).map_err(|e| e.to_string())?;
    let url = repo.web_url();

    if src.join(".git").is_dir() {
        step("Fetching the newest commit", 0.04);
        let mut c = Command::new("git");
        c.args(["-C"]).arg(&src).args(["fetch", "--depth", "1", "origin", "HEAD"]);
        if !run(c, cancel, &mut log)? {
            return Err("git fetch failed".into());
        }
        let mut c = Command::new("git");
        c.args(["-C"]).arg(&src).args(["reset", "--hard", "FETCH_HEAD"]);
        if !run(c, cancel, &mut log)? {
            return Err("git reset failed".into());
        }
    } else {
        step("Downloading the source", 0.04);
        let mut c = Command::new("git");
        c.args(["clone", "--depth", "1", &url]).arg(&src);
        if !run(c, cancel, &mut log)? {
            return Err("git clone failed".into());
        }
    }

    let sha = Command::new("git")
        .args(["-C"])
        .arg(&src)
        .args(["rev-parse", "--short=7", "HEAD"])
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| e.to_string())?;
    let sha = String::from_utf8_lossy(&sha.stdout).trim().to_string();
    if sha.is_empty() {
        return Err("Could not read the commit id".into());
    }
    let tag = format!("src-{sha}");
    let out = net::build_dir(&repo.id, &tag);
    if net::find_exe(&out, &repo.exes).is_some() {
        step("This commit is already built", 1.0);
        return Ok(tag);
    }

    // compile with the project's own documented command
    let mut crates = 0u32;
    step("Compiling", 0.1);
    // compiler warnings are normal for these projects and read like failures, so they are left out of the log
    let mut in_warning = false;
    let ok = {
        let mut counting = |l: String| {
            let t = l.trim_start();
            if t.starts_with("Compiling") || t.starts_with("Building") {
                crates += 1;
                step(&format!("Compiling ({crates} crates so far)"), 0.1 + 0.8 * (1.0 - (-(crates as f32) / 260.0).exp()));
            }
            if shows_in_log(t, &mut in_warning) {
                log(l);
            }
        };
        let mut c;
        if repo.id == "foxhound" {
            c = Command::new("powershell");
            c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "scripts\\build-launcher.ps1", "-Package"]);
        } else if src.join("Cargo.toml").is_file() {
            c = Command::new("cargo");
            c.args(["build", "--release"]);
            if src.join("Cargo.lock").is_file() {
                c.arg("--locked");
            }
            if src.join("apps").join("victory").join("Cargo.toml").is_file() {
                c.args(["-p", "victory"]);
            }
        } else {
            return Err("This project does not use Cargo, so the launcher cannot build it automatically. Open its project page for build steps.".into());
        }
        c.current_dir(&src);
        run(c, cancel, &mut counting)?
    };
    if !ok {
        return Err("The build failed. The last lines of the log above say why.".into());
    }

    step("Installing", 0.95);
    let _ = fs::remove_dir_all(&out);
    if repo.id == "foxhound" {
        copy_dir(&src.join("target").join("foxhound-windows-x64"), &out).map_err(|e| e.to_string())?;
    } else {
        fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        let rel = src.join("target").join("release");
        let mut copied = 0;
        for e in fs::read_dir(&rel).map_err(|e| format!("No build output: {e}"))?.flatten() {
            let p = e.path();
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
            if p.is_file() && (ext == "exe" || ext == "dll") {
                if let Some(n) = p.file_name() {
                    fs::copy(&p, out.join(n)).map_err(|e| e.to_string())?;
                    copied += 1;
                }
            }
        }
        if copied == 0 {
            return Err("The build finished but produced no program.".into());
        }
    }
    if net::find_exe(&out, &repo.exes).is_none() {
        return Err("The build finished but produced no program.".into());
    }
    step("Done", 1.0);
    Ok(tag)
}

/// A warning block starts with "warning" and runs to the next blank line, progress line or error.
fn shows_in_log(line: &str, in_warning: &mut bool) -> bool {
    if line.starts_with("warning") {
        *in_warning = true;
        return false;
    }
    if *in_warning {
        if line.is_empty() {
            *in_warning = false;
            return false;
        }
        if ["error", "Compiling", "Building", "Finished", "Downloaded", "Running"].iter().any(|w| line.starts_with(w)) {
            *in_warning = false;
            return true;
        }
        return false;
    }
    !line.is_empty()
}

#[cfg(test)]
mod tests {
    #[test]
    fn warnings_are_hidden_errors_are_not() {
        let mut w = false;
        let lines = ["Compiling a v1", "warning: unused", "--> src/x.rs", "|", "= note: dead_code", "", "warning: `a` generated 1 warning", "Compiling b v1", "error[E0425]: nope", "--> src/y.rs"];
        let shown: Vec<&str> = lines.iter().copied().filter(|l| super::shows_in_log(l, &mut w)).collect();
        assert_eq!(shown, ["Compiling a v1", "Compiling b v1", "error[E0425]: nope", "--> src/y.rs"]);
    }
}
