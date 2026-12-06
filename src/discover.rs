//! "Discover": the community tracker at portwatch-vi.xyz, filtered and ranked for this PC's GPU.
//! The data is a fan-run, third-party feed and is shown as reported, never trusted blindly.

use super::*;
use serde_json::Value;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TRACKER_URL: &str = "https://portwatch-vi.xyz/data/tracker.json";

#[derive(Clone)]
pub struct Pick {
    pub id: String,
    pub name: String,
    pub repo: String,
    pub summary: String,
    pub gpus: Vec<String>,
    pub verified: bool,
    pub fps: f32,
    pub playable: f32,
    pub render: f32,
    pub stability: f32,
    pub story: f32,
    pub pushed: String,
    pub stars: u64,
    pub blocker: String,
    pub tier: String,
    /// Why it cannot be used (taken down, archived, repository gone); such entries are listed under "All" only.
    pub off: Option<String>,
    /// PortWatch Lab score (0-100) from testers' reports, the number the site's race is ranked by. 0 = none.
    pub lab: f32,
    pub testers: u32,
    pub crashes: f32,
    /// True when the Lab counts this score (enough testers, every part measured), like the site's race.
    pub counts: bool,
}

#[derive(Clone)]
pub struct Tracker {
    pub updated: String,
    pub picks: Vec<Pick>,
    pub total: usize,
    pub taken: Vec<(String, String)>,
    /// Set when the live tracker could not be reached and a saved copy is shown instead.
    pub offline: Option<String>,
}

fn num(v: &Value) -> f32 {
    v.as_f64()
        .map(|x| x as f32)
        .or_else(|| v.as_bool().map(|b| if b { 1.0 } else { 0.0 }))
        .unwrap_or(0.0)
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// Only plain "owner/name" values become links; anything else from the feed is ignored.
fn safe_repo(r: &str) -> bool {
    let mut parts = r.split('/');
    let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    let ok = |x: &str| !x.is_empty() && x.len() < 100 && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
    ok(a) && ok(b)
}

/// Uses the system DNS first. Only when that cannot find the tracker's host (a router or filter that
/// blocks the domain) it asks Cloudflare's DNS-over-HTTPS for that one host name. The name is public
/// and nothing about you is sent. The connection to the tracker itself stays normal HTTPS.
#[derive(Debug)]
struct FallbackResolver;

impl ureq::unversioned::resolver::Resolver for FallbackResolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        use ureq::unversioned::resolver::Resolver;
        let first = ureq::unversioned::resolver::DefaultResolver::default().resolve(uri, config, timeout);
        if first.is_ok() {
            return first;
        }
        let host = uri.authority().map(|a| a.host().to_string()).ok_or(ureq::Error::HostNotFound)?;
        if host != "portwatch-vi.xyz" {
            return first;
        }
        let mut resp = net::agent()
            .get(&format!("https://1.1.1.1/dns-query?name={host}&type=A"))
            .header("accept", "application/dns-json")
            .call()
            .map_err(|_| ureq::Error::HostNotFound)?;
        let v: Value = resp.body_mut().read_json().map_err(|_| ureq::Error::HostNotFound)?;
        let mut out = self.empty();
        for a in v["Answer"].as_array().into_iter().flatten() {
            if a["type"].as_u64() == Some(1) {
                if let Some(ip) = a["data"].as_str().and_then(|s| s.parse::<std::net::Ipv4Addr>().ok()) {
                    out.push(std::net::SocketAddr::new(std::net::IpAddr::V4(ip), 443));
                }
            }
        }
        if out.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(out) }
    }
}

fn tracker_agent() -> ureq::Agent {
    let cfg = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(Duration::from_secs(60))).build();
    ureq::Agent::with_parts(cfg, ureq::unversioned::transport::DefaultConnector::default(), FallbackResolver)
}

