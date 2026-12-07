use super::*;
use std::time::Duration;

use eframe::egui::{epaint::Mesh, Pos2, Shape};

pub const SKY: Color32 = Color32::from_rgb(96, 196, 255);

#[derive(Clone, Default)]
pub struct GpuSample {
    pub util: f32,
    pub vram_used: f64,
    pub vram_total: f64,
    pub temp: f32,
    pub power: f32,
    pub clock_gr: f32,
    pub clock_mem: f32,
    pub fan: f32,
}

#[derive(Clone, Default)]
pub struct GameProc {
    pub name: String,
    pub cpu: f32,
    pub mem_mb: f64,
}

#[derive(Clone, Default)]
pub struct Sample {
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub ram_used: f64,
    pub ram_total: f64,
    pub gpu: Option<GpuSample>,
    pub game: Option<GameProc>,
}

fn read_gpu() -> Option<GpuSample> {
    let out = sys::run(
        "nvidia-smi",
        &[
            "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,clocks.gr,clocks.mem,fan.speed",
            "--format=csv,noheader,nounits",
        ],
    )?;
    let v: Vec<f32> = out
        .lines()
        .next()?
        .split(',')
        .map(|s| s.trim().parse::<f32>().unwrap_or(0.0))
        .collect();
    if v.len() < 8 {
        return None;
    }
    Some(GpuSample {
        util: v[0],
        vram_used: v[1] as f64,
        vram_total: v[2] as f64,
        temp: v[3],
        power: v[4],
        clock_gr: v[5],
        clock_mem: v[6],
        fan: v[7],
    })
}

/// Samples the machine once a second and hands each sample to `send`.
pub fn spawn_sampler(send: impl Fn(Sample) + Send + 'static) {
    std::thread::spawn(move || {
        let Ok(mut si) = sysinfo::System::new() else { return };
        si.refresh_cpu_usage();
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            si.refresh_cpu_usage();
            si.refresh_memory();
            si.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            let cores: Vec<f32> = si.cpus().iter().map(|c| c.usage()).collect();
            let n = cores.len().max(1) as f32;
            let mut game: Option<GameProc> = None;
            for pr in si.processes().values() {
                let name = pr.name().to_string_lossy().to_lowercase();
                if matches!(name.as_str(), "game_scarlett_master.exe" | "victory.exe" | "foxhound.exe") {
                    let g = GameProc {
                        name,
                        cpu: pr.cpu_usage() / n,
                        mem_mb: pr.memory() as f64 / 1_048_576.0,
                    };
                    if game.as_ref().map(|b| g.mem_mb > b.mem_mb).unwrap_or(true) {
                        game = Some(g);
                    }
                }
            }
            send(Sample {
                cpu: si.global_cpu_usage(),
                cores,
                ram_used: si.used_memory() as f64 / 1_073_741_824.0,
                ram_total: si.total_memory() as f64 / 1_073_741_824.0,
                gpu: read_gpu(),
                game,
            });
        }
    });
}

pub fn card_bg(p: &egui::Painter, rect: Rect) {
    p.rect_filled(rect, CornerRadius::same(14), Color32::from_rgba_unmultiplied(15, 12, 30, 214));
    p.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0, Color32::from_white_alpha(22)), egui::StrokeKind::Inside);
}

fn ring(p: &egui::Painter, c: Pos2, r: f32, frac: f32, col: Color32) {
    let pts = |a0: f32, a1: f32| -> Vec<Pos2> {
        let n = 48;
        (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                c + vec2(a.cos(), a.sin()) * r
            })
            .collect()
    };
    p.add(Shape::line(pts(135.0, 405.0), Stroke::new(8.0, Color32::from_white_alpha(22))));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.005 {
        p.add(Shape::line(pts(135.0, 135.0 + 270.0 * f), Stroke::new(8.0, col)));
        let a = (135.0f32).to_radians();
        p.circle_filled(c + vec2(a.cos(), a.sin()) * r, 4.0, col);
        let a = (135.0 + 270.0 * f).to_radians();
        p.circle_filled(c + vec2(a.cos(), a.sin()) * r, 4.0, col);
    }
}

