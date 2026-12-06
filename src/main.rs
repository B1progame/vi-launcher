#![windows_subsystem = "windows"]

mod cfg;
mod net;
mod sys;
mod discover;
mod extras;
mod settings;
mod guide;
mod intro;
mod play;
mod repos;
mod shell;
mod srcbuild;
mod stats;
mod tour;
mod ui;

use std::os::windows::process::CommandExt;
use std::{
    collections::VecDeque,
    path::PathBuf,
    process::{Child, Command},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
};

use cfg::Config;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, TextureHandle,
    Ui, UiBuilder, ViewportCommand,
};
use net::{Release, Verify};
use sys::{BenchResult, SysReport};
use ui::*;

const LOGO_PNG: &[u8] = include_bytes!("../assets/logo_installer.png");
const FORK_PNG: [&[u8]; 2] = [
    include_bytes!("../assets/fork_foxhound.png"),
    include_bytes!("../assets/fork_victory.png"),
];
const LAUNCHER_ICO: &[u8] = include_bytes!("../assets/icons/launcher.ico");
const FORK_ICO: [&[u8]; 2] = [
    include_bytes!("../assets/icons/foxhound.ico"),
    include_bytes!("../assets/icons/victory-nvidia.ico"),
];

struct Logos {
    launcher: TextureHandle,
    forks: [TextureHandle; 2],
    cover: TextureHandle,
}

fn tex(ctx: &egui::Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let img = image::load_from_memory(bytes).expect("embedded asset").to_rgba8();
    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    ctx.load_texture(name, ci, egui::TextureOptions::LINEAR)
}

/// Reads the game's own splash and cover art (read-only) from the game folder.
fn load_game_art(tx: Sender<Msg>, dir: String) {
    std::thread::spawn(move || {
        let d = PathBuf::from(dir);
        let load = |name: &str| -> Option<egui::ColorImage> {
            let img = image::open(d.join(name)).ok()?.to_rgba8();
            Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
        };
        if let Some(i) = load("xbs_splash.png") {
            let _ = tx.send(Msg::Splash(i));
        }
        if let Some(i) = load("xbs_logo_480.png") {
            let _ = tx.send(Msg::Cover(i));
        }
    });
}

fn launch_cwd(repo_id: &str, exe: &std::path::Path, game_dir: &str) -> PathBuf {
    let g = PathBuf::from(game_dir);
    let is_layer = exe.file_name().map(|n| n.eq_ignore_ascii_case("victory.exe")).unwrap_or(false);
    if (repo_id == "victory-nvidia" || is_layer) && g.is_dir() {
        g
    } else {
        exe.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    }
}

/// Desktop shortcut that carries the fork's own logo as its icon.
fn make_shortcut(i: usize, tag: &str, game_dir: &str) -> Result<String, String> {
    let repo = repos::get(i);
    let exe = net::find_exe(&net::build_dir(&repo.id, tag), &repo.exes).ok_or("Build is not installed")?;
    let icons = cfg::data_dir().join("icons");
    std::fs::create_dir_all(&icons).map_err(|e| e.to_string())?;
    let ico = icons.join(format!("{}.ico", repo.id));
    std::fs::write(&ico, FORK_ICO.get(i).copied().unwrap_or(LAUNCHER_ICO)).map_err(|e| e.to_string())?;
    let desktop = dirs::desktop_dir().ok_or("No desktop folder")?;
    let lnk = desktop.join(format!("{}.lnk", repo.title));
    let cwd = launch_cwd(&repo.id, &exe, game_dir);
    let q = |p: &std::path::Path| p.to_string_lossy().replace("'", "''");
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{}';$s.Description='{}';$s.Save()",
        q(&lnk), q(&exe), q(&cwd), q(&ico), repo.title
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(format!("Shortcut \"{}\" created on the desktop", repo.title))
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// A newer release (or, for a build made from source, a newer commit) than what is installed for this project.
fn update_for(cfg: &Config, b: &BuildState, repo_id: &str) -> Option<String> {
    let installed = cfg.active_tag.get(repo_id)?;
    if let Some(sha) = installed.strip_prefix("src-") {
        let head = b.head.as_ref()?;
        return (!head.sha.is_empty() && head.sha != sha).then(|| format!("commit {}", head.sha));
    }
    let latest = b.releases.iter().find(|r| r.asset.is_some())?;
    (&latest.tag != installed).then(|| latest.tag.clone())
}

/// Plain words for a version tag: "src-1a2b3c4" is a program compiled on this PC, anything else a release download.
fn version_name(tag: &str) -> String {
    match tag.strip_prefix("src-") {
        Some(sha) => format!("Own build {sha}"),
        None => format!("Release {tag}"),
    }
}

const TITLE_H: f32 = 58.0;

enum Msg {
    Releases(usize, Result<Vec<Release>, String>),
    Progress(usize, f32, String),
    Installed(usize, String, Result<(bool, String), String>),
    BenchProgress(f32, String),
    BenchDone(BenchResult),
    Sys(SysReport),
    Image(egui::ColorImage),
    Splash(egui::ColorImage),
    Cover(egui::ColorImage),
    Toast(String),
    Stats(stats::Sample),
    Tracker(Result<discover::Tracker, String>),
    Head(usize, Result<srcbuild::Head, String>),
    SrcProgress(usize, String, f32),
    SrcLog(usize, String),
    SrcDone(usize, Result<String, String>),
    Update(Option<net::Update>),
    UpdateProgress(f32),
    UpdateDone,
    UpdateFailed(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Play,
    Stats,
    Discover,
    Builds,
    Bench,
    Settings,
}

struct SrcState {
    step: String,
    frac: f32,
    log: VecDeque<String>,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct BuildState {
    head: Option<srcbuild::Head>,
    head_err: Option<String>,
    src: Option<SrcState>,
    releases: Vec<Release>,
    installed: Vec<bool>,
    /// Versions compiled from source that are on disk (they are not in the release list).
    own: Vec<String>,
    loading: bool,
    error: Option<String>,
    sel: usize,
    progress: Option<(f32, String)>,
    verify: Option<(bool, String)>,
}

struct GameCheck {
    dir_ok: bool,
    exe: Option<String>,
}

struct App {
    cfg: Config,
    page: Page,
    page_t0: f32,
    builds: Vec<BuildState>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    sys: Option<SysReport>,
    bench: Option<BenchResult>,
    bench_running: Option<(f32, String)>,
    bg: Backgrounds,
    logos: Logos,
    stats: VecDeque<stats::Sample>,
    update: Option<net::Update>,
    updating: Option<f32>,
    tracker: Option<Result<discover::Tracker, String>>,
    tracker_loading: bool,
    confirm_src: Option<usize>,
    more_open: bool,
    guide: Option<usize>,
    tour: Option<tour::Tour>,
    stat_t: f32,
    intro_hold: Option<(usize, egui::ColorImage)>,
    was_min: bool,
    new_ids: Vec<String>,
    checking: bool,
    set_sec: usize,
    set_t0: f32,
    disc_v: u8,
    was_running: bool,
    run_t0: f32,
    run_wall: std::time::SystemTime,
    last_exit: Option<i32>,
    crash_note: Option<(String, String, Option<PathBuf>)>,
    pending_clean: Option<usize>,
    pending_delete: Option<(usize, f32)>,
    welcome: bool,
    welcomed: bool,
    intro_exit: Option<f32>,
    reveal_t0: f32,
    intro_done: bool,
    intro_n: usize,
    intro_rx: Option<std::sync::mpsc::Receiver<(usize, egui::ColorImage)>>,
    intro_tex: Option<TextureHandle>,
    intro_idx: usize,
    toasts: Vec<(String, f32)>,
    child: Option<Child>,
    game: GameCheck,
    game_checked: f32,
    now: f32,
}

fn check_game(dir: &str) -> GameCheck {
    let p = PathBuf::from(dir);
    let dir_ok = p.is_dir();
    let mut exe = None;
    if dir_ok {
        if let Ok(rd) = std::fs::read_dir(&p) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.to_lowercase().ends_with(".exe") {
                    if n.eq_ignore_ascii_case("game_scarlett_master.exe") {
                        exe = Some(n);
                        break;
                    }
                    exe.get_or_insert(n);
                }
            }
        }
    }
    GameCheck { dir_ok, exe }
}

fn background_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            v.push(d.join("assets").join("backgrounds"));
        }
    }
    v.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join("backgrounds"));
    v.push(cfg::data_dir().join("backgrounds"));
    v
}