pub fn fetch() -> Result<Tracker, String> {
    let cache = cfg::data_dir().join("cache").join("tracker.json");
    let live: Result<Value, String> = tracker_agent()
        .get(TRACKER_URL)
        .header("User-Agent", "vi-launcher")
        .call()
        .map_err(|e| format!("{e}"))
        .and_then(|mut r| r.body_mut().read_json::<Value>().map_err(|e| format!("unreadable data: {e}")));
    let (v, offline) = match live {
        Ok(v) => {
            let _ = std::fs::create_dir_all(cache.parent().unwrap());
            let _ = std::fs::write(&cache, v.to_string());
            (v, None)
        }
        Err(e) => {
            let hint = if e.contains("11001") || e.to_lowercase().contains("dns") || e.contains("unbekannt") || e.to_lowercase().contains("host") {
                "Your network's DNS cannot find portwatch-vi.xyz (other DNS servers can). Set your DNS to 1.1.1.1 or 8.8.8.8, or turn off a DNS filter or VPN, then press Refresh."
            } else {
                "The tracker could not be reached right now. Press Refresh to try again."
            };
            match std::fs::read_to_string(&cache).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                Some(v) => (v, Some(format!("Showing a saved copy of the tracker. {hint}"))),
                None => return Err(format!("Could not reach the tracker. {hint}")),
            }
        }
    };
    let efforts = v["efforts"].as_array().ok_or("The tracker data has no project list")?;
    let mut picks = Vec::new();
    let mut taken = Vec::new();
    for e in efforts {
        let repo = s(&e["repo"]);
        if safe_repo(&repo) && !e["nuked"].is_null() {
            let note: String = s(&e["nuked"]["note"]).chars().take(220).collect();
            taken.push((repo.to_lowercase(), format!("{} {}", s(&e["nuked"]["at"]), note).trim().to_string()));
        }
        let off = if !e["nuked"].is_null() {
            Some("Taken down".to_string())
        } else if e["stats"]["missing"].as_bool().unwrap_or(false) {
            Some("Repository no longer exists".to_string())
        } else if e["stats"]["archived"].as_bool().unwrap_or(false) {
            Some("Archived".to_string())
        } else if !safe_repo(&repo) {
            Some("No public repository".to_string())
        } else {
            None
        };
        let repo = if safe_repo(&repo) { repo } else { String::new() };
        picks.push(Pick {
            off,
            id: s(&e["id"]),
            name: { let n = s(&e["name"]); if n.is_empty() { s(&e["id"]) } else { n } },
            repo,
            summary: s(&e["summary"]).chars().take(300).collect(),
            gpus: e["gpu"].as_array().map(|a| a.iter().map(s).collect()).unwrap_or_default(),
            verified: e["verification"].as_str() == Some("portwatch"),
            fps: num(&e["gta"]["fps"]),
            playable: num(&e["gta"]["playable"]),
            render: num(&e["gta"]["render"]),
            stability: num(&e["gta"]["stability"]),
            story: num(&e["gta"]["story"]),
            pushed: s(&e["stats"]["pushedAt"]),
            stars: e["stats"]["stars"].as_u64().unwrap_or(0),
            blocker: e["blockers"].get(0).map(s).unwrap_or_default().chars().take(180).collect(),
            tier: s(&e["tier"]),
            lab: 0.0,
            testers: 0,
            crashes: 0.0,
            counts: false,
        });
    }
    merge_lab(&mut picks, &v);
    Ok(Tracker { updated: s(&v["updated"]), picks, total: efforts.len(), taken, offline })
}

