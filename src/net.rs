use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use crate::cfg::data_dir;

pub use crate::repos::Repo as RepoDef;

#[derive(Clone)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub digest: Option<String>,
}

use crate::repos::{self, Host};

#[derive(Clone)]
pub struct Release {
    pub tag: String,
    pub published: String,
    pub body: String,
    pub prerelease: bool,
    pub asset: Option<Asset>,
}

pub fn agent() -> ureq::Agent {
    let cfg = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(900)))
        .build();
    ureq::Agent::new_with_config(cfg)
}

/// Turns a GitHub error into something a person can act on.
pub fn gh_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403) | ureq::Error::StatusCode(429) => {
            "GitHub's hourly request limit for this PC was reached. Try again in a while. Answers are cached for 10 minutes.".into()
        }
        ureq::Error::StatusCode(404) => "Not found on GitHub".into(),
        ureq::Error::StatusCode(451) => "GitHub has blocked this project for legal reasons (a copyright takedown), so it cannot be downloaded.".into(),
        other => format!("Could not reach GitHub: {other}"),
    }
}

/// GitHub API GET with a short disk cache. Unauthenticated GitHub allows 60 requests an hour,
/// so restarting the launcher must not spend them all. A stale copy is used when GitHub cannot be reached.
pub fn github_json(key: &str, ttl_secs: u64, url: &str) -> Result<Value, String> {
    api_json(Host::GitHub, key, ttl_secs, url)
}

/// The same for any of the supported hosts.
pub fn api_json(host: Host, key: &str, ttl_secs: u64, url: &str) -> Result<Value, String> {
    let dir = data_dir().join("cache");
    let path = dir.join(format!("{key}.json"));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cached: Option<(u64, Value)> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| Some((v["t"].as_u64()?, v["v"].clone())));
    if let Some((t, v)) = &cached {
        if now.saturating_sub(*t) < ttl_secs {
            return Ok(v.clone());
        }
    }
    let fresh = (|| -> Result<Value, String> {
        let mut resp = agent()
            .get(url)
            .header("User-Agent", "vi-launcher")
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| gh_error(e).replace("GitHub", host.name()))?;
        resp.body_mut().read_json::<Value>().map_err(|e| format!("Bad response: {e}"))
    })();
    match fresh {
        Ok(v) => {
            let _ = fs::create_dir_all(&dir);
            let _ = fs::write(&path, serde_json::json!({ "t": now, "v": v }).to_string());
            Ok(v)
        }
        Err(e) => match cached {
            Some((_, v)) => Ok(v),
            None => Err(e),
        },
    }
}

fn pick_asset(repo: &RepoDef, assets: &[Value]) -> Option<Asset> {
    let mk = |a: &Value| -> Option<Asset> {
        Some(Asset {
            name: a["name"].as_str()?.to_string(),
            url: a["browser_download_url"].as_str()?.to_string(),
            size: a["size"].as_u64().unwrap_or(0),
            digest: a["digest"]
                .as_str()
                .and_then(|d| d.strip_prefix("sha256:"))
                .map(|d| d.to_lowercase()),
        })
    };
    let all: Vec<Asset> = assets.iter().filter_map(mk).collect();
    all.iter()
        .find(|a| repo.exes.iter().any(|e| a.name.eq_ignore_ascii_case(e)))
        .or_else(|| all.iter().find(|a| {
            let n = a.name.to_lowercase();
            repo.exes.is_empty() && n.ends_with(".exe") && !n.contains("setup") && !n.contains("install")
        }))
        .or_else(|| {
            all.iter().find(|a| {
                let n = a.name.to_lowercase();
                n.ends_with(".zip") && n.contains("windows")
            })
        })
        .or_else(|| all.iter().find(|a| a.name.to_lowercase().ends_with(".zip")))
        .or_else(|| all.iter().find(|a| a.name.to_lowercase().ends_with(".exe")))
        .cloned()
}

