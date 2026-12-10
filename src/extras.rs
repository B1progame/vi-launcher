//! Extra features: compatibility check, crash detector, rollback and cleanup, benchmark history,
//! running pill, start with Windows and keyboard shortcuts.

use super::*;
use std::time::SystemTime;
use crate::stats::SKY;
use eframe::egui::Shape;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn set_autostart(on: bool) -> Result<(), String> {
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let val = format!("\"{}\"", exe.display());
        sys::run("reg", &["add", RUN_KEY, "/v", "GTA6Launcher", "/t", "REG_SZ", "/d", &val, "/f"]).map(|_| ()).ok_or_else(|| "could not write the startup entry".to_string())
    } else {
        let _ = sys::run("reg", &["delete", RUN_KEY, "/v", "GTA6Launcher", "/f"]);
        Ok(())
    }
}

fn walk(dir: &std::path::Path, depth: usize, budget: &mut usize, out: &mut Vec<(SystemTime, std::path::PathBuf)>, since: SystemTime) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let p = e.path();
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, budget, out, since);
            }
        } else if let Ok(m) = md.modified() {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            let ext = p.extension().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if m >= since && (ext == "log" || ext == "txt" || ext == "dmp" || name.contains("crash")) {
                out.push((m, p));
            }
        }
    }
}

fn exit_hint(code: Option<i32>) -> Option<&'static str> {
    match code.map(|c| c as u32) {
        Some(0xC000_0135) | Some(0xC000_0139) => Some("Windows reports a missing DLL. Install the Microsoft Visual C++ runtime, and for DLSS builds the NVIDIA files the project's README asks for."),
        Some(0xC000_0005) => Some("The build crashed with an access violation. That is a bug in the build, not your setup: send the bug-report zip to its authors."),
        Some(0xC000_0409) => Some("The build stopped itself after a fatal error. Update your GPU driver, then send the bug-report zip if it repeats."),
        _ => None,
    }
}

impl App {
    /// A quick, honest check of whether this PC fits a build. It is a rule of thumb, not a guarantee.
    pub fn compat_of(sysr: &Option<sys::SysReport>, id: &str) -> (Color32, String) {
        let Some(s) = sysr else { return (MUTED, "Checking your PC".into()) };
        let Some(g) = s.gpus.first() else { return (WARN, "No GPU found".into()) };
        let nv = g.name.to_lowercase().contains("nvidia") || g.name.to_lowercase().contains("geforce") || g.name.to_lowercase().contains("rtx");
        if id == "victory-nvidia" && !nv {
            return (BAD, "Needs an NVIDIA GPU".into());
        }
        let gb = g.vram_mb as f64 / 1024.0;
        if s.ram_gb < 15.0 {
            return (WARN, format!("{:.0} GB RAM is low, 16 GB or more is safer", s.ram_gb));
        }
        if gb < 6.0 {
            return (WARN, format!("{:.0} GB VRAM: expect low settings", gb));
        }
        if gb < 8.0 {
            return (WARN, format!("{:.0} GB VRAM: playable, tight", gb));
        }
        (GOOD, format!("Fits your PC ({:.0} GB VRAM, {:.0} GB RAM)", gb, s.ram_gb))
    }

    pub fn track_run(&mut self, t: f32) {
        let r = self.running();
        if r && !self.was_running {
            self.run_t0 = t;
            self.run_wall = SystemTime::now();
        }
        if !r && self.was_running {
            self.on_game_exit(t);
        }
        self.was_running = r;
    }