/// The graphics-card brands a build really runs on, worked out like the website does: from testers' reports
/// (5+ reports), a brand counts when it reaches half the frame rate of the best brand. Builds whose name says
/// "NVIDIA" can run badly there, and builds with too few reports get no label.
fn runs_on(b: &Value) -> Vec<String> {
    let mut best = [0.0f32; 2];
    let mut rows: [Vec<(String, f32)>; 2] = [Vec::new(), Vec::new()];
    for (i, mode) in ["off", "on"].iter().enumerate() {
        let src = if b["rt"].as_str() == Some(mode) { b } else { &b["modes"][*mode] };
        if let Some(o) = src["byVendor"].as_object() {
            for (n, x) in o {
                let n = n.to_uppercase();
                if !["AMD", "NVIDIA", "INTEL"].contains(&n.as_str()) || x["reports"].as_u64().unwrap_or(0) < 5 || !x["fps"].is_number() {
                    continue;
                }
                let f = num(&x["fps"]);
                best[i] = best[i].max(f);
                rows[i].push((n, f));
            }
        }
    }
    let mut out = Vec::new();
    for n in ["AMD", "NVIDIA", "INTEL"] {
        let hit = (0..2).find_map(|i| rows[i].iter().find(|(k, _)| k == n).map(|(_, f)| (i, *f)));
        if let Some((i, f)) = hit {
            if f >= best[i] * 0.5 {
                out.push(if n == "INTEL" { "Intel".to_string() } else { n.to_string() });
            }
        }
    }
    out
}

fn vendors_for(_p: &Pick, v: &[String]) -> Vec<String> {
    v.to_vec()
}

/// The site's race is ranked by PortWatch Lab (data/community.json), not by the hand-set tracker scores.
/// This folds those scores in so the launcher's order and numbers match the website.
fn merge_lab(picks: &mut Vec<Pick>, tracker: &Value) {
    let cache = cfg::data_dir().join("cache").join("community.json");
    let live = tracker_agent()
        .get("https://portwatch-vi.xyz/data/community.json")
        .header("User-Agent", "vi-launcher")
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_json::<Value>().ok());
    let c = match live {
        Some(v) => {
            let _ = std::fs::write(&cache, v.to_string());
            v
        }
        None => match std::fs::read_to_string(&cache).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
            Some(v) => v,
            None => return,
        },
    };
    let nuked: Vec<String> = tracker["nukedBuilds"].as_array().map(|a| a.iter().map(|n| s(&n["lab"])).collect()).unwrap_or_default();
    let Some(builds) = c["builds"].as_object() else { return };
    for (id, b) in builds {
        if let Some(st) = b["status"].as_str() {
            if st != "testing" {
                continue;
            }
        }
        // the better of the two ray-tracing modes that counts; else the best one so far
        let mut best: Option<(bool, f32, u32, f32, f32, f32)> = None; // counts, score, testers, fps, render, crashes
        for mode in ["off", "on"] {
            let main = b["rt"].as_str() == Some(mode);
            let m = if b["modes"][mode].is_object() { &b["modes"][mode] } else if main { b } else { continue };
            let testers = m["testers"].as_u64().or(if main { b["testers"].as_u64() } else { None }).unwrap_or(0) as u32;
            let tracks = if m["lab"]["tracks"].is_object() { &m["lab"]["tracks"] } else { &b["lab"]["tracks"] };
            let measured = ["perf", "render", "memory"].iter().all(|k| tracks[*k].is_number());
            let score = num(&m["lab"]["score"]).max(num(&m["score"]));
            let g = if m["gta"].is_object() { &m["gta"] } else { &b["gta"] };
            let counts = testers >= 25 && measured && m["lab"]["playable"].as_bool().unwrap_or(true);
            let cand = (counts, score, testers, num(&g["fps"]), num(&g["render"]), num(&b["crashesPerHour"]));
            if best.map(|x| (cand.0, cand.1) > (x.0, x.1)).unwrap_or(true) {
                best = Some(cand);
            }
        }
        let Some((counts, score, testers, fps, render, crashes)) = best else { continue };
        let repo = s(&b["repo"]);
        let eff = s(&b["effortId"]);
        let i = picks.iter().position(|p| (!eff.is_empty() && p.id == eff) || (!repo.is_empty() && p.repo.eq_ignore_ascii_case(&repo)));
        let off = if nuked.contains(id) { Some("Taken down".to_string()) } else { None };
        let vendors = runs_on(b);
        let p = match i {
            Some(i) => &mut picks[i],
            None => {
                picks.push(Pick {
                    id: id.clone(),
                    name: { let n = s(&b["name"]); if n.is_empty() { id.clone() } else { n } },
                    repo: if safe_repo(&repo) { repo } else { String::new() },
                    summary: "Community-tested build from the PortWatch Lab. Check its source before using it.".into(),
                    gpus: vendors,
                    verified: false,
                    fps: 0.0,
                    playable: 1.0,
                    render: 0.0,
                    stability: 0.7,
                    story: 0.0,
                    pushed: String::new(),
                    stars: 0,
                    blocker: String::new(),
                    tier: "lab".into(),
                    off: None,
                    lab: 0.0,
                    testers: 0,
                    crashes: 0.0,
                    counts: false,
                });
                picks.last_mut().unwrap()
            }
        };
        p.gpus = vendors_for(p, &runs_on(b));
        p.lab = score;
        p.counts = counts;
        p.testers = testers;
        p.crashes = crashes;
        p.fps = fps;
        if render > 0.0 {
            p.render = render;
        }
        p.playable = 1.0;
        p.verified = testers >= 25;
        if off.is_some() {
            p.off = off;
        }
    }
}