/// A GitLab release in the shape GitHub uses. Release links may point anywhere, so only files on gitlab.com
/// are kept, and the file name is made safe because it becomes a name on disk.
fn gitlab_release(r: &Value) -> Value {
    let assets: Vec<Value> = r["assets"]["links"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|a| {
            let url = a["direct_asset_url"].as_str().or_else(|| a["url"].as_str())?;
            if !url.starts_with("https://gitlab.com/") {
                return None;
            }
            let label = a["name"].as_str().unwrap_or("");
            let has_kind = |n: &str| n.to_lowercase().ends_with(".zip") || n.to_lowercase().ends_with(".exe");
            let name = if has_kind(label) { label } else { url.split('?').next()?.rsplit('/').next()? };
            let name = safe_name(name);
            (has_kind(&name) && !name.starts_with('.')).then(|| serde_json::json!({ "name": name, "browser_download_url": url }))
        })
        .collect();
    serde_json::json!({ "tag_name": r["tag_name"], "published_at": r["released_at"], "body": r["description"], "assets": assets })
}

pub fn fetch_releases(repo: &RepoDef) -> Result<Vec<Release>, String> {
    let (host, owner) = repos::split_owner(&repo.owner);
    let url = match host {
        Host::GitHub => format!("https://api.github.com/repos/{owner}/{}/releases?per_page=20", repo.repo),
        Host::GitLab => format!("https://gitlab.com/api/v4/projects/{owner}%2F{}/releases?per_page=20", repo.repo),
        Host::Codeberg => format!("https://codeberg.org/api/v1/repos/{owner}/{}/releases?limit=20", repo.repo),
    };
    let v = api_json(host, &format!("releases-{}", repo.id), 600, &url)?;
    let mut arr = v.as_array().ok_or("Unexpected response")?.clone();
    if host == Host::GitLab {
        arr = arr.iter().map(gitlab_release).collect();
    }
    if host == Host::Codeberg {
        // same shape as GitHub, but the file names are not restricted there
        for r in &mut arr {
            if let Some(a) = r["assets"].as_array_mut() {
                for x in a.iter_mut() {
                    let n = safe_name(x["name"].as_str().unwrap_or(""));
                    x["name"] = if n.starts_with('.') { Value::Null } else { Value::String(n) };
                }
            }
        }
    }
    let mut out = Vec::new();
    for r in &arr {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let assets = r["assets"].as_array().cloned().unwrap_or_default();
        out.push(Release {
            tag: r["tag_name"].as_str().unwrap_or("?").to_string(),
            published: r["published_at"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(10)
                .collect(),
            body: r["body"].as_str().unwrap_or("").to_string(),
            prerelease: r["prerelease"].as_bool().unwrap_or(false),
            asset: pick_asset(repo, &assets),
        });
    }
    Ok(out)
}

pub fn safe_name(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

pub fn build_dir(repo_id: &str, tag: &str) -> PathBuf {
    data_dir().join("builds").join(repo_id).join(safe_name(tag))
}

pub fn find_exe(dir: &Path, names: &[String]) -> Option<PathBuf> {
    fn walk(dir: &Path, names: &[String], depth: u32, best: &mut Option<(u64, PathBuf)>) -> Option<PathBuf> {
        let rd = fs::read_dir(dir).ok()?;
        let mut subdirs = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                subdirs.push(p);
            } else if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                if !names.is_empty() {
                    if names.iter().any(|x| x.eq_ignore_ascii_case(n)) {
                        return Some(p);
                    }
                } else {
                    let l = n.to_lowercase();
                    if l.ends_with(".exe") && !l.contains("unins") && !l.contains("setup") && !l.contains("crash") {
                        let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
                        if best.as_ref().map(|b| sz > b.0).unwrap_or(true) {
                            *best = Some((sz, p.clone()));
                        }
                    }
                }
            }
        }
        if depth > 0 {
            for s in subdirs {
                if let Some(f) = walk(&s, names, depth - 1, best) {
                    return Some(f);
                }
            }
        }
        None
    }
    let mut best = None;
    walk(dir, names, 3, &mut best).or_else(|| best.map(|b| b.1))
}

/// Looks for a hash for `asset_name` in the release notes (a line that mentions the file name).
fn hash_from_notes(body: &str, asset_name: &str) -> Option<String> {
    let needle = asset_name.to_lowercase();
    for line in body.lines() {
        if !line.to_lowercase().contains(&needle) {
            continue;
        }
        for tok in line.split(|c: char| !c.is_ascii_hexdigit()) {
            if tok.len() == 64 {
                return Some(tok.to_lowercase());
            }
        }
    }
    None
}

