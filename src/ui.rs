use eframe::egui::{
    self, epaint::Mesh, pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Margin, Painter,
    Rect, Response, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui,
};

pub const PINK: Color32 = Color32::from_rgb(255, 61, 139);
pub const ORANGE: Color32 = Color32::from_rgb(255, 159, 67);
pub const TEXT: Color32 = Color32::from_rgb(244, 240, 252);
pub const MUTED: Color32 = Color32::from_rgb(165, 156, 190);
pub const GOOD: Color32 = Color32::from_rgb(88, 224, 150);
pub const WARN: Color32 = Color32::from_rgb(255, 196, 82);
pub const BAD: Color32 = Color32::from_rgb(255, 98, 108);

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

pub fn ease_out(k: f32) -> f32 {
    1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(3)
}


pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn black(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("black".into()))
}

/// Uses the Segoe UI family that ships with Windows; falls back to egui's default font.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let load = |fonts: &mut egui::FontDefinitions, key: &str, files: &[&str]| -> bool {
        for f in files {
            if let Ok(bytes) = std::fs::read(dir.join(f)) {
                fonts.font_data.insert(key.to_string(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                return true;
            }
        }
        false
    };
    let base = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut regular = base.clone();
    if load(&mut fonts, "seg", &["segoeui.ttf"]) {
        regular.insert(0, "seg".to_string());
    }
    let mut semi = base.clone();
    if load(&mut fonts, "segb", &["seguisb.ttf", "segoeuib.ttf"]) {
        semi.insert(0, "segb".to_string());
    }
    let mut heavy = semi.clone();
    if load(&mut fonts, "segk", &["seguibl.ttf", "segoeuib.ttf"]) {
        heavy.insert(0, "segk".to_string());
    }
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Name("bold".into()), semi);
    fonts.families.insert(FontFamily::Name("black".into()), heavy);
    ctx.set_fonts(fonts);
}

pub struct Backgrounds {
    pub textures: Vec<TextureHandle>,
    pub splash: Option<TextureHandle>,
}

pub fn vgradient(p: &Painter, rect: Rect, stops: &[(f32, Color32)]) {
    let mut m = Mesh::default();
    for (i, (t, c)) in stops.iter().enumerate() {
        let y = rect.top() + rect.height() * t;
        m.colored_vertex(pos2(rect.left(), y), *c);
        m.colored_vertex(pos2(rect.right(), y), *c);
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b + 1, b + 3, b + 2);
        }
    }
    p.add(Shape::mesh(m));
}

