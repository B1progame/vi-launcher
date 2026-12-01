use super::*;
use crate::stats::{spark, SKY};

impl App {
    fn build_row(&self, ui: &mut Ui, i: usize, active: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(320.0, 62.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(Id::new(("brow", i)), resp.hovered(), 0.14);
        let act = ui.ctx().animate_bool_with_time(Id::new(("browact", i)), active, 0.2);
        let p = ui.painter();
        let rad = CornerRadius::same(14);
        p.rect_filled(rect, rad, Color32::from_rgba_unmultiplied(10, 8, 22, (190.0 + 40.0 * hov + 20.0 * act) as u8));
        p.rect_stroke(
            rect,
            rad,
            Stroke::new(1.0 + 0.6 * act, lerp_color(Color32::from_white_alpha(34), PINK, act)),
            egui::StrokeKind::Inside,
        );
        let lr = Rect::from_min_size(rect.left_top() + vec2(11.0, 11.0), vec2(40.0, 40.0));
        rounded_image(ui, &self.logos.forks[i], lr, 10, Color32::WHITE);
        let installed = self.active_exists(i);
        let tag = self.cfg.active_tag.get(REPOS[i].id).cloned();
        let (status, scol) = match (&tag, installed, self.builds[i].releases.first()) {
            (Some(tg), true, _) => (format!("{tg} installed"), GOOD),
            (_, _, Some(rel)) => (format!("{} available", rel.tag), MUTED),
            _ if self.builds[i].loading => ("Checking GitHub".to_string(), MUTED),
            _ => ("Could not reach GitHub".to_string(), WARN),
        };
        let p = ui.painter();
        p.text(rect.left_top() + vec2(64.0, 13.0), Align2::LEFT_TOP, REPOS[i].title, bold(15.0), TEXT);
        p.text(rect.left_top() + vec2(64.0, 34.0), Align2::LEFT_TOP, status, FontId::proportional(12.0), scol);
        if active {
            p.circle_filled(rect.right_center() - vec2(20.0, 0.0), 5.0, PINK);
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    pub fn active_exists(&self, i: usize) -> bool {
        self.cfg
            .active_tag
            .get(REPOS[i].id)
            .map(|tag| net::find_exe(&net::build_dir(REPOS[i].id, tag), REPOS[i].exes).is_some())
            .unwrap_or(false)
    }

    pub fn page_play(&mut self, ui: &mut Ui, t: f32) {
        let c = ui.max_rect();
        let mut do_launch = false;
        let mut set_active: Option<usize> = None;
        let mut goto: Option<Page> = None;
        let active = self.active();
        let running = self.running();
        let p = ui.painter().clone();

        // layout: a live ticker along the bottom, the dock (title, builds, launch) above it
        let tick_h = 70.0;
        let ticker = Rect::from_min_max(pos2(c.left(), c.bottom() - tick_h), c.right_bottom());
        let db = ticker.top() - 22.0;

        // title block
        let name = std::path::Path::new(&self.cfg.game_dir)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        ui.scope_builder(
            UiBuilder::new().max_rect(Rect::from_min_size(pos2(c.left(), db - 172.0), vec2(460.0, 28.0))),
            |ui| {
                ui.horizontal(|ui| {
                    chip(ui, &name, TEXT);
                    chip(ui, "Xbox Series build", MUTED);
                    if self.game.dir_ok { chip(ui, "Folder found", GOOD) } else { chip(ui, "Folder missing", BAD) }
                });
            },
        );
        let font = black(94.0);
        let gta = p.layout_no_wrap("GTA ".to_string(), font.clone(), TEXT);
        let tp = pos2(c.left() - 2.0, db - 146.0);
        p.text(tp + vec2(3.0, 5.0), Align2::LEFT_TOP, "GTA ", font.clone(), Color32::from_black_alpha(120));
        p.text(tp, Align2::LEFT_TOP, "GTA ", font.clone(), TEXT);
        p.text(tp + vec2(gta.size().x, 0.0), Align2::LEFT_TOP, "VI", font, PINK);
        p.text(pos2(c.left() + 2.0, db - 22.0), Align2::LEFT_TOP, "Choose a build, launch it, watch it run.", FontId::proportional(14.5), Color32::from_gray(200));

        // builds
        let bx = c.left() + 440.0;
        p.text(pos2(bx, db - 154.0), Align2::LEFT_TOP, "BUILD", bold(10.0), Color32::from_gray(190));
        for i in 0..2 {
            let y = db - 132.0 + i as f32 * 70.0;
            let is_active = active.as_ref().map(|a| a.0) == Some(i);
            let clicked = ui
                .scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(bx, y), vec2(320.0, 62.0))), |ui| {
                    self.build_row(ui, i, is_active).clicked()
                })
                .inner;
            if clicked {
                if self.active_exists(i) {
                    set_active = Some(i);
                } else {
                    goto = Some(Page::Builds);
                }
            }
        }

        // launch
        let rx = c.right() - 290.0;
        let hint = match &active {
            Some((i, tag)) => format!("Starts {} {}", REPOS[*i].title, tag),
            None => "Download a build on the Builds page".to_string(),
        };
        p.text(pos2(c.right(), db - 152.0), Align2::RIGHT_TOP, hint, FontId::proportional(12.5), Color32::from_gray(200));
        let open = ui
            .scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(rx, db - 108.0), vec2(290.0, 36.0))), |ui| {
                button(ui, "Open game folder", vec2(290.0, 36.0), Kind::Ghost, self.game.dir_ok).clicked()
            })
            .inner;
        if open {
            open_path(std::path::Path::new(&self.cfg.game_dir));
        }
        let (lbl, enabled) = if running {
            ("RUNNING", false)
        } else if active.is_none() {
            ("INSTALL A BUILD FIRST", false)
        } else {
            ("LAUNCH", true)
        };
        let launch = ui
            .scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(rx, db - 62.0), vec2(290.0, 62.0))), |ui| {
                button(ui, lbl, vec2(290.0, 62.0), Kind::Primary, enabled).clicked()
            })
            .inner;
        if launch {
            do_launch = true;
        }

        // live ticker: one bar, four readings, click for the full page
        p.rect_filled(ticker, CornerRadius::same(16), Color32::from_rgba_unmultiplied(8, 6, 18, 228));
        p.rect_stroke(ticker, CornerRadius::same(16), Stroke::new(1.0, Color32::from_white_alpha(28)), egui::StrokeKind::Inside);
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
                p.line_segment(
                    [r.left_top() + vec2(0.0, 16.0), r.left_bottom() - vec2(0.0, 16.0)],
                    Stroke::new(1.0, Color32::from_white_alpha(22)),
                );
            }
            p.text(r.left_top() + vec2(20.0, 14.0), Align2::LEFT_TOP, title.to_uppercase(), bold(10.0), MUTED);
            p.text(r.left_top() + vec2(20.0, 28.0), Align2::LEFT_TOP, big, bold(22.0), TEXT);
            p.text(r.left_top() + vec2(20.0 + p.layout_no_wrap(big.clone(), bold(22.0), TEXT).size().x + 10.0, 37.0), Align2::LEFT_TOP, sub, FontId::proportional(11.5), MUTED);
            let sp = Rect::from_min_max(r.right_top() + vec2(-(sw * 0.30) - 14.0, 20.0), r.right_bottom() + vec2(-14.0, -18.0));
            spark(&p.with_clip_rect(sp.expand(2.0)), sp, data, 100.0, *col, 120);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                goto = Some(Page::Stats);
            }
        }

        if let Some(pg) = goto {
            self.page = pg;
            self.page_t0 = t;
        }
        if let Some(i) = set_active {
            self.cfg.active_repo = REPOS[i].id.into();
            self.cfg.save();
        }
        if do_launch {
            self.launch();
        }
    }
}