/// The SHA-256 the publisher gave for this release's file, if any.
pub fn published_hash(rel: &Release) -> Option<String> {
    let a = rel.asset.as_ref()?;
    a.digest.clone().or_else(|| hash_from_notes(&rel.body, &a.name))
}

pub enum Verify {
    Verified(String),
    NotPublished(String),
}

pub fn install(
    repo: &RepoDef,
    rel: &Release,
    mut progress: impl FnMut(f32, &str),
) -> Result<(PathBuf, Verify), String> {
    let asset = rel.asset.as_ref().ok_or("This release has no downloadable file")?;
    let dir = build_dir(&repo.id, &rel.tag);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join(format!("{}.part", asset.name));
    let dest = dir.join(&asset.name);

    progress(0.0, "Connecting");
    let mut resp = agent()
        .get(&asset.url)
        .header("User-Agent", "GTA6-Launcher")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(451) => "Download failed: GitHub has blocked this project for legal reasons (a copyright takedown).".to_string(),
            e => format!("Download failed: {e}"),
        })?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(asset.size)
        .max(1);

    let mut reader = resp
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024 * 1024)
        .reader();
    let mut out = File::create(&part).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(
            (done as f32 / total as f32).min(1.0) * 0.9,
            &format!("Downloading {:.1} / {:.1} MB", done as f64 / 1e6, total as f64 / 1e6),
        );
    }
    out.flush().ok();
    drop(out);
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();

    progress(0.92, "Verifying SHA-256");
    let expected = asset
        .digest
        .clone()
        .or_else(|| hash_from_notes(&rel.body, &asset.name));
    let verify = match expected {
        Some(exp) if exp == actual => Verify::Verified(actual),
        Some(exp) => {
            let _ = fs::remove_file(&part);
            return Err(format!(
                "Checksum mismatch, file deleted.\nexpected {exp}\nactual   {actual}"
            ));
        }
        None => Verify::NotPublished(actual),
    };

    fs::rename(&part, &dest).map_err(|e| e.to_string())?;

    if asset.name.to_lowercase().ends_with(".zip") {
        progress(0.95, "Unpacking");
        let f = File::open(&dest).map_err(|e| e.to_string())?;
        let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        for i in 0..z.len() {
            let mut e = z.by_index(i).map_err(|e| e.to_string())?;
            let Some(rel_path) = e.enclosed_name() else { continue };
            let target = dir.join(rel_path);
            if e.is_dir() {
                fs::create_dir_all(&target).ok();
            } else {
                if let Some(p) = target.parent() {
                    fs::create_dir_all(p).ok();
                }
                let mut o = File::create(&target).map_err(|e| e.to_string())?;
                std::io::copy(&mut e, &mut o).map_err(|e| e.to_string())?;
            }
        }
    }

    if find_exe(&dir, &repo.exes).is_none() {
        return Err(format!("Installed, but no program ({}) was found in the download", repo.exes.first().map(|s| s.as_str()).unwrap_or(".exe")));
    }
    progress(1.0, "Done");
    Ok((dir, verify))
}

// ------------------------------------------------------------- self update
pub const UPDATE_OWNER: &str = "B1progame";
pub const UPDATE_REPO: &str = "vi-launcher";

#[derive(Clone)]
pub struct Update {
    pub tag: String,
    pub asset: Asset,
}