pub fn hgradient(p: &Painter, rect: Rect, left: Color32, right: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(rect.left_top(), left);
    m.colored_vertex(rect.right_top(), right);
    m.colored_vertex(rect.right_bottom(), right);
    m.colored_vertex(rect.left_bottom(), left);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// Procedural sunset scene used until real screenshots are dropped into assets/backgrounds.
/// The backdrop for every page but Home: deep violet with slow pink and violet glows.
fn dark_theme(p: &Painter, r: Rect, t: f32) {
    vgradient(
        p,
        r,
        &[
            (0.0, Color32::from_rgb(11, 8, 26)),
            (0.55, Color32::from_rgb(20, 11, 42)),
            (1.0, Color32::from_rgb(12, 7, 24)),
        ],
    );
    let glows = [(0.12, 0.10, PINK, 340.0), (0.92, 0.22, Color32::from_rgb(110, 70, 255), 380.0), (0.55, 1.05, Color32::from_rgb(255, 90, 120), 420.0)];
    for (i, (gx, gy, col, rad)) in glows.iter().enumerate() {
        let f = i as f32;
        let c = pos2(r.left() + r.width() * (gx + 0.03 * (t * 0.08 + f * 2.0).sin()), r.top() + r.height() * (gy + 0.03 * (t * 0.06 + f).cos()));
        for k in 0..8 {
            let kk = k as f32 / 8.0;
            p.circle_filled(c, rad * (1.0 - kk * 0.85), alpha(*col, 5));
        }
    }
}

fn procedural(p: &Painter, r: Rect, t: f32) {
    vgradient(
        p,
        r,
        &[
            (0.0, Color32::from_rgb(10, 8, 28)),
            (0.45, Color32::from_rgb(58, 16, 84)),
            (0.68, Color32::from_rgb(168, 36, 112)),
            (0.80, Color32::from_rgb(255, 108, 84)),
            (1.0, Color32::from_rgb(20, 8, 30)),
        ],
    );
    // drifting glows
    for i in 0..5 {
        let f = i as f32;
        let cx = r.left() + r.width() * (0.5 + 0.38 * (t * 0.07 + f * 1.7).sin());
        let cy = r.top() + r.height() * (0.35 + 0.18 * (t * 0.05 + f * 2.3).cos());
        let rad = 140.0 + 60.0 * (t * 0.2 + f).sin();
        let col = if i % 2 == 0 { PINK } else { Color32::from_rgb(120, 70, 255) };
        for k in 0..6 {
            let kk = k as f32 / 6.0;
            p.circle_filled(pos2(cx, cy), rad * (1.0 - kk * 0.8), alpha(col, 7));
        }
    }
    // sun
    let c = pos2(r.left() + r.width() * 0.62, r.top() + r.height() * 0.62);
    let sr = r.height().min(r.width()) * 0.22;
    for k in 0..8 {
        p.circle_filled(c, sr * (1.5 - k as f32 * 0.06), alpha(ORANGE, 6));
    }
    p.circle_filled(c, sr, lerp_color(Color32::from_rgb(255, 214, 112), PINK, 0.25));
    // sun stripes
    let bg_c = Color32::from_rgb(168, 36, 112);
    for i in 0..7 {
        let y = c.y + sr * (0.05 + i as f32 * 0.14);
        let h = 2.0 + i as f32 * 1.6;
        let half = (sr * sr - (y - c.y).powi(2)).max(0.0).sqrt();
        if half > 1.0 {
            p.rect_filled(
                Rect::from_min_size(pos2(c.x - half, y), vec2(half * 2.0, h)),
                CornerRadius::ZERO,
                bg_c,
            );
        }
    }
    // horizon + moving perspective grid
    let hy = r.top() + r.height() * 0.80;
    p.rect_filled(
        Rect::from_min_max(pos2(r.left(), hy), r.right_bottom()),
        CornerRadius::ZERO,
        Color32::from_rgb(18, 6, 32),
    );
    let vp = pos2(r.center().x, hy);
    for i in -14..=14 {
        let x = r.center().x + i as f32 * r.width() * 0.12;
        p.line_segment([vp, pos2(x, r.bottom())], Stroke::new(1.0, alpha(PINK, 70)));
    }
    let depth = r.bottom() - hy;
    for i in 0..9 {
        let k = ((i as f32 + (t * 0.35).fract()) / 9.0).powf(2.2);
        let y = hy + depth * k;
        p.line_segment(
            [pos2(r.left(), y), pos2(r.right(), y)],
            Stroke::new(1.0, alpha(PINK, (20.0 + 90.0 * k) as u8)),
        );
    }
    // skyline silhouette
    let mut x = r.left();
    let mut s = 7u32;
    while x < r.right() {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        let w = 26.0 + (s >> 24) as f32 * 0.18;
        let h = 20.0 + ((s >> 8) & 0xff) as f32 * 0.55;
        p.rect_filled(
            Rect::from_min_size(pos2(x, hy - h), vec2(w, h)),
            CornerRadius::ZERO,
            Color32::from_rgb(22, 8, 38),
        );
        x += w + 2.0;
    }
}

pub fn paint_background(p: &Painter, full: Rect, t: f32, bg: &Backgrounds, mouse: Option<egui::Pos2>, focus: f32) {
    let list: Vec<&TextureHandle> = if !bg.textures.is_empty() {
        bg.textures.iter().collect()
    } else if let Some(s) = &bg.splash {
        vec![s]
    } else {
        vec![]
    };
    // only the Home page shows the game art; every other page sits on the dark themed backdrop
    let photo = !list.is_empty() && focus > 0.003;
    if list.is_empty() && focus > 0.5 {
        procedural(p, full, t);
    } else {
        dark_theme(p, full, t);
    }
    if photo {
        let n = list.len();
        let slot = 12.0;
        let idx = (t / slot) as usize % n;
        let local = t % slot;
        let par = mouse
            .map(|m| (m - full.center()) / full.size() * -14.0)
            .unwrap_or(vec2(0.0, 0.0));
        let draw = |tex: &TextureHandle, local: f32, a: f32| {
            // cover the window with no extra zoom: a hair of drift and parallax, never enough to crop the art
            let drift = 1.035 + 0.02 * (local / slot);
            let ts = tex.size_vec2();
            let scale = (full.width() / ts.x).max(full.height() / ts.y) * drift;
            let r = Rect::from_center_size(full.center() + par, ts * scale);
            p.with_clip_rect(full).image(
                tex.id(),
                r,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::from_white_alpha((255.0 * a) as u8),
            );
        };
        draw(list[idx], local, focus);
        if n > 1 && local > slot - 1.4 {
            draw(list[(idx + 1) % n], 0.0, (local - (slot - 1.4)) / 1.4 * focus);
        }
        // tint the photo into the launcher palette and dim it
        p.rect_filled(full, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(12, 5, 30, ((205.0 - 150.0 * focus) * focus) as u8));
    }
    // readability: a side wash on content pages, a rising floor under the Play dock, a top veil for the bar
    let f = focus;
    hgradient(
        p,
        Rect::from_min_size(full.min, vec2(full.width() * 0.95, full.height())),
        Color32::from_rgba_unmultiplied(8, 6, 18, ((if photo { 238.0 } else { 215.0 }) * (1.0 - f)) as u8),
        Color32::from_rgba_unmultiplied(8, 6, 18, 0),
    );
    vgradient(
        p,
        full,
        &[
            (0.0, Color32::from_rgba_unmultiplied(6, 4, 14, 190)),
            (0.16, Color32::from_rgba_unmultiplied(6, 4, 14, 0)),
            (0.46, Color32::from_rgba_unmultiplied(6, 4, 14, 0)),
            (0.66, Color32::from_rgba_unmultiplied(6, 4, 14, (170.0 * f) as u8)),
            (1.0, Color32::from_rgba_unmultiplied(6, 4, 14, (215.0 + 32.0 * f) as u8)),
        ],
    );
    if photo {
        embers(p, full, t, f);
    }
}

/// Slowly rising glowing dots.
fn embers(p: &Painter, r: Rect, t: f32, k: f32) {
    for i in 0..26 {
        let f = i as f32;
        let seed = (f * 12.9898).sin() * 43758.547;
        let sx = seed - seed.floor();
        let sy = ((f * 7.233).sin() * 24634.635).fract().abs();
        let speed = 0.012 + 0.03 * ((f * 3.7).sin().abs());
        let y = 1.0 - ((sy + t * speed).fract());
        let x = sx + 0.02 * (t * 0.6 + f).sin();
        let tw = 0.5 + 0.5 * (t * 1.7 + f * 2.1).sin();
        let col = if i % 3 == 0 { ORANGE } else { PINK };
        let c = pos2(r.left() + r.width() * x, r.top() + r.height() * y);
        let rad = 1.0 + 1.8 * ((f * 1.3).sin().abs());
        p.circle_filled(c, rad * 4.0, alpha(col, (8.0 * tw * k) as u8));
        p.circle_filled(c, rad, alpha(col, ((50.0 + 110.0 * tw) * k) as u8));
    }
}

/// Draws a texture inside `rect` with rounded corners.
pub fn rounded_image(ui: &Ui, tex: &TextureHandle, rect: Rect, radius: u8, tint: Color32) {
    egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size()))
        .corner_radius(CornerRadius::same(radius))
        .tint(tint)
        .paint_at(ui, rect);
}

