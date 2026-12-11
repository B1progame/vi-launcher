//! Notifications at the top right: a live card for every download or build, and a card when it is done.
//! Each can be closed; closing a progress card only hides it, the work goes on.

use super::*;

#[derive(Clone)]
pub struct Note {
    pub repo: usize,
    pub title: String,
    pub text: String,
    pub ok: bool,
}

struct Card {
    repo: usize,
    title: String,
    text: String,
    color: Color32,
    frac: Option<f32>,
}

const W: f32 = 344.0;

/// Returns (closed, clicked).
fn card(ui: &mut Ui, logos: &Logos, c: &Card) -> (bool, bool) {
    let h = if c.frac.is_some() { 76.0 } else { 66.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(W, h), Sense::click());
    let p = ui.painter().clone();
    let rad = CornerRadius::same(12);
    p.rect_filled(r.translate(vec2(0.0, 5.0)).expand(2.0), rad, Color32::from_black_alpha(70));
    p.rect_filled(r, rad, Color32::from_rgb(20, 16, 36));
    p.rect_stroke(r, rad, Stroke::new(1.0, alpha(c.color, if resp.hovered() { 190 } else { 110 })), egui::StrokeKind::Inside);
    shell::repo_logo_with(logos, ui, c.repo, Rect::from_min_size(r.min + vec2(12.0, 13.0), vec2(36.0, 36.0)), 9);
    let x = r.left() + 60.0;
    let line = |text: &str, font: FontId, color: Color32, width: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        p.layout_job(job)
    };
    p.galley(pos2(x, r.top() + 13.0), line(&c.title, bold(13.5), TEXT, W - 100.0), TEXT);
    p.galley(pos2(x, r.top() + 33.0), line(&c.text, FontId::proportional(12.0), MUTED, W - 74.0), MUTED);
    if let Some(f) = c.frac {
        let bar = Rect::from_min_size(pos2(x, r.top() + 58.0), vec2(W - 110.0, 4.0));
        p.rect_filled(bar, CornerRadius::same(2), Color32::from_white_alpha(24));
        let f = ui.ctx().animate_value_with_time(Id::unique(("note_bar", c.repo)), f.clamp(0.0, 1.0), 0.25);
        p.rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * f).max(4.0), 4.0)), CornerRadius::same(2), lerp_color(PINK, ORANGE, f));
        p.text(pos2(r.right() - 14.0, bar.center().y), Align2::RIGHT_CENTER, format!("{:.0}%", f * 100.0), bold(11.0), TEXT);
    }
    // close: a drawn cross
    let xr = Rect::from_center_size(pos2(r.right() - 20.0, r.top() + 20.0), vec2(22.0, 22.0));
    let close = ui.interact(xr, Id::unique(("note_x", c.repo, c.frac.is_some())), Sense::click());
    if close.hovered() {
        p.rect_filled(xr, CornerRadius::same(6), Color32::from_white_alpha(22));
    }
    let col = if close.hovered() { TEXT } else { MUTED };
    let m = xr.center();
    p.line_segment([m + vec2(-4.0, -4.0), m + vec2(4.0, 4.0)], Stroke::new(1.5, col));
    p.line_segment([m + vec2(-4.0, 4.0), m + vec2(4.0, -4.0)], Stroke::new(1.5, col));
    let closed = close.clicked();
    let clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !closed;
    (closed, clicked)
}

impl App {
    /// A finished (or failed) job. It stays until closed.
    pub fn notify(&mut self, ctx: &egui::Context, repo: usize, title: String, text: String, ok: bool) {
        self.notes.retain(|n| n.repo != repo);
        self.notes.push(Note { repo, title, text, ok });
        if self.notes.len() > 3 {
            self.notes.remove(0);
        }
        // no taskbar flashing: Windows keeps the icon orange until the window is clicked, which looked like a bug
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Reset));
    }

    pub fn notifications(&mut self, ctx: &egui::Context) {
        let mut live: Vec<Card> = Vec::new();
        for (i, b) in self.builds.iter().enumerate() {
            if repos::hidden(i) || self.hushed.contains(&i) {
                continue;
            }
            let name = repos::get(i).title.clone();
            if let Some((f, s)) = &b.progress {
                live.push(Card { repo: i, title: format!("Downloading {name}"), text: s.clone(), color: PINK, frac: Some(*f) });
            } else if let Some(s) = &b.src {
                live.push(Card { repo: i, title: format!("Building {name}"), text: s.step.clone(), color: ORANGE, frac: Some(s.frac) });
            }
        }
        let done: Vec<Card> = self
            .notes
            .iter()
            .map(|n| Card { repo: n.repo, title: n.title.clone(), text: n.text.clone(), color: if n.ok { GOOD } else { BAD }, frac: None })
            .collect();
        if live.is_empty() && done.is_empty() {
            return;
        }
        let mut hush: Option<usize> = None;
        let mut dismiss: Option<usize> = None;
        let mut open = false;
        egui::Area::new(Id::unique("notifications"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_TOP, vec2(-16.0, TITLE_H + 12.0))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for c in &live {
                    let (closed, clicked) = card(ui, &self.logos, c);
                    if closed {
                        hush = Some(c.repo);
                    }
                    open |= clicked;
                }
                for c in &done {
                    let (closed, clicked) = card(ui, &self.logos, c);
                    if closed || clicked {
                        dismiss = Some(c.repo);
                    }
                    open |= clicked;
                }
            });
        if let Some(i) = hush {
            self.hushed.insert(i);
        }
        if let Some(i) = dismiss {
            self.notes.retain(|n| n.repo != i);
        }
        if open && self.page != Page::Builds {
            self.page = Page::Builds;
            self.page_t0 = self.now;
        }
    }
}
