//! The Builds page: one calm card per project. The versions on disk are the card's centre (which one Play
//! starts is always visible); everything used rarely sits behind "Manage".

use super::*;

const LINE: u8 = 16;

fn hairline(ui: &mut Ui) {
    ui.add_space(12.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_white_alpha(LINE));
    ui.add_space(12.0);
}

fn one_line(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(size).color(color)).truncate());
}

/// A list row: a state dot, a name with a short explanation, and actions on the right.
fn row(ui: &mut Ui, lit: bool, title: &str, sub: &str, actions: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(if lit { alpha(PINK, 16) } else { Color32::from_white_alpha(5) })
        .stroke(Stroke::new(1.0, if lit { alpha(PINK, 110) } else { Color32::from_white_alpha(LINE) }))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_min_height(38.0);
                let (d, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                ui.painter().circle_stroke(d.center(), 7.0, Stroke::new(1.5, if lit { PINK } else { Color32::from_white_alpha(70) }));
                if lit {
                    ui.painter().circle_filled(d.center(), 3.5, PINK);
                }
                ui.add_space(6.0);
                let text_w = (ui.available_width() - 310.0).max(160.0);
                ui.vertical(|ui| {
                    ui.set_width(text_w);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(egui::Label::new(egui::RichText::new(title).font(bold(14.0)).color(TEXT)).truncate());
                    one_line(ui, sub, 12.0, MUTED);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
            });
        });
    ui.add_space(6.0);
}