/// Crisp vector icons so no emoji fonts are needed. kind: 0 play, 1 download, 2 gauge, 3 gear
pub fn nav_icon(p: &Painter, kind: u8, c: egui::Pos2, col: Color32) {
    let s = Stroke::new(2.0, col);
    match kind {
        0 => {
            p.add(Shape::convex_polygon(
                vec![c + vec2(-5.0, -8.0), c + vec2(-5.0, 8.0), c + vec2(8.0, 0.0)],
                col,
                Stroke::NONE,
            ));
        }
        1 => {
            p.line_segment([c + vec2(0.0, -9.0), c + vec2(0.0, 3.0)], s);
            p.line_segment([c + vec2(-5.5, -2.5), c + vec2(0.0, 3.5)], s);
            p.line_segment([c + vec2(5.5, -2.5), c + vec2(0.0, 3.5)], s);
            p.line_segment([c + vec2(-8.0, 8.0), c + vec2(8.0, 8.0)], s);
        }
        2 => {
            let pts: Vec<egui::Pos2> = (0..=24)
                .map(|i| {
                    let a = (150.0 + 240.0 * i as f32 / 24.0).to_radians();
                    c + vec2(a.cos(), a.sin()) * 10.0
                })
                .collect();
            p.add(Shape::line(pts, s));
            p.line_segment([c, c + vec2(5.0, -6.0)], s);
            p.circle_filled(c, 2.0, col);
        }
        5 => {
            p.circle_stroke(c, 8.0, s);
            p.circle_filled(c, 2.4, col);
            for d in [vec2(0.0, -11.5), vec2(0.0, 11.5), vec2(-11.5, 0.0), vec2(11.5, 0.0)] {
                p.line_segment([c + d * 0.62, c + d * 1.0], s);
            }
        }
        4 => {
            for (i, h) in [7.0f32, 14.0, 10.0].iter().enumerate() {
                let x = c.x - 7.0 + i as f32 * 7.0;
                p.line_segment([pos2(x, c.y + 8.0), pos2(x, c.y + 8.0 - h)], Stroke::new(3.2, col));
            }
        }
        _ => {
            p.circle_stroke(c, 5.0, s);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 7.5, c + d * 10.5], Stroke::new(2.6, col));
            }
        }
    }
}