static AVATAR_ASKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The project owner's GitHub picture, as the website shows it. Downloaded once (88 px) into the cache folder;
/// until then, or if it cannot be fetched, the generated logo is used.
pub fn avatar_tex(ctx: &egui::Context, repo: &str) -> Option<egui::TextureHandle> {
    let owner = repo.split('/').next().filter(|o| !o.is_empty() && safe_repo(repo))?.to_string();
    let key = egui::Id::new(("avatar", owner.to_lowercase()));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return Some(t);
    }
    let path = cfg::data_dir().join("cache").join("avatars").join(format!("{}.png", owner.to_lowercase()));
    if let Ok(bytes) = std::fs::read(&path) {
        let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let ci = egui::ColorImage::from_rgba_unmultiplied([w, h], img.as_raw());
        let t = ctx.load_texture(format!("avatar_{owner}"), ci, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(key, t.clone()));
        return Some(t);
    }
    let first = {
        let mut a = AVATAR_ASKED.lock().ok()?;
        if a.contains(&owner.to_lowercase()) { false } else { a.push(owner.to_lowercase()); true }
    };
    if first {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let url = format!("https://github.com/{owner}.png?size=88");
            if let Ok(mut r) = crate::net::agent().get(&url).header("User-Agent", "vi-launcher").call() {
                if let Ok(b) = r.body_mut().with_config().limit(2_000_000).read_to_vec() {
                    if image::load_from_memory(&b).is_ok() {
                        let _ = std::fs::create_dir_all(path.parent().unwrap());
                        let _ = std::fs::write(&path, b);
                        ctx.request_repaint();
                    }
                }
            }
        });
    }
    None
}

