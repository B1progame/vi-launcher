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

        // right side first, so the tabs know how much room is left
        let bw = 46.0;
        let right_edge = rect.right() - bw * 3.0 - 10.0;
        let upd_w = if self.update.is_some() { 160.0 } else { 0.0 };
        let running = self.running();
        let (txt, tcol) = if running { ("Game running", GOOD) } else { ("Ready", MUTED) };
        // (logo index, line 1, line 2, colour)
        let status: Option<(Option<usize>, String, String, Color32)> = match self.active() {
            Some((i, tag)) => {
                let (l2, c2) = match self.build_update(i) {
                    Some(n) => (format!("Update available: {n}"), ORANGE),
                    None => (format!("{tag}  ·  {txt}"), tcol),
                };
                Some((Some(i), repos::get(i).title.clone(), l2, c2))
            }
            None => Some((None, "No build installed".to_string(), format!("Launcher {}", env!("CARGO_PKG_VERSION")), MUTED)),
        };
        let st_full_w = status
            .as_ref()
            .map(|(lg, a, b, _)| {
                let w1 = p.layout_no_wrap(a.clone(), bold(12.5), TEXT).size().x;
                let w2 = p.layout_no_wrap(b.clone(), FontId::proportional(11.0), MUTED).size().x;
                w1.max(w2) + if lg.is_some() { 56.0 } else { 28.0 }
            })
            .unwrap_or(0.0);
        let st_min_w = 44.0;

        // tabs: full labels when they fit, otherwise only the open page keeps its label
        let font = bold(14.0);
        let brand_r = rect.left() + 168.0;
        let full_w: Vec<f32> = TABS.iter().map(|(_, n, _)| p.layout_no_wrap(n.to_string(), font.clone(), TEXT).size().x + 58.0).collect();
        let full_total: f32 = full_w.iter().sum();
        let avail_with = |status_w: f32| right_edge - upd_w - 16.0 - status_w - brand_r - 8.0;
        let (compact, st_w) = if full_total <= avail_with(st_full_w) {
            (false, st_full_w)
        } else if full_total <= avail_with(st_min_w) {
            (false, st_min_w)
        } else {
            (true, st_min_w)
        };
        let widths: Vec<f32> = TABS
            .iter()
            .enumerate()
            .map(|(i, (pg, _, _))| if !compact { full_w[i] } else if *pg == self.page { full_w[i] } else { 50.0 })
            .collect();
        let total: f32 = widths.iter().sum();
        let right_left = right_edge - upd_w - 16.0 - st_w;
        let lo = brand_r + 8.0;
        let hi = (right_left - total - 8.0).max(lo);
        let mut x = (rect.center().x - total / 2.0).clamp(lo, hi);
        let mut tabs: Vec<(Rect, Page, &str, u8)> = Vec::new();
        for (i, (pg, name, icon)) in TABS.iter().enumerate() {
            tabs.push((Rect::from_min_size(pos2(x, rect.center().y - 20.0), vec2(widths[i], 40.0)), *pg, name, *icon));
            x += widths[i];
        }
        if let Some((ar, _, _, _)) = tabs.iter().find(|tb| tb.1 == self.page) {
            let ix = ctx.animate_value_with_time(Id::new("tab_x"), ar.left(), 0.22);
            let iw = ctx.animate_value_with_time(Id::new("tab_w"), ar.width(), 0.22);
            let ir = Rect::from_min_size(pos2(ix, ar.top()), vec2(iw, ar.height()));
            p.rect_filled(ir, CornerRadius::same(10), Color32::from_white_alpha(16));
            p.rect_filled(
                Rect::from_min_size(pos2(ir.left() + 14.0, rect.bottom() - 3.0), vec2((ir.width() - 28.0).max(8.0), 3.0)),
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
            let show_label = !compact || active;
            let ic = if show_label { r.left_center() + vec2(24.0, 0.0) } else { r.center() };
            let bob = if hov > 0.0 && !active { -1.5 * hov } else { 0.0 };
            nav_icon(&p, *icon, ic + vec2(0.0, bob), if active { PINK } else { col });
            if show_label {
                p.text(r.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, *name, font.clone(), col);
            }
            if resp.clicked() && !active {
                self.page = *pg;
                self.page_t0 = t;
            }
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if !show_label {
                resp.on_hover_text(*name);
            }
        }

        // window controls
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

        // update control and the status pill
        let mut right = right_edge;
        if let Some(u) = self.update.clone() {
            let ur = Rect::from_min_size(pos2(right - 148.0, rect.center().y - 16.0), vec2(148.0, 32.0));
            match self.updating {
                Some(f) => {
                    ui.scope_builder(UiBuilder::new().max_rect(ur), |ui| {
                        ui.add_space(10.0);
                        progress_bar(ui, Id::new("upd_pb"), f, ur.width(), t);
                    });
                }
                None => {
                    let clicked = ui
                        .scope_builder(UiBuilder::new().max_rect(ur), |ui| button(ui, &format!("Update to {}", u.tag), ur.size(), Kind::Primary, true).clicked())
                        .inner;
                    if clicked {
                        self.start_update();
                    }
                }
            }
            right = ur.left() - 12.0;
        }
        if let Some((lg, l1, l2, c2)) = status {
            let pill = Rect::from_min_size(pos2(right - st_w, rect.center().y - 19.0), vec2(st_w, 38.0));
            p.rect_filled(pill, CornerRadius::same(12), Color32::from_white_alpha(10));
            p.rect_stroke(pill, CornerRadius::same(12), Stroke::new(1.0, Color32::from_white_alpha(18)), egui::StrokeKind::Inside);
            if let Some(i) = lg {
                let lr = Rect::from_center_size(pill.left_center() + vec2(20.0, 0.0), vec2(26.0, 26.0));
                self.repo_logo(ui, i, lr, 7);
            } else {
                p.circle_filled(pill.left_center() + vec2(16.0, 0.0), 4.0, alpha(MUTED, 160));
            }
            if st_w > st_min_w + 1.0 {
                let tx = pill.left() + if lg.is_some() { 40.0 } else { 28.0 };
                p.text(pos2(tx, pill.center().y - 8.0), Align2::LEFT_CENTER, l1, bold(12.5), TEXT);
                p.text(pos2(tx, pill.center().y + 8.0), Align2::LEFT_CENTER, l2, FontId::proportional(11.0), c2);
            } else {
                let resp = ui.interact(pill, Id::new("status_pill"), Sense::hover());
                resp.on_hover_text(format!("{l1}\n{l2}"));
            }
        }
    }
}