pub fn glass() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(15, 13, 26, 232))
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(16)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(20))
}

pub fn label(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.label(egui::RichText::new(text).size(size).color(color));
}

pub fn strong(ui: &mut Ui, text: &str, size: f32) {
    ui.label(egui::RichText::new(text).font(bold(size)).color(TEXT));
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Ghost,
}

pub fn button(ui: &mut Ui, text: &str, size: egui::Vec2, kind: Kind, enabled: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let id = Id::unique(("btn", text, r.min.x as i32, r.min.y as i32));
    let hov = ui.ctx().animate_bool_with_time(id, resp.hovered() && enabled, 0.14);
    let down = resp.is_pointer_button_down_on() && enabled;
    let rr = if down { r.shrink(1.0) } else { r };
    let big = size.y >= 50.0;
    let rad = CornerRadius::same(if big { 12 } else { 8 });
    let p = ui.painter();
    if !enabled {
        p.rect_filled(rr, rad, Color32::from_white_alpha(10));
    } else if kind == Kind::Primary {
        brand_fill(p, rr, rad);
        p.rect_filled(rr, rad, Color32::from_white_alpha((26.0 * hov) as u8));
    } else {
        p.rect_filled(rr, rad, Color32::from_rgba_unmultiplied(10, 8, 20, 170));
        p.rect_filled(rr, rad, alpha(PINK, (22.0 + 38.0 * hov) as u8));
        p.rect_stroke(rr, rad, Stroke::new(1.0, alpha(PINK, (110.0 + 100.0 * hov) as u8)), StrokeKind::Inside);
    }
    let font = bold(if big { 17.0 } else { 13.5 });
    p.text(rr.center(), Align2::CENTER_CENTER, text, font, if enabled { Color32::WHITE } else { Color32::from_gray(125) });
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// The launcher's pink-to-orange, on a rounded rectangle.
fn brand_fill(p: &Painter, r: Rect, rad: CornerRadius) {
    let key = Id::unique("brand_gradient");
    let tex = match p.ctx().data(|d| d.get_temp::<TextureHandle>(key)) {
        Some(t) => t,
        None => {
            let px: Vec<Color32> = (0..256).map(|x| lerp_color(PINK, ORANGE, x as f32 / 255.0 * 0.85)).collect();
            let img = eframe::egui::ColorImage::new([256, 1], px);
            let t = p.ctx().load_texture("brand_gradient", img, eframe::egui::TextureOptions::LINEAR);
            p.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
            t
        }
    };
    let uv = Rect::from_min_max(pos2(0.002, 0.0), pos2(0.998, 1.0));
    p.add(eframe::egui::epaint::RectShape::filled(r, rad, Color32::WHITE).with_texture(tex.id(), uv));
}

/// A text-only action.
pub fn quiet(ui: &mut Ui, text: &str, color: Color32, enabled: bool) -> Response {
    let font = FontId::proportional(13.0);
    let w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), color).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(w + 20.0, 30.0), if enabled { Sense::click() } else { Sense::hover() });
    let hot = enabled && resp.hovered();
    if hot {
        ui.painter().rect_filled(r, CornerRadius::same(8), Color32::from_white_alpha(14));
    }
    let c = if !enabled { Color32::from_gray(100) } else if hot { TEXT } else { color };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, font, c);
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A compact filled (main action) or outlined button, as wide as its words.
pub fn compact(ui: &mut Ui, text: &str, filled: bool, enabled: bool) -> Response {
    let w = ui.painter().layout_no_wrap(text.to_string(), bold(13.5), TEXT).size().x;
    button(ui, text, vec2((w + 32.0).max(76.0), 32.0), if filled { Kind::Primary } else { Kind::Ghost }, enabled)
}