pub fn vendor_of(gpu: &str) -> Option<&'static str> {
    let g = gpu.to_lowercase();
    if g.contains("nvidia") || g.contains("geforce") || g.contains("rtx") || g.contains("gtx") {
        Some("NVIDIA")
    } else if g.contains("amd") || g.contains("radeon") {
        Some("AMD")
    } else if g.contains("intel") || g.contains("arc") {
        Some("Intel")
    } else {
        None
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Hours since an ISO timestamp like 2026-12-01T04:33:10Z.
pub fn age_hours(iso: &str) -> Option<i64> {
    let p = |a: usize, b: usize| iso.get(a..b)?.parse::<i64>().ok();
    let (y, m, d, h) = (p(0, 4)?, p(5, 7)?, p(8, 10)?, p(11, 13).unwrap_or(0));
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(now / 3600 - (days_from_civil(y, m, d) * 24 + h))
}

fn age_text(iso: &str) -> String {
    match age_hours(iso) {
        Some(h) if h < 1 => "pushed just now".into(),
        Some(h) if h < 48 => format!("pushed {h} h ago"),
        Some(h) => format!("pushed {} days ago", h / 24),
        None => "push date unknown".into(),
    }
}

/// Best matches for this GPU vendor, best first.
pub fn rank(t: &Tracker, vendor: Option<&str>) -> Vec<(f32, Pick)> {
    rank_n(t, vendor, 6)
}

/// Everything the tracker lists: usable projects by score first, unusable ones (taken down, archived, gone) last.
pub fn rank_all(t: &Tracker) -> Vec<(f32, Pick)> {
    let mut v = rank_n(t, None, usize::MAX);
    let seen: Vec<String> = v.iter().map(|(_, p)| p.id.clone()).collect();
    let mut rest: Vec<(f32, Pick)> = t.picks.iter().filter(|p| p.off.is_none() && !seen.contains(&p.id)).map(|p| (0.0, p.clone())).collect();
    rest.sort_by(|a, b| b.1.stars.cmp(&a.1.stars));
    v.extend(rest);
    let mut off: Vec<(f32, Pick)> = t.picks.iter().filter(|p| p.off.is_some()).map(|p| (0.0, p.clone())).collect();
    off.sort_by(|a, b| b.1.stars.cmp(&a.1.stars));
    v.extend(off);
    v
}

pub fn rank_n(t: &Tracker, vendor: Option<&str>, limit: usize) -> Vec<(f32, Pick)> {
    let mut v: Vec<(f32, Pick)> = t
        .picks
        .iter()
        .filter(|p| p.off.is_none())
        .filter(|p| match vendor {
            None => true,
            Some(v) => p.gpus.iter().any(|g| g.eq_ignore_ascii_case(v)),
        })
        .map(|p| {
            let mut score = 0.40 * (p.fps / 60.0).min(1.0) + 0.20 * p.render + 0.15 * p.stability + 0.10 * p.story;
            if p.verified {
                score += 0.15;
            }
            if age_hours(&p.pushed).map(|h| h < 72).unwrap_or(false) {
                score += 0.05;
            }
            if p.playable < 0.5 {
                score *= 0.4;
            }
            (if p.counts { p.lab / 100.0 } else { score.min(0.99) }, p.clone())
        })
        .filter(|(sc, _)| *sc > 0.05)
        .collect();
    // the site's order: builds the Lab counts first, by Lab score; then the rest by the older estimate
    v.sort_by(|a, b| b.1.counts.cmp(&a.1.counts).then(b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal)));
    v.truncate(limit);
    v
}

