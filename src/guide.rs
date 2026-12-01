//! A short "what to do next" guide that opens after a build is installed, tailored to that build.

use super::*;

#[derive(Clone)]
enum Act {
    Folder,
    Copy,
    Url(String),
    Launch,
    Settings,
    Shortcut,
}

struct Step {
    title: String,
    body: String,
    btn: Option<(String, Act)>,
}

fn step(title: &str, body: &str, btn: Option<(&str, Act)>) -> Step {
    Step { title: title.into(), body: body.into(), btn: btn.map(|(l, a)| (l.to_string(), a)) }
}

impl App {
    fn guide_steps(&self, i: usize) -> Vec<Step> {
        let r = repos::get(i);
        let mut v = Vec::new();
        if self.game.dir_ok {
            v.push(step("Your game folder is set", "The launcher found your game folder. The build needs your own copy of the game to run.", Some(("Open the folder", Act::Folder))));
        } else {
            v.push(step("Set your game folder", "The launcher cannot find your game folder yet. Point it at the folder that holds the game's .exe.", Some(("Open Settings", Act::Settings))));
        }
        match r.id.as_str() {
            "victory-nvidia" => {
                v.push(step(
                    "Put victory.exe next to the game",
                    "This build's own instructions say victory.exe goes into the game folder, beside game_scarlett_master.exe. The button copies it there. Nothing else in the folder is touched.",
                    Some(("Copy it there", Act::Copy)),
                ));
                v.push(step(
                    "DLSS and frame generation need NVIDIA's files",
                    "They are NVIDIA's, so they are not included. The project's README explains how to fetch them once (about 70 MB). Frame generation needs an RTX 40 or newer card.",
                    Some(("Open the README", Act::Url(format!("https://github.com/{}/{}#readme", r.owner, r.repo)))),
                ));
            }
            "foxhound" => {
                v.push(step(
                    "Start Foxhound once",
                    "The first start asks for the folder that holds your copy of the game and offers a desktop shortcut. The button here makes a shortcut with Foxhound's logo.",
                    Some(("Create desktop shortcut", Act::Shortcut)),
                ));
                v.push(step(
                    "Optional: DLSS and frame generation",
                    "Download NVIDIA's Streamline SDK once, unpack it, and choose its folder in Foxhound's Streamline row. It is not bundled because of NVIDIA's license.",
                    Some(("Open the download page", Act::Url("https://github.com/NVIDIA-RTX/Streamline/releases".into()))),
                ));
            }
            _ => {
                v.push(step(
                    "Read the project's requirements",
                    "Every project sets up a little differently. Its README lists what the build needs and how to point it at your game.",
                    Some(("Open the README", Act::Url(format!("https://github.com/{}/{}#readme", r.owner, r.repo)))),
                ));
            }
        }
        v.push(step(
            "Expect a slow first start",
            "The first start translates shaders and compiles pipelines: a few minutes once, and each new scene may run at a few frames per second the first time you see it. Later starts are much faster. In the game, F1 usually opens the build's settings.",
            None,
        ));
        v.push(step(
            "Windows may warn about an unknown publisher",
            "These builds are not code-signed, so SmartScreen may say so. The launcher already checked the download against the publisher's SHA-256. Choose More info, then Run anyway.",
            None,
        ));
        v.push(step("Then press Launch", "Come back to the home screen and press Launch. This guide stays available under Next steps on the Builds page.", Some(("Launch now", Act::Launch))));
        v
    }

    pub fn guide_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.guide else { return };
        if i >= repos::len() {
            self.guide = None;
            return;
        }
        let steps = self.guide_steps(i);
        let title = repos::get(i).title.clone();
        let mut act: Option<Act> = None;
        let mut close = false;
        egui::Window::new("Next steps")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 20.0])
            .frame(glass().fill(Color32::from_rgb(18, 14, 36)))
            .show(ctx, |ui| {
                ui.set_width(600.0);
                ui.horizontal(|ui| {
                    strong(ui, &format!("{title} is installed"), 20.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, "Close", vec2(80.0, 30.0), Kind::Ghost, true).clicked() {
                            close = true;
                        }
                    });
                });
                label(ui, "Here is what to do before you play.", 13.0, MUTED);
                ui.add_space(10.0);
                egui::ScrollArea::vertical().id_salt("guide_scroll").max_height(390.0).min_scrolled_height(390.0).auto_shrink([false, false]).show(ui, |ui| {
                    for (n, s) in steps.iter().enumerate() {
                        ui.horizontal_top(|ui| {
                            let (cr, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                            ui.painter().circle_filled(cr.center(), 14.0, alpha(PINK, 46));
                            ui.painter().circle_stroke(cr.center(), 14.0, Stroke::new(1.4, PINK));
                            ui.painter().text(cr.center(), Align2::CENTER_CENTER, (n + 1).to_string(), bold(13.0), TEXT);
                            ui.vertical(|ui| {
                                ui.set_max_width(520.0);
                                strong(ui, &s.title, 15.0);
                                label(ui, &s.body, 12.5, MUTED);
                                if let Some((lbl, a)) = &s.btn {
                                    ui.add_space(4.0);
                                    if button(ui, lbl, vec2(210.0, 32.0), Kind::Ghost, true).clicked() {
                                        act = Some(a.clone());
                                    }
                                }
                            });
                        });
                        ui.add_space(10.0);
                    }
                });
                ui.add_space(6.0);
                if button(ui, "Got it", vec2(160.0, 40.0), Kind::Primary, true).clicked() {
                    close = true;
                }
            });
        match act {
            Some(Act::Folder) => open_path(std::path::Path::new(&self.cfg.game_dir)),
            Some(Act::Copy) => self.copy_victory_to_game(),
            Some(Act::Url(u)) => ctx.open_url(egui::OpenUrl::new_tab(u)),
            Some(Act::Settings) => {
                self.page = Page::Settings;
                close = true;
            }
            Some(Act::Shortcut) => {
                let tag = self.cfg.active_tag.get(&repos::get(i).id).cloned().unwrap_or_default();
                match make_shortcut(i, &tag, &self.cfg.game_dir) {
                    Ok(m) => self.toast(m),
                    Err(e) => self.toast(format!("Shortcut failed: {e}")),
                }
            }
            Some(Act::Launch) => {
                close = true;
                self.launch();
            }
            None => {}
        }
        if close {
            self.guide = None;
        }
    }
}