static PHASE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How far (0..1) we are into the current one-second sample; lets every chart glide instead of jump.
pub fn set_phase(v: f32) {
    PHASE.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

fn phase() -> f32 {
    f32::from_bits(PHASE.load(std::sync::atomic::Ordering::Relaxed))
}

/// Polyline with a soft fill underneath. `data` is 0..=max. The line slides left continuously and its
/// head glides toward the newest sample, so nothing snaps once a second.
pub fn spark(p: &egui::Painter, rect: Rect, data: &[f32], max: f32, col: Color32, window: usize) {
    if data.len() < 3 {
        return;
    }
    let s = phase();
    let step = rect.width() / (window.max(2) - 1) as f32;
    let n = data.len();
    let y_of = |v: f32| rect.bottom() - (v / max).clamp(0.0, 1.0) * rect.height();
    let mut pts: Vec<Pos2> = (0..n - 1)
        .map(|i| pos2(rect.right() - ((n - 2 - i) as f32 + s) * step, y_of(data[i])))
        .collect();
    let head = data[n - 2] + (data[n - 1] - data[n - 2]) * s;
    pts.push(pos2(rect.right(), y_of(head)));
    let mut m = Mesh::default();
    for (i, pt) in pts.iter().enumerate() {
        m.colored_vertex(*pt, alpha(col, 64));
        m.colored_vertex(pos2(pt.x, rect.bottom()), alpha(col, 0));
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b + 1, b + 3, b + 2);
        }
    }
    p.add(Shape::mesh(m));
    p.add(Shape::line(pts, Stroke::new(1.8, col)));
}

fn series(hist: &VecDeque<Sample>, f: impl Fn(&Sample) -> f32) -> Vec<f32> {
    hist.iter().map(f).collect()
}

fn gauge_card(
    ui: &mut Ui,
    size: egui::Vec2,
    label: &str,
    val: Option<(f32, f32)>, // (value, full scale)
    fmt: &dyn Fn(f32) -> String,
    sub: String,
    col: Color32,
    hist: &[f32],
    glide: f32,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter().clone();
    card_bg(&p, rect);
    let shown = ui.ctx().animate_value_with_time(Id::unique(("gauge_v", label)), val.map(|v| v.0).unwrap_or(0.0), glide);
    let frac = val.map(|v| shown / v.1.max(0.001)).unwrap_or(0.0);
    ring(&p, rect.left_top() + vec2(58.0, size.y / 2.0 - 4.0), 34.0, frac, col);
    p.text(rect.left_top() + vec2(112.0, 16.0), Align2::LEFT_TOP, label.to_uppercase(), bold(10.5), MUTED);
    p.text(rect.left_top() + vec2(112.0, 32.0), Align2::LEFT_TOP, if val.is_some() { fmt(shown) } else { "-".into() }, bold(26.0), TEXT);
    p.text(rect.left_top() + vec2(112.0, 66.0), Align2::LEFT_TOP, sub, FontId::proportional(12.0), MUTED);
    let sp = Rect::from_min_max(rect.left_bottom() + vec2(112.0, -28.0), rect.right_bottom() + vec2(-14.0, -12.0));
    spark(&p.with_clip_rect(sp.expand(2.0)), sp, hist, 100.0, col, 120);
}

fn kv(p: &egui::Painter, pos: Pos2, w: f32, k: &str, v: &str) {
    p.text(pos, Align2::LEFT_TOP, k, FontId::proportional(13.0), MUTED);
    p.text(pos + vec2(w, 0.0), Align2::RIGHT_TOP, v, bold(13.5), TEXT);
}