    fn on_game_exit(&mut self, t: f32) {
        let secs = t - self.run_t0;
        let code = self.last_exit;
        let abnormal = code.map(|c| c != 0).unwrap_or(false) || secs < 45.0;
        if !abnormal {
            return;
        }
        let mut found: Option<(std::path::PathBuf, String)> = None;
        let mut dirs = vec![PathBuf::from(&self.cfg.game_dir)];
        if let Some((i, tag)) = self.active() {
            dirs.insert(0, net::build_dir(&repos::get(i).id, &tag));
        }
        let since = self.run_wall.checked_sub(std::time::Duration::from_secs(5)).unwrap_or(self.run_wall);
        let mut files = Vec::new();
        for d in &dirs {
            let mut budget = 600usize;
            walk(d, 3, &mut budget, &mut files, since);
        }
        files.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, p) in files.iter().take(4) {
            if let Ok(bytes) = std::fs::read(p) {
                let tail = &bytes[bytes.len().saturating_sub(48_000)..];
                found = Some((p.clone(), String::from_utf8_lossy(tail).to_lowercase()));
                break;
            }
        }
        let mut cause = String::new();
        if let Some((_, text)) = &found {
            let has = |k: &[&str]| k.iter().any(|x| text.contains(x));
            cause = if has(&["device_lost", "device lost", "dxgi_error_device"]) {
                "The GPU driver reset during the run (device lost). Update your GPU driver, close overlays, and lower the resolution or frame generation."
            } else if has(&["out_of_device_memory", "out of memory", "outofmemory", "bad_alloc"]) {
                "The build ran out of video or system memory. Close other apps, lower the resolution and texture quality."
            } else if has(&["nvngx", "streamline", "sl.interposer"]) {
                "It looks like NVIDIA's DLSS or Streamline files are missing or wrong. The project's README explains where to get them."
            } else if has(&["access violation", "0xc0000005"]) {
                "A crash inside the build (access violation). Send the bug-report zip to the authors."
            } else if has(&["dll"]) && has(&["not found", "missing", "failed to load"]) {
                "A DLL could not be loaded. Install the Microsoft Visual C++ runtime and check the project's requirements."
            } else {
                ""
            }
            .to_string();
        }
        if cause.is_empty() {
            cause = exit_hint(code).unwrap_or("The build closed early. There is no clear cause in its logs. Export the bug-report zip so the authors can look.").to_string();
        }
        let secs_txt = if secs < 60.0 { format!("{:.0} seconds", secs) } else { format!("{:.0} minutes", secs / 60.0) };
        let log_dir = found.as_ref().and_then(|(p, _)| p.parent().map(|d| d.to_path_buf()));
        self.crash_note = Some((format!("It ran for {secs_txt} and exited{}.", code.map(|c| format!(" with code 0x{:08X}", c as u32)).unwrap_or_default()), cause, log_dir));
    }

    pub fn crash_window(&mut self, ctx: &egui::Context) {
        let Some((head, cause, dir)) = self.crash_note.clone() else { return };
        let mut close = false;
        let mut open = false;
        let mut export = false;
        egui::Window::new("Stopped")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(glass().fill(Color32::from_rgb(18, 14, 36)))
            .show(ctx, |ui| {
                ui.set_width(500.0);
                strong(ui, "The build stopped early", 20.0);
                ui.add_space(4.0);
                label(ui, &head, 12.5, MUTED);
                ui.add_space(8.0);
                label(ui, &cause, 13.5, TEXT);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if dir.is_some() && button(ui, "Open logs folder", vec2(160.0, 38.0), Kind::Ghost, true).clicked() {
                        open = true;
                    }
                    if button(ui, "Export bug report", vec2(170.0, 38.0), Kind::Primary, true).clicked() {
                        export = true;
                    }
                    if button(ui, "Close", vec2(90.0, 38.0), Kind::Ghost, true).clicked() {
                        close = true;
                    }
                });
            });
        if open {
            if let Some(d) = &dir {
                open_path(d);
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
        if close {
            self.crash_note = None;
        }
    }

    /// Go back to the next older installed version of a project.
    pub fn rollback(&mut self, i: usize) {
        let id = repos::get(i).id.clone();
        let b = &self.builds[i];
        let cur = self.cfg.active_tag.get(&id).cloned().unwrap_or_default();
        let ai = b.releases.iter().position(|r| r.tag == cur);
        let pick = b.releases.iter().enumerate().find(|(k, _)| ai.map(|a| *k > a).unwrap_or(false) && b.installed.get(*k).copied().unwrap_or(false)).map(|(_, r)| r.tag.clone());
        match pick {
            Some(tag) => {
                self.cfg.active_tag.insert(id, tag.clone());
                self.cfg.save();
                self.toast(format!("Rolled back to {tag}"));
            }
            None => self.toast("No older installed version to go back to"),
        }
    }

    /// Delete every installed version of a project except the active one.
    pub fn remove_other_versions(&mut self, i: usize) {
        let id = repos::get(i).id.clone();
        let keep = self.cfg.active_tag.get(&id).cloned().unwrap_or_default();
        let root = build_folders(&id).into_iter().next();
        let mut n = 0;
        if let Some(root) = root {
            if let Ok(rd) = std::fs::read_dir(&root) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if e.path().is_dir() && name != keep && !name.is_empty() && std::fs::remove_dir_all(e.path()).is_ok() {
                        n += 1;
                    }
                }
            }
        }
        self.refresh_installed(i);
        self.toast(format!("Removed {n} old version{}", if n == 1 { "" } else { "s" }));
    }

    /// Every version of a project that is on disk.
    pub fn versions_on_disk(&self, i: usize) -> Vec<String> {
        let b = &self.builds[i];
        b.own
            .iter()
            .cloned()
            .chain(b.releases.iter().enumerate().filter(|(k, _)| b.installed.get(*k).copied().unwrap_or(false)).map(|(_, r)| r.tag.clone()))
            .collect()
    }

    /// After a newer version arrived: remember the older ones so the user can be asked about them.
    pub fn offer_old_cleanup(&mut self, i: usize, new_tag: &str) {
        let old: Vec<String> = self.versions_on_disk(i).into_iter().filter(|t| t != new_tag).collect();
        if !old.is_empty() {
            self.offer_clean = Some((i, new_tag.to_string(), old));
        }
    }

    pub fn cleanup_window(&mut self, ctx: &egui::Context) {
        let Some((i, new_tag, old)) = self.offer_clean.clone() else { return };
        let mut answer: Option<bool> = None;
        egui::Window::new("Delete older versions")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(glass().fill(Color32::from_rgb(18, 14, 36)))
            .show(ctx, |ui| {
                ui.set_width(440.0);
                strong(ui, "Delete the older versions?", 18.0);
                ui.add_space(6.0);
                label(ui, &format!("{}: {} is ready. These are still on your disk:", repos::get(i).title, version_name(&new_tag)), 13.0, TEXT);
                ui.add_space(6.0);
                for t in &old {
                    label(ui, &version_name(t), 13.0, MUTED);
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if button(ui, "Delete older versions", vec2(200.0, 38.0), Kind::Primary, true).clicked() {
                        answer = Some(true);
                    }
                    if button(ui, "Keep them", vec2(120.0, 38.0), Kind::Ghost, true).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if let Some(yes) = answer {
            self.offer_clean = None;
            if yes {
                for t in &old {
                    self.delete_version(i, t);
                }
            }
        }
    }

    /// "Delete this version?" with the project and the version named, so nothing goes by accident.
    pub fn delete_window(&mut self, ctx: &egui::Context) {
        let Some((i, tag)) = self.confirm_del.clone() else { return };
        let mut answer: Option<bool> = None;
        egui::Window::new("Delete version")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(glass().fill(Color32::from_rgb(18, 14, 36)))
            .show(ctx, |ui| {
                ui.set_width(430.0);
                strong(ui, "Delete this version?", 18.0);
                ui.add_space(6.0);
                label(ui, &format!("{}  ·  {}", repos::get(i).title, version_name(&tag)), 13.5, TEXT);
                ui.add_space(4.0);
                label(ui, "Its files are removed from this PC. Other versions and projects are not touched.", 12.5, MUTED);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if button(ui, "Delete", vec2(120.0, 38.0), Kind::Primary, true).clicked() {
                        answer = Some(true);
                    }
                    if button(ui, "Cancel", vec2(110.0, 38.0), Kind::Ghost, true).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if ctx.input(|k| k.key_pressed(egui::Key::Escape)) {
            answer = Some(false);
        }
        if let Some(yes) = answer {
            self.confirm_del = None;
            if yes {
                self.delete_version(i, &tag);
            }
        }
    }

    /// Delete one version of a project. If Play pointed at it, it moves to another installed one.
    pub fn delete_version(&mut self, i: usize, tag: &str) {
        let repo = repos::get(i);
        let current = self.cfg.active_tag.get(&repo.id).map(|t| t == tag).unwrap_or(false);
        if current && self.cfg.active_repo == repo.id && self.running() {
            self.toast("Close the running build first, then delete it");
            return;
        }
        if !repos::safe_part(&repo.id) || !repos::safe_part(&net::safe_name(tag)) {
            return;
        }
        let dir = net::build_dir(&repo.id, tag);
        if dir.exists() && discard(&dir).is_err() {
            self.toast("Some files are in use. Close the build and its folder, then try again");
            return;
        }
        self.refresh_installed(i);
        let mut note = format!("{} deleted", version_name(tag));
        if current {
            match self.versions_on_disk(i).into_iter().next() {
                Some(next) => {
                    note = format!("{note}. Play now uses {}", version_name(&next));
                    self.cfg.active_tag.insert(repo.id.clone(), next);
                }
                None => {
                    self.cfg.active_tag.remove(&repo.id);
                }
            }
            self.cfg.save();
        }
        self.toast(note);
    }

    /// Delete a project's files and take it off the list. Built-in ones can be brought back from Settings.
    pub fn delete_build(&mut self, i: usize) {
        let repo = repos::get(i);
        if self.cfg.active_repo == repo.id && self.running() {
            self.toast("Close the running build first, then delete it");
            return;
        }
        // two projects with the same repository name share a folder; keep the files while the other one is listed
        let shared = repos::all().iter().enumerate().any(|(k, r)| k != i && !repos::hidden(k) && r.id == repo.id);
        if !shared {
            for dir in build_folders(&repo.id) {
                if dir.exists() && discard(&dir).is_err() {
                    self.refresh_installed(i);
                    self.toast("Some files are in use. Close the build and its folder, then try again");
                    return;
                }
            }
            self.cfg.active_tag.remove(&repo.id);
            self.cfg.launch_args.remove(&repo.id);
            if self.cfg.active_repo == repo.id {
                self.cfg.active_repo.clear();
            }
        }
        if repo.builtin {
            self.cfg.removed.retain(|id| *id != repo.id);
            self.cfg.removed.push(repo.id.clone());
        } else {
            self.cfg.extra_repos.retain(|r| !(r.owner.eq_ignore_ascii_case(&repo.owner) && r.repo.eq_ignore_ascii_case(&repo.repo)));
        }
        repos::hide(i);
        self.builds[i] = Default::default();
        self.notes.retain(|n| n.repo != i);
        self.toast(format!("{} deleted", repo.title));
        self.cfg.save();
    }

    pub fn bench_history_card(&self, ui: &mut Ui) {
        let h = &self.cfg.bench_history;
        glass().show(ui, |ui| {
            ui.set_width(ui.available_width() - 4.0);
            strong(ui, "History", 18.0);
            if h.len() < 2 {
                label(ui, "Run the benchmark a few times and your results are charted here, so you can see what a driver or a setting changed.", 12.5, MUTED);
                return;
            }
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
            let p = ui.painter();
            for (name, col, pick) in [("CPU multi", PINK, 0usize), ("Memory", ORANGE, 1), ("Disk write", SKY, 2)] {
                let vals: Vec<f32> = h.iter().map(|e| [e.multi, e.mem, e.disk_w][pick] as f32).collect();
                let mx = vals.iter().cloned().fold(0.001, f32::max);
                let pts: Vec<egui::Pos2> = vals.iter().enumerate().map(|(k, v)| pos2(r.left() + r.width() * k as f32 / (vals.len() - 1) as f32, r.bottom() - 4.0 - (r.height() - 10.0) * v / mx)).collect();
                p.add(Shape::line(pts, Stroke::new(2.0, alpha(col, 220))));
                let _ = name;
            }
            ui.horizontal(|ui| {
                chip(ui, "CPU multi", PINK);
                chip(ui, "Memory", ORANGE);
                chip(ui, "Disk write", SKY);
                label(ui, &format!("{} runs, each line scaled to its own best", h.len()), 12.0, MUTED);
            });
        });
    }

    pub fn running_pill(&self, ui: &mut Ui, c: Rect, t: f32) {
        if !self.was_running {
            return;
        }
        let Some((i, tag)) = self.active() else { return };
        let secs = (t - self.run_t0).max(0.0) as u32;
        let gpu = self.stats.back().and_then(|s| s.gpu.as_ref().map(|g| g.util));
        let txt = format!("RUNNING  {} {}  ·  {:02}:{:02}{}", repos::get(i).title, tag, secs / 60, secs % 60, gpu.map(|g| format!("  ·  GPU {:.0}%", g)).unwrap_or_default());
        let p = ui.painter();
        let g = p.layout_no_wrap(txt, bold(12.0), TEXT);
        let r = Rect::from_min_size(pos2(c.right() - g.size().x - 44.0, c.top() + 4.0), g.size() + vec2(40.0, 16.0));
        p.rect_filled(r, CornerRadius::same(14), Color32::from_rgba_unmultiplied(10, 8, 22, 225));
        p.rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0, alpha(GOOD, 120)), egui::StrokeKind::Inside);
        let pulse = 0.5 + 0.5 * (t * 3.0).sin();
        p.circle_filled(r.left_center() + vec2(16.0, 0.0), 4.5, alpha(GOOD, (140.0 + 115.0 * pulse) as u8));
        p.galley(r.left_top() + vec2(30.0, 8.0), g, TEXT);
    }

    /// 1 to 6 jump between pages, Enter launches from Home.
    pub fn shortcuts(&mut self, ctx: &egui::Context, t: f32) {
        if self.tour.is_some() || self.welcome || !self.intro_done || ctx.egui_wants_keyboard_input() {
            return;
        }
        let pages = [(egui::Key::Num1, Page::Play), (egui::Key::Num2, Page::Builds), (egui::Key::Num3, Page::Discover), (egui::Key::Num4, Page::Stats), (egui::Key::Num5, Page::Bench), (egui::Key::Num6, Page::Settings)];
        for (k, pg) in pages {
            if ctx.input(|i| i.key_pressed(k) && !i.modifiers.any()) && self.page != pg {
                self.page = pg;
                self.page_t0 = t;
            }
        }
        if self.page == Page::Play && ctx.input(|i| i.key_pressed(egui::Key::Enter)) && self.active().is_some() && !self.was_running {
            self.launch();
        }
    }
}

/// The folders that belong to one project. None for an empty id: that would be everything.
pub fn build_folders(id: &str) -> Vec<std::path::PathBuf> {
    if !repos::safe_part(id) {
        return Vec::new();
    }
    vec![cfg::data_dir().join("builds").join(id), cfg::data_dir().join("src").join(id)]
}

/// Renames the folder aside (instant, and fails if something in it is running), then deletes it in the
/// background so a multi-gigabyte source build does not freeze the window.
fn discard(dir: &std::path::Path) -> std::io::Result<()> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let aside = dir.with_file_name(format!("{name}.deleting-{stamp}"));
    std::fs::rename(dir, &aside)?;
    std::thread::spawn(move || {
        if std::fs::remove_dir_all(&aside).is_err() {
            // git keeps read-only files
            clear_readonly(&aside);
            let _ = std::fs::remove_dir_all(&aside);
        }
    });
    Ok(())
}

fn clear_readonly(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            clear_readonly(&e.path());
        } else if kind.is_file() {
            if let Ok(m) = e.metadata() {
                let mut p = m.permissions();
                if p.readonly() {
                    p.set_readonly(false);
                    let _ = std::fs::set_permissions(e.path(), p);
                }
            }
        }
    }
}

/// Folders that were being deleted when the launcher was closed.
pub fn clear_leftovers() {
    let roots = [cfg::data_dir().join("builds"), cfg::data_dir().join("src")];
    std::thread::spawn(move || {
        let mut dirs: Vec<std::path::PathBuf> = Vec::new();
        for root in &roots {
            for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
                dirs.push(e.path());
                dirs.extend(std::fs::read_dir(e.path()).into_iter().flatten().flatten().map(|x| x.path()));
            }
        }
        // version folders live one level under builds; source trees are not searched further
        for d in dirs.iter().filter(|d| d.is_dir() && d.file_name().map(|n| n.to_string_lossy().contains(".deleting-")).unwrap_or(false)) {
            if std::fs::remove_dir_all(d).is_err() {
                clear_readonly(d);
                let _ = std::fs::remove_dir_all(d);
            }
        }
    });
}
