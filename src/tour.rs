//! First-launch welcome and the guided tour: a spotlight, an animated mouse pointer that glides to each
//! thing worth knowing about, and a short explanation next to it.

use super::*;
use eframe::egui::{LayerId, Order, Shape};

pub fn set_target(ctx: &egui::Context, key: &str, rect: Rect) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(("tour_target", key.to_string())), rect));
}

fn get_target(ctx: &egui::Context, key: &str) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Rect>(Id::unique(("tour_target", key.to_string()))))
}

#[derive(Clone)]
pub struct Tour {
    pub step: usize,
    pub t0: f32,
    pub from: egui::Pos2,
}

struct TStep {
    page: Page,
    target: &'static str,
    title: &'static str,
    body: &'static str,
}

const STEPS: [TStep; 9] = [
    TStep { page: Page::Play, target: "launch", title: "Launch", body: "This starts the build you picked. It says GET A BUILD until you have installed one." },
    TStep { page: Page::Play, target: "ticker", title: "Live numbers", body: "GPU, VRAM, CPU and memory, updated every second. Click it any time for the full Live stats page." },
    TStep { page: Page::Builds, target: "tab_builds", title: "Builds", body: "Everything about builds lives here. The tabs along the top take you to every page of the launcher." },
    TStep { page: Page::Builds, target: "rec", title: "Best for your PC", body: "The two builds that match your GPU best sit on top, with a match score, fps and a Verified badge when the tracker confirmed it. Show all builds lists the rest." },
    TStep { page: Page::Builds, target: "install", title: "Install or build", body: "Download & install fetches a release and checks its SHA-256. Build newest from source compiles the latest commit instead. A short guide opens after your first install." },
    TStep { page: Page::Discover, target: "tab_discover", title: "Discover", body: "The community tracker, ranked for your hardware. Add any build to the launcher with one click." },
    TStep { page: Page::Stats, target: "tab_stats", title: "Live stats", body: "Charts for GPU load, VRAM, temperature, power and every CPU thread, plus the CPU and memory use of your running build." },
    TStep { page: Page::Bench, target: "tab_bench", title: "Benchmark", body: "Quick CPU, memory and disk tests, and a bug-report zip with the logs the projects ask for." },
    TStep { page: Page::Settings, target: "tab_settings", title: "Settings", body: "Your game folder, automatic build updates, the start animation, and this tour. You can replay it here whenever you like." },
];

fn arrow(p: &egui::Painter, tip: egui::Pos2, s: f32, a: u8) {
    let pt = |x: f32, y: f32| tip + vec2(x, y) * s;
    let head1 = vec![pt(0.0, 0.0), pt(0.0, 17.0), pt(4.4, 13.2)];
    let head2 = vec![pt(0.0, 0.0), pt(4.4, 13.2), pt(11.8, 12.4)];
    let tail = vec![pt(4.4, 13.2), pt(7.6, 20.0), pt(10.4, 18.8), pt(7.6, 12.6)];
    for off in [vec2(2.0, 3.0)] {
        for poly in [&head1, &head2, &tail] {
            p.add(Shape::convex_polygon(poly.iter().map(|q| *q + off).collect(), Color32::from_black_alpha(a / 4), Stroke::NONE));
        }
    }
    for poly in [&head1, &head2, &tail] {
        p.add(Shape::convex_polygon(poly.clone(), Color32::from_white_alpha(a), Stroke::NONE));
    }
    let outline = vec![pt(0.0, 0.0), pt(0.0, 17.0), pt(4.4, 13.2), pt(7.6, 20.0), pt(10.4, 18.8), pt(7.6, 12.6), pt(11.8, 12.4)];
    p.add(Shape::closed_line(outline, Stroke::new(1.7, Color32::from_rgba_unmultiplied(24, 10, 44, a))));
}