impl App {
    pub fn page_stats(&mut self, ui: &mut Ui, _t: f32) {
        strong(ui, "Live stats", 30.0);
        label(ui, "Read from Windows and nvidia-smi once a second. Nothing is sent anywhere.", 14.0, MUTED);
        ui.add_space(14.0);
        let last = self.stats.back().cloned();
        let stat_t = self.stat_t;
        let hist = &self.stats;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let gap = 12.0;
            let w = ui.available_width() - 8.0;
            let cw = (w - gap * 3.0) / 4.0;
            let gpu_hist = series(hist, |s| s.gpu.as_ref().map(|g| g.util).unwrap_or(0.0));
            let vram_hist = series(hist, |s| s.gpu.as_ref().map(|g| (g.vram_used / g.vram_total.max(1.0) * 100.0) as f32).unwrap_or(0.0));
            let cpu_hist = series(hist, |s| s.cpu);
            let ram_hist = series(hist, |s| (s.ram_used / s.ram_total.max(0.1) * 100.0) as f32);
            // each card takes the new reading a beat after the one before it, so they do not all jump together
            let age = (ui.ctx().input(|i| i.time) as f32 - stat_t).max(0.0);
            let pick = |k: usize| -> Option<Sample> {
                if hist.len() >= 2 && age < 0.22 * k as f32 {
                    hist.get(hist.len() - 2).cloned()
                } else {
                    last.clone()
                }
            };
            let (s0, s1, s2, s3) = (pick(0), pick(1), pick(2), pick(3));
            let g0 = s0.as_ref().and_then(|s| s.gpu.clone());
            let g1 = s1.as_ref().and_then(|s| s.gpu.clone());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let sz = vec2(cw, 124.0);
                match &g0 {
                    Some(g) => gauge_card(ui, sz, "GPU load", Some((g.util, 100.0)), &|v| format!("{:.0}%", v), format!("{:.0} °C  ·  {:.0} W", g.temp, g.power), PINK, &gpu_hist, 1.1),
                    None => gauge_card(ui, sz, "GPU load", None, &|_| String::new(), "No NVIDIA data".into(), PINK, &gpu_hist, 1.1),
                }
                match &g1 {
                    Some(g) => gauge_card(ui, sz, "VRAM", Some((g.vram_used as f32 / 1024.0, g.vram_total as f32 / 1024.0)), &|v| format!("{:.1} GB", v), format!("of {:.0} GB", g.vram_total / 1024.0), ORANGE, &vram_hist, 1.3),
                    None => gauge_card(ui, sz, "VRAM", None, &|_| String::new(), "No NVIDIA data".into(), ORANGE, &vram_hist, 1.3),
                }
                match &s2 {
                    Some(s) => gauge_card(ui, sz, "CPU", Some((s.cpu, 100.0)), &|v| format!("{:.0}%", v), format!("{} threads", s.cores.len()), SKY, &cpu_hist, 0.9),
                    None => gauge_card(ui, sz, "CPU", None, &|_| String::new(), "Sampling...".into(), SKY, &cpu_hist, 0.9),
                }
                match &s3 {
                    Some(s) => gauge_card(ui, sz, "Memory", Some((s.ram_used as f32, s.ram_total as f32)), &|v| format!("{:.1} GB", v), format!("of {:.0} GB", s.ram_total), SKY, &ram_hist, 1.5),
                    None => gauge_card(ui, sz, "Memory", None, &|_| String::new(), "Sampling...".into(), SKY, &ram_hist, 1.5),
                }
            });
            let gpu = last.as_ref().and_then(|s| s.gpu.clone());
            ui.add_space(gap);

            // chart + gpu details
            let ch = 244.0;
            let lw = (w - gap) * 0.64;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let (rect, _) = ui.allocate_exact_size(vec2(lw, ch), Sense::hover());
                let p = ui.painter().clone();
                card_bg(&p, rect);
                p.text(rect.left_top() + vec2(18.0, 16.0), Align2::LEFT_TOP, "Load over the last two minutes", bold(15.0), TEXT);
                let mut lx = rect.right() - 18.0;
                for (name, col) in [("CPU", SKY), ("GPU", PINK)] {
                    let g = p.layout_no_wrap(name.to_string(), FontId::proportional(12.0), MUTED);
                    lx -= g.size().x;
                    p.galley(pos2(lx, rect.top() + 19.0), g, MUTED);
                    lx -= 14.0;
                    p.circle_filled(pos2(lx + 4.0, rect.top() + 26.0), 4.0, col);
                    lx -= 14.0;
                }
                let plot = Rect::from_min_max(rect.left_top() + vec2(52.0, 52.0), rect.right_bottom() + vec2(-18.0, -22.0));
                for i in 0..=4 {
                    let y = plot.bottom() - plot.height() * i as f32 / 4.0;
                    p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, Color32::from_white_alpha(if i == 0 { 34 } else { 14 })));
                    p.text(pos2(plot.left() - 10.0, y), Align2::RIGHT_CENTER, format!("{}%", i * 25), FontId::proportional(11.0), MUTED);
                }
                let clip = p.with_clip_rect(plot.expand2(vec2(2.0, 2.0)));
                spark(&clip, plot, &cpu_hist, 100.0, SKY, 120);
                spark(&clip, plot, &gpu_hist, 100.0, PINK, 120);
                if hist.len() < 2 {
                    p.text(plot.center(), Align2::CENTER_CENTER, "Collecting samples...", FontId::proportional(13.0), MUTED);
                }
                p.text(plot.left_bottom() + vec2(0.0, 6.0), Align2::LEFT_TOP, "2 min ago", FontId::proportional(11.0), MUTED);
                p.text(plot.right_bottom() + vec2(0.0, 6.0), Align2::RIGHT_TOP, "now", FontId::proportional(11.0), MUTED);

                let (rect, _) = ui.allocate_exact_size(vec2(w - lw - gap, ch), Sense::hover());
                let p = ui.painter().clone();
                card_bg(&p, rect);
                p.text(rect.left_top() + vec2(18.0, 16.0), Align2::LEFT_TOP, "GPU details", bold(15.0), TEXT);
                let vw = rect.width() - 36.0;
                match &gpu {
                    Some(g) => {
                        let rows = [
                            ("Temperature", format!("{:.0} °C", g.temp)),
                            ("Power draw", format!("{:.1} W", g.power)),
                            ("Core clock", format!("{:.0} MHz", g.clock_gr)),
                            ("Memory clock", format!("{:.0} MHz", g.clock_mem)),
                            ("Fan", format!("{:.0}%", g.fan)),
                            ("VRAM used", format!("{:.0} / {:.0} MB", g.vram_used, g.vram_total)),
                        ];
                        for (i, (k, v)) in rows.iter().enumerate() {
                            kv(&p, rect.left_top() + vec2(18.0, 56.0 + i as f32 * 28.0), vw, k, v);
                        }
                    }
                    None => {
                        p.text(rect.left_top() + vec2(18.0, 56.0), Align2::LEFT_TOP, "No NVIDIA GPU data.", FontId::proportional(13.0), TEXT);
                        p.text(rect.left_top() + vec2(18.0, 78.0), Align2::LEFT_TOP, "Install the NVIDIA driver so nvidia-smi\nis available, then reopen this page.", FontId::proportional(12.0), MUTED);
                    }
                }
            });
            ui.add_space(gap);

            // game process + cores
            let bh = 150.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let (rect, _) = ui.allocate_exact_size(vec2(lw * 0.62, bh), Sense::hover());
                let p = ui.painter().clone();
                card_bg(&p, rect);
                p.text(rect.left_top() + vec2(18.0, 16.0), Align2::LEFT_TOP, "Running build", bold(15.0), TEXT);
                match last.as_ref().and_then(|s| s.game.clone()) {
                    Some(g) => {
                        p.circle_filled(rect.left_top() + vec2(24.0, 62.0), 4.5, GOOD);
                        p.text(rect.left_top() + vec2(38.0, 62.0), Align2::LEFT_CENTER, &g.name, bold(14.0), TEXT);
                        kv(&p, rect.left_top() + vec2(18.0, 84.0), rect.width() - 36.0, "CPU", &format!("{:.1}%", g.cpu));
                        kv(&p, rect.left_top() + vec2(18.0, 110.0), rect.width() - 36.0, "Memory", &format!("{:.0} MB", g.mem_mb));
                    }
                    None => {
                        p.text(rect.left_top() + vec2(18.0, 54.0), Align2::LEFT_TOP, "No build is running.", FontId::proportional(13.0), TEXT);
                        p.text(rect.left_top() + vec2(18.0, 76.0), Align2::LEFT_TOP, "Start one from Play and its CPU and\nmemory use appear here.", FontId::proportional(12.0), MUTED);
                    }
                }

                let (rect, _) = ui.allocate_exact_size(vec2(w - lw * 0.62 - gap, bh), Sense::hover());
                let p = ui.painter().clone();
                card_bg(&p, rect);
                p.text(rect.left_top() + vec2(18.0, 16.0), Align2::LEFT_TOP, "CPU threads", bold(15.0), TEXT);
                if let Some(s) = &last {
                    let n = s.cores.len().max(1);
                    let area = Rect::from_min_max(rect.left_top() + vec2(18.0, 52.0), rect.right_bottom() + vec2(-18.0, -14.0));
                    let bw = (area.width() - (n as f32 - 1.0) * 4.0) / n as f32;
                    for (i, c) in s.cores.iter().enumerate() {
                        let x = area.left() + i as f32 * (bw + 4.0);
                        let track = Rect::from_min_size(pos2(x, area.top()), vec2(bw, area.height()));
                        p.rect_filled(track, CornerRadius::same(3), Color32::from_white_alpha(18));
                        let sm = ui.ctx().animate_value_with_time(Id::unique(("core", i)), *c, 0.9 + (i % 4) as f32 * 0.12);
                        let hh = (sm / 100.0).clamp(0.0, 1.0) * area.height();
                        p.rect_filled(Rect::from_min_max(pos2(x, area.bottom() - hh), pos2(x + bw, area.bottom())), CornerRadius::same(3), SKY);
                    }
                }
            });
        });
    }
}
