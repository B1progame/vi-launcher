use super::*;

const TABS: [(Page, &str, u8); 6] = [
    (Page::Play, "Play", 0),
    (Page::Builds, "Builds", 1),
    (Page::Discover, "Discover", 5),
    (Page::Stats, "Live stats", 4),
    (Page::Bench, "Benchmark", 2),
    (Page::Settings, "Settings", 3),
];

pub fn repo_logo_with(logos: &Logos, ui: &mut Ui, i: usize, rect: Rect, radius: u8) {
    if i < 2 {
        rounded_image(ui, &logos.forks[i], rect, radius, Color32::WHITE);
    } else {
        generic_logo(ui, &repos::get(i).title, rect, radius);
    }
}

impl App {
    /// The logo of the project at index `i`: the two built-in ones have artwork, others get a generated tile.
    pub fn repo_logo(&self, ui: &mut Ui, i: usize, rect: Rect, radius: u8) {
        repo_logo_with(&self.logos, ui, i, rect, radius);
    }

    /// One bar for brand, navigation, build status and window controls.
    pub fn topbar(&mut self, ui: &mut Ui, rect: Rect, t: f32) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();

        // dragging the empty bar moves the window
        let drag = ui.interact(rect, Id::new("bar_drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
        }
        p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(6, 4, 14, 205));
        p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, Color32::from_white_alpha(18)));

        // brand
        let lr = Rect::from_center_size(pos2(rect.left() + 42.0, rect.center().y), vec2(36.0, 36.0));
        rounded_image(ui, &self.logos.launcher, lr, 9, Color32::WHITE);
        p.text(lr.right_center() + vec2(12.0, -8.0), Align2::LEFT_CENTER, "GTA VI", black(17.0), TEXT);
        p.text(lr.right_center() + vec2(12.0, 9.0), Align2::LEFT_CENTER, "LAUNCHER", bold(9.5), MUTED);

        // tabs, centred
        let font = bold(14.0);
        let widths: Vec<f32> = TABS
            .iter()
            .map(|(_, n, _)| p.layout_no_wrap(n.to_string(), font.clone(), TEXT).size().x + 58.0)
            .collect();
        let total: f32 = widths.iter().sum();
        let mut x = rect.center().x - total / 2.0;
        let mut tabs: Vec<(Rect, Page, &str, u8)> = Vec::new();
        for (i, (pg, name, icon)) in TABS.iter().enumerate() {
            tabs.push((
                Rect::from_min_size(pos2(x, rect.center().y - 20.0), vec2(widths[i], 40.0)),
                *pg,
                name,
                *icon,
            ));
            x += widths[i];
        }
        if let Some((ar, _, _, _)) = tabs.iter().find(|tb| tb.1 == self.page) {
            let ix = ctx.animate_value_with_time(Id::new("tab_x"), ar.left(), 0.22);
            let iw = ctx.animate_value_with_time(Id::new("tab_w"), ar.width(), 0.22);
            let ir = Rect::from_min_size(pos2(ix, ar.top()), vec2(iw, ar.height()));
            p.rect_filled(ir, CornerRadius::same(10), Color32::from_white_alpha(16));
            p.rect_filled(
                Rect::from_min_size(pos2(ir.left() + 18.0, rect.bottom() - 3.0), vec2(ir.width() - 36.0, 3.0)),
                CornerRadius::same(2),
                PINK,
            );
        }
        for (n, (r, pg, name, icon)) in tabs.iter().enumerate() {
            let key = match *pg { Page::Builds => "tab_builds", Page::Discover => "tab_discover", Page::Stats => "tab_stats", Page::Bench => "tab_bench", Page::Settings => "tab_settings", _ => "tab_play" };
            crate::tour::set_target(&ctx, key, *r);
            let resp = ui.interact(*r, Id::new(("tab", n)), Sense::click());
            let hov = ctx.animate_bool_with_time(Id::new(("tabh", n)), resp.hovered(), 0.14);
            let active = *pg == self.page;
            if !active {
                p.rect_filled(*r, CornerRadius::same(10), Color32::from_white_alpha((10.0 * hov) as u8));
            }
            let col = if active { TEXT } else { lerp_color(MUTED, TEXT, hov) };
            nav_icon(&p, *icon, r.left_center() + vec2(24.0, 0.0), if active { PINK } else { col });
            p.text(r.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, *name, font.clone(), col);
            if resp.clicked() && !active {
                self.page = *pg;
                self.page_t0 = t;
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }

        // window controls
        let bw = 46.0;
        let mk = |n: f32| Rect::from_min_size(pos2(rect.right() - bw * n, rect.top()), vec2(bw, 40.0));
        if caption_button(ui, mk(3.0), 0).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if caption_button(ui, mk(2.0), 1).clicked() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
        }
        if caption_button(ui, mk(1.0), 2).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        // right side: update control, then active build and run state
        let mut right = rect.right() - bw * 3.0 - 14.0;
        if let Some(u) = self.update.clone() {
            let ur = Rect::from_min_size(pos2(right - 168.0, rect.center().y - 17.0), vec2(168.0, 34.0));
            match self.updating {
                Some(f) => {
                    ui.scope_builder(UiBuilder::new().max_rect(ur), |ui| {
                        ui.add_space(12.0);
                        progress_bar(ui, Id::new("upd_pb"), f, ur.width(), t);
                    });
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
            right = ur.left() - 16.0;
        }
        let running = self.running();
        let (txt, col) = if running { ("Game running", GOOD) } else { ("Ready", MUTED) };
        match self.active() {
            Some((i, tag)) => {
                let line1 = repos::get(i).title.clone();
                let upd = self.build_update(i);
                let (line2, col) = match &upd {
                    Some(n) => (format!("Update available: {n}"), ORANGE),
                    None => (format!("{tag}  ·  {txt}"), col),
                };
                let w1 = p.layout_no_wrap(line1.to_string(), bold(12.5), TEXT).size().x;
                let w2 = p.layout_no_wrap(line2.clone(), FontId::proportional(11.0), col).size().x;
                let tw = w1.max(w2);
                p.text(pos2(right, rect.center().y - 9.0), Align2::RIGHT_CENTER, line1, bold(12.5), TEXT);
                p.text(pos2(right, rect.center().y + 8.0), Align2::RIGHT_CENTER, line2, FontId::proportional(11.0), col);
                let lr = Rect::from_center_size(pos2(right - tw - 24.0, rect.center().y), vec2(30.0, 30.0));
                self.repo_logo(ui, i, lr, 8);
            }
            None => {
                p.text(pos2(right, rect.center().y - 8.0), Align2::RIGHT_CENTER, "No build installed", bold(12.0), MUTED);
                p.text(pos2(right, rect.center().y + 8.0), Align2::RIGHT_CENTER, format!("Version {}", env!("CARGO_PKG_VERSION")), FontId::proportional(11.0), MUTED);
            }
        }
    }
}