fn open_path(p: &std::path::Path) {
    let _ = Command::new("explorer").arg(p).spawn();
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut v = egui::Visuals::dark();
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = Color32::from_rgb(20, 16, 38);
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = alpha(PINK, 120);
        v.widgets.inactive.bg_fill = Color32::from_white_alpha(18);
        v.widgets.inactive.bg_stroke = Stroke::new(1.2, Color32::from_white_alpha(90));
        v.widgets.hovered.bg_stroke = Stroke::new(1.2, alpha(PINK, 200));
        v.selection.stroke = Stroke::new(1.5, PINK);
        v.widgets.inactive.weak_bg_fill = Color32::from_white_alpha(18);
        v.widgets.hovered.bg_fill = Color32::from_white_alpha(36);
        v.widgets.hovered.weak_bg_fill = Color32::from_white_alpha(36);
        v.extreme_bg_color = Color32::from_rgb(10, 8, 20);
        cc.egui_ctx.set_visuals(v);
        install_fonts(&cc.egui_ctx);
        for th in [egui::Theme::Dark, egui::Theme::Light] {
            cc.egui_ctx.style_mut_of(th, |st| {
                st.spacing.scroll = egui::style::ScrollStyle::solid();
                st.spacing.scroll.bar_width = 9.0;
            });
        }

        let (tx, rx) = channel();
        let ctx = cc.egui_ctx.clone();

        let cfg = Config::load();
        for r in &cfg.extra_repos {
            repos::add(&r.owner, &r.repo, &r.title, &r.tagline);
        }

        // releases for every known project
        for i in 0..repos::len() {
            let tx = tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Releases(i, net::fetch_releases(&repos::get(i))));
                ctx.request_repaint();
            });
        }
        // community tracker used by the Discover page
        {
            let tx = tx.clone();
            // the watcher: re-reads the tracker every 20 minutes while the launcher is open
            std::thread::spawn(move || loop {
                if tx.send(Msg::Tracker(discover::fetch())).is_err() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(1200));
            });
        }
        // newest commit of each project
        for i in 0..repos::len() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Head(i, srcbuild::fetch_head(&repos::get(i))));
            });
        }
        // system info
        {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Sys(sys::collect()));
            });
        }
        // background images
        {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for dir in background_dirs() {
                    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                        .map(|rd| {
                            rd.flatten()
                                .map(|e| e.path())
                                .filter(|p| {
                                    p.extension()
                                        .and_then(|e| e.to_str())
                                        .map(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp"))
                                        .unwrap_or(false)
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if files.is_empty() {
                        continue;
                    }
                    files.sort();
                    for f in files.into_iter().take(12) {
                        if let Ok(img) = image::open(&f) {
                            let img = img.resize(1920, 1080, image::imageops::FilterType::Triangle).to_rgba8();
                            let size = [img.width() as usize, img.height() as usize];
                            let _ = tx.send(Msg::Image(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw())));
                        }
                    }
                    break;
                }
            });
        }

        // live stats sampler and update check
        {
            let tx = tx.clone();
            stats::spawn_sampler(move |s| {
                let _ = tx.send(Msg::Stats(s));
            });
        }
        {
            let tx = tx.clone();
            std::thread::spawn(move || {
                if let Ok(u) = net::check_update() {
                    let _ = tx.send(Msg::Update(u));
                }
            });
        }
        if let Ok(e) = std::env::current_exe() {
            let _ = std::fs::remove_file(e.with_extension("old"));
        }

        let game = check_game(&cfg.game_dir);
        let mut builds: Vec<BuildState> = (0..repos::len()).map(|_| BuildState::default()).collect();
        for b in builds.iter_mut() {
            b.loading = true;
        }
        let page = match std::env::var("GTA6_PAGE").as_deref() {
            Ok("builds") => Page::Builds,
            Ok("stats") => Page::Stats,
            Ok("discover") => Page::Discover,
            Ok("bench") => Page::Bench,
            Ok("settings") => Page::Settings,
            _ => Page::Play,
        };
        let auto_bench = std::env::var("GTA6_BENCH").is_ok();
        let skip_intro = cfg.skip_intro;
        load_game_art(tx.clone(), cfg.game_dir.clone());
        let (intro_n, intro_rx) = intro::start_decoder(skip_intro);
        let mut app = App {
            cfg,
            page,
            page_t0: 0.0,
            builds,
            tx,
            rx,
            sys: None,
            bench: None,
            bench_running: None,
            bg: Backgrounds { textures: Vec::new(), splash: None },
            logos: Logos {
                launcher: tex(&ctx, "logo", LOGO_PNG),
                forks: [tex(&ctx, "fork0", FORK_PNG[0]), tex(&ctx, "fork1", FORK_PNG[1])],
                cover: tex(&ctx, "cover", LOGO_PNG),
            },
            toasts: Vec::new(),
            stats: VecDeque::new(),
            update: None,
            updating: None,
            tracker: None,
            tracker_loading: true,
            confirm_src: None,
            more_open: false,
            guide: std::env::var("GTA6_GUIDE").ok().and_then(|v| v.parse().ok()),
            tour: None,
            stat_t: 0.0,
            intro_hold: None,
            was_min: false,
            new_ids: Vec::new(),
            checking: false,
            set_sec: 0,
            set_t0: -10.0,
            disc_v: 0,
            was_running: false,
            run_t0: 0.0,
            run_wall: std::time::SystemTime::now(),
            last_exit: None,
            crash_note: None,
            pending_clean: None,
            pending_delete: None,
            welcome: false,
            welcomed: std::env::var("GTA6_PAGE").is_ok(),
            intro_exit: None,
            reveal_t0: if skip_intro { -10.0 } else { 1.0e9 },
            intro_done: skip_intro,
            intro_n,
            intro_rx,
            intro_tex: None,
            intro_idx: usize::MAX,
            child: None,
            game,
            game_checked: 0.0,
            now: 0.0,
        };
        if auto_bench {
            app.start_bench();
        }
        app
    }

    fn toast(&mut self, s: impl Into<String>) {
        let s = s.into();
        // the same message is shown once: repeating it just keeps the existing one alive
        if let Some(e) = self.toasts.iter_mut().find(|(m, _)| *m == s) {
            e.1 = self.now;
        } else {
            self.toasts.push((s, self.now));
        }
    }

    fn refresh_installed(&mut self, i: usize) {
        let repo = repos::get(i);
        let b = &mut self.builds[i];
        b.own = std::fs::read_dir(net::build_dir(&repo.id, "x").parent().unwrap_or(std::path::Path::new("")))
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let n = e.file_name().to_string_lossy().to_string();
                        (n.starts_with("src-") && net::find_exe(&e.path(), &repo.exes).is_some()).then_some(n)
                    })
                    .collect()
            })
            .unwrap_or_default();
        b.installed = b
            .releases
            .iter()
            .map(|r| net::find_exe(&net::build_dir(&repos::get(i).id, &r.tag), &repos::get(i).exes).is_some())
            .collect();
    }

    fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Releases(i, r) => {
                    if repos::hidden(i) {
                        continue;
                    }
                    self.builds[i].loading = false;
                    match r {
                        Ok(v) => {
                            self.builds[i].releases = v;
                            self.builds[i].error = None;
                            // select the installed-active tag, else the newest
                            if let Some(tag) = self.cfg.active_tag.get(&repos::get(i).id) {
                                if let Some(p) = self.builds[i].releases.iter().position(|r| &r.tag == tag) {
                                    self.builds[i].sel = p;
                                }
                            }
                            self.refresh_installed(i);
                            self.maybe_auto_update(i);
                        }
                        Err(e) => {
                            self.builds[i].error = Some(e);
                            self.refresh_installed(i);
                        }
                    }
                }
                Msg::Progress(i, f, s) => self.builds[i].progress = Some((f, s)),
                Msg::Installed(i, tag, res) => {
                    self.builds[i].progress = None;
                    match res {
                        Ok((verified, hash)) => {
                            let first = !self.cfg.active_tag.contains_key(&repos::get(i).id);
                            self.builds[i].verify = Some((verified, hash));
                            self.cfg.active_tag.insert(repos::get(i).id.clone(), tag.clone());
                            if self.cfg.active_repo.is_empty() {
                                self.cfg.active_repo = repos::get(i).id.clone();
                            }
                            self.cfg.save();
                            self.refresh_installed(i);
                            self.toast(format!("{} {} installed", repos::get(i).title.clone(), tag));
                            if first {
                                self.guide = Some(i);
                            }
                        }
                        Err(e) => {
                            self.builds[i].error = Some(e.clone());
                            self.toast(format!("Install failed: {}", e.lines().next().unwrap_or("")));
                        }
                    }
                }
                Msg::BenchProgress(f, s) => self.bench_running = Some((f, s)),
                Msg::BenchDone(r) => {
                    self.bench_running = None;
                    let b = &mut self.cfg.best;
                    b.single = b.single.max(r.single);
                    b.multi = b.multi.max(r.multi);
                    b.mem = b.mem.max(r.mem);
                    b.disk_w = b.disk_w.max(r.disk_w);
                    b.disk_r = b.disk_r.max(r.disk_r);
                    self.cfg.bench_history.push(cfg::HistEntry { multi: r.multi, mem: r.mem, disk_w: r.disk_w });
                    let hl = self.cfg.bench_history.len();
                    if hl > 40 {
                        self.cfg.bench_history.drain(0..hl - 40);
                    }
                    self.cfg.save();
                    self.bench = Some(r);
                    self.toast("Benchmark finished");
                }
                Msg::Sys(s) => self.sys = Some(s),
                Msg::Image(img) => {
                    let n = self.bg.textures.len();
                    self.bg.textures.push(ctx.load_texture(format!("bg{n}"), img, egui::TextureOptions::LINEAR));
                }
                Msg::Splash(img) => self.bg.splash = Some(ctx.load_texture("splash", img, egui::TextureOptions::LINEAR)),
                Msg::Cover(img) => self.logos.cover = ctx.load_texture("cover_game", img, egui::TextureOptions::LINEAR),
                Msg::Stats(s) => {
                    self.stat_t = self.now;
                    self.stats.push_back(s);
                    while self.stats.len() > 120 {
                        self.stats.pop_front();
                    }
                }
                Msg::Tracker(r) => {
                    self.tracker_loading = false;
                    if let Ok(tr) = &r {
                        let ids: Vec<String> = tr.picks.iter().filter(|p| p.off.is_none() && p.tier != "lab" && !p.repo.is_empty()).map(|p| p.repo.to_lowercase()).collect();
                        if !self.cfg.seen_tracker.is_empty() {
                            let fresh: Vec<String> = ids.iter().filter(|i| !self.cfg.seen_tracker.contains(i)).cloned().collect();
                            if !fresh.is_empty() {
                                self.toast(format!("{} new build{} on PortWatch. See Discover.", fresh.len(), if fresh.len() == 1 { "" } else { "s" }));
                                self.new_ids.extend(fresh);
                            }
                        }
                        for k in 0..repos::len() {
                            let r = repos::get(k);
                            if tr.taken.iter().any(|(x, _)| *x == format!("{}/{}", r.owner, r.repo).to_lowercase()) {
                                self.toast(format!("{} was taken down. It can no longer be installed.", r.title));
                            }
                        }
                        for i in ids {
                            if !self.cfg.seen_tracker.contains(&i) {
                                self.cfg.seen_tracker.push(i);
                            }
                        }
                        self.cfg.save();
                    }
                    self.tracker = Some(r);
                }
                Msg::Head(i, r) => match r {
                    Ok(h) => {
                        self.builds[i].head = Some(h);
                        self.builds[i].head_err = None;
                    }
                    Err(e) => self.builds[i].head_err = Some(e),
                },
                Msg::SrcProgress(i, s, f) => {
                    if let Some(src) = self.builds[i].src.as_mut() {
                        src.step = s;
                        src.frac = f;
                    }
                }
                Msg::SrcLog(i, l) => {
                    if let Some(src) = self.builds[i].src.as_mut() {
                        src.log.push_back(l.chars().take(150).collect());
                        while src.log.len() > 6 {
                            src.log.pop_front();
                        }
                    }
                }
                Msg::SrcDone(i, r) => {
                    self.builds[i].src = None;
                    match r {
                        Ok(tag) => {
                            let first = !self.cfg.active_tag.contains_key(&repos::get(i).id);
                            self.cfg.active_tag.insert(repos::get(i).id.clone(), tag.clone());
                            self.cfg.active_repo = repos::get(i).id.clone();
                            self.cfg.save();
                            self.builds[i].error = None;
                            self.refresh_installed(i);
                            self.toast(format!("{} built from source ({tag})", repos::get(i).title.clone()));
                            if first {
                                self.guide = Some(i);
                            }
                        }
                        Err(e) => {
                            self.builds[i].error = Some(e.clone());
                            self.toast(format!("Build stopped: {}", e.lines().next().unwrap_or("")));
                        }
                    }
                }
                Msg::Update(u) => {
                    self.update = u;
                    self.checking = false;
                    self.toasts.retain(|(m, _)| m != "Checking for updates");
                }
                Msg::UpdateProgress(f) => self.updating = Some(f),
                Msg::UpdateDone => std::process::exit(0),
                Msg::UpdateFailed(e) => {
                    self.updating = None;
                    self.toast(format!("Update failed: {e}"));
                }
                Msg::Toast(s) => {
                    self.checking = false;
                    self.toasts.retain(|(m, _)| m != "Checking for updates");
                    self.toast(s);
                }
            }
        }
    }

    fn active(&self) -> Option<(usize, String)> {
        let i = repos::index_of_id(&self.cfg.active_repo)?;
        let tag = self.cfg.active_tag.get(&repos::get(i).id)?.clone();
        net::find_exe(&net::build_dir(&repos::get(i).id, &tag), &repos::get(i).exes)?;
        Some((i, tag))
    }

    fn running(&mut self) -> bool {
        if let Some(c) = self.child.as_mut() {
            match c.try_wait() {
                Ok(None) => return true,
                Ok(Some(st)) => {
                    self.last_exit = st.code();
                    self.child = None;
                }
                Err(_) => self.child = None,
            }
        }
        false
    }

    fn launch(&mut self) {
        let Some((i, tag)) = self.active() else {
            self.toast("Install a build first");
            return;
        };
        let repo = &repos::get(i);
        let Some(exe) = net::find_exe(&net::build_dir(&repo.id, &tag), &repo.exes) else {
            self.toast("Build files are missing, reinstall it");
            return;
        };
        let cwd = launch_cwd(&repo.id, &exe, &self.cfg.game_dir);
        let args = self.cfg.launch_args.get(&repo.id).cloned().unwrap_or_default();
        match Command::new(&exe).args(args.split_whitespace()).current_dir(cwd).spawn() {
            Ok(c) => {
                self.child = Some(c);
                self.toast(format!("Started {} {}", repo.title, tag));
            }
            Err(e) => self.toast(format!("Could not start: {e}")),
        }
    }

    fn start_install(&mut self, i: usize) {
        let Some(rel) = self.builds[i].releases.get(self.builds[i].sel).cloned() else { return };
        if self.builds[i].progress.is_some() {
            return;
        }
        self.builds[i].progress = Some((0.0, "Starting".into()));
        self.builds[i].error = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = net::install(&repos::get(i), &rel, |f, s| {
                let _ = tx.send(Msg::Progress(i, f, s.to_string()));
            })
            .map(|(_, v)| match v {
                Verify::Verified(h) => (true, h),
                Verify::NotPublished(h) => (false, h),
            });
            let _ = tx.send(Msg::Installed(i, rel.tag.clone(), r));
        });
    }

    fn copy_victory_to_game(&mut self) {
        let Some(tag) = self.cfg.active_tag.get("victory-nvidia").cloned() else {
            self.toast("Install VIctory NVIDIA first");
            return;
        };
        let Some(src) = net::find_exe(&net::build_dir("victory-nvidia", &tag), &["victory.exe".to_string()]) else {
            self.toast("victory.exe not found");
            return;
        };
        let game = PathBuf::from(&self.cfg.game_dir);
        if !game.join("game_scarlett_master.exe").is_file() {
            self.toast("game_scarlett_master.exe not found in the game folder");
            return;
        }
        match std::fs::copy(&src, game.join("victory.exe")) {
            Ok(_) => self.toast("victory.exe copied next to the game executable"),
            Err(e) => self.toast(format!("Copy failed: {e}")),
        }
    }

    /// Adds a project (from Discover or the start screen) to the list and starts reading its releases.
    pub fn add_repo(&mut self, owner: &str, repo: &str, title: &str, tagline: &str) -> usize {
        if let Some(i) = repos::index_of_repo(&format!("{owner}/{repo}")) {
            return i;
        }
        let i = repos::add(owner, repo, title, tagline);
        let fresh = BuildState { loading: true, ..Default::default() };
        match self.builds.get_mut(i) {
            Some(b) => *b = fresh,
            None => self.builds.push(fresh),
        }
        self.cfg.extra_repos.push(cfg::ExtraRepo { owner: owner.into(), repo: repo.into(), title: title.into(), tagline: tagline.chars().take(160).collect() });
        self.cfg.save();
        let (tx1, tx2) = (self.tx.clone(), self.tx.clone());
        std::thread::spawn(move || {
            let _ = tx1.send(Msg::Releases(i, net::fetch_releases(&repos::get(i))));
        });
        std::thread::spawn(move || {
            let _ = tx2.send(Msg::Head(i, srcbuild::fetch_head(&repos::get(i))));
        });
        i
    }

    /// Text of the newer version for project `i`, if there is one.
    pub fn build_update(&self, i: usize) -> Option<String> {
        update_for(&self.cfg, self.builds.get(i)?, &repos::get(i).id)
    }

    /// One click: a release build installs the newest release; a source build asks before rebuilding.
    pub fn update_build(&mut self, i: usize) {
        let is_src = self.cfg.active_tag.get(&repos::get(i).id).map(|t| t.starts_with("src-")).unwrap_or(false);
        if is_src {
            self.confirm_src = Some(i);
        } else if let Some(p) = self.builds[i].releases.iter().position(|r| r.asset.is_some()) {
            self.builds[i].sel = p;
            self.start_install(i);
        }
    }

    /// With "update builds automatically" on, newer releases of installed builds install by themselves.
    fn maybe_auto_update(&mut self, i: usize) {
        if !self.cfg.auto_update_builds || self.builds[i].progress.is_some() || self.running() {
            return;
        }
        let is_src = self.cfg.active_tag.get(&repos::get(i).id).map(|t| t.starts_with("src-")).unwrap_or(true);
        if is_src {
            return; // building from source is never started without asking
        }
        if let Some(newer) = self.build_update(i) {
            self.toast(format!("Updating {} to {}", repos::get(i).title, newer));
            self.update_build(i);
        }
    }

    fn start_src_build(&mut self, i: usize) {
        if self.builds[i].src.is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.builds[i].error = None;
        self.builds[i].src = Some(SrcState {
            step: "Starting".into(),
            frac: 0.0,
            log: VecDeque::new(),
            cancel: cancel.clone(),
        });
        let (tx1, tx2, tx3) = (self.tx.clone(), self.tx.clone(), self.tx.clone());
        std::thread::spawn(move || {
            let r = srcbuild::build_newest(
                &repos::get(i),
                &cancel,
                |s, f| {
                    let _ = tx1.send(Msg::SrcProgress(i, s.to_string(), f));
                },
                |l| {
                    let _ = tx2.send(Msg::SrcLog(i, l));
                },
            );
            let _ = tx3.send(Msg::SrcDone(i, r));
        });
    }

    fn start_update(&mut self) {
        let Some(u) = self.update.clone() else { return };
        self.updating = Some(0.0);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = net::apply_update(&u, |f| {
                let _ = tx.send(Msg::UpdateProgress(f));
            });
            let _ = tx.send(match r {
                Ok(()) => Msg::UpdateDone,
                Err(e) => Msg::UpdateFailed(e),
            });
        });
    }

    fn start_bench(&mut self) {
        if self.bench_running.is_some() {
            return;
        }
        self.bench_running = Some((0.0, "Starting".into()));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = sys::run_benchmark(|f, s| {
                let _ = tx.send(Msg::BenchProgress(f, s.to_string()));
            });
            let _ = tx.send(Msg::BenchDone(r));
        });
    }

    fn report(&self) -> String {
        let mut s = String::new();
        s.push_str("GTA6 Launcher system report\n===========================\n");
        if let Some(r) = &self.sys {
            s.push_str(&format!("Windows : {}\nCPU     : {} ({} cores / {} threads)\nRAM     : {:.1} GB\n", r.os, r.cpu, r.cores_physical, r.cores_logical, r.ram_gb));
            for g in &r.gpus {
                s.push_str(&format!("GPU     : {} | {} MB VRAM | driver {}\n", g.name, g.vram_mb, g.driver));
            }
            s.push_str(&format!("Frame generation: {}\n", sys::frame_gen_note(r.gpus.first())));
        }
        s.push_str("\nBuilds\n------\n");
        for (i, r) in repos::all().iter().enumerate().filter(|(i, _)| !repos::hidden(*i)) {
            let tag = self.cfg.active_tag.get(&r.id).map(String::as_str).unwrap_or("not installed");
            s.push_str(&format!("{:<16}: {}  ({}/{})\n", r.title, tag, r.owner, r.repo));
            let _ = i;
        }
        s.push_str(&format!("\nGame folder: {}\n", self.cfg.game_dir));
        if let Some(b) = &self.bench {
            s.push_str(&format!(
                "\nBenchmark\n---------\nCPU single : {:.1} Mops/s\nCPU multi  : {:.1} Mops/s ({} threads)\nMemory copy: {:.1} GB/s\nDisk write : {:.0} MB/s\nDisk read  : {:.0} MB/s (may be cached)\n",
                b.single, b.multi, b.threads, b.mem, b.disk_w, b.disk_r
            ));
        }
        s
    }

    // ---------------------------------------------------------------- chrome

    // ----------------------------------------------------------------- pages

    fn page_builds(&mut self, ui: &mut Ui, t: f32) {
        strong(ui, "Builds", 30.0);
        label(ui, "Each project is read from its GitHub releases. Downloads are checked against the published SHA-256 and nothing is started automatically. Add more projects from Discover.", 14.0, MUTED);
        ui.add_space(14.0);
        let mut install: Option<usize> = None;
        let mut refresh: Option<usize> = None;
        let mut activate: Option<(usize, String)> = None;
        let mut copy_game = false;
        let mut shortcut: Option<(usize, String)> = None;
        let mut src_ask: Option<usize> = None;
        let mut update_now: Option<usize> = None;
        let mut guide_open: Option<usize> = None;
        let mut roll: Option<usize> = None;
        let mut clean: Option<usize> = None;
        let mut delete: Option<usize> = None;
        let mut args_changed = false;
        let mut src_stop: Option<usize> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.builds_recommended(ui);
            strong(ui, "Your builds", 20.0);
            ui.add_space(8.0);
            let mut order: Vec<usize> = (0..repos::len()).filter(|k| !repos::hidden(*k)).collect();
            order.sort_by_key(|k| {
                let r = repos::get(*k);
                let key = format!("{}/{}", r.owner, r.repo).to_lowercase();
                matches!(&self.tracker, Some(Ok(tr)) if tr.taken.iter().any(|(x, _)| *x == key))
            });
            for i in order {
                let repo = repos::get(i);
                let taken: Option<String> = match &self.tracker {
                    Some(Ok(tr)) => tr.taken.iter().find(|(r, _)| *r == format!("{}/{}", repo.owner, repo.repo).to_lowercase()).map(|(_, n)| n.clone()),
                    _ => None,
                };
                let blocked = taken.is_some() || self.builds[i].error.as_deref().map(|e| e.contains("blocked this project")).unwrap_or(false);
                let b = &mut self.builds[i];
                let dimmed = blocked;
                glass().show(ui, |ui| {
                    if dimmed {
                        ui.multiply_opacity(0.55);
                    }
                    ui.set_width(ui.available_width() - 4.0);
                    let row_w = ui.available_width();
                    ui.horizontal(|ui| {
                        let (lr, _) = ui.allocate_exact_size(vec2(62.0, 62.0), Sense::hover());
                        shell::repo_logo_with(&self.logos, ui, i, lr, 15);
                        ui.vertical(|ui| {
                            ui.set_max_width((row_w - 62.0 - 390.0).max(280.0));
                            strong(ui, &repo.title, 22.0);
                            label(ui, &repo.tagline, 13.0, MUTED);
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if button(ui, "GitHub", vec2(90.0, 32.0), Kind::Ghost, true).clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://github.com/{}/{}", repo.owner, repo.repo)));
                            }
                            if button(ui, "Refresh", vec2(90.0, 32.0), Kind::Ghost, !b.loading).clicked() {
                                refresh = Some(i);
                            }
                            // built-in projects stay listed, so there is only something to delete once files exist
                            if !repo.builtin || extras::has_files(&repo.id) {
                                let pending = matches!(self.pending_delete, Some((k, at)) if k == i && t - at < 4.0);
                                let idle = b.progress.is_none() && b.src.is_none();
                                let (txt, w) = if pending { ("Click again to delete", 180.0) } else { ("Delete", 90.0) };
                                let hint = if repo.builtin { "Delete its downloaded and built files" } else { "Delete its files and remove it from the launcher" };
                                if button(ui, txt, vec2(w, 32.0), if pending { Kind::Primary } else { Kind::Ghost }, idle).on_hover_text(hint).clicked() {
                                    if pending {
                                        delete = Some(i);
                                    } else {
                                        self.pending_delete = Some((i, t));
                                    }
                                }
                            }
                        });
                    });
                    ui.add_space(8.0);
                    {
                        let (cc, ct) = Self::compat_of(&self.sys, &repo.id);
                        ui.horizontal(|ui| {
                            chip(ui, &ct, cc);
                            label(ui, "A rule of thumb from your GPU, VRAM and RAM", 11.5, MUTED);
                        });
                    }
                    if blocked {
                        ui.add_space(4.0);
                        chip(ui, "TAKEN DOWN", BAD);
                        label(ui, &format!("This project was taken down (copyright notice). {} Installing and building are turned off.", taken.clone().unwrap_or_default()), 12.5, BAD);
                    }
                    // one box that says which of the downloaded or compiled versions actually starts
                    let have: Vec<String> = b
                        .own
                        .iter()
                        .cloned()
                        .chain(b.releases.iter().enumerate().filter(|(k, _)| b.installed.get(*k).copied().unwrap_or(false)).map(|(_, r)| r.tag.clone()))
                        .collect();
                    if !have.is_empty() {
                        let chosen = self.cfg.active_repo == repo.id;
                        let current = self.cfg.active_tag.get(&repo.id).cloned().filter(|c| have.contains(c));
                        ui.add_space(8.0);
                        egui::Frame::new()
                            .fill(Color32::from_white_alpha(8))
                            .stroke(Stroke::new(1.0, if chosen && current.is_some() { alpha(GOOD, 120) } else { Color32::from_white_alpha(26) }))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(560.0);
                                match (&current, chosen) {
                                    (Some(c), true) => {
                                        label(ui, "Play starts this version:", 12.5, MUTED);
                                        strong(ui, &version_name(c), 19.0);
                                    }
                                    _ => {
                                        label(ui, "Play does not start this project right now:", 12.5, MUTED);
                                        strong(ui, "Choose a version below to use it", 16.0);
                                    }
                                }
                                ui.add_space(6.0);
                                for tag in &have {
                                    ui.horizontal(|ui| {
                                        let own = tag.starts_with("src-");
                                        let in_use = chosen && current.as_ref() == Some(tag);
                                        chip(ui, if own { "BUILT ON THIS PC" } else { "RELEASE DOWNLOAD" }, if own { ORANGE } else { crate::stats::SKY });
                                        label(ui, tag.strip_prefix("src-").map(|s| format!("commit {s}")).as_deref().unwrap_or(tag), 13.0, TEXT);
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if button(ui, "Folder", vec2(80.0, 30.0), Kind::Ghost, true).clicked() {
                                                open_path(&net::build_dir(&repo.id, tag));
                                            }
                                            if in_use {
                                                chip(ui, "IN USE", GOOD);
                                            } else if button(ui, "Use this", vec2(100.0, 30.0), Kind::Primary, true).clicked() {
                                                activate = Some((i, tag.clone()));
                                            }
                                        });
                                    });
                                }
                                if have.iter().any(|t| t.starts_with("src-")) {
                                    label(ui, "A build made on this PC holds only the compiled program. A release download can ship extra files the project needs.", 11.5, MUTED);
                                }
                            });
                    }
                    ui.add_space(6.0);
                    if let Some(newer) = update_for(&self.cfg, b, &repo.id) {
                        if b.progress.is_none() && b.src.is_none() {
                            ui.horizontal(|ui| {
                                chip(ui, &format!("Update available: {newer}"), ORANGE);
                                if button(ui, "Update now", vec2(140.0, 34.0), Kind::Primary, true).clicked() {
                                    update_now = Some(i);
                                }
                            });
                            ui.add_space(8.0);
                        }
                    }

                    if b.loading {
                        label(ui, "Loading releases...", 14.0, MUTED);
                    } else if b.releases.is_empty() {
                        label(ui, b.error.as_deref().unwrap_or("No releases found"), 13.0, BAD);
                    } else {
                        let sel_txt = |b: &BuildState, k: usize| {
                            let r = &b.releases[k];
                            format!("{}   ·   {}{}{}", r.tag, r.published, if r.prerelease { "   (pre-release)" } else { "" }, if b.installed.get(k).copied().unwrap_or(false) { "   (downloaded)" } else { "" })
                        };
                        let mut sel = b.sel.min(b.releases.len() - 1);
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt(("rel", i))
                                .width(430.0)
                                .selected_text(sel_txt(b, sel))
                                .show_ui(ui, |ui| {
                                    for k in 0..b.releases.len() {
                                        ui.selectable_value(&mut sel, k, sel_txt(b, k));
                                    }
                                });
                        });
                        b.sel = sel;
                        let rel = &b.releases[sel];
                        ui.add_space(8.0);
                        match &rel.asset {
                            Some(a) => {
                                label(ui, &format!("{}  ·  {:.1} MB", a.name, a.size as f64 / 1e6), 13.0, TEXT);
                                ui.horizontal_wrapped(|ui| match net::published_hash(rel) {
                                    Some(h) => chip(ui, &format!("SHA-256 published  {}...", &h[..12]), GOOD),
                                    None => chip(ui, "No published SHA-256 for this file", WARN),
                                });
                            }
                            None => label(ui, "This release has no downloadable file", 13.0, BAD),
                        }
                        ui.add_space(10.0);

                        let installed = b.installed.get(sel).copied().unwrap_or(false);
                        // "Active" means the one the top bar and Play use, so it needs the project to be the chosen one too
                        let is_active = self.cfg.active_repo == repo.id && self.cfg.active_tag.get(&repo.id) == Some(&rel.tag) && installed;
                        if let Some((f, s)) = &b.progress {
                            progress_bar(ui, Id::new(("pb", i)), *f, 430.0, t);
                            label(ui, s, 13.0, MUTED);
                        } else {
                            ui.horizontal(|ui| {
                                let txt = if installed { "Reinstall" } else { "Download & install" };
                                let ib = button(ui, txt, vec2(190.0, 40.0), Kind::Primary, rel.asset.is_some() && !blocked);
                                if i == 0 || ui.ctx().data(|d| d.get_temp::<Rect>(Id::new(("tour_target", "install".to_string())))).is_none() {
                                    tour::set_target(ui.ctx(), "install", ib.rect);
                                }
                                if ib.clicked() {
                                    install = Some(i);
                                }
                                if installed && !is_active && button(ui, "Use this release", vec2(160.0, 40.0), Kind::Ghost, true).clicked() {
                                    activate = Some((i, rel.tag.clone()));
                                }
                                if installed && button(ui, "Open folder", vec2(130.0, 40.0), Kind::Ghost, true).clicked() {
                                    open_path(&net::build_dir(&repo.id, &rel.tag));
                                }
                                if installed && button(ui, "Next steps", vec2(130.0, 40.0), Kind::Ghost, true).clicked() {
                                    guide_open = Some(i);
                                }
                                if installed && button(ui, "Desktop shortcut", vec2(160.0, 40.0), Kind::Ghost, true).clicked() {
                                    shortcut = Some((i, rel.tag.clone()));
                                }
                                if is_active {
                                    chip(ui, "Active", GOOD);
                                }
                            });
                            let n_inst = b.installed.iter().filter(|x| **x).count();
                            if installed {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Launch arguments").size(12.5).color(MUTED));
                                    let a = self.cfg.launch_args.entry(repo.id.clone()).or_default();
                                    if ui.add(egui::TextEdit::singleline(a).desired_width(300.0).hint_text("optional, for this build only")).lost_focus() {
                                        args_changed = true;
                                    }
                                });
                            }
                            if n_inst > 1 {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if button(ui, "Roll back", vec2(120.0, 34.0), Kind::Ghost, true).clicked() {
                                        roll = Some(i);
                                    }
                                    let pending = self.pending_clean == Some(i);
                                    if button(ui, if pending { "Click again to delete" } else { "Remove other versions" }, vec2(220.0, 34.0), if pending { Kind::Primary } else { Kind::Ghost }, true).clicked() {
                                        if pending {
                                            clean = Some(i);
                                        } else {
                                            self.pending_clean = Some(i);
                                        }
                                    }
                                    label(ui, &format!("{n_inst} versions installed"), 12.0, MUTED);
                                });
                            }
                            if installed && repo.id == "victory-nvidia" {
                                ui.add_space(6.0);
                                if button(ui, "Copy victory.exe next to the game exe", vec2(300.0, 34.0), Kind::Ghost, true).clicked() {
                                    copy_game = true;
                                }
                                label(ui, "That is the setup its README describes. Only this button touches the game folder.", 12.0, MUTED);
                            }
                        }
                        if let Some((ok, h)) = &b.verify {
                            ui.add_space(6.0);
                            if *ok {
                                chip(ui, "Release download: SHA-256 verified", GOOD);
                            } else {
                                chip(ui, &format!("Last install: no published hash, got {}...", &h[..12]), WARN);
                            }
                        }
                        if let Some(e) = &b.error {
                            ui.add_space(6.0);
                            label(ui, e, 13.0, BAD);
                        }
                    }

                    // newest source: build the latest commit instead of a published release
                    ui.add_space(14.0);
                    strong(ui, "Build the newest version", 16.0);
                    match (&b.head, &b.head_err) {
                        (Some(h), _) => label(ui, &format!("Latest commit {}  ·  {}  ·  {}", h.sha, h.date, h.msg), 12.5, MUTED),
                        (None, Some(e)) => label(ui, e, 12.5, WARN),
                        _ => label(ui, "Checking the latest commit...", 12.5, MUTED),
                    }
                    ui.add_space(6.0);
                    if let Some(s) = &b.src {
                        progress_bar(ui, Id::new(("srcpb", i)), s.frac, 560.0, t);
                        label(ui, &s.step, 13.0, TEXT);
                        for l in &s.log {
                            ui.label(egui::RichText::new(l).size(11.0).monospace().color(MUTED));
                        }
                        ui.add_space(6.0);
                        if button(ui, "Cancel build", vec2(150.0, 34.0), Kind::Ghost, true).clicked() {
                            src_stop = Some(i);
                        }
                    } else {
                        let built = b.head.as_ref().map(|h| b.own.contains(&format!("src-{}", h.sha))).unwrap_or(false);
                        ui.horizontal(|ui| {
                            if button(ui, "Build newest from source", vec2(250.0, 40.0), Kind::Ghost, b.head.is_some() && !blocked).clicked() {
                                src_ask = Some(i);
                            }
                            if built {
                                chip(ui, "The newest commit is already built", GOOD);
                            }
                        });
                        label(ui, "Needs Git, Rust and the Visual Studio C++ build tools. Takes 10 to 30 minutes the first time.", 12.0, MUTED);
                        if let Some(e) = &b.error {
                            if b.releases.is_empty() || e.contains("build") || e.contains("not found") {
                                ui.add_space(4.0);
                                label(ui, e, 12.5, BAD);
                            }
                        }
                    }
                });
                ui.add_space(14.0);
            }
        });
        if let Some(i) = update_now {
            self.update_build(i);
        }
        if let Some(i) = roll {
            self.rollback(i);
        }
        if let Some(i) = clean {
            self.pending_clean = None;
            self.remove_other_versions(i);
        }
        if args_changed {
            self.cfg.save();
        }
        if let Some(i) = delete {
            self.pending_delete = None;
            self.delete_build(i);
        }
        if let Some(i) = guide_open {
            self.guide = Some(i);
        }
        if let Some(i) = src_ask {
            self.confirm_src = Some(i);
        }
        if let Some(i) = src_stop {
            if let Some(s) = &self.builds[i].src {
                s.cancel.store(true, Ordering::Relaxed);
            }
        }
        if let Some(i) = install {
            self.start_install(i);
        }
        if let Some(i) = refresh {
            self.builds[i].loading = true;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Releases(i, net::fetch_releases(&repos::get(i))));
                let _ = tx.send(Msg::Head(i, srcbuild::fetch_head(&repos::get(i))));
            });
        }
        if let Some((i, tag)) = activate {
            self.cfg.active_tag.insert(repos::get(i).id.clone(), tag);
            self.cfg.active_repo = repos::get(i).id.clone();
            self.cfg.save();
        }
        if copy_game {
            self.copy_victory_to_game();
        }
        if let Some((i, tag)) = shortcut {
            match make_shortcut(i, &tag, &self.cfg.game_dir) {
                Ok(m) => self.toast(m),
                Err(e) => self.toast(format!("Shortcut failed: {e}")),
            }
        }
    }

    fn tile(&self, ui: &mut Ui, w: f32, name: &str, unit: &str, value: Option<f64>, best: f64, dec: usize) {
        let (rect, _) = ui.allocate_exact_size(vec2(w, 118.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(14), Color32::from_rgba_unmultiplied(14, 11, 28, 205));
        p.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0, Color32::from_white_alpha(26)), egui::StrokeKind::Inside);
        p.text(rect.left_top() + vec2(14.0, 12.0), Align2::LEFT_TOP, name, FontId::proportional(13.0), MUTED);
        let shown = ui.ctx().animate_value_with_time(Id::new(("tile", name)), value.unwrap_or(0.0) as f32, 0.9);
        let txt = if value.is_some() { format!("{:.*}", dec, shown) } else { "-".into() };
        p.text(rect.left_top() + vec2(14.0, 34.0), Align2::LEFT_TOP, txt, FontId::proportional(30.0), TEXT);
        p.text(rect.left_top() + vec2(14.0, 72.0), Align2::LEFT_TOP, unit, FontId::proportional(12.0), MUTED);
        let frac = if best > 0.0 { (shown as f64 / best).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let bar = Rect::from_min_size(rect.left_bottom() + vec2(14.0, -16.0), vec2(rect.width() - 28.0, 6.0));
        p.rect_filled(bar, CornerRadius::same(3), Color32::from_white_alpha(22));
        p.rect_filled(
            Rect::from_min_size(bar.min, vec2((bar.width() * frac).max(6.0), bar.height())),
            CornerRadius::same(3),
            lerp_color(PINK, ORANGE, frac),
        );
    }

    fn page_bench(&mut self, ui: &mut Ui, t: f32) {
        strong(ui, "Benchmark", 30.0);
        label(ui, "Quick CPU, memory and disk tests, plus the system details the projects ask for in bug reports.", 14.0, MUTED);
        ui.add_space(14.0);
        let mut start = false;
        let mut copy = false;
        let mut save = false;
        let mut export = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                match &self.bench_running {
                    Some((f, s)) => {
                        ui.vertical(|ui| {
                            progress_bar(ui, Id::new("bench_pb"), *f, 420.0, t);
                            label(ui, s, 13.0, MUTED);
                        });
                    }
                    None => {
                        if button(ui, "Run benchmark", vec2(210.0, 46.0), Kind::Primary, true).clicked() {
                            start = true;
                        }
                        label(ui, "Takes about 15 seconds. Close other apps for clean numbers.", 13.0, MUTED);
                    }
                }
            });
            ui.add_space(14.0);
            let gap = 12.0;
            let tw = (ui.available_width() - gap * 4.0 - 6.0) / 5.0;
            let b = self.bench.clone();
            let best = self.cfg.best.clone();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                self.tile(ui, tw, "CPU single-thread", "Mops/s", b.as_ref().map(|b| b.single), best.single, 1);
                self.tile(ui, tw, "CPU multi-thread", "Mops/s", b.as_ref().map(|b| b.multi), best.multi, 1);
                self.tile(ui, tw, "Memory copy", "GB/s", b.as_ref().map(|b| b.mem), best.mem, 1);
                self.tile(ui, tw, "Disk write", "MB/s", b.as_ref().map(|b| b.disk_w), best.disk_w, 0);
                self.tile(ui, tw, "Disk read", "MB/s (may be cached)", b.as_ref().map(|b| b.disk_r), best.disk_r, 0);
            });
            label(ui, "Bars compare against your own best run on this PC.", 12.0, MUTED);
            ui.add_space(14.0);
            self.bench_history_card(ui);
            ui.add_space(14.0);
            glass().show(ui, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                strong(ui, "System", 18.0);
                ui.add_space(6.0);
                match &self.sys {
                    None => label(ui, "Reading system information...", 13.0, MUTED),
                    Some(s) => {
                        let row = |ui: &mut Ui, k: &str, v: &str| {
                            ui.horizontal(|ui| {
                                ui.allocate_ui(vec2(110.0, 18.0), |ui| label(ui, k, 13.0, MUTED));
                                label(ui, v, 13.0, TEXT);
                            });
                        };
                        row(ui, "Windows", &s.os);
                        row(ui, "CPU", &format!("{}  ({} cores / {} threads)", s.cpu, s.cores_physical, s.cores_logical));
                        row(ui, "RAM", &format!("{:.1} GB", s.ram_gb));
                        for g in &s.gpus {
                            row(ui, "GPU", &format!("{}  ·  {:.1} GB  ·  driver {}", g.name, g.vram_mb as f64 / 1024.0, g.driver));
                        }
                        row(ui, "Frame gen", &sys::frame_gen_note(s.gpus.first()));
                    }
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if button(ui, "Copy report", vec2(140.0, 38.0), Kind::Ghost, true).clicked() {
                        copy = true;
                    }
                    if button(ui, "Save report", vec2(140.0, 38.0), Kind::Ghost, true).clicked() {
                        save = true;
                    }
                    if button(ui, "Export bug-report zip", vec2(210.0, 38.0), Kind::Primary, true).clicked() {
                        export = true;
                    }
                });
                label(ui, "The zip holds the report, the two newest VIctory play logs and its crash log, which is what the projects ask for.", 12.0, MUTED);
            });
        });
        if start {
            self.start_bench();
        }
        if copy {
            ui.ctx().copy_text(self.report());
            self.toast("Report copied to clipboard");
        }
        if save {
            let p = cfg::data_dir().join("system-report.txt");
            let _ = std::fs::create_dir_all(cfg::data_dir());
            match std::fs::write(&p, self.report()) {
                Ok(_) => {
                    open_path(&cfg::data_dir());
                    self.toast("Report saved");
                }
                Err(e) => self.toast(format!("Save failed: {e}")),
            }
        }
        if export {
            match sys::export_diagnostics(&self.report()) {
                Ok(p) => {
                    let _ = Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
                    self.toast("Bug-report zip created");
                }
                Err(e) => self.toast(format!("Export failed: {e}")),
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let t = ctx.input(|i| i.time) as f32;
        self.now = t;
        self.pump(&ctx);
        self.track_run(t);
        stats::set_phase((t - self.stat_t).clamp(0.0, 1.0));
        if t - self.game_checked > if self.was_running { 30.0 } else { 3.0 } {
            self.game = check_game(&self.cfg.game_dir);
            self.game_checked = t;
        }

        let full = ctx.content_rect();
        let mouse = ctx.input(|i| i.pointer.hover_pos());
        let focus = ctx.animate_value_with_time(Id::new("bg_focus"), if self.page == Page::Play { 1.0 } else { 0.0 }, 0.7);
        paint_background(ui.painter(), full, t, &self.bg, mouse, focus);

        let title = Rect::from_min_size(full.min, vec2(full.width(), TITLE_H));
        let cw = (full.width() - 88.0).min(1240.0);
        let left = full.center().x - cw / 2.0;
        let content = Rect::from_min_max(
            pos2(left, full.top() + TITLE_H + 16.0),
            pos2(left + cw, full.bottom() - 22.0),
        );

        // page transition: fade + slide
        let k = ease_out((t - self.page_t0) / 0.38);
        let shifted = content.translate(vec2(0.0, (1.0 - k) * 22.0));
        let page = self.page;
        ui.scope_builder(UiBuilder::new().max_rect(shifted), |ui| {
            ui.set_clip_rect(content.expand2(vec2(40.0, 0.0)));
            ui.multiply_opacity(k);
            match page {
                Page::Play => self.page_play(ui, t),
                Page::Stats => self.page_stats(ui, t),
                Page::Discover => self.page_discover(ui, t),
                Page::Builds => self.page_builds(ui, t),
                Page::Bench => self.page_bench(ui, t),
                Page::Settings => self.page_settings(ui, t),
            }
        });

        let kbar = ease_out((t - self.reveal_t0 + 0.1) / 0.6);
        self.topbar(ui, title.translate(vec2(0.0, -(1.0 - kbar) * TITLE_H)), t);

        // toasts
        self.toasts.retain(|(_, t0)| t - *t0 < 4.5);
        for (n, (msg, t0)) in self.toasts.iter().rev().take(3).enumerate() {
            let age = t - *t0;
            let a = ease_out(age / 0.3) * (1.0 - ease_out((age - 3.8) / 0.7));
            let galley = ui.painter().layout_no_wrap(msg.clone(), FontId::proportional(14.0), TEXT);
            let size = galley.size() + vec2(36.0, 22.0);
            let r = Rect::from_min_size(
                pos2(full.right() - size.x - 24.0, full.bottom() - 24.0 - size.y - n as f32 * (size.y + 8.0) + (1.0 - a) * 16.0),
                size,
            );
            let fa = (a * 255.0) as u8;
            ui.painter().rect_filled(r, CornerRadius::same(12), Color32::from_rgba_unmultiplied(24, 18, 46, (fa as f32 * 0.96) as u8));
            ui.painter().rect_stroke(r, CornerRadius::same(12), Stroke::new(1.0, alpha(PINK, fa / 2)), egui::StrokeKind::Inside);
            ui.painter().galley(r.min + vec2(18.0, 11.0), galley, Color32::from_white_alpha(fa));
        }

        // consent before running a project's build
        let mut decision: Option<bool> = None;
        if let Some(i) = self.confirm_src {
            egui::Window::new("Build from source")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .frame(glass().fill(Color32::from_rgb(18, 14, 36)))
                .show(&ctx, |ui| {
                    ui.set_width(470.0);
                    strong(ui, &format!("Build {} from source?", repos::get(i).title.clone()), 18.0);
                    ui.add_space(6.0);
                    label(ui, &format!("This downloads the source of {}/{} from GitHub and compiles it on your PC. The project's own build commands run with your user rights, so only continue if you trust it.", repos::get(i).owner.clone(), repos::get(i).repo.clone()), 13.0, TEXT);
                    ui.add_space(6.0);
                    label(ui, "It needs Git, Rust and the Visual Studio C++ build tools, about 10 GB of free disk space and 10 to 30 minutes. Rust may download the exact toolchain the project pins.", 12.5, MUTED);
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if button(ui, "Build it", vec2(150.0, 40.0), Kind::Primary, true).clicked() {
                            decision = Some(true);
                        }
                        if button(ui, "Cancel", vec2(120.0, 40.0), Kind::Ghost, true).clicked() {
                            decision = Some(false);
                        }
                    });
                });
        }
        match decision {
            Some(true) => {
                if let Some(i) = self.confirm_src.take() {
                    self.start_src_build(i);
                }
            }
            Some(false) => self.confirm_src = None,
            None => {}
        }

        self.guide_window(&ctx);
        self.crash_window(&ctx);
        self.shortcuts(&ctx, t);
        self.tour_ui(&ctx, t);
        self.intro(ui, full, t);

        // while a game runs or the window is in the background, draw about 12 times a second so the
        // launcher never competes with the game for the CPU and GPU
        let focused = ctx.input(|i| i.focused);
        // coming back from the taskbar: an undecorated window is restored but not always activated
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if self.was_min && !minimized {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        self.was_min = minimized;
        if self.intro_done && (self.was_running || !focused) {
            ctx.request_repaint_after(std::time::Duration::from_millis(if self.was_running { 80 } else { 120 }));
        } else {
            ctx.request_repaint();
        }
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.03, 0.02, 0.07, 1.0]
    }
}

fn main() -> eframe::Result<()> {
    let mut vp = egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 780.0])
            .with_min_inner_size([1180.0, 680.0])
            .with_decorations(false)
            .with_icon(std::sync::Arc::new({
                let img = image::load_from_memory(LOGO_PNG).expect("logo").to_rgba8();
                egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
            }))
            .with_title("GTA VI Launcher");
    if let Some((w, h)) = std::env::var("GTA6_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
    }) {
        vp = vp.with_inner_size([w, h]);
    }
    if std::env::var("GTA6_TOP").is_ok() {
        vp = vp.with_always_on_top();
    }
    let opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    eframe::run_native("GTA VI Launcher", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
