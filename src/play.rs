use super::*;
use crate::stats::{spark, SKY};

#[derive(Clone)]
struct Row {
    title: String,
    sub: String,
    sub_col: Color32,
    idx: Option<usize>,
    owner: String,
    repo: String,
    tagline: String,
    score: Option<f32>,
    verified: bool,
    fps: Option<f32>,
}

fn row_from_repo(i: usize) -> Row {
    let r = repos::get(i);
    Row { title: r.title.clone(), sub: String::new(), sub_col: MUTED, idx: Some(i), owner: r.owner.clone(), repo: r.repo.clone(), tagline: r.tagline.clone(), score: None, verified: false, fps: None }
}

fn ring_small(p: &egui::Painter, c: egui::Pos2, r: f32, frac: f32, col: Color32) {
    use eframe::egui::Shape;
    let pts = |a0: f32, a1: f32| -> Vec<egui::Pos2> {
        (0..=40).map(|i| { let a = (a0 + (a1 - a0) * i as f32 / 40.0).to_radians(); c + vec2(a.cos(), a.sin()) * r }).collect()
    };
    p.add(Shape::line(pts(0.0, 360.0), Stroke::new(3.0, Color32::from_white_alpha(28))));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.01 {
        p.add(Shape::line(pts(-90.0, -90.0 + 360.0 * f), Stroke::new(3.2, col)));
    }
}