/// For destructive actions: fills while the button is held and fires once when full. Letting go cancels.
pub fn hold_button(ui: &mut Ui, key: &str, text: &str, enabled: bool) -> bool {
    const SECS: f64 = 1.1;
    let font = FontId::proportional(13.0);
    let width = |ui: &Ui, s: &str| ui.painter().layout_no_wrap(s.to_string(), FontId::proportional(13.0), MUTED).size().x;
    let w = width(ui, text).max(width(ui, "Keep holding")) + 24.0;
    let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let id = Id::unique(("hold", key));
    let down = enabled && resp.is_pointer_button_down_on();
    let now = ui.input(|i| i.time);
    let (mut part, mut fire) = (0.0f32, false);
    if down {
        let (start, done) = ui.ctx().data(|d| d.get_temp::<(f64, bool)>(id)).unwrap_or((now, false));
        part = ((now - start) / SECS).clamp(0.0, 1.0) as f32;
        fire = part >= 1.0 && !done;
        ui.ctx().data_mut(|d| d.insert_temp(id, (start, done || fire)));
        ui.ctx().request_repaint();
    } else {
        ui.ctx().data_mut(|d| d.remove::<(f64, bool)>(id));
    }
    let hot = enabled && (resp.hovered() || down);
    let rad = CornerRadius::same(8);
    let p = ui.painter();
    if hot {
        p.rect_filled(r, rad, alpha(BAD, 20));
    }
    if part > 0.0 {
        p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * part, r.height())), rad, alpha(BAD, 100));
    }
    let c = if !enabled { Color32::from_gray(100) } else if down { Color32::WHITE } else if hot { BAD } else { MUTED };
    p.text(r.center(), Align2::CENTER_CENTER, if down { "Keep holding" } else { text }, font, c);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Press and hold");
    }
    fire
}

/// The top of a card: logo, name and one line under it, all placed on the same grid, actions on the right.
pub fn card_header(ui: &mut Ui, title: &str, sub: &str, right_w: f32, logo: impl FnOnce(&mut Ui, Rect), right: impl FnOnce(&mut Ui)) {
    const H: f32 = 46.0;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), H), Sense::hover());
    logo(ui, Rect::from_min_size(r.min, vec2(H, H)));
    let x = r.left() + H + 14.0;
    let max_w = (r.right() - right_w - x - 12.0).max(120.0);
    let line = |ui: &Ui, text: &str, font: FontId, color: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(max_w);
        ui.painter().layout_job(job)
    };
    let a = line(ui, title, bold(17.0), TEXT);
    let b = line(ui, sub, FontId::proportional(12.5), MUTED);
    // the two lines are centred on the logo together
    let top = r.top() + (H - a.size().y - b.size().y - 1.0) / 2.0;
    let ah = a.size().y;
    ui.painter().galley(pos2(x, top), a, TEXT);
    ui.painter().galley(pos2(x, top + ah + 1.0), b, MUTED);
    let area = Rect::from_min_max(pos2(r.right() - right_w, r.top()), r.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::right_to_left(egui::Align::Center)), right);
}

