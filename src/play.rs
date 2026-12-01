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
}

impl App {
    /// The two builds shown on the start screen: the best matches for this GPU from the tracker,
    /// always including the one that Launch would start.
    fn start_rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let vendor = self.sys.as_ref().and_then(|s| s.gpus.first()).and_then(|g| discover::vendor_of(&g.name));
        if let Some(Ok(tr)) = &self.tracker {
            for (_, p) in discover::rank(tr, vendor).into_iter().take(2) {
                let (o, r) = p.repo.split_once('/').unwrap_or(("", ""));
                rows.push(Row {
                    title: p.name.clone(),
                    sub: String::new(),
                    sub_col: MUTED,
                    idx: repos::index_of_repo(&p.repo),
                    owner: o.into(),
                    repo: r.into(),
                    tagline: p.summary.clone(),
                });
            }
        }
        if rows.is_empty() {
            for i in 0..repos::len().min(2) {
                let r = repos::get(i);
                rows.push(Row { title: r.title.clone(), sub: String::new(), sub_col: MUTED, idx: Some(i), owner: r.owner.clone(), repo: r.repo.clone(), tagline: r.tagline.clone() });
            }
        }
        if let Some((ai, _)) = self.active() {
            if !rows.iter().any(|r| r.idx == Some(ai)) {
                let r = repos::get(ai);
                let row = Row { title: r.title.clone(), sub: String::new(), sub_col: MUTED, idx: Some(ai), owner: r.owner.clone(), repo: r.repo.clone(), tagline: r.tagline.clone() };
                if rows.len() >= 2 { rows[1] = row } else { rows.push(row) }
            }
        }
        for row in rows.iter_mut() {
            match row.idx {
                Some(i) => {
                    let tag = self.cfg.active_tag.get(&repos::get(i).id).cloned();
                    let b = &self.builds[i];
                    (row.sub, row.sub_col) = match (&tag, self.active_exists(i), b.releases.first()) {
                        (Some(tg), true, _) => (format!("{tg} installed"), GOOD),
                        (_, _, Some(rel)) => (format!("{} available", rel.tag), MUTED),
                        _ if b.loading => ("Checking GitHub".to_string(), MUTED),
                        _ => ("Release list unavailable, see Builds".to_string(), WARN),
                    };
                }
                None => {
                    row.sub = "Recommended for your GPU. Click to add".into();
                    row.sub_col = ORANGE;
                }
            }
        }
        rows
    }

    fn build_row(&self, ui: &mut Ui, key: usize, row: &Row, active: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(320.0, 62.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(Id::new(("brow", key)), resp.hovered(), 0.14);
        let act = ui.ctx().animate_bool_with_time(Id::new(("browact", key)), active, 0.2);
        let p = ui.painter().clone();
        let rad = CornerRadius::same(14);
        p.rect_filled(rect, rad, Color32::from_rgba_unmultiplied(10, 8, 22, (190.0 + 40.0 * hov + 20.0 * act) as u8));
        p.rect_stroke(rect, rad, Stroke::new(1.0 + 0.6 * act, lerp_color(Color32::from_white_alpha(34), PINK, act)), egui::StrokeKind::Inside);
        let lr = Rect::from_min_size(rect.left_top() + vec2(11.0, 11.0), vec2(40.0, 40.0));
        match row.idx {
            Some(i) => self.repo_logo(ui, i, lr, 10),
            None => generic_logo(ui, &row.title, lr, 10),
        }
        p.text(rect.left_top() + vec2(64.0, 13.0), Align2::LEFT_TOP, &row.title, bold(15.0), TEXT);
        p.text(rect.left_top() + vec2(64.0, 34.0), Align2::LEFT_TOP, &row.sub, FontId::proportional(12.0), row.sub_col);
        if active {
            p.circle_filled(rect.right_center() - vec2(20.0, 0.0), 5.0, PINK);
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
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

        // the two best builds for this PC
        let bx = c.left() + 440.0;
        let rows_k = rv(1.0);
        p.text(pos2(bx, db - 154.0), Align2::LEFT_TOP, "BEST FOR YOUR PC", bold(10.0), alpha(Color32::from_gray(190), (255.0 * rows_k) as u8));
        let rows = self.start_rows();
        for (n, row) in rows.iter().enumerate() {
            let y = db - 132.0 + n as f32 * 70.0 + (1.0 - rows_k) * 14.0;
            let is_active = row.idx.is_some() && active.as_ref().map(|a| a.0) == row.idx;
            let clicked = ui
                .scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(bx, y), vec2(320.0, 62.0))), |ui| {
                    ui.multiply_opacity(rows_k);
                    self.build_row(ui, n, row, is_active).clicked()
                })
                .inner;
            if clicked {
                match row.idx {
                    Some(i) if self.active_exists(i) => set_active = Some(i),
                    Some(_) => goto = Some(Page::Builds),
                    None => add = Some(row.clone()),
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
            _ => "Pick a build on the left to get started".to_string(),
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
                goto = Some(Page::Discover);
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
