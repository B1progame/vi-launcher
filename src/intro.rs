//! Start animation: frames rendered from the HyperFrames project in `intro-video/`
//! (a canvas drawing, captured frame by frame by `intro-video/tools/capture.mjs`) are embedded as WebP images and played back at 30 fps.
//! The last frame holds until the real startup work is done, then the camera flies through the
//! title into a flash of light and the app appears. Click, Esc, Space or Enter skip it.

use super::*;
use eframe::egui::ColorImage;

const FPS: f32 = 30.0;
const CINEMATIC_ZIP: &[u8] = include_bytes!("../assets/intro_cinematic.zip");
const CLASSIC_ZIP: &[u8] = include_bytes!("../assets/intro_classic.zip");
/// Where the camera flies into: the middle of the title (as fractions of the frame).
const FOCUS_CINEMATIC: (f32, f32) = (0.5, 0.49);
const FOCUS_CLASSIC: (f32, f32) = (0.5, 0.27);
/// Seconds the exit takes: a zoom through the title, then the flash clears onto the app.
const EXIT_SECS: f32 = 1.0;
const ZOOM_PART: f32 = 0.5;

/// Starts a worker that decodes the frames in order, a few ahead of playback, so the UI thread never waits on it.
/// Returns the number of frames and the receiving end.
pub fn start_decoder(skip: bool, classic: bool) -> (usize, Option<std::sync::mpsc::Receiver<(usize, ColorImage)>>) {
    let zip_bytes: &'static [u8] = if classic { CLASSIC_ZIP } else { CINEMATIC_ZIP };
    if skip {
        return (0, None);
    }
    let Ok(z) = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)) else { return (0, None) };
    let n = z.len();
    let (tx, rx) = std::sync::mpsc::sync_channel::<(usize, ColorImage)>(24);
    std::thread::spawn(move || {
        let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)) else { return };
        for i in 0..z.len() {
            let mut bytes = Vec::new();
            match z.by_index(i) {
                Ok(mut f) => {
                    if std::io::Read::read_to_end(&mut f, &mut bytes).is_err() {
                        continue;
                    }
                }
                Err(_) => continue,
            }
            let t0 = std::time::Instant::now();
            if let Ok(img) = image::load_from_memory(&bytes) {
                let img = img.to_rgba8();
                let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                use std::sync::atomic::Ordering::Relaxed;
                let us = t0.elapsed().as_micros() as u64;
                DECODE_US.fetch_add(us, Relaxed);
                DECODE_N.fetch_add(1, Relaxed);
                DECODE_MAX.fetch_max(us, Relaxed);
                if tx.send((i, ci)).is_err() {
                    return;
                }
            }
        }
    });
    (n, Some(rx))
}