pub fn chip(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.0), color);
    let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(18.0, 9.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(10, 8, 20, 190));
    ui.painter().rect_filled(rect, CornerRadius::same(6), alpha(color, 24));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
}

pub fn progress_bar(ui: &mut Ui, id: Id, frac: f32, width: f32, t: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 10.0), Sense::hover());
    let f = ui.ctx().animate_value_with_time(id, frac.clamp(0.0, 1.0), 0.25);
    let rad = CornerRadius::same(5);
    ui.painter().rect_filled(rect, rad, Color32::from_white_alpha(22));
    let fill = Rect::from_min_size(rect.min, vec2((rect.width() * f).max(10.0), rect.height()));
    ui.painter().rect_filled(fill, rad, lerp_color(PINK, ORANGE, f));
    // shimmer
    let sx = fill.left() + ((t * 0.9).fract()) * fill.width();
    let sh = Rect::from_center_size(pos2(sx, fill.center().y), vec2(36.0, fill.height())).intersect(fill);
    ui.painter().rect_filled(sh, rad, Color32::from_white_alpha(70));
}

/// Window button glyphs drawn with lines so no font is needed.
pub fn caption_button(ui: &mut Ui, rect: Rect, kind: u8) -> Response {
    let resp = ui.interact(rect, Id::unique(("cap", kind)), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(Id::unique(("caph", kind)), resp.hovered(), 0.12);
    let p = ui.painter();
    let hover_col = if kind == 2 { Color32::from_rgb(232, 64, 80) } else { Color32::from_white_alpha(40) };
    p.rect_filled(rect, CornerRadius::ZERO, alpha(hover_col, (hov * 255.0) as u8));
    let c = rect.center();
    let s = Stroke::new(1.3, Color32::WHITE);
    match kind {
        0 => {
            p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s);
        }
        1 => {
            p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), CornerRadius::ZERO, s, StrokeKind::Middle);
        }
        _ => {
            p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
            p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], s);
        }
    }
    resp
}

