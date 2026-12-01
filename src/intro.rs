//! Start animation, drawn live from vector paths (the same idea as an animated SVG):
//! a particle swarm assembles a neon "VI", the outlines draw themselves, a retro sun rises behind,
//! the letters fill with a sunset gradient, a flash stamps the app logo, then the screen splits open.
//! It stays up until the real startup work (game folder, GitHub, hardware, artwork) has finished.

use super::*;
use eframe::egui::{epaint::Mesh, Pos2, Shape};

const T_FLASH: f32 = 2.25;

fn prog(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn hash(i: u32) -> f32 {
    let x = (i as f32 * 12.9898 + 4.1414).sin() * 43758.547;
    x - x.floor()
}

/// Sunset gradient by height: violet, pink, orange.
fn grad(y: f32, a: u8) -> Color32 {
    let t = ((y + 100.0) / 200.0).clamp(0.0, 1.0);
    let (r, g, b) = if t < 0.5 {
        let k = t / 0.5;
        (lerp(124.0, 255.0, k), lerp(92.0, 61.0, k), lerp(255.0, 139.0, k))
    } else {
        let k = (t - 0.5) / 0.5;
        (255.0, lerp(61.0, 159.0, k), lerp(139.0, 67.0, k))
    };
    Color32::from_rgba_unmultiplied(r as u8, g as u8, b as u8, a)
}

/// The part of a polyline drawn so far, and the position of its leading end.
fn trim(pts: &[Pos2], frac: f32) -> (Vec<Pos2>, Pos2) {
    let seg: Vec<f32> = pts.windows(2).map(|w| (w[1] - w[0]).length()).collect();
    let total: f32 = seg.iter().sum();
    let target = total * frac;
    let mut out = vec![pts[0]];
    let mut acc = 0.0;
    for (i, l) in seg.iter().enumerate() {
        if acc + l <= target {
            out.push(pts[i + 1]);
            acc += l;
        } else {
            let f = (target - acc) / l.max(0.0001);
            out.push(pts[i] + (pts[i + 1] - pts[i]) * f);
            break;
        }
    }
    let head = *out.last().unwrap_or(&pts[0]);
    (out, head)
}

fn point_at(pts: &[Pos2], frac: f32) -> Pos2 {
    trim(pts, frac.clamp(0.0, 1.0)).1
}

impl App {
    pub fn intro(&mut self, ui: &mut Ui, full: Rect, t: f32) {
        if self.intro_done {
            return;
        }
        let steps = [
            ("Reading the game folder", self.game.dir_ok || t > 1.2),
            ("Contacting GitHub", (!self.builds[0].loading && !self.builds[1].loading) || t > 5.0),
            ("Reading your hardware", self.sys.is_some() || t > 5.0),
            ("Loading the artwork", self.bg.splash.is_some() || !self.bg.textures.is_empty() || t > 3.5),
        ];
        let done = steps.iter().filter(|s| s.1).count();
        if self.intro_exit.is_none() && ((done == steps.len() && t > T_FLASH + 1.1) || t > 7.0) {
            self.intro_exit = Some(t);
        }
        let ex = self.intro_exit.map(|t0| (t - t0) / 0.9);
        if ex.map(|e| e >= 1.0).unwrap_or(false) {
            self.intro_done = true;
            return;
        }
        let k = ex.map(ease_out).unwrap_or(0.0);
        let a = 1.0 - (ex.unwrap_or(0.0) / 0.3).clamp(0.0, 1.0);
        let p = ui.painter().clone();
        let bg = Color32::from_rgb(7, 4, 18);

        // two halves that slide apart on exit
        let mid = full.center().y;
        let off = k * full.height() / 2.0;
        p.rect_filled(Rect::from_min_max(full.min, pos2(full.right(), mid)).translate(vec2(0.0, -off)), CornerRadius::ZERO, bg);
        p.rect_filled(Rect::from_min_max(pos2(full.left(), mid), full.max).translate(vec2(0.0, off)), CornerRadius::ZERO, bg);

        if a > 0.0 {
            let c = full.center() - vec2(0.0, 34.0);
            let s = 1.15 * (0.94 + 0.06 * ease_out(prog(t, 0.0, 1.2)));
            let map = |x: f32, y: f32| pos2(c.x + (x - 30.0) * s, c.y + y * s);

            // letter geometry (local units, 200 tall)
            let v: Vec<Pos2> = [(-100.0, -100.0), (-55.0, -100.0), (0.0, 50.0), (55.0, -100.0), (100.0, -100.0), (25.0, 100.0), (-25.0, 100.0), (-100.0, -100.0)]
                .iter()
                .map(|(x, y)| map(*x, *y))
                .collect();
            let i_: Vec<Pos2> = [(122.0, -100.0), (166.0, -100.0), (139.0, 100.0), (95.0, 100.0), (122.0, -100.0)]
                .iter()
                .map(|(x, y)| map(*x, *y))
                .collect();
            let v_tris: [[(f32, f32); 3]; 5] = [
                [(-100.0, -100.0), (-55.0, -100.0), (0.0, 50.0)],
                [(-100.0, -100.0), (0.0, 50.0), (-25.0, 100.0)],
                [(0.0, 50.0), (55.0, -100.0), (100.0, -100.0)],
                [(0.0, 50.0), (100.0, -100.0), (25.0, 100.0)],
                [(0.0, 50.0), (25.0, 100.0), (-25.0, 100.0)],
            ];
            let i_tris: [[(f32, f32); 3]; 2] = [
                [(122.0, -100.0), (166.0, -100.0), (139.0, 100.0)],
                [(122.0, -100.0), (139.0, 100.0), (95.0, 100.0)],
            ];

            let stamp = prog(t, T_FLASH, T_FLASH + 0.4);
            let letters_a = a * (1.0 - ease_out(stamp));

            let hy = c.y + 128.0 * s;
            // retro sun rising behind the letters, cut by horizontal stripes, setting behind the horizon
            let sp = p.with_clip_rect(Rect::from_min_max(full.min, pos2(full.right(), hy)));
            let sun_p = ease_out(prog(t, 0.4, 2.0));
            let sun_c = pos2(c.x, lerp(c.y + 260.0, c.y + 18.0, sun_p));
            let sun_r = 175.0 * s;
            if sun_p > 0.0 {
                for g in 1..7 {
                    sp.circle_filled(sun_c, sun_r * (1.0 + g as f32 * 0.09), alpha(ORANGE, ((5.0 * sun_p * a) as u8).max(1)));
                }
                sp.circle_filled(sun_c, sun_r, alpha(lerp_color(Color32::from_rgb(255, 205, 110), PINK, 0.45), (95.0 * sun_p * a) as u8));
                for n in 0..7 {
                    let y = sun_c.y + sun_r * (0.02 + n as f32 * 0.14);
                    let h = 2.0 + n as f32 * 2.2;
                    let half = (sun_r * sun_r - (y - sun_c.y).powi(2)).max(0.0).sqrt();
                    sp.rect_filled(
                        Rect::from_min_size(pos2(sun_c.x - half, y), vec2(half * 2.0, h)),
                        CornerRadius::ZERO,
                        alpha(bg, (255.0 * sun_p * a) as u8),
                    );
                }
            }

            // neon horizon that ignites with a flicker
            let hz = prog(t, 0.0, 0.8);
            let flick = if t < 0.9 { 0.5 + 0.5 * ((t * 61.0).sin() * (t * 37.0).sin()).abs() } else { 1.0 };
            let hw = full.width() * 0.46 * ease_out(hz);
            for (w, al) in [(9.0f32, 18.0f32), (4.0, 60.0), (1.5, 230.0)] {
                p.line_segment(
                    [pos2(full.center().x - hw, hy), pos2(full.center().x + hw, hy)],
                    Stroke::new(w, alpha(lerp_color(PINK, Color32::WHITE, if w < 2.0 { 0.55 } else { 0.0 }), (al * flick * a) as u8)),
                );
            }

            // particle swarm that assembles into the outlines
            for n in 0..150u32 {
                let ang = hash(n + 7) * std::f32::consts::TAU;
                let start = c + vec2(ang.cos(), ang.sin()) * (320.0 + hash(n + 3) * 420.0);
                let (path, u) = if n % 3 == 2 { (&i_, hash(n + 11)) } else { (&v, hash(n + 11)) };
                let target = point_at(path, u);
                let d0 = 0.05 + hash(n + 19) * 0.55;
                let f = ease_out(prog(t, d0, d0 + 0.95));
                let pos = pos2(lerp(start.x, target.x, f), lerp(start.y, target.y, f));
                let fade = if f < 1.0 { 1.0 } else { 1.0 - prog(t, 1.5, 2.1) };
                let col = match n % 3 {
                    0 => PINK,
                    1 => ORANGE,
                    _ => Color32::WHITE,
                };
                let al = fade * a * prog(t, d0 - 0.05, d0 + 0.15);
                if al > 0.01 {
                    let trail = pos + (start - pos).normalized() * (14.0 * (1.0 - f));
                    p.line_segment([pos, trail], Stroke::new(1.0, alpha(col, (90.0 * al) as u8)));
                    p.circle_filled(pos, 4.5, alpha(col, (22.0 * al) as u8));
                    p.circle_filled(pos, 1.6 + hash(n + 5) * 1.4, alpha(col, (230.0 * al) as u8));
                }
            }

            // outlines drawing themselves with a glowing head
            for (pts, f) in [(&v, ease_out(prog(t, 0.35, 1.5))), (&i_, ease_out(prog(t, 0.8, 1.7)))] {
                if f <= 0.0 {
                    continue;
                }
                let (part, head) = trim(pts, f);
                for (w, al, col) in [(16.0f32, 16.0f32, PINK), (8.0, 55.0, PINK), (3.2, 255.0, Color32::from_rgb(255, 214, 236))] {
                    p.add(Shape::line(part.clone(), Stroke::new(w, alpha(col, (al * letters_a.max(0.0)) as u8))));
                }
                if f < 1.0 {
                    for g in 1..5 {
                        p.circle_filled(head, 5.0 + g as f32 * 4.0, alpha(ORANGE, (34.0 / g as f32 * letters_a) as u8));
                    }
                    p.circle_filled(head, 3.6, Color32::from_white_alpha((255.0 * letters_a) as u8));
                }
            }

            // sunset fill
            let fill = ease_out(prog(t, 1.45, 2.05));
            if fill > 0.0 && letters_a > 0.0 {
                let mut m = Mesh::default();
                let fa = (255.0 * fill * letters_a) as u8;
                for tri in v_tris.iter().chain(i_tris.iter()) {
                    let base = m.vertices.len() as u32;
                    for (x, y) in tri {
                        m.colored_vertex(map(*x, *y), grad(*y, fa));
                    }
                    m.add_triangle(base, base + 1, base + 2);
                }
                p.add(Shape::mesh(m));
                // light sweep across the filled letters
                let sw = prog(t, 1.9, 2.3);
                if sw > 0.0 && sw < 1.0 {
                    let sx = lerp(c.x - 190.0 * s, c.x + 190.0 * s, sw);
                    let sweep = Rect::from_center_size(pos2(sx, c.y), vec2(26.0 * s, 210.0 * s));
                    p.with_clip_rect(Rect::from_center_size(c, vec2(300.0 * s, 210.0 * s)))
                        .rect_filled(sweep, CornerRadius::ZERO, Color32::from_white_alpha((70.0 * letters_a) as u8));
                }
            }

            // flash and logo stamp
            if t >= T_FLASH {
                let fl = 1.0 - prog(t, T_FLASH, T_FLASH + 0.55);
                p.circle_filled(c, 340.0 * (1.1 - fl), Color32::from_white_alpha((70.0 * fl * a) as u8));
                p.circle_stroke(c, 70.0 + 260.0 * (1.0 - fl), Stroke::new(2.0, alpha(PINK, (180.0 * fl * a) as u8)));
                let side = 150.0 * (1.14 - 0.14 * ease_out(stamp));
                let lr = Rect::from_center_size(c, vec2(side, side));
                for g in 1..5u8 {
                    p.rect_filled(lr.expand(g as f32 * 7.0), CornerRadius::same(30 + g * 7), alpha(PINK, ((18.0 * stamp * a) as u8) / g + 1));
                }
                rounded_image(ui, &self.logos.launcher, lr, 30, Color32::from_white_alpha((255.0 * ease_out(stamp) * a) as u8));
            }

            // title and the real progress of startup
            let ta = (255.0 * prog(t, 0.9, 1.5) * a) as u8;
            p.text(c + vec2(0.0, 182.0), Align2::CENTER_CENTER, "G T A   V I   L A U N C H E R", bold(13.0), alpha(TEXT, ta));
            let status = steps.iter().find(|s| !s.1).map(|s| format!("{}...", s.0)).unwrap_or_else(|| "Ready".to_string());
            p.text(c + vec2(0.0, 204.0), Align2::CENTER_CENTER, status, FontId::proportional(12.5), alpha(MUTED, ta));
            let frac = ui.ctx().animate_value_with_time(Id::new("intro_prog"), (done as f32 / steps.len() as f32).min(ease_out(t / 2.6)), 0.4);
            let bar = Rect::from_center_size(c + vec2(0.0, 228.0), vec2(230.0, 3.0));
            p.rect_filled(bar, CornerRadius::same(2), Color32::from_white_alpha((26.0 * prog(t, 0.9, 1.5) * a) as u8));
            p.rect_filled(
                Rect::from_min_size(bar.min, vec2(bar.width() * frac, 3.0)),
                CornerRadius::same(2),
                alpha(lerp_color(PINK, ORANGE, frac), ta),
            );
            p.text(
                pos2(full.center().x, full.bottom() - 26.0),
                Align2::CENTER_CENTER,
                format!("Version {}", env!("CARGO_PKG_VERSION")),
                FontId::proportional(11.0),
                alpha(MUTED, (150.0 * a) as u8),
            );
        }

        // bright seam where the halves part
        if ex.is_some() {
            for (n, w) in [10.0f32, 5.0, 2.0].iter().enumerate() {
                let al = [30u8, 80, 255][n];
                let col = alpha(lerp_color(PINK, Color32::WHITE, n as f32 * 0.35), (al as f32 * (1.0 - k)) as u8);
                p.line_segment([pos2(full.left(), mid - off), pos2(full.right(), mid - off)], Stroke::new(*w, col));
                p.line_segment([pos2(full.left(), mid + off), pos2(full.right(), mid + off)], Stroke::new(*w, col));
            }
        }
    }
}
