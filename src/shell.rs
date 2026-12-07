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
        let word = p.text(lr.right_center() + vec2(12.0, 9.0), Align2::LEFT_CENTER, "LAUNCHER", bold(9.0), MUTED);
        let ver = p.text(word.right_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, concat!("v", env!("CARGO_PKG_VERSION")), bold(9.0), ORANGE);
        let brand_r = (ver.right() + 8.0).max(rect.left() + 152.0);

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
            None if (0..self.builds.len()).any(|i| !repos::hidden(i) && !self.versions_on_disk(i).is_empty()) => (None, "Choose a build".to_string(), "Click to pick one".to_string(), MUTED),
            None => (None, "No build installed".to_string(), "Get one in Builds".to_string(), MUTED),
        };
        let st_full = {
            let w1 = p.layout_no_wrap(status.1.clone(), bold(12.5), TEXT).size().x;
            let w2 = p.layout_no_wrap(status.2.clone(), FontId::proportional(11.0), MUTED).size().x;
            w1.max(w2) + if status.0.is_some() { 76.0 } else { 68.0 }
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
        let open_id = Id::unique("switcher_open");
        let mut open = ctx.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        let resp = ui.interact(pill, Id::unique("status_pill"), Sense::click());
        let hov = ctx.animate_bool_with_time(Id::unique("status_h"), resp.hovered() || open, 0.14);
        p.rect_filled(pill, CornerRadius::same(20), Color32::from_white_alpha((11.0 + 12.0 * hov) as u8));
        p.rect_stroke(pill, CornerRadius::same(20), Stroke::new(1.0, if open { alpha(PINK, 170) } else { Color32::from_white_alpha((24.0 + 30.0 * hov) as u8) }), egui::StrokeKind::Inside);
        if let Some(i) = lg {
            self.repo_logo(ui, i, Rect::from_center_size(pill.left_center() + vec2(22.0, 0.0), vec2(26.0, 26.0)), 13);
        } else {
            p.circle_filled(pill.left_center() + vec2(20.0, 0.0), 4.0, alpha(MUTED, 170));
        }
        if st_w > st_min + 1.0 {
            let tx = pill.left() + if lg.is_some() { 42.0 } else { 34.0 };
            p.text(pos2(tx, pill.center().y - 7.5), Align2::LEFT_CENTER, &l1, bold(12.5), TEXT);
            p.text(pos2(tx, pill.center().y + 8.0), Align2::LEFT_CENTER, &l2, FontId::proportional(11.0), c2);
            // chevron, pointing up while the list is open
            let c = pill.right_center() - vec2(18.0, 0.0);
            let d = if open { -2.5 } else { 2.5 };
            let s = Stroke::new(1.6, lerp_color(MUTED, TEXT, hov));
            p.line_segment([c + vec2(-4.5, -d), c + vec2(0.0, d)], s);
            p.line_segment([c + vec2(0.0, d), c + vec2(4.5, -d)], s);
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let clicked_pill = resp.clicked();
        if !open && st_w <= st_min + 1.0 {
            resp.on_hover_text(format!("{l1}\n{l2}"));
        }
        if clicked_pill {
            open = !open;
        }
        open = self.build_switcher(&ctx, pill, open, running, clicked_pill, t);
        ctx.data_mut(|d| d.insert_temp(open_id, open));
    }

    /// The list under the status pill: every version on disk, one click makes Play start it.
    fn build_switcher(&mut self, ctx: &egui::Context, pill: Rect, mut open: bool, running: bool, just_clicked: bool, t: f32) -> bool {
        let k = ctx.animate_bool_with_time(Id::unique("switcher_k"), open, 0.16);
        if k <= 0.01 {
            return open;
        }
        let k = ease_out(k);
        let current = self.active();
        let rows: Vec<(usize, String)> = (0..self.builds.len())
            .filter(|i| !repos::hidden(*i))
            .flat_map(|i| self.versions_on_disk(i).into_iter().map(move |tag| (i, tag)))
            .collect();
        let width = 330.0;
        let screen = ctx.content_rect();
        let x = (pill.right() - width).max(screen.left() + 10.0);
        let y = pill.bottom() + 10.0 - 8.0 * (1.0 - k);
        let mut pick: Option<(usize, String)> = None;
        let mut manage = false;
        let area = egui::Area::new(Id::unique("switcher"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(x, y))
            .interactable(open)
            .show(ctx, |ui| {
                ui.set_opacity(k);
                egui::Frame::new()
                    .fill(Color32::from_rgb(18, 13, 34))
                    .stroke(Stroke::new(1.0, alpha(PINK, 70)))
                    .corner_radius(CornerRadius::same(18))
                    .shadow(egui::Shadow { offset: [0, 14], blur: 34, spread: 0, color: Color32::from_black_alpha(150) })
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(width - 18.0);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                        let p = ui.painter();
                        p.text(head.left_center() + vec2(8.0, -2.0), Align2::LEFT_CENTER, "PLAY STARTS", bold(10.5), TEXT);
                        if running {
                            p.text(head.right_center() + vec2(-8.0, -2.0), Align2::RIGHT_CENTER, "Close the game to switch", FontId::proportional(11.0), ORANGE);
                        }
                        let line = Rect::from_min_size(pos2(head.left() + 8.0, head.bottom() - 3.0), vec2(head.width() - 16.0, 2.0));
                        hgradient(p, line, PINK, ORANGE);
                        ui.add_space(2.0);
                        if rows.is_empty() {
                            ui.add_space(6.0);
                            label(ui, "Nothing is installed yet.", 12.5, MUTED);
                            ui.add_space(6.0);
                        }
                        let max_h = (screen.height() - y - 130.0).max(120.0);
                        egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                            for (i, tag) in &rows {
                                let on = current.as_ref().map(|(a, b)| a == i && b == tag).unwrap_or(false);
                                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), if running || on { Sense::hover() } else { Sense::click() });
                                let h = ctx.animate_bool_with_time(Id::unique(("sw_row", *i, tag)), resp.hovered() && !running && !on, 0.12);
                                let p = ui.painter().clone();
                                if on {
                                    p.rect_filled(r, CornerRadius::same(12), alpha(PINK, 38));
                                    p.rect_stroke(r, CornerRadius::same(12), Stroke::new(1.0, alpha(PINK, 120)), egui::StrokeKind::Inside);
                                } else {
                                    p.rect_filled(r, CornerRadius::same(12), Color32::from_white_alpha((18.0 * h) as u8));
                                }
                                repo_logo_with(&self.logos, ui, *i, Rect::from_center_size(r.left_center() + vec2(26.0, 0.0), vec2(32.0, 32.0)), 9);
                                let clip = p.with_clip_rect(Rect::from_min_max(r.min, pos2(r.right() - 40.0, r.bottom())).intersect(p.clip_rect()));
                                clip.text(pos2(r.left() + 52.0, r.center().y - 8.0), Align2::LEFT_CENTER, &repos::get(*i).title, bold(13.0), if running && !on { MUTED } else { TEXT });
                                clip.text(pos2(r.left() + 52.0, r.center().y + 9.0), Align2::LEFT_CENTER, version_name(tag), FontId::proportional(11.5), MUTED);
                                if on {
                                    let c = r.right_center() - vec2(22.0, 0.0);
                                    p.circle_filled(c, 10.0, PINK);
                                    let s = Stroke::new(2.0, Color32::WHITE);
                                    p.line_segment([c + vec2(-4.5, 0.0), c + vec2(-1.2, 3.4)], s);
                                    p.line_segment([c + vec2(-1.2, 3.4), c + vec2(4.8, -3.2)], s);
                                }
                                if !running && !on && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    pick = Some((*i, tag.clone()));
                                }
                            }
                        });
                        let (foot, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                        let h = ctx.animate_bool_with_time(Id::unique("sw_foot"), resp.hovered(), 0.12);
                        ui.painter().rect_filled(foot, CornerRadius::same(12), Color32::from_white_alpha((8.0 + 14.0 * h) as u8));
                        ui.painter().text(foot.center(), Align2::CENTER_CENTER, "Manage builds", bold(12.0), lerp_color(MUTED, TEXT, h));
                        manage = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                    });
            });
        if let Some((i, tag)) = pick {
            let repo = repos::get(i);
            if let Some(k) = self.builds[i].releases.iter().position(|r| r.tag == tag) {
                self.builds[i].sel = k;
            }
            self.toast(format!("Play now starts {} · {}", repo.title, version_name(&tag)));
            self.cfg.active_tag.insert(repo.id.clone(), tag);
            self.cfg.active_repo = repo.id.clone();
            self.cfg.save();
            open = false;
        }
        if manage {
            if self.page != Page::Builds {
                self.page = Page::Builds;
                self.page_t0 = t;
            }
            open = false;
        }
        // a click anywhere else, or Escape, closes it
        let outside = ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().map(|p| !area.response.rect.contains(p) && !pill.contains(p)).unwrap_or(false));
        if (outside && !just_clicked) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
        open
    }
}