/// A generated logo for a project without artwork: a gradient and a pattern chosen from its name,
/// with its first letter on top. Each name always gets the same, distinct mark.
pub fn generic_logo(ui: &Ui, name: &str, rect: Rect, _radius: u8) {
    let h = name.bytes().fold(2166136261u32, |a, b| (a ^ b as u32).wrapping_mul(16777619));
    let key = Id::unique(("gen_logo", name.to_string()));
    let tex = match ui.ctx().data(|d| d.get_temp::<TextureHandle>(key)) {
        Some(t) => t,
        None => {
            let img = make_logo_image(h);
            let t = ui.ctx().load_texture(format!("logo_{name}"), img, eframe::egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
            t
        }
    };
    let p = ui.painter();
    p.image(tex.id(), rect, Rect::from_min_max(eframe::egui::pos2(0.0, 0.0), eframe::egui::pos2(1.0, 1.0)), Color32::WHITE);
    let ch = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string();
    p.text(rect.center() + vec2(0.0, rect.height() * 0.02), Align2::CENTER_CENTER, &ch, black(rect.height() * 0.5), Color32::from_black_alpha(70));
    p.text(rect.center(), Align2::CENTER_CENTER, ch, black(rect.height() * 0.5), Color32::WHITE);
}

fn make_logo_image(h: u32) -> eframe::egui::ColorImage {
    const S: usize = 128;
    let pal = [
        (Color32::from_rgb(255, 61, 139), Color32::from_rgb(255, 150, 60)),
        (Color32::from_rgb(124, 92, 255), Color32::from_rgb(255, 80, 170)),
        (Color32::from_rgb(40, 130, 255), Color32::from_rgb(130, 90, 255)),
        (Color32::from_rgb(255, 120, 40), Color32::from_rgb(235, 40, 110)),
        (Color32::from_rgb(20, 190, 150), Color32::from_rgb(50, 120, 255)),
        (Color32::from_rgb(235, 70, 200), Color32::from_rgb(90, 70, 230)),
        (Color32::from_rgb(250, 190, 50), Color32::from_rgb(255, 90, 90)),
    ];
    let (a, b) = pal[(h >> 3) as usize % pal.len()];
    let pat = (h >> 11) % 6;
    let ph = ((h >> 17) % 100) as f32 / 100.0;
    let mut px = vec![Color32::TRANSPARENT; S * S];
    let rad = S as f32 * 0.24;
    for y in 0..S {
        for x in 0..S {
            let (fx, fy) = (x as f32 / S as f32, y as f32 / S as f32);
            let g = ((fx + fy) * 0.5 + ph * 0.2).clamp(0.0, 1.0);
            let mut c = lerp_color(a, b, g);
            // pattern: a light or dark veil on top of the gradient
            let v: f32 = match pat {
                0 => { let d = ((fx - 1.0).powi(2) + (fy - 0.0).powi(2)).sqrt(); if ((d * 7.0 + ph).fract()) < 0.5 { 0.16 } else { 0.0 } }
                1 => if (((fx + fy) * 7.0 + ph).fract()) < 0.5 { 0.14 } else { 0.0 },
                2 => { let (cx, cy) = ((fx * 6.0 + ph).fract() - 0.5, (fy * 6.0).fract() - 0.5); if cx * cx + cy * cy < 0.07 { 0.20 } else { 0.0 } }
                3 => { let q = ((fy * 5.0 + (fx - 0.5).abs() * 2.5 + ph).fract()) < 0.45; if q { 0.15 } else { 0.0 } }
                4 => { let d = ((fx - 0.3).powi(2) + (fy - 0.25).powi(2)).sqrt(); (0.35 - d).max(0.0) * 0.8 }
                _ => if ((fx * 6.0 + ph).fract() < 0.08) || ((fy * 6.0).fract() < 0.08) { 0.17 } else { 0.0 },
            };
            c = lerp_color(c, Color32::WHITE, v);
            // soft vignette so the letter reads
            let dc = ((fx - 0.5).powi(2) + (fy - 0.5).powi(2)).sqrt();
            c = lerp_color(c, Color32::from_rgb(20, 8, 40), (dc - 0.35).max(0.0) * 0.5);
            // rounded-rect coverage
            let (qx, qy) = ((x as f32 + 0.5 - S as f32 / 2.0).abs() - (S as f32 / 2.0 - rad), (y as f32 + 0.5 - S as f32 / 2.0).abs() - (S as f32 / 2.0 - rad));
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            px[y * S + x] = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (cov * 255.0) as u8);
        }
    }
    eframe::egui::ColorImage { size: [S, S], source_size: eframe::egui::vec2(S as f32, S as f32), pixels: px }
}

#[cfg(test)]
mod hold_tests {
    use super::*;
    use eframe::egui::{Context, Event, Modifiers, PointerButton, RawInput};

    fn frame(ctx: &Context, time: f64, events: Vec<Event>) -> bool {
        let mut fired = false;
        let input = RawInput { time: Some(time), events, screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))), ..Default::default() };
        let _ = ctx.run_ui(input, |ui| fired |= hold_button(ui, "t", "Hold to delete", true));
        fired
    }

    fn press(down: bool) -> Vec<Event> {
        let pos = pos2(30.0, 20.0);
        vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE }]
    }

    #[test]
    fn fires_once_only_after_a_full_hold() {
        let ctx = Context::default();
        install_fonts(&ctx);
        frame(&ctx, 0.0, vec![]);
        // a quick click does nothing
        assert!(!frame(&ctx, 0.1, press(true)));
        assert!(!frame(&ctx, 0.3, press(false)));
        // letting go early cancels, so the time does not add up
        assert!(!frame(&ctx, 1.0, press(true)));
        assert!(!frame(&ctx, 1.8, vec![]));
        assert!(!frame(&ctx, 1.9, press(false)));
        assert!(!frame(&ctx, 2.0, press(true)));
        assert!(!frame(&ctx, 2.8, vec![]));
        // a full hold fires exactly once
        assert!(frame(&ctx, 3.2, vec![]));
        assert!(!frame(&ctx, 4.5, vec![]));
    }
}
