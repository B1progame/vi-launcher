use super::*;
use crate::stats::{card_bg, spark, SKY};

impl App {
    fn build_row(&self, ui: &mut Ui, i: usize, active: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(330.0, 70.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(Id::new(("brow", i)), resp.hovered(), 0.14);
        let act = ui.ctx().animate_bool_with_time(Id::new(("browact", i)), active, 0.2);
        let p = ui.painter();
        let rad = CornerRadius::same(14);
        p.rect_filled(rect, rad, Color32::from_rgba_unmultiplied(16, 12, 32, (196.0 + 30.0 * hov) as u8));
        p.rect_stroke(
            rect,
            rad,
            Stroke::new(1.0 + 0.6 * act, lerp_color(Color32::from_white_alpha(30), PINK, act)),
            egui::StrokeKind::Inside,
        );
        let lr = Rect::from_min_size(rect.left_top() + vec2(12.0, 11.0), vec2(48.0, 48.0));
        rounded_image(ui, &self.logos.forks[i], lr, 12, Color32::WHITE);
        let installed = self.active_exists(i);
        let tag = self.cfg.active_tag.get(REPOS[i].id).cloned();
        let (status, scol) = match (&tag, installed, self.builds[i].releases.first()) {
            (Some(tg), true, _) => (format!("{tg} installed"), GOOD),
            (_, _, Some(rel)) => (format!("{} available, not installed", rel.tag), MUTED),
            _ if self.builds[i].loading => ("Checking GitHub".to_string(), MUTED),
            _ => ("Could not reach GitHub".to_string(), WARN),
        };
        let p = ui.painter();
        p.text(rect.left_top() + vec2(74.0, 15.0), Align2::LEFT_TOP, REPOS[i].title, bold(16.0), TEXT);
        p.text(rect.left_top() + vec2(74.0, 38.0), Align2::LEFT_TOP, status, FontId::proportional(12.0), scol);
        if active {
            p.text(rect.right_center() + vec2(-16.0, 0.0), Align2::RIGHT_CENTER, "Selected", bold(11.0), PINK);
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
        let content = ui.max_rect();
        let mut do_launch = false;
        let mut set_active: Option<usize> = None;
        let mut goto: Option<Page> = None;
        let active = self.active();
        let running = self.running();

        ui.add_space(26.0);
        let name = std::path::Path::new(&self.cfg.game_dir)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            chip(ui, &name, MUTED);
            chip(ui, "Xbox Series build", MUTED);
            if self.game.dir_ok { chip(ui, "Game folder found", GOOD) } else { chip(ui, "Game folder missing", BAD) }
        });
        ui.add_space(2.0);
        let (r, _) = ui.allocate_exact_size(vec2(520.0, 112.0), Sense::hover());
        let font = black(96.0);
        let gta = ui.painter().layout_no_wrap("GTA ".to_string(), font.clone(), TEXT);
        ui.painter().text(r.left_top() + vec2(3.0, 5.0), Align2::LEFT_TOP, "GTA ", font.clone(), Color32::from_black_alpha(110));
        ui.painter().text(r.left_top(), Align2::LEFT_TOP, "GTA ", font.clone(), TEXT);
        ui.painter().text(r.left_top() + vec2(gta.size().x, 0.0), Align2::LEFT_TOP, "VI", font, PINK);
        ui.add_space(10.0);
        label(ui, "Pick a community build, launch it, and watch live performance.", 15.0, MUTED);
        ui.add_space(22.0);

        label(ui, "BUILD", 10.5, MUTED);
        ui.add_space(6.0);
        for i in 0..2 {
            let is_active = active.as_ref().map(|a| a.0) == Some(i);
            if self.build_row(ui, i, is_active).clicked() {
                if self.active_exists(i) {
                    set_active = Some(i);
                } else {
                    goto = Some(Page::Builds);
                }
            }
            ui.add_space(8.0);
        }
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (lbl, enabled) = if running {
                ("RUNNING", false)
            } else if active.is_none() {
                ("INSTALL A BUILD FIRST", false)
            } else {
                ("LAUNCH", true)
            };
            if button(ui, lbl, vec2(250.0, 58.0), Kind::Primary, enabled).clicked() {
                do_launch = true;
            }
            if button(ui, "Game folder", vec2(130.0, 58.0), Kind::Ghost, self.game.dir_ok).clicked() {
                open_path(std::path::Path::new(&self.cfg.game_dir));
            }
        });
        ui.add_space(8.0);
        match &active {
            Some((i, tag)) => label(ui, &format!("Starts {} {}", REPOS[*i].title, tag), 12.5, MUTED),
            None => label(ui, "Open Builds, download one of the two projects, then come back here.", 12.5, MUTED),
        }

        // live strip along the bottom: real numbers, click for the full page
        let strip_h = 88.0;
        let gap = 12.0;
        let tw = (content.width() - gap * 3.0) / 4.0;
        let last = self.stats.back().cloned();
        let gpu_name = self
            .sys
            .as_ref()
            .and_then(|s| s.gpus.first().map(|g| g.name.replace("NVIDIA GeForce ", "")))
            .unwrap_or_else(|| "GPU".into());
        let gpu = last.as_ref().and_then(|s| s.gpu.clone());
        let hist = &self.stats;
        let tiles: [(String, String, String, Color32, Vec<f32>); 4] = [
            (
                gpu_name,
                gpu.as_ref().map(|g| format!("{:.0}%", g.util)).unwrap_or_else(|| "-".into()),
                gpu.as_ref().map(|g| format!("{:.0} °C", g.temp)).unwrap_or_else(|| "no data".into()),
                PINK,
                hist.iter().map(|s| s.gpu.as_ref().map(|g| g.util).unwrap_or(0.0)).collect(),
            ),
            (
                "VRAM".into(),
                gpu.as_ref().map(|g| format!("{:.1} GB", g.vram_used / 1024.0)).unwrap_or_else(|| "-".into()),
                gpu.as_ref().map(|g| format!("of {:.0} GB", g.vram_total / 1024.0)).unwrap_or_else(|| "no data".into()),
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
        for (n, (title, big, sub, col, data)) in tiles.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(content.left() + n as f32 * (tw + gap), content.bottom() - strip_h),
                vec2(tw, strip_h),
            );
            let resp = ui.interact(rect, Id::new(("strip", n)), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(Id::new(("striph", n)), resp.hovered(), 0.14);
            let p = ui.painter().clone();
            card_bg(&p, rect);
            if hov > 0.0 {
                p.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0, alpha(col.to_owned(), (120.0 * hov) as u8)), egui::StrokeKind::Inside);
            }
            p.text(rect.left_top() + vec2(14.0, 12.0), Align2::LEFT_TOP, title.to_uppercase(), bold(10.0), MUTED);
            p.text(rect.left_top() + vec2(14.0, 28.0), Align2::LEFT_TOP, big, bold(23.0), TEXT);
            p.text(rect.left_top() + vec2(14.0, 60.0), Align2::LEFT_TOP, sub, FontId::proportional(11.5), MUTED);
            let sp = Rect::from_min_max(rect.right_top() + vec2(-(tw * 0.42), 20.0), rect.right_bottom() + vec2(-14.0, -14.0));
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
