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
        let r = repos::get(i);
        match crate::discover::avatar_tex(ui.ctx(), &format!("{}/{}", r.owner, r.repo)) {
            Some(t) => egui::Image::new((t.id(), rect.size())).corner_radius(radius).paint_at(ui, rect),
            None => generic_logo(ui, &r.title, rect, radius),
        }
    }
}

impl App {
    /// The logo of the project at index `i`: the two built-in ones have artwork, others get a generated tile.
    pub fn repo_logo(&self, ui: &mut Ui, i: usize, rect: Rect, radius: u8) {
        repo_logo_with(&self.logos, ui, i, rect, radius);
    }

    /// The top bar: brand on the left, a floating navigation capsule in the middle, status and window controls on the right.
    pub fn topbar(&mut self, ui: &mut Ui, rect: Rect, t: f32) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();

        // dragging the empty bar moves the window
        let drag = ui.interact(rect, Id::unique("bar_drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
        }
        // soft glass strip with a hairline that fades out at both ends
        vgradient(&p, rect, &[(0.0, Color32::from_rgba_unmultiplied(8, 5, 20, 238)), (1.0, Color32::from_rgba_unmultiplied(8, 5, 20, 168))]);
        let hl = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 1.0), vec2(rect.width() / 2.0, 1.0));
        hgradient(&p, hl, Color32::from_white_alpha(0), Color32::from_white_alpha(34));
        hgradient(&p, hl.translate(vec2(rect.width() / 2.0, 0.0)), Color32::from_white_alpha(34), Color32::from_white_alpha(0));

        // brand
        let lr = Rect::from_center_size(pos2(rect.left() + 38.0, rect.center().y), vec2(34.0, 34.0));
        rounded_image(ui, &self.logos.launcher, lr, 9, Color32::WHITE);
        p.text(lr.right_center() + vec2(12.0, -7.0), Align2::LEFT_CENTER, "GTA VI", black(16.0), TEXT);
        p.text(lr.right_center() + vec2(12.0, 9.0), Align2::LEFT_CENTER, "LAUNCHER", bold(9.0), MUTED);
        let brand_r = rect.left() + 152.0;

        // right side measurements
        let bw = 46.0;
        let ctrl_l = rect.right() - bw * 3.0;
        let right_edge = ctrl_l - 12.0;
        let upd = self.update.clone();
        let upd_w = match (&upd, self.updating) {
            (Some(_), Some(_)) => 150.0,
            (Some(u), None) => p.layout_no_wrap(format!("Update {}", u.tag), bold(12.5), TEXT).size().x + 44.0,
            _ => 0.0,
        };
        let running = self.running();
        let (txt, tcol) = if running { ("Game running", GOOD) } else { ("Ready", MUTED) };
        let status: (Option<usize>, String, String, Color32) = match self.active() {
            Some((i, tag)) => {
                let (l2, c2) = match self.build_update(i) {
                    Some(n) => (format!("Update available: {n}"), ORANGE),
                    None => (format!("{}  ·  {txt}", version_name(&tag)), tcol),
                };
                (Some(i), repos::get(i).title.clone(), l2, c2)
            }
            None => (None, "No build installed".to_string(), format!("Launcher {}", env!("CARGO_PKG_VERSION")), MUTED),
        };
        let st_full = {
            let w1 = p.layout_no_wrap(status.1.clone(), bold(12.5), TEXT).size().x;
            let w2 = p.layout_no_wrap(status.2.clone(), FontId::proportional(11.0), MUTED).size().x;
            w1.max(w2) + if status.0.is_some() { 58.0 } else { 34.0 }
        };
        let st_min = 46.0;
        let gap = 12.0;

        // the capsule: full labels if they fit, else only the open page keeps its label
        let font = bold(13.5);
        let full_w: Vec<f32> = TABS.iter().map(|(_, n, _)| p.layout_no_wrap(n.to_string(), font.clone(), TEXT).size().x + 52.0).collect();
        let pad = 5.0;
        let full_total: f32 = full_w.iter().sum::<f32>() + pad * 2.0;
        let room = |sw: f32| right_edge - (if upd_w > 0.0 { upd_w + gap } else { 0.0 }) - gap - sw - brand_r - 10.0;
        let (compact, st_w) = if full_total <= room(st_full) { (false, st_full) } else if full_total <= room(st_min) { (false, st_min) } else { (true, st_min) };
        let widths: Vec<f32> = TABS.iter().enumerate().map(|(i, (pg, _, _))| if !compact || *pg == self.page { full_w[i] } else { 44.0 }).collect();
        let inner: f32 = widths.iter().sum();
        let cap_w = inner + pad * 2.0;
        let right_left = right_edge - (if upd_w > 0.0 { upd_w + gap } else { 0.0 }) - gap - st_w;
        let lo = brand_r + 10.0;
        let hi = (right_left - cap_w - 10.0).max(lo);
        let cap_x = (rect.center().x - cap_w / 2.0).clamp(lo, hi);
        let cap = Rect::from_min_size(pos2(cap_x, rect.center().y - 22.0), vec2(cap_w, 44.0));
        p.rect_filled(cap, CornerRadius::same(22), Color32::from_white_alpha(11));
        p.rect_stroke(cap, CornerRadius::same(22), Stroke::new(1.0, Color32::from_white_alpha(24)), egui::StrokeKind::Inside);
        p.line_segment([cap.left_top() + vec2(22.0, 1.0), cap.right_top() + vec2(-22.0, 1.0)], Stroke::new(1.0, Color32::from_white_alpha(22)));

        let mut x = cap.left() + pad;
        let mut tabs: Vec<(Rect, Page, &str, u8)> = Vec::new();
        for (i, (pg, name, icon)) in TABS.iter().enumerate() {
            tabs.push((Rect::from_min_size(pos2(x, cap.top() + 4.0), vec2(widths[i], 36.0)), *pg, name, *icon));
            x += widths[i];
        }
        if let Some((ar, _, _, _)) = tabs.iter().find(|tb| tb.1 == self.page) {
            let ix = ctx.animate_value_with_time(Id::unique("tab_x"), ar.left(), 0.26);
            let iw = ctx.animate_value_with_time(Id::unique("tab_w"), ar.width(), 0.26);
            let ir = Rect::from_min_size(pos2(ix, ar.top()), vec2(iw, ar.height()));
            for k in 1..4 {
                p.rect_filled(ir.expand(k as f32 * 2.0), CornerRadius::same(18 + k * 2), alpha(PINK, 9 / k as u8));
            }
            p.rect_filled(ir, CornerRadius::same(18), alpha(PINK, 46));
            p.rect_stroke(ir, CornerRadius::same(18), Stroke::new(1.0, alpha(PINK, 130)), egui::StrokeKind::Inside);
        }
        for (n, (r, pg, name, icon)) in tabs.iter().enumerate() {
            let key = match *pg { Page::Builds => "tab_builds", Page::Discover => "tab_discover", Page::Stats => "tab_stats", Page::Bench => "tab_bench", Page::Settings => "tab_settings", _ => "tab_play" };
            crate::tour::set_target(&ctx, key, *r);
            let resp = ui.interact(*r, Id::unique(("tab", n)), Sense::click());
            let hov = ctx.animate_bool_with_time(Id::unique(("tabh", n)), resp.hovered(), 0.14);
            let active = *pg == self.page;
            if !active {
                p.rect_filled(*r, CornerRadius::same(18), Color32::from_white_alpha((12.0 * hov) as u8));
            }
            let col = if active { TEXT } else { lerp_color(MUTED, TEXT, hov) };
            let show_label = !compact || active;
            let ic = if show_label { r.left_center() + vec2(22.0, 0.0) } else { r.center() };
            nav_icon(&p, *icon, ic + vec2(0.0, -1.5 * hov * (!active) as u8 as f32), if active { PINK } else { col });
            if show_label {
                p.text(r.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, *name, font.clone(), col);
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
        let mk = |n: f32| Rect::from_min_size(pos2(rect.right() - bw * n, rect.top()), vec2(bw, rect.height()));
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

        // update pill, then the status pill
        let mut right = right_edge;
        if let Some(u) = upd {
            let ur = Rect::from_min_size(pos2(right - upd_w, rect.center().y - 17.0), vec2(upd_w, 34.0));
            let resp = ui.interact(ur, Id::unique("upd_pill"), if self.updating.is_some() { Sense::hover() } else { Sense::click() });
            let hov = ctx.animate_bool_with_time(Id::unique("upd_h"), resp.hovered(), 0.14);
            p.rect_filled(ur, CornerRadius::same(17), alpha(PINK, (40.0 + 40.0 * hov) as u8));
            p.rect_stroke(ur, CornerRadius::same(17), Stroke::new(1.0, alpha(PINK, 150)), egui::StrokeKind::Inside);
            match self.updating {
                Some(f) => {
                    let inner = ur.shrink2(vec2(14.0, 13.0));
                    p.rect_filled(inner, CornerRadius::same(4), Color32::from_white_alpha(26));
                    p.rect_filled(Rect::from_min_size(inner.min, vec2(inner.width() * f.clamp(0.0, 1.0), inner.height())), CornerRadius::same(4), PINK);
                }
                None => {
                    let pulse = 0.5 + 0.5 * (t * 2.4).sin();
                    p.circle_filled(ur.left_center() + vec2(18.0, 0.0), 4.0, alpha(PINK, (150.0 + 105.0 * pulse) as u8));
                    p.text(ur.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, format!("Update {}", u.tag), bold(12.5), TEXT);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.start_update();
                    }
                }
            }
            right = ur.left() - gap;
        }
        let (lg, l1, l2, c2) = status;
        let pill = Rect::from_min_size(pos2(right - st_w, rect.center().y - 20.0), vec2(st_w, 40.0));
        p.rect_filled(pill, CornerRadius::same(20), Color32::from_white_alpha(11));
        p.rect_stroke(pill, CornerRadius::same(20), Stroke::new(1.0, Color32::from_white_alpha(24)), egui::StrokeKind::Inside);
        if let Some(i) = lg {
            self.repo_logo(ui, i, Rect::from_center_size(pill.left_center() + vec2(22.0, 0.0), vec2(26.0, 26.0)), 13);
        } else {
            p.circle_filled(pill.left_center() + vec2(20.0, 0.0), 4.0, alpha(MUTED, 170));
        }
        if st_w > st_min + 1.0 {
            let tx = pill.left() + if lg.is_some() { 42.0 } else { 34.0 };
            p.text(pos2(tx, pill.center().y - 7.5), Align2::LEFT_CENTER, l1, bold(12.5), TEXT);
            p.text(pos2(tx, pill.center().y + 8.0), Align2::LEFT_CENTER, l2, FontId::proportional(11.0), c2);
        } else {
            ui.interact(pill, Id::unique("status_pill"), Sense::hover()).on_hover_text(format!("{l1}\n{l2}"));
        }
    }
}