fn parse_ver(s: &str) -> (u32, u32, u32) {
    let mut it = s.trim_start_matches('v').split('.').map(|x| {
        x.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().unwrap_or(0)
    });
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// Ok(None) when up to date or when the project has no release yet.
pub fn check_update() -> Result<Option<Update>, String> {
    check_update_ttl(120)
}

/// The button in Settings: always asks GitHub, never a saved answer.
pub fn check_update_now() -> Result<Option<Update>, String> {
    check_update_ttl(0)
}

fn check_update_ttl(ttl: u64) -> Result<Option<Update>, String> {
    let url = format!("https://api.github.com/repos/{UPDATE_OWNER}/{UPDATE_REPO}/releases/latest");
    let v = match github_json("update", ttl, &url) {
        Ok(v) => v,
        Err(e) if e.contains("Not found") => return Ok(None),
        Err(e) => return Err(e),
    };
    let tag = v["tag_name"].as_str().unwrap_or("").to_string();
    if parse_ver(&tag) <= parse_ver(env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    for a in &assets {
        let name = a["name"].as_str().unwrap_or("");
        if name.ends_with("windows-x64.exe") {
            return Ok(Some(Update {
                tag,
                asset: Asset {
                    name: name.to_string(),
                    url: a["browser_download_url"].as_str().unwrap_or("").to_string(),
                    size: a["size"].as_u64().unwrap_or(0),
                    digest: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|d| d.to_lowercase()),
                },
            }));
        }
    }
    Ok(None)
}

/// Downloads the new exe next to the running one, checks its SHA-256, swaps it in and starts it.
pub fn apply_update(u: &Update, mut progress: impl FnMut(f32)) -> Result<(), String> {
    let expected = u
        .asset
        .digest
        .clone()
        .ok_or("The release has no published checksum, so the update was not applied")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("No install folder")?;
    let tmp = dir.join("vi-launcher.update.tmp");
    let old = exe.with_extension("old");

    let mut resp = agent()
        .get(&u.asset.url)
        .header("User-Agent", "vi-launcher")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(451) => "Download failed: GitHub has blocked this project for legal reasons (a copyright takedown).".to_string(),
            e => format!("Download failed: {e}"),
        })?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(u.asset.size)
        .max(1);
    let mut reader = resp.body_mut().with_config().limit(512 * 1024 * 1024).reader();
    let mut out = File::create(&tmp).map_err(|e| format!("Cannot write to the install folder: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        let k = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if k == 0 {
            break;
        }
        hasher.update(&buf[..k]);
        out.write_all(&buf[..k]).map_err(|e| e.to_string())?;
        done += k as u64;
        progress((done as f32 / total as f32).min(1.0) * 0.95);
    }
    out.flush().ok();
    drop(out);
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected {
        let _ = fs::remove_file(&tmp);
        return Err("Update checksum mismatch, download discarded".into());
    }
    let _ = fs::remove_file(&old);
    fs::rename(&exe, &old).map_err(|e| format!("Cannot replace the running file: {e}"))?;
    if let Err(e) = fs::rename(&tmp, &exe) {
        let _ = fs::rename(&old, &exe);
        return Err(format!("Cannot install the update: {e}"));
    }
    std::process::Command::new(&exe).spawn().map_err(|e| e.to_string())?;
    progress(1.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gitlab_links_stay_on_gitlab_and_get_safe_names() {
        let r = serde_json::json!({ "tag_name": "v1", "released_at": "2026-01-02T00:00:00Z", "description": "notes", "assets": { "links": [
            { "name": "tool windows.zip", "url": "https://gitlab.com/a/b/uploads/x/tool.zip" },
            { "name": "evil.exe", "url": "https://example.org/evil.exe" },
            { "name": "Windows build", "url": "https://gitlab.com/a/b/uploads/y/app.exe" },
            { "name": "..\\..\\x.exe", "url": "https://gitlab.com/a/b/x.exe" }
        ] } });
        let v = gitlab_release(&r);
        let names: Vec<&str> = v["assets"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["tool_windows.zip", "app.exe"]);
        assert_eq!(v["published_at"], "2026-01-02T00:00:00Z");
    }

    /// Talks to the real hosts: cargo test --release -- --ignored
    #[test]
    #[ignore]
    fn real_public_projects_answer() {
        for link in ["https://codeberg.org/forgejo/forgejo", "https://gitlab.com/gitlab-org/cli"] {
            let (o, r) = repos::parse_link(link).unwrap();
            let def = repos::get(repos::add(&o, &r, "test", ""));
            let rel = fetch_releases(&def).unwrap();
            let head = crate::srcbuild::fetch_head(&def).unwrap();
            println!("{link}: {} releases, newest {}, head {} {}", rel.len(), rel[0].tag, head.sha, head.date);
            assert!(!rel.is_empty() && head.sha.len() == 7 && !head.date.is_empty());
        }
    }
}