static DECODE_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static DECODE_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static DECODE_MAX: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl App {
    pub fn intro(&mut self, ui: &mut Ui, full: Rect, t: f32) {
        if self.intro_done {
            return;
        }
        if std::env::var("GTA6_DEBUG").is_ok() {
            use std::io::Write;
            let dt = ui.input(|i| i.unstable_dt);
            if dt > 0.08 || (t * 4.0) as i32 != ((t - dt) * 4.0) as i32 {
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(cfg::data_dir().join("intro-hitches.txt")) {
                    let _ = writeln!(f, "t={:.2} dt={:.0}ms exit={:?} idx={}", t, dt * 1000.0, self.intro_exit, self.intro_idx);
                }
            }
        }
        let n = self.intro_n;
        if n == 0 {
            self.intro_done = true;
            return;
        }
        let steps = [
            ("Reading the game folder", self.game.dir_ok || t > 1.2),
            ("Contacting GitHub", !self.builds.iter().any(|b| b.loading) || t > 5.0),
            ("Reading your hardware", self.sys.is_some() || t > 5.0),
            ("Loading the artwork", self.bg.splash.is_some() || !self.bg.textures.is_empty() || !self.late.is_empty() || t > 3.5),
        ];
        let done = steps.iter().filter(|s| s.1).count();
        let video_end = n as f32 / FPS;
        // the whole window can be dragged while the film plays; a plain click still skips it
        let grab = ui.interact(full, Id::unique("intro_grab"), Sense::click_and_drag());
        if grab.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let skip = t > 0.3
            && (grab.clicked()
                || ui.input(|i| {
                i.key_pressed(egui::Key::Escape)
                    || i.key_pressed(egui::Key::Space)
                    || i.key_pressed(egui::Key::Enter)
            }));
        if self.intro_exit.is_none() && (skip || t > video_end - 1.0) {
            self.intro_exit = Some(t);
            self.reveal_t0 = t + 0.8;
        }
        let ex = self.intro_exit.map(|t0| (t - t0) / EXIT_SECS);
        if ex.map(|e| e >= 1.0).unwrap_or(false) {
            if std::env::var("GTA6_DEBUG").is_ok() {
                use std::sync::atomic::Ordering::Relaxed;
                let (us, c) = (DECODE_US.load(Relaxed), DECODE_N.load(Relaxed).max(1));
                let _ = std::fs::write(cfg::data_dir().join("intro-timing.txt"), format!("frames decoded: {c}
average decode: {:.2} ms
slowest decode: {:.2} ms
", us as f64 / c as f64 / 1000.0, DECODE_MAX.load(Relaxed) as f64 / 1000.0));
            }
            self.intro_done = true;
            self.intro_tex = None;
            self.intro_rx = None;
            return;
        }
        let e = ex.unwrap_or(0.0).clamp(0.0, 1.0);
        let p = ui.painter().clone();

        // show the frame for this moment (the worker is a few frames ahead); late frames are skipped, never waited for
        let want = ((t * FPS) as usize).min(n - 1);
        if let Some(rx) = &self.intro_rx {
            let mut newest = None;
            // a frame is shown at its own time, never earlier: later frames wait in `intro_hold`
            loop {
                let item = self.intro_hold.take().or_else(|| rx.try_recv().ok());
                match item {
                    None => break,
                    Some((i, img)) if i > want => {
                        self.intro_hold = Some((i, img));
                        break;
                    }
                    Some(x) => newest = Some(x),
                }
            }
            if let Some((i, ci)) = newest {
                match self.intro_tex.as_mut() {
                    Some(tex) => tex.set(ci, egui::TextureOptions::LINEAR),
                    None => self.intro_tex = Some(ui.ctx().load_texture("intro", ci, egui::TextureOptions::LINEAR)),
                }
                self.intro_idx = i;
            }
        }

        let fo = if self.cfg.intro_classic { FOCUS_CLASSIC } else { FOCUS_CINEMATIC };
        let focus = pos2(full.left() + full.width() * fo.0, full.top() + full.height() * fo.1);
        let flash_col = Color32::from_rgb(255, 226, 242);
        // phase A: the camera pushes through the title while light builds; phase B: the flash clears onto the app
        let a_ph = (e / ZOOM_PART).clamp(0.0, 1.0);
        let b_ph = ((e - ZOOM_PART) / (1.0 - ZOOM_PART)).clamp(0.0, 1.0);

        if e < ZOOM_PART {
            if let Some(tex) = &self.intro_tex {
                let ts = tex.size_vec2();
                let fit = (full.width() / ts.x).max(full.height() / ts.y);
                let base = Rect::from_center_size(full.center(), ts * fit);
                let zoom = 1.0 + 3.4 * a_ph.powf(2.2);
                let r = Rect::from_min_max(focus + (base.min - focus) * zoom, focus + (base.max - focus) * zoom);
                p.rect_filled(full, CornerRadius::ZERO, Color32::from_rgb(7, 4, 15));
                p.with_clip_rect(full).image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            } else {
                p.rect_filled(full, CornerRadius::ZERO, Color32::from_rgb(7, 4, 15));
            }
            // light gathers at the title and floods the frame
            let glow = smooth(a_ph).powf(1.4);
            for g in 1..7 {
                p.circle_filled(focus, 90.0 * g as f32 * (0.5 + a_ph * 2.6), alpha(flash_col, (40.0 * glow / g as f32) as u8));
            }
            p.rect_filled(full, CornerRadius::ZERO, alpha(flash_col, (255.0 * glow.powf(1.6)) as u8));
        } else {
            // the app is already drawn underneath: only the light fades away
            let fade = 1.0 - smooth(b_ph);
            p.rect_filled(full, CornerRadius::ZERO, alpha(flash_col, (255.0 * fade) as u8));
            for g in 1..5 {
                p.circle_filled(focus, 160.0 * g as f32 * (1.0 + b_ph * 2.0), alpha(flash_col, (30.0 * fade / g as f32) as u8));
            }
        }

        // real startup progress on top of the film
        let a = 1.0 - (e / 0.2).clamp(0.0, 1.0);
        if a > 0.0 {
            let ta = (255.0 * a * ease_out(((t - if self.cfg.intro_classic { 3.0 } else { 1.2 }) / if self.cfg.intro_classic { 0.8 } else { 0.6 }).clamp(0.0, 1.0))) as u8;
            let cx = full.center().x;
            let y0 = full.top() + full.height() * 0.855;
            let status = steps.iter().find(|s| !s.1).map(|s| format!("{}...", s.0)).unwrap_or_else(|| "Ready".to_string());
            p.text(pos2(cx, y0), Align2::CENTER_CENTER, status, FontId::proportional(12.5), alpha(Color32::from_gray(215), ta));
            let frac = ui.ctx().animate_value_with_time(Id::unique("intro_prog"), (done as f32 / steps.len() as f32).min(ease_out(t / 5.0)), 0.4);
            let bar = Rect::from_center_size(pos2(cx, y0 + 24.0), vec2(230.0, 3.0));
            p.rect_filled(bar, CornerRadius::same(2), alpha(Color32::WHITE, (ta as f32 * 0.14) as u8));
            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * frac, 3.0)), CornerRadius::same(2), alpha(lerp_color(PINK, ORANGE, frac), ta));
            p.text(
                pos2(cx, full.bottom() - 22.0),
                Align2::CENTER_CENTER,
                format!("Version {}  ·  click to skip", env!("CARGO_PKG_VERSION")),
                FontId::proportional(11.0),
                alpha(Color32::from_gray(190), (140.0 * a * ease_out((t - 1.0).clamp(0.0, 1.0))) as u8),
            );
        }
    }
}