impl App {
    pub fn page_builds(&mut self, ui: &mut Ui, t: f32) {
        strong(ui, "Builds", 30.0);
        label(ui, "Choose which version Play starts. Downloads are checked against the published checksum and nothing runs on its own.", 13.5, MUTED);
        ui.add_space(14.0);
        let mut install: Option<usize> = None;
        let mut refresh: Option<usize> = None;
        let mut activate: Option<(usize, String)> = None;
        let mut copy_game = false;
        let mut shortcut: Option<(usize, String)> = None;
        let mut src_ask: Option<usize> = None;
        let mut update_now: Option<usize> = None;
        let mut guide_open: Option<usize> = None;
        let mut roll: Option<usize> = None;
        let mut clean: Option<usize> = None;
        let mut delete: Option<usize> = None;
        let mut delete_one: Option<(usize, String)> = None;
        let mut args_changed = false;
        let mut src_stop: Option<usize> = None;
        let mut new_order: Option<Vec<String>> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.builds_recommended(ui);
            strong(ui, "Your builds", 18.0);
            ui.add_space(8.0);
            let mut order: Vec<usize> = (0..repos::len()).filter(|k| !repos::hidden(*k)).collect();
            order.sort_by_key(|k| {
                let r = repos::get(*k);
                let key = format!("{}/{}", r.owner, r.repo).to_lowercase();
                let taken = matches!(&self.tracker, Some(Ok(tr)) if tr.taken.iter().any(|(x, _)| *x == key));
                (taken, self.cfg.card_order.iter().position(|id| *id == r.id).unwrap_or(usize::MAX), *k)
            });
            let drag_id = Id::unique("card_drag");
            let mut dragging: Option<usize> = ui.ctx().data(|d| d.get_temp::<usize>(drag_id));
            let mut cards: Vec<(usize, Rect)> = Vec::new();
            for (pos, i) in order.into_iter().enumerate() {
                let repo = repos::get(i);
                let taken: Option<String> = match &self.tracker {
                    Some(Ok(tr)) => tr.taken.iter().find(|(r, _)| *r == format!("{}/{}", repo.owner, repo.repo).to_lowercase()).map(|(_, n)| n.clone()),
                    _ => None,
                };
                let blocked = taken.is_some() || self.builds[i].error.as_deref().map(|e| e.contains("blocked this project")).unwrap_or(false);
                let b = &mut self.builds[i];
                let card = egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(15, 13, 26, 232))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(LINE)))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        if blocked {
                            ui.multiply_opacity(0.55);
                        }
                        ui.set_width(ui.available_width() - 4.0);
                        let row_w = ui.available_width();
                        let idle = b.progress.is_none() && b.src.is_none();

                        card_header(
                            ui,
                            &repo.title,
                            &repo.tagline,
                            300.0,
                            |ui, lr| shell::repo_logo_with(&self.logos, ui, i, lr, 11),
                            |ui| {
                                if quiet(ui, "GitHub", MUTED, true).clicked() {
                                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://github.com/{}/{}", repo.owner, repo.repo)));
                                }
                                if quiet(ui, "Refresh", MUTED, !b.loading).clicked() {
                                    refresh = Some(i);
                                }
                                if hold_button(ui, &format!("del-{}", repo.id), "Hold to delete", idle) {
                                    delete = Some(i);
                                }
                            },
                        );

                        // one quiet status line, everything centred on the same axis
                        ui.add_space(6.0);
                        ui.allocate_ui_with_layout(vec2(row_w, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_height(30.0);
                            let (cc, ct) = Self::compat_of(&self.sys, &repo.id);
                            let (d, _) = ui.allocate_exact_size(vec2(8.0, 16.0), Sense::hover());
                            ui.painter().circle_filled(d.center(), 3.5, cc);
                            ui.label(egui::RichText::new(ct).size(12.5).color(MUTED)).on_hover_text("A rule of thumb from your GPU, VRAM and RAM");
                            if let Some(newer) = update_for(&self.cfg, b, &repo.id) {
                                if idle && !blocked {
                                    ui.add_space(10.0);
                                    ui.label(egui::RichText::new(format!("Newer version: {newer}")).size(12.5).color(ORANGE));
                                    if quiet(ui, "Update", TEXT, true).clicked() {
                                        update_now = Some(i);
                                    }
                                }
                            }
                        });
                        if blocked {
                            ui.add_space(6.0);
                            label(ui, &format!("Taken down after a copyright notice. {} Installing and building are turned off.", taken.clone().unwrap_or_default()), 12.5, BAD);
                        }
                        hairline(ui);

                        // versions
                        let chosen = self.cfg.active_repo == repo.id;
                        let current = self.cfg.active_tag.get(&repo.id).cloned();
                        let have: Vec<String> = b
                            .own
                            .iter()
                            .cloned()
                            .chain(b.releases.iter().enumerate().filter(|(k, _)| b.installed.get(*k).copied().unwrap_or(false)).map(|(_, r)| r.tag.clone()))
                            .collect();
                        let top = ui.cursor().min;
                        for tag in &have {
                            let lit = chosen && current.as_ref() == Some(tag);
                            let (title, sub) = match tag.strip_prefix("src-") {
                                Some(sha) => (format!("Built on this PC  ·  {sha}"), "Compiled from source. Holds only the program, not a release's extra files.".to_string()),
                                None => {
                                    let rel = b.releases.iter().find(|r| &r.tag == tag);
                                    let extra = rel.map(|r| {
                                        let size = r.asset.as_ref().map(|a| format!("  ·  {:.0} MB", a.size as f64 / 1e6)).unwrap_or_default();
                                        format!("{size}  ·  {}", r.published)
                                    });
                                    let gone = if rel.is_none() && !b.loading && b.error.is_none() { "  ·  no longer listed there" } else { "" };
                                    (format!("Release {tag}"), format!("Downloaded from GitHub{}{gone}", extra.unwrap_or_default()))
                                }
                            };
                            row(ui, lit, &title, &sub, |ui| {
                                if quiet(ui, "Folder", MUTED, true).clicked() {
                                    open_path(&net::build_dir(&repo.id, tag));
                                }
                                if quiet(ui, "Delete", MUTED, idle).clicked() {
                                    delete_one = Some((i, tag.clone()));
                                }
                                if lit {
                                    ui.add_space(8.0);
                                    ui.label(egui::RichText::new("Play starts this").font(bold(12.5)).color(GOOD));
                                } else if compact(ui, "Use", false, true).clicked() {
                                    activate = Some((i, tag.clone()));
                                }
                            });
                        }

                        // the newest release, if it is not on disk yet
                        let newest = b.releases.iter().position(|r| r.asset.is_some());
                        if let Some((f, s)) = &b.progress {
                            progress_bar(ui, Id::unique(("pb", i)), *f, ui.available_width(), t);
                            label(ui, s, 12.5, MUTED);
                        } else if b.loading {
                            label(ui, "Loading releases...", 13.0, MUTED);
                        } else if let Some(k) = newest.filter(|k| !b.installed.get(*k).copied().unwrap_or(false)) {
                            let rel = &b.releases[k];
                            let size = rel.asset.as_ref().map(|a| a.size as f64 / 1e6).unwrap_or(0.0);
                            let sum = if net::published_hash(rel).is_some() { "checksum published" } else { "no published checksum" };
                            let sub = format!("{size:.0} MB  ·  {}  ·  {sum}{}", rel.published, if rel.prerelease { "  ·  pre-release" } else { "" });
                            let tag = rel.tag.clone();
                            let mut pick = false;
                            row(ui, false, &format!("Release {tag}"), &sub, |ui| {
                                pick = compact(ui, "Download", true, !blocked).clicked();
                            });
                            if pick {
                                b.sel = k;
                                install = Some(i);
                            }
                        } else if have.is_empty() {
                            label(ui, b.error.as_deref().unwrap_or("No releases published yet"), 12.5, MUTED);
                            ui.add_space(8.0);
                        }
                        if pos == 0 {
                            tour::set_target(ui.ctx(), "install", Rect::from_min_max(top, egui::pos2(top.x + row_w, ui.cursor().min.y.max(top.y + 40.0))));
                        }

                        // newest source
                        if let Some(s) = &b.src {
                            progress_bar(ui, Id::unique(("srcpb", i)), s.frac, ui.available_width(), t);
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                label(ui, &s.step, 13.0, TEXT);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if compact(ui, "Cancel build", false, true).clicked() {
                                        src_stop = Some(i);
                                    }
                                });
                            });
                            for l in &s.log {
                                ui.add(egui::Label::new(egui::RichText::new(l).size(11.0).monospace().color(MUTED)).truncate());
                            }
                        } else {
                            let built = b.head.as_ref().map(|h| b.own.contains(&format!("src-{}", h.sha))).unwrap_or(false);
                            let (title, sub) = match (&b.head, &b.head_err) {
                                (Some(h), _) => (format!("Newest source  ·  {}", h.sha), format!("{}  ·  {}", h.date, h.msg)),
                                (None, Some(e)) => ("Newest source".to_string(), e.clone()),
                                _ => ("Newest source".to_string(), "Checking the latest commit...".to_string()),
                            };
                            if !built {
                                let can = b.head.is_some() && !blocked;
                                row(ui, false, &title, &sub, |ui| {
                                    if compact(ui, "Build", false, can).on_hover_text("Needs Git, Rust and the Visual Studio C++ build tools. 10 to 30 minutes the first time.").clicked() {
                                        src_ask = Some(i);
                                    }
                                });
                            }
                        }
                        if let Some(e) = &b.error {
                            if !have.is_empty() || b.src.is_none() && (e.contains("build") || e.contains("not found")) {
                                label(ui, e, 12.5, BAD);
                            }
                        }

                        // rarely used things
                        let open_id = Id::unique(("manage", repo.id.clone()));
                        let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
                        if quiet(ui, if open { "Hide options" } else { "Manage" }, MUTED, true).clicked() {
                            open = !open;
                            ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
                        }
                        if !open {
                            return;
                        }
                        hairline(ui);
                        if !b.releases.is_empty() {
                            let name = |b: &BuildState, k: usize| {
                                let r = &b.releases[k];
                                format!("{}  ·  {}{}", r.tag, r.published, if b.installed.get(k).copied().unwrap_or(false) { "  ·  downloaded" } else { "" })
                            };
                            let mut sel = b.sel.min(b.releases.len() - 1);
                            ui.horizontal(|ui| {
                                label(ui, "Any release", 12.5, MUTED);
                                egui::ComboBox::from_id_salt(("rel", i)).width(320.0).selected_text(name(b, sel)).show_ui(ui, |ui| {
                                    for k in 0..b.releases.len() {
                                        ui.selectable_value(&mut sel, k, name(b, k));
                                    }
                                });
                                b.sel = sel;
                                let txt = if b.installed.get(sel).copied().unwrap_or(false) { "Reinstall" } else { "Download" };
                                if compact(ui, txt, false, b.releases[sel].asset.is_some() && !blocked && idle).clicked() {
                                    install = Some(i);
                                }
                            });
                        }
                        if let Some(tag) = current.clone().filter(|c| have.contains(c)) {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                label(ui, "Launch arguments", 12.5, MUTED);
                                let a = self.cfg.launch_args.entry(repo.id.clone()).or_default();
                                if ui.add(egui::TextEdit::singleline(a).desired_width(320.0).hint_text("optional")).lost_focus() {
                                    args_changed = true;
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if compact(ui, "Next steps", false, true).clicked() {
                                    guide_open = Some(i);
                                }
                                if compact(ui, "Desktop shortcut", false, true).clicked() {
                                    shortcut = Some((i, tag.clone()));
                                }
                                if have.len() > 1 {
                                    if compact(ui, "Roll back", false, true).clicked() {
                                        roll = Some(i);
                                    }
                                    if idle && hold_button(ui, &format!("clean-{}", repo.id), "Hold to remove other versions", true) {
                                        clean = Some(i);
                                    }
                                }
                                if repo.id == "victory-nvidia"
                                    && compact(ui, "Copy victory.exe next to the game exe", false, true)
                                        .on_hover_text("The setup its README describes. Only this button touches the game folder.")
                                        .clicked()
                                {
                                    copy_game = true;
                                }
                            });
                        }
                        if let Some((ok, h)) = &b.verify {
                            ui.add_space(6.0);
                            if *ok {
                                label(ui, "Last release download: SHA-256 verified", 12.0, GOOD);
                            } else {
                                label(ui, &format!("Last download had no published hash, got {}...", &h[..12]), 12.0, WARN);
                            }
                        }
                    });
                // the grip at the left edge: drag a card up or down
                let rect = card.response.rect;
                cards.push((i, rect));
                let grip = Rect::from_min_size(rect.left_top() + vec2(3.0, 18.0), vec2(16.0, 50.0));
                let gr = ui.interact(grip, Id::unique(("grip", i)), Sense::drag()).on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag to move this project");
                if gr.drag_started() {
                    dragging = Some(i);
                }
                let hot = gr.hovered() || dragging == Some(i);
                for cx in 0..2 {
                    for cy in 0..3 {
                        ui.painter().circle_filled(grip.center() + vec2(-3.0 + 6.0 * cx as f32, -8.0 + 8.0 * cy as f32), 1.7, if hot { PINK } else { alpha(MUTED, 120) });
                    }
                }
                ui.add_space(12.0);
            }
            if let Some(d) = dragging {
                let others: Vec<&(usize, Rect)> = cards.iter().filter(|c| c.0 != d).collect();
                let py = ui.input(|i| i.pointer.latest_pos().map(|p| p.y)).unwrap_or(0.0);
                let target = others.iter().filter(|c| c.1.center().y < py).count();
                if let Some(c) = cards.iter().find(|c| c.0 == d) {
                    ui.painter().rect_filled(c.1, CornerRadius::same(14), Color32::from_black_alpha(110));
                }
                let y = match others.get(target) {
                    Some(c) => c.1.top() - 7.0,
                    None => others.last().map(|c| c.1.bottom() + 7.0).unwrap_or(0.0),
                };
                if let Some(c) = others.first() {
                    ui.painter().rect_filled(Rect::from_min_size(pos2(c.1.left(), y - 1.5), vec2(c.1.width(), 3.0)), CornerRadius::same(2), PINK);
                }
                // near the edge of the page the list scrolls on its own
                let clip = ui.clip_rect();
                if py < clip.top() + 70.0 {
                    ui.scroll_with_delta(vec2(0.0, 9.0));
                } else if py > clip.bottom() - 70.0 {
                    ui.scroll_with_delta(vec2(0.0, -9.0));
                }
                ui.ctx().request_repaint();
                if ui.input(|i| !i.pointer.primary_down()) {
                    let mut ids: Vec<String> = others.iter().map(|c| repos::get(c.0).id.clone()).collect();
                    ids.insert(target.min(ids.len()), repos::get(d).id.clone());
                    new_order = Some(ids);
                    dragging = None;
                }
            }
            match dragging {
                Some(d) => ui.ctx().data_mut(|m| {
                    m.insert_temp(drag_id, d);
                }),
                None => ui.ctx().data_mut(|m| m.remove::<usize>(drag_id)),
            }
        });
        if let Some(o) = new_order {
            self.cfg.card_order = o;
            self.cfg.save();
        }
        if let Some(i) = update_now {
            self.update_build(i);
        }
        if let Some(i) = roll {
            self.rollback(i);
        }
        if let Some(i) = clean {
            self.remove_other_versions(i);
        }
        if args_changed {
            self.cfg.save();
        }
        if let Some(v) = delete_one {
            self.confirm_del = Some(v);
        }
        if let Some(i) = delete {
            self.delete_build(i);
        }
        if let Some(i) = guide_open {
            self.guide = Some(i);
        }
        if let Some(i) = src_ask {
            self.confirm_src = Some(i);
        }
        if let Some(i) = src_stop {
            if let Some(s) = &self.builds[i].src {
                s.cancel.store(true, Ordering::Relaxed);
            }
        }
        if let Some(i) = install {
            self.start_install(i);
        }
        if let Some(i) = refresh {
            self.builds[i].loading = true;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Releases(i, net::fetch_releases(&repos::get(i))));
                let _ = tx.send(Msg::Head(i, srcbuild::fetch_head(&repos::get(i))));
            });
        }
        if let Some((i, tag)) = activate {
            self.cfg.active_tag.insert(repos::get(i).id.clone(), tag);
            self.cfg.active_repo = repos::get(i).id.clone();
            self.cfg.save();
        }
        if copy_game {
            self.copy_victory_to_game();
        }
        if let Some((i, tag)) = shortcut {
            match make_shortcut(i, &tag, &self.cfg.game_dir) {
                Ok(m) => self.toast(m),
                Err(e) => self.toast(format!("Shortcut failed: {e}")),
            }
        }
    }
}