impl App {
    pub fn start_tour(&mut self, t: f32) {
        self.tour = Some(Tour { step: 0, t0: t, from: pos2(640.0, 420.0) });
        self.welcome = false;
    }

    fn finish_tour(&mut self) {
        self.tour = None;
        self.cfg.tour_done = true;
        self.cfg.save();
    }

    pub fn tour_ui(&mut self, ctx: &egui::Context, t: f32) {
        // the question on the very first launch, once the intro is over
        if !self.cfg.tour_done && !self.welcomed && self.intro_done && t > self.reveal_t0 + 2.2 && self.tour.is_none() {
            self.welcome = true;
            self.welcomed = true;
        }
        if self.welcome {
            let mut start = false;
            let mut skip = false;
            egui::Window::new("Welcome")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 10.0])
                .frame(glass().fill(Color32::from_rgb(18, 14, 36)))
                .show(ctx, |ui| {
                    ui.set_width(460.0);
                    strong(ui, "Welcome to the launcher", 22.0);
                    ui.add_space(6.0);
                    label(ui, "Want a quick guided tour? A mouse pointer will show you exactly where everything is: how to get a build, what each page does, and what to do next. It takes about a minute.", 13.5, TEXT);
                    ui.add_space(4.0);
                    label(ui, "You can replay it any time from Settings.", 12.5, MUTED);
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if button(ui, "Show me around", vec2(190.0, 44.0), Kind::Primary, true).clicked() {
                            start = true;
                        }
                        if button(ui, "Skip", vec2(110.0, 44.0), Kind::Ghost, true).clicked() {
                            skip = true;
                        }
                    });
                });
            if start {
                self.cfg.tour_done = true;
                self.cfg.save();
                self.start_tour(t);
            }
            if skip {
                self.welcome = false;
                self.cfg.tour_done = true;
                self.cfg.save();
            }
        }

        let Some(tr) = self.tour.clone() else { return };
        let full = ctx.content_rect();
        let last = tr.step >= STEPS.len();
        let (target, title, body) = if last {
            (None, "You are all set", "Open Builds, install one of the two best matches, and a short guide will tell you exactly what to do next. Have fun.")
        } else {
            let s = &STEPS[tr.step];
            (get_target(ctx, s.target), s.title, s.body)
        };
        if !last && self.page != STEPS[tr.step].page {
            self.page = STEPS[tr.step].page;
            self.page_t0 = t;
        }
        let a = t - tr.t0;
        let dim_k = ease_out(a / 0.45);
        let dim = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("tour_dim")));
        let cur = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("tour_cursor")));
        let shade = Color32::from_black_alpha((170.0 * dim_k) as u8);
        let hole = target.map(|r| r.expand(9.0));
        match hole {
            Some(h) => {
                let h = h.intersect(full);
                dim.rect_filled(Rect::from_min_max(full.min, pos2(full.right(), h.top())), CornerRadius::ZERO, shade);
                dim.rect_filled(Rect::from_min_max(pos2(full.left(), h.bottom()), full.max), CornerRadius::ZERO, shade);
                dim.rect_filled(Rect::from_min_max(pos2(full.left(), h.top()), pos2(h.left(), h.bottom())), CornerRadius::ZERO, shade);
                dim.rect_filled(Rect::from_min_max(pos2(h.right(), h.top()), pos2(full.right(), h.bottom())), CornerRadius::ZERO, shade);
                let pulse = 0.5 + 0.5 * (a * 4.0).sin();
                for k in 1..4 {
                    dim.rect_stroke(h.expand(k as f32 * 3.0 + 4.0 * pulse), CornerRadius::same(14 + k * 2), Stroke::new(2.0, alpha(PINK, ((90.0 - k as f32 * 25.0) * dim_k) as u8)), egui::StrokeKind::Outside);
                }
                dim.rect_stroke(h, CornerRadius::same(12), Stroke::new(2.4, alpha(PINK, (255.0 * dim_k) as u8)), egui::StrokeKind::Outside);
            }
            None => { dim.rect_filled(full, CornerRadius::ZERO, shade); }
        }

        // the pointer glides from where it was to the new target, then clicks
        let dest = target.map(|r| r.center()).unwrap_or(full.center());
        let k = ease_out(((a - 0.2) / 0.9).clamp(0.0, 1.0));
        let pos = pos2(lerp_f(tr.from.x, dest.x, k), lerp_f(tr.from.y, dest.y, k)) + vec2(0.0, -10.0 * (k * std::f32::consts::PI).sin());
        let arrive = 1.15;
        if a > arrive && target.is_some() {
            let ph = ((a - arrive) % 1.7) / 1.7;
            for g in 0..3 {
                let q = (ph - g as f32 * 0.18).clamp(0.0, 1.0);
                if q > 0.0 && q < 1.0 {
                    cur.circle_stroke(dest, 8.0 + 44.0 * q, Stroke::new(2.4 * (1.0 - q) + 0.4, alpha(Color32::WHITE, ((1.0 - q) * 200.0) as u8)));
                }
            }
        }
        let press = if a > arrive { (1.0 - (((a - arrive) % 1.7) * 6.0).min(1.0)) * 0.12 } else { 0.0 };
        arrow(&cur, pos, 1.35 - press, (255.0 * dim_k) as u8);

        // block clicks on the app underneath while the tour runs
        egui::Area::new(Id::unique("tour_block")).order(Order::Foreground).fixed_pos(full.min).show(ctx, |ui| {
            ui.allocate_exact_size(full.size(), Sense::click_and_drag());
        });

        // the explanation card, on whichever side of the target has room
        let cw = 400.0;
        let ch = 188.0;
        let cpos = match target {
            Some(r) => {
                let below = r.bottom() + 22.0 + ch < full.bottom();
                let x = (r.center().x - cw / 2.0).clamp(full.left() + 16.0, full.right() - cw - 16.0);
                let y = if below { r.bottom() + 22.0 } else { (r.top() - ch - 22.0).max(full.top() + 70.0) };
                pos2(x, y)
            }
            None => pos2(full.center().x - cw / 2.0, full.center().y - ch / 2.0),
        };
        let mut next = false;
        let mut back = false;
        let mut stop = false;
        egui::Area::new(Id::unique("tour_card")).order(Order::Tooltip).fixed_pos(cpos + vec2(0.0, (1.0 - dim_k) * 12.0)).show(ctx, |ui| {
            ui.multiply_opacity(dim_k);
            glass().fill(Color32::from_rgb(20, 15, 40)).show(ui, |ui| {
                ui.set_width(cw - 36.0);
                ui.horizontal(|ui| {
                    chip(ui, &format!("{} / {}", (tr.step + 1).min(STEPS.len() + 1), STEPS.len() + 1), PINK);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, "Skip tour", vec2(96.0, 26.0), Kind::Ghost, true).clicked() {
                            stop = true;
                        }
                    });
                });
                ui.add_space(6.0);
                strong(ui, title, 19.0);
                ui.add_space(2.0);
                label(ui, body, 13.0, TEXT);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if button(ui, "Back", vec2(92.0, 36.0), Kind::Ghost, tr.step > 0).clicked() {
                        back = true;
                    }
                    if button(ui, if last { "Done" } else { "Next" }, vec2(120.0, 36.0), Kind::Primary, true).clicked() {
                        next = true;
                    }
                });
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            stop = true;
        }
        if stop {
            self.finish_tour();
            return;
        }
        if next || back {
            let from = dest;
            if next && last {
                self.finish_tour();
                self.page = Page::Builds;
                self.page_t0 = t;
                return;
            }
            let step = if next { tr.step + 1 } else { tr.step.saturating_sub(1) };
            self.tour = Some(Tour { step, t0: t, from });
        }
    }
}

fn lerp_f(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