impl App {
    /// Every build this PC can use: tracker matches for the GPU first (best first), then anything added by hand.
    fn all_rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let vendor = self.sys.as_ref().and_then(|s| s.gpus.first()).and_then(|g| discover::vendor_of(&g.name));
        if let Some(Ok(tr)) = &self.tracker {
            for (sc, p) in discover::rank_n(tr, vendor, 14) {
                let (o, r) = p.repo.split_once('/').unwrap_or(("", ""));
                rows.push(Row {
                    title: p.name.clone(),
                    sub: String::new(),
                    sub_col: MUTED,
                    idx: repos::index_of_repo(&p.repo),
                    owner: o.into(),
                    repo: r.into(),
                    tagline: p.summary.clone(),
                    score: Some(sc),
                    verified: p.verified,
                    fps: Some(p.fps),
                });
            }
        }
        for i in 0..repos::len() {
            if !rows.iter().any(|r| r.idx == Some(i)) {
                rows.push(row_from_repo(i));
            }
        }
        for row in rows.iter_mut() {
            let fps = row.fps.filter(|f| *f > 0.0).map(|f| format!("{f:.0} fps  ·  "));
            let (state, col) = match row.idx {
                Some(i) => {
                    let tag = self.cfg.active_tag.get(&repos::get(i).id).cloned();
                    let b = &self.builds[i];
                    match (&tag, self.active_exists(i), b.releases.first()) {
                        (Some(tg), true, _) => (format!("{tg} installed"), GOOD),
                        (_, _, Some(rel)) => (format!("{} available", rel.tag), MUTED),
                        _ if b.loading => ("Checking GitHub".to_string(), MUTED),
                        _ => ("Open Builds to install".to_string(), WARN),
                    }
                }
                None => ("Not added yet".to_string(), ORANGE),
            };
            row.sub = format!("{}{}", fps.unwrap_or_default(), state);
            row.sub_col = col;
        }
        rows
    }

    fn build_row(&self, ui: &mut Ui, key: usize, row: &Row, active: bool) -> egui::Response {
        let (rect0, resp) = ui.allocate_exact_size(vec2(330.0, 66.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(Id::new(("brow", key)), resp.hovered(), 0.14);
        let act = ui.ctx().animate_bool_with_time(Id::new(("browact", key)), active, 0.2);
        let rect = rect0.translate(vec2(0.0, -2.0 * hov));
        let p = ui.painter().clone();
        let rad = CornerRadius::same(15);
        if act > 0.0 {
            for k in 1..4u8 {
                p.rect_filled(rect.expand(k as f32 * 2.5), CornerRadius::same(15 + k * 2), alpha(PINK, ((20.0 * act) as u8) / k));
            }
        }
        p.rect_filled(rect, rad, Color32::from_rgba_unmultiplied(14, 10, 30, (205.0 + 30.0 * hov) as u8));
        p.line_segment([rect.left_top() + vec2(16.0, 1.0), rect.right_top() + vec2(-16.0, 1.0)], Stroke::new(1.0, Color32::from_white_alpha((34.0 + 30.0 * hov) as u8)));
        p.rect_stroke(rect, rad, Stroke::new(1.0 + 0.6 * act, lerp_color(Color32::from_white_alpha(32), PINK, act.max(hov * 0.5))), egui::StrokeKind::Inside);
        let lr = Rect::from_min_size(rect.left_top() + vec2(11.0, 11.0), vec2(44.0, 44.0));
        match row.idx {
            Some(i) => self.repo_logo(ui, i, lr, 11),
            None => generic_logo(ui, &row.title, lr, 11),
        }
        let tw = p.layout_no_wrap(row.title.clone(), bold(15.5), TEXT).size().x;
        p.text(rect.left_top() + vec2(68.0, 13.0), Align2::LEFT_TOP, &row.title, bold(15.5), TEXT);
        if row.verified {
            let br = Rect::from_min_size(rect.left_top() + vec2(68.0 + tw + 8.0, 14.0), vec2(56.0, 16.0));
            p.rect_filled(br, CornerRadius::same(5), alpha(GOOD, 34));
            p.text(br.center(), Align2::CENTER_CENTER, "VERIFIED", bold(8.5), GOOD);
        }
        p.text(rect.left_top() + vec2(68.0, 37.0), Align2::LEFT_TOP, &row.sub, FontId::proportional(12.0), row.sub_col);
        let rc = rect.right_center() - vec2(28.0, 0.0);
        match (row.idx, row.score) {
            (None, _) => {
                p.circle_stroke(rc, 15.0, Stroke::new(1.6, ORANGE));
                p.line_segment([rc - vec2(6.0, 0.0), rc + vec2(6.0, 0.0)], Stroke::new(2.0, ORANGE));
                p.line_segment([rc - vec2(0.0, 6.0), rc + vec2(0.0, 6.0)], Stroke::new(2.0, ORANGE));
            }
            (_, Some(sc)) => {
                ring_small(&p, rc, 15.0, sc, if active { PINK } else if row.verified { GOOD } else { Color32::from_gray(190) });
                p.text(rc, Align2::CENTER_CENTER, format!("{:.0}", (sc * 100.0).min(99.0)), bold(10.5), TEXT);
            }
            _ => {
                if active {
                    p.circle_filled(rc, 6.0, PINK);
                }
            }
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// "Best for your PC": the two best tracker matches on top, every other build one click away.
    /// Lives at the top of the Builds page.
    pub fn builds_recommended(&mut self, ui: &mut Ui) {
        let all = self.all_rows();
        if all.is_empty() {
            return;
        }
        let active = self.active();
        let mut set_active: Option<usize> = None;
        let mut add: Option<Row> = None;
        strong(ui, "Best for your PC", 20.0);
        label(ui, "The builds that match your GPU best, from the community tracker. Click one to use it, or the + to add it to the list below.", 12.5, MUTED);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (n, row) in all.iter().take(2).enumerate() {
                let is_active = row.idx.is_some() && active.as_ref().map(|a| a.0) == row.idx;
                if self.build_row(ui, n, row, is_active).clicked() {
                    match row.idx {
                        Some(i) if self.active_exists(i) => set_active = Some(i),
                        Some(_) => {}
                        None => add = Some(row.clone()),
                    }
                }
            }
        });
        if all.len() > 2 {
            ui.add_space(8.0);
            let lbl = format!("{} all builds ({})", if self.more_open { "Hide" } else { "Show" }, all.len() - 2);
            if button(ui, &lbl, vec2(190.0, 32.0), Kind::Ghost, true).clicked() {
                self.more_open = !self.more_open;
            }
            if self.more_open {
                ui.add_space(8.0);
                for row in all.iter().skip(2) {
                    ui.horizontal(|ui| {
                        let (lr, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                        match row.idx {
                            Some(i) => self.repo_logo(ui, i, lr, 9),
                            None => generic_logo(ui, &row.title, lr, 9),
                        }
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                strong(ui, &row.title, 14.5);
                                if row.verified {
                                    chip(ui, "Verified", GOOD);
                                }
                            });
                            label(ui, &row.sub, 12.0, row.sub_col);
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (txt, kind) = match row.idx {
                                Some(i) if self.active_exists(i) => ("Use", Kind::Primary),
                                Some(_) => ("Added", Kind::Ghost),
                                None => ("Add", Kind::Ghost),
                            };
                            if button(ui, txt, vec2(76.0, 30.0), kind, row.idx.is_none() || txt == "Use").clicked() {
                                match row.idx {
                                    Some(i) if self.active_exists(i) => set_active = Some(i),
                                    None => add = Some(row.clone()),
                                    _ => {}
                                }
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        }
        if let Some(i) = set_active {
            self.cfg.active_repo = repos::get(i).id.clone();
            self.cfg.save();
            self.toast(format!("{} is now the build Launch starts", repos::get(i).title));
        }
        if let Some(row) = add {
            self.add_repo(&row.owner, &row.repo, &row.title, &row.tagline);
            self.toast(format!("{} added. Install it from its card below.", row.title));
        }
        ui.add_space(18.0);
    }

    pub fn active_exists(&self, i: usize) -> bool {
        let r = repos::get(i);
        self.cfg
            .active_tag
            .get(&r.id)
            .map(|tag| net::find_exe(&net::build_dir(&r.id, tag), &r.exes).is_some())
            .unwrap_or(false)
    }

    pub fn page_play(&mut self, ui: &mut Ui, t: f32) {
        let c = ui.max_rect();
        let mut do_launch = false;
        let mut set_active: Option<usize> = None;
        let mut goto: Option<Page> = None;
        let mut add: Option<Row> = None;
        let active = self.active();
        let running = self.running();
        let p = ui.painter().clone();
        // letters and blocks appear one after another once the intro hands over
        let rv = |delay: f32| ease_out((t - self.reveal_t0 - delay) / 0.8);

        // layout: a live ticker along the bottom, the dock (title, builds, launch) above it
        let tick_h = 70.0;
        let ticker = Rect::from_min_max(pos2(c.left(), c.bottom() - tick_h), c.right_bottom());
        let db = ticker.top() - 22.0;

        // title block
        let name = std::path::Path::new(&self.cfg.game_dir)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let chips_k = rv(0.1);
        ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(c.left(), db - 172.0 + (1.0 - chips_k) * 10.0), vec2(460.0, 28.0))), |ui| {
            ui.multiply_opacity(chips_k);
            ui.horizontal(|ui| {
                chip(ui, &name, TEXT);
                chip(ui, "Xbox Series build", MUTED);
                if self.game.dir_ok { chip(ui, "Folder found", GOOD) } else { chip(ui, "Folder missing", BAD) }
            });
        });
        // "GTA VI" letter by letter
        let font = black(94.0);
        let mut x = c.left() - 2.0;
        for (n, ch) in ["G", "T", "A", " ", "V", "I"].iter().enumerate() {
            let k = rv(0.2 + n as f32 * 0.14);
            let g = p.layout_no_wrap(ch.to_string(), font.clone(), TEXT);
            let col = if n >= 4 { PINK } else { TEXT };
            let pos = pos2(x, db - 146.0 + (1.0 - k) * 26.0);
            p.text(pos + vec2(3.0, 5.0), Align2::LEFT_TOP, ch, font.clone(), Color32::from_black_alpha((120.0 * k) as u8));
            p.text(pos, Align2::LEFT_TOP, ch, font.clone(), alpha(col, (255.0 * k) as u8));
            x += g.size().x;
        }
        p.text(pos2(c.left() + 2.0, db - 22.0), Align2::LEFT_TOP, "Choose a build, launch it, watch it run.", FontId::proportional(14.5), alpha(Color32::from_gray(200), (255.0 * rv(1.25)) as u8));

        // the middle of the dock: a short checklist until a build is installed, then just the active build
        let bx = c.left() + 440.0;
        let mid_k = rv(1.0);
        let mut open_guide: Option<usize> = None;
        match &active {
            None => {
                p.text(pos2(bx, db - 162.0), Align2::LEFT_TOP, "GET STARTED", bold(10.0), alpha(Color32::from_gray(190), (255.0 * mid_k) as u8));
                let card = Rect::from_min_size(pos2(bx, db - 142.0 + (1.0 - mid_k) * 14.0), vec2(330.0, 142.0));
                p.rect_filled(card, CornerRadius::same(15), Color32::from_rgba_unmultiplied(14, 10, 30, (205.0 * mid_k) as u8));
                p.line_segment([card.left_top() + vec2(16.0, 1.0), card.right_top() + vec2(-16.0, 1.0)], Stroke::new(1.0, Color32::from_white_alpha((36.0 * mid_k) as u8)));
                p.rect_stroke(card, CornerRadius::same(15), Stroke::new(1.0, Color32::from_white_alpha((32.0 * mid_k) as u8)), egui::StrokeKind::Inside);
                let steps: [(&str, &str, bool, Option<Page>); 3] = [
                    ("Game folder", if self.game.dir_ok { "Found, ready to go" } else { "Not found. Set it in Settings" }, self.game.dir_ok, if self.game.dir_ok { None } else { Some(Page::Settings) }),
                    ("Install a build", "Pick one on the Builds page", false, Some(Page::Builds)),
                    ("Launch", "A short guide follows the install", false, None),
                ];
                for (n, (title, sub, done, target)) in steps.iter().enumerate() {
                    let r = Rect::from_min_size(card.left_top() + vec2(8.0, 8.0 + n as f32 * 42.0), vec2(314.0, 40.0));
                    let resp = ui.interact(r, Id::new(("gs", n)), if target.is_some() { Sense::click() } else { Sense::hover() });
                    let hov = ui.ctx().animate_bool_with_time(Id::new(("gsh", n)), resp.hovered() && target.is_some(), 0.14);
                    p.rect_filled(r, CornerRadius::same(10), Color32::from_white_alpha((12.0 * hov * mid_k) as u8));
                    let cc = r.left_center() + vec2(20.0, 0.0);
                    if *done {
                        p.circle_filled(cc, 12.0, alpha(GOOD, (255.0 * mid_k) as u8));
                        p.line_segment([cc + vec2(-5.0, 0.5), cc + vec2(-1.5, 4.0)], Stroke::new(2.2, alpha(Color32::from_rgb(8, 30, 20), (255.0 * mid_k) as u8)));
                        p.line_segment([cc + vec2(-1.5, 4.0), cc + vec2(5.5, -4.0)], Stroke::new(2.2, alpha(Color32::from_rgb(8, 30, 20), (255.0 * mid_k) as u8)));
                    } else {
                        p.circle_stroke(cc, 12.0, Stroke::new(1.5, alpha(PINK, (255.0 * mid_k) as u8)));
                        p.text(cc, Align2::CENTER_CENTER, (n + 1).to_string(), bold(12.0), alpha(TEXT, (255.0 * mid_k) as u8));
                    }
                    p.text(r.left_top() + vec2(44.0, 5.0), Align2::LEFT_TOP, *title, bold(14.0), alpha(TEXT, (255.0 * mid_k) as u8));
                    p.text(r.left_top() + vec2(44.0, 23.0), Align2::LEFT_TOP, *sub, FontId::proportional(11.5), alpha(if *done { GOOD } else { MUTED }, (255.0 * mid_k) as u8));
                    if resp.on_hover_cursor(if target.is_some() { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default }).clicked() {
                        goto = *target;
                    }
                }
            }
            Some((ai, tag)) => {
                p.text(pos2(bx, db - 94.0), Align2::LEFT_TOP, "ACTIVE BUILD", bold(10.0), alpha(Color32::from_gray(190), (255.0 * mid_k) as u8));
                let mut row = row_from_repo(*ai);
                row.sub = format!("{tag} installed");
                row.sub_col = GOOD;
                let help = ui
                    .scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(bx + 330.0 - 118.0, db - 100.0), vec2(118.0, 24.0))), |ui| {
                        ui.multiply_opacity(mid_k);
                        button(ui, "Next steps", vec2(118.0, 24.0), Kind::Ghost, true).clicked()
                    })
                    .inner;
                if help {
                    open_guide = Some(*ai);
                }
                let clicked = ui
                    .scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(bx, db - 66.0 + (1.0 - mid_k) * 14.0), vec2(330.0, 66.0))), |ui| {
                        ui.multiply_opacity(mid_k);
                        self.build_row(ui, 0, &row, true).clicked()
                    })
                    .inner;
                if clicked {
                    goto = Some(Page::Builds);
                }
            }
        }

        // launch
        let rx = c.right() - 290.0;
        let btn_k = rv(1.3);
        let upd = active.as_ref().and_then(|(i, _)| self.build_update(*i).map(|n| (*i, n)));
        let hint = match (&active, &upd) {
            (Some((i, _)), Some((_, n))) => format!("{}: update available ({n})", repos::get(*i).title),
            (Some((i, tag)), None) => format!("Starts {} {}", repos::get(*i).title, tag),
            _ => "Install a build first. The checklist shows how".to_string(),
        };
        p.text(pos2(c.right(), db - 152.0), Align2::RIGHT_TOP, hint, FontId::proportional(12.5), alpha(Color32::from_gray(200), (255.0 * btn_k) as u8));
        let mut do_update: Option<usize> = None;
        let open = if let Some((ui_i, n)) = &upd {
            let short = format!("Update to {}", n.replace("commit ", ""));
            let clicked = ui
                .scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(rx, db - 108.0), vec2(188.0, 36.0))), |ui| {
                    ui.multiply_opacity(btn_k);
                    button(ui, &short, vec2(188.0, 36.0), Kind::Primary, true).clicked()
                })
                .inner;
            if clicked {
                do_update = Some(*ui_i);
            }
            ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(rx + 198.0, db - 108.0), vec2(92.0, 36.0))), |ui| {
                ui.multiply_opacity(btn_k);
                button(ui, "Folder", vec2(92.0, 36.0), Kind::Ghost, self.game.dir_ok).clicked()
            })
            .inner
        } else {
            ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(rx, db - 108.0), vec2(290.0, 36.0))), |ui| {
                ui.multiply_opacity(btn_k);
                button(ui, "Open game folder", vec2(290.0, 36.0), Kind::Ghost, self.game.dir_ok).clicked()
            })
            .inner
        };
        if open {
            open_path(std::path::Path::new(&self.cfg.game_dir));
        }
        let (lbl, enabled) = if running {
            ("RUNNING", false)
        } else if active.is_none() {
            ("GET A BUILD", true)
        } else {
            ("LAUNCH", true)
        };
        let launch = ui
            .scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(rx, db - 62.0), vec2(290.0, 62.0))), |ui| {
                ui.multiply_opacity(btn_k);
                button(ui, lbl, vec2(290.0, 62.0), Kind::Primary, enabled).clicked()
            })
            .inner;
        if launch {
            if active.is_none() {
                goto = Some(Page::Builds);
            } else {
                do_launch = true;
            }
        }

        // live ticker: one bar, four readings, click for the full page
        let tk = rv(1.5);
        p.rect_filled(ticker, CornerRadius::same(16), Color32::from_rgba_unmultiplied(8, 6, 18, (228.0 * tk) as u8));
        p.rect_stroke(ticker, CornerRadius::same(16), Stroke::new(1.0, Color32::from_white_alpha((28.0 * tk) as u8)), egui::StrokeKind::Inside);
        let last = self.stats.back().cloned();
        let gpu = last.as_ref().and_then(|s| s.gpu.clone());
        let gpu_name = self
            .sys
            .as_ref()
            .and_then(|s| s.gpus.first().map(|g| g.name.replace("NVIDIA GeForce ", "")))
            .unwrap_or_else(|| "GPU".into());
        let hist = &self.stats;
        let segs: [(String, String, String, Color32, Vec<f32>); 4] = [
            (
                gpu_name,
                gpu.as_ref().map(|g| format!("{:.0}%", g.util)).unwrap_or_else(|| "-".into()),
                gpu.as_ref().map(|g| format!("{:.0} °C  ·  {:.0} W", g.temp, g.power)).unwrap_or_else(|| "no NVIDIA data".into()),
                PINK,
                hist.iter().map(|s| s.gpu.as_ref().map(|g| g.util).unwrap_or(0.0)).collect(),
            ),
            (
                "VRAM".into(),
                gpu.as_ref().map(|g| format!("{:.1} GB", g.vram_used / 1024.0)).unwrap_or_else(|| "-".into()),
                gpu.as_ref().map(|g| format!("of {:.0} GB", g.vram_total / 1024.0)).unwrap_or_else(|| "no NVIDIA data".into()),
                ORANGE,
                hist.iter().map(|s| s.gpu.as_ref().map(|g| (g.vram_used / g.vram_total.max(1.0) * 100.0) as f32).unwrap_or(0.0)).collect(),
            ),
            (
                "CPU".into(),
                last.as_ref().map(|s| format!("{:.0}%", s.cpu)).unwrap_or_else(|| "-".into()),
                last.as_ref().map(|s| format!("{} threads", s.cores.len())).unwrap_or_else(|| "sampling".into()),
                SKY,
                hist.iter().map(|s| s.cpu).collect(),
            ),
            (
                "Memory".into(),
                last.as_ref().map(|s| format!("{:.1} GB", s.ram_used)).unwrap_or_else(|| "-".into()),
                last.as_ref().map(|s| format!("of {:.0} GB", s.ram_total)).unwrap_or_else(|| "sampling".into()),
                SKY,
                hist.iter().map(|s| (s.ram_used / s.ram_total.max(0.1) * 100.0) as f32).collect(),
            ),
        ];
        let sw = ticker.width() / 4.0;
        for (n, (title, big, sub, col, data)) in segs.iter().enumerate() {
            let r = Rect::from_min_size(ticker.left_top() + vec2(n as f32 * sw, 0.0), vec2(sw, tick_h));
            let resp = ui.interact(r, Id::new(("seg", n)), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(Id::new(("segh", n)), resp.hovered(), 0.14);
            if hov > 0.0 {
                p.rect_filled(r.shrink(4.0), CornerRadius::same(12), Color32::from_white_alpha((12.0 * hov) as u8));
            }
            if n > 0 {
                p.line_segment([r.left_top() + vec2(0.0, 16.0), r.left_bottom() - vec2(0.0, 16.0)], Stroke::new(1.0, Color32::from_white_alpha((22.0 * tk) as u8)));
            }
            p.text(r.left_top() + vec2(20.0, 14.0), Align2::LEFT_TOP, title.to_uppercase(), bold(10.0), alpha(MUTED, (255.0 * tk) as u8));
            p.text(r.left_top() + vec2(20.0, 28.0), Align2::LEFT_TOP, big, bold(22.0), alpha(TEXT, (255.0 * tk) as u8));
            p.text(r.left_top() + vec2(20.0 + p.layout_no_wrap(big.clone(), bold(22.0), TEXT).size().x + 10.0, 37.0), Align2::LEFT_TOP, sub, FontId::proportional(11.5), alpha(MUTED, (255.0 * tk) as u8));
            let sp = Rect::from_min_max(r.right_top() + vec2(-(sw * 0.30) - 14.0, 20.0), r.right_bottom() + vec2(-14.0, -18.0));
            spark(&p.with_clip_rect(sp.expand(2.0)), sp, data, 100.0, *col, 120);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                goto = Some(Page::Stats);
            }
        }

        if let Some(i) = do_update {
            self.update_build(i);
            self.toast("Updating the build");
        }
        if let Some(i) = open_guide {
            self.guide = Some(i);
        }
        if let Some(row) = add {
            self.add_repo(&row.owner, &row.repo, &row.title, &row.tagline);
            self.toast(format!("{} added. Install it from here.", row.title));
            goto = Some(Page::Builds);
        }
        if let Some(pg) = goto {
            self.page = pg;
            self.page_t0 = t;
        }
        if let Some(i) = set_active {
            self.cfg.active_repo = repos::get(i).id.clone();
            self.cfg.save();
        }
        if do_launch {
            self.launch();
        }
    }
}