impl App {
    pub fn page_discover(&mut self, ui: &mut Ui, t: f32) {
        let gpu_name = self.sys.as_ref().and_then(|s| s.gpus.first().map(|g| g.name.clone()));
        let own = gpu_name.as_deref().and_then(vendor_of);
        if self.disc_v == 0 {
            self.disc_v = match own {
                Some("AMD") => 2,
                Some("NVIDIA") => 1,
                None if gpu_name.is_some() => 3,
                _ => 0,
            };
        }
        let vendor: Option<&str> = match self.disc_v {
            1 => Some("NVIDIA"),
            2 => Some("AMD"),
            3 => None,
            _ => own,
        };
        let mut add_top = false;
        let mut refresh = false;
        let mut goto: Option<Page> = None;
        let mut add: Option<Pick> = None;
        let mut add_many: Vec<Pick> = Vec::new();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                strong(ui, "Discover", 30.0);
                match (&gpu_name, vendor) {
                    (Some(n), Some(v)) => label(ui, &format!("Builds made for {v} cards, ranked for your {n}"), 14.0, MUTED),
                    (Some(_), None) => label(ui, "Every vendor, ranked by match score", 14.0, MUTED),
                    _ => label(ui, "Reading your GPU...", 14.0, MUTED),
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, "Refresh", vec2(100.0, 34.0), Kind::Ghost, !self.tracker_loading).clicked() {
                    refresh = true;
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for (k, name) in [(1u8, "NVIDIA"), (2, "AMD"), (3, "All")] {
                let sel = self.disc_v == k;
                if button(ui, name, vec2(92.0, 32.0), if sel { Kind::Primary } else { Kind::Ghost }, true).clicked() {
                    self.disc_v = k;
                }
            }
            ui.add_space(10.0);
            if button(ui, "Add the top 10", vec2(150.0, 32.0), Kind::Ghost, self.tracker.as_ref().map(|t| t.is_ok()).unwrap_or(false)).clicked() {
                add_top = true;
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            label(ui, "Data: the PortWatch VI community tracker (portwatch-vi.xyz). Figures are reports from the community unless marked verified, and not checked by this launcher.", 12.0, MUTED);
        });
        ui.add_space(8.0);
        glass().show(ui, |ui| {
            ui.set_width(ui.available_width() - 4.0);
            label(ui, "Beware of fake \"GTA VI PC installers\". The tracker lists dozens of copycat repositories that ship malware. Only use projects whose source you can read, and check release checksums.", 12.5, WARN);
        });
        if let Some(Ok(tr)) = &self.tracker {
            if let Some(o) = &tr.offline {
                ui.add_space(8.0);
                label(ui, o, 12.5, WARN);
            }
        }
        ui.add_space(12.0);

        match &self.tracker {
            None => label(ui, "Loading the tracker...", 14.0, MUTED),
            Some(Err(e)) => {
                label(ui, e, 13.0, BAD);
                label(ui, "Press Refresh to try again.", 12.5, MUTED);
            }
            Some(Ok(tr)) => {
                let picks = if self.disc_v == 3 { rank_all(tr) } else { rank_n(tr, vendor, 80) };
                let top: Vec<Pick> = picks.iter().filter(|(_, p)| p.off.is_none()).take(10).map(|(_, p)| p.clone()).collect();
                if add_top {
                    add_many = top;
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if picks.is_empty() {
                        label(ui, "No active public project matches this filter right now. Try All.", 14.0, MUTED);
                    }
                    for (n, (score, p)) in picks.iter().enumerate() {
                        glass().show(ui, |ui| {
                            ui.set_width(ui.available_width() - 4.0);
                            if p.off.is_some() {
                                ui.set_opacity(0.55);
                            }
                            ui.horizontal(|ui| {
                                let (lr, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
                                match avatar_tex(ui.ctx(), &p.repo) {
                                    Some(t) => {
                                        ui.put(lr, egui::Image::new((t.id(), lr.size())).corner_radius(10));
                                    }
                                    None => generic_logo(ui, &p.name, lr, 10),
                                }
                                ui.label(egui::RichText::new(format!("#{}", n + 1)).font(black(22.0)).color(if n == 0 && p.off.is_none() { PINK } else { MUTED }));
                                ui.vertical(|ui| {
                                    strong(ui, &p.name, 19.0);
                                    label(ui, &p.repo, 12.0, MUTED);
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if p.off.is_none() && p.counts {
                                        ui.vertical(|ui| {
                                            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                                                ui.label(egui::RichText::new(format!("{:.1}%", p.lab)).font(black(26.0)).color(TEXT));
                                                label(ui, "Playable", 12.0, MUTED);
                                            });
                                        });
                                    } else if p.off.is_none() && *score > 0.0 {
                                        label(ui, "Waiting for testers", 12.0, MUTED);
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if let Some(o) = &p.off {
                                    chip(ui, o, BAD);
                                }
                                if n == 0 && p.off.is_none() {
                                    chip(ui, "Best match", PINK);
                                }
                                if self.new_ids.contains(&p.repo.to_lowercase()) {
                                    chip(ui, "New on PortWatch", ORANGE);
                                }
                                if p.testers > 0 {
                                    chip(ui, &format!("{} testers", p.testers), if p.testers >= 25 { GOOD } else { WARN });
                                } else if p.verified {
                                    chip(ui, "Verified by PortWatch", GOOD)
                                } else {
                                    chip(ui, "Self-reported", WARN)
                                }
                                if p.crashes > 0.0 {
                                    chip(ui, &format!("{:.2} crashes an hour", p.crashes), MUTED);
                                }
                                let fcol = if p.fps >= 20.0 { GOOD } else if p.fps >= 8.0 { WARN } else { BAD };
                                chip(ui, &format!("{:.0} fps reported", p.fps), fcol);
                                if let Some(v) = vendor {
                                    if p.gpus.iter().any(|g| g.eq_ignore_ascii_case(v)) {
                                        chip(ui, &format!("Made for {v}"), TEXT);
                                    }
                                }
                                if !p.pushed.is_empty() {
                                    chip(ui, &age_text(&p.pushed), MUTED);
                                }
                                if p.stars > 0 {
                                    chip(ui, &format!("{} stars", p.stars), MUTED);
                                }
                            });
                            ui.add_space(6.0);
                            label(ui, &p.summary, 13.0, TEXT);
                            if !p.blocker.is_empty() {
                                ui.add_space(4.0);
                                label(ui, &format!("Known issue: {}", p.blocker), 12.5, MUTED);
                            }
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if !p.repo.is_empty() && button(ui, "Open on GitHub", vec2(160.0, 36.0), Kind::Ghost, true).clicked() {
                                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://github.com/{}", p.repo)));
                                }
                                if p.off.is_some() || p.repo.is_empty() {
                                    label(ui, "Not available to add: shown so the list is complete.", 12.0, MUTED);
                                    return;
                                }
                                match repos::index_of_repo(&p.repo) {
                                    Some(_) => {
                                        if button(ui, "Open in Builds", vec2(150.0, 36.0), Kind::Primary, true).clicked() {
                                            goto = Some(Page::Builds);
                                        }
                                        chip(ui, "In your launcher", GOOD);
                                    }
                                    None => {
                                        if button(ui, "Add to launcher", vec2(170.0, 36.0), Kind::Primary, true).clicked() {
                                            add = Some(p.clone());
                                        }
                                        label(ui, "Adds it to Builds: install a release or build the newest source.", 12.0, MUTED);
                                    }
                                }
                            });
                        });
                        ui.add_space(10.0);
                    }
                    label(
                        ui,
                        &format!(
                            "{} projects tracked, {} shown. Updated {}. Foxhound is also in this launcher but is not tracked by PortWatch.",
                            tr.total,
                            picks.len(),
                            tr.updated.chars().take(10).collect::<String>()
                        ),
                        12.0,
                        MUTED,
                    );
                });
            }
        }

        if !add_many.is_empty() {
            let mut n = 0;
            for p in &add_many {
                if repos::index_of_repo(&p.repo).is_none() {
                    let (o, r) = p.repo.split_once('/').unwrap_or(("", ""));
                    self.add_repo(o, r, &p.name, &p.summary);
                    n += 1;
                }
            }
            self.toast(if n == 0 { "The top 10 are already in your launcher".to_string() } else { format!("{n} builds added to Builds") });
        }
        if refresh {
            self.tracker = None;
            self.tracker_loading = true;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Tracker(fetch()));
            });
        }
        if let Some(p) = add {
            let (o, r) = p.repo.split_once('/').unwrap_or(("", ""));
            self.add_repo(o, r, &p.name, &p.summary);
            self.toast(format!("{} added to Builds", p.name));
            goto = Some(Page::Builds);
        }
        if let Some(pg) = goto {
            self.page = pg;
            self.page_t0 = t;
        }
    }
}
