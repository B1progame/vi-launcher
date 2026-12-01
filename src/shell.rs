use super::*;

impl App {
    pub fn sidebar(&mut self, ui: &mut Ui, rect: Rect, t: f32) {
        let p = ui.painter().clone();
        p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(8, 6, 18, 178));
        p.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0, Color32::from_white_alpha(18)));

        let lr = Rect::from_min_size(rect.left_top() + vec2(22.0, 22.0), vec2(48.0, 48.0));
        rounded_image(ui, &self.logos.launcher, lr, 12, Color32::WHITE);
        p.text(lr.right_top() + vec2(12.0, 3.0), Align2::LEFT_TOP, "GTA VI", black(21.0), TEXT);
        p.text(lr.right_top() + vec2(12.0, 29.0), Align2::LEFT_TOP, "LAUNCHER", bold(10.0), MUTED);

        let groups: [(&str, Vec<(Page, &str, u8)>); 2] = [
            ("LIBRARY", vec![(Page::Play, "Play", 0), (Page::Builds, "Builds", 1)]),
            ("SYSTEM", vec![(Page::Stats, "Live stats", 4), (Page::Bench, "Benchmark", 2), (Page::Settings, "Settings", 3)]),
        ];
        let mut y = rect.top() + 96.0;
        let mut items: Vec<(Rect, Page, &str, u8)> = Vec::new();
        for (g, list) in &groups {
            p.text(pos2(rect.left() + 26.0, y), Align2::LEFT_TOP, *g, bold(10.0), MUTED);
            y += 22.0;
            for (pg, name, icon) in list {
                items.push((
                    Rect::from_min_size(pos2(rect.left() + 12.0, y), vec2(rect.width() - 24.0, 40.0)),
                    *pg,
                    name,
                    *icon,
                ));
                y += 44.0;
            }
            y += 12.0;
        }
        if let Some((ar, _, _, _)) = items.iter().find(|i| i.1 == self.page) {
            let ind_y = ui.ctx().animate_value_with_time(Id::new("nav_ind_y"), ar.top(), 0.22);
            let ir = Rect::from_min_size(pos2(ar.left(), ind_y), ar.size());
            p.rect_filled(ir, CornerRadius::same(10), alpha(PINK, 30));
            p.rect_filled(Rect::from_min_size(ir.left_top() + vec2(0.0, 9.0), vec2(3.0, ir.height() - 18.0)), CornerRadius::same(2), PINK);
        }
        for (n, (r, pg, name, icon)) in items.iter().enumerate() {
            let resp = ui.interact(*r, Id::new(("nav", n)), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(Id::new(("navh", n)), resp.hovered(), 0.14);
            let active = *pg == self.page;
            if !active {
                p.rect_filled(*r, CornerRadius::same(10), Color32::from_white_alpha((12.0 * hov) as u8));
            }
            let col = if active { TEXT } else { lerp_color(MUTED, TEXT, hov) };
            nav_icon(&p, *icon, r.left_center() + vec2(26.0, 0.0), if active { PINK } else { col });
            p.text(r.left_center() + vec2(50.0, 0.0), Align2::LEFT_CENTER, *name, bold(14.5), col);
            if resp.clicked() && !active {
                self.page = *pg;
                self.page_t0 = t;
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }

        // update control
        let ur = Rect::from_min_size(rect.left_bottom() + vec2(16.0, -150.0), vec2(rect.width() - 32.0, 36.0));
        if let Some(u) = self.update.clone() {
            match self.updating {
                Some(f) => {
                    ui.scope_builder(UiBuilder::new().max_rect(ur), |ui| {
                        progress_bar(ui, Id::new("upd_pb"), f, ur.width(), t);
                    });
                    p.text(ur.left_bottom() + vec2(0.0, 8.0), Align2::LEFT_TOP, "Updating, the launcher will restart", FontId::proportional(11.0), MUTED);
                }
                None => {
                    let clicked = ui
                        .scope_builder(UiBuilder::new().max_rect(ur), |ui| {
                            button(ui, &format!("Update to {}", u.tag), ur.size(), Kind::Primary, true).clicked()
                        })
                        .inner;
                    if clicked {
                        self.start_update();
                    }
                }
            }
        }

        // footer: active build and run state
        let running = self.running();
        let act = self.active();
        let (txt, col) = if running { ("Game running", GOOD) } else { ("Ready", MUTED) };
        let fr = Rect::from_min_size(rect.left_bottom() + vec2(20.0, -92.0), vec2(34.0, 34.0));
        if let Some((i, tag)) = &act {
            rounded_image(ui, &self.logos.forks[*i], fr, 9, Color32::WHITE);
            p.text(fr.right_top() + vec2(10.0, 1.0), Align2::LEFT_TOP, REPOS[*i].title, bold(12.5), TEXT);
            p.text(fr.right_top() + vec2(10.0, 18.0), Align2::LEFT_TOP, format!("{tag}  ·  {txt}"), FontId::proportional(11.0), col);
        } else {
            p.text(fr.left_center(), Align2::LEFT_CENTER, "No build installed", FontId::proportional(12.0), MUTED);
        }
        p.text(rect.left_bottom() + vec2(22.0, -34.0), Align2::LEFT_TOP, format!("Version {}", env!("CARGO_PKG_VERSION")), FontId::proportional(11.0), MUTED);
    }
}
