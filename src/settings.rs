//! Settings: a section rail on the left, modules with one setting per row on the right.

use super::*;

const SECS: [(&str, &str); 5] = [
    ("Game", "Folder and backdrop"),
    ("Builds", "Updates and source builds"),
    ("Launcher", "Startup, tour, shortcuts"),
    ("Privacy", "What it downloads, and where"),
    ("About", "Version and credits"),
];

/// An animated on/off switch. Returns true when it was flipped.
const LEGAL: [(&str, &str); 6] = [
    ("No affiliation", "This launcher is made by one independent developer. It is not a product of, partner of or spokesperson for PortWatch VI, Rockstar Games, Take-Two Interactive, Microsoft, Xbox, NVIDIA, AMD, GitHub or the authors of any project it can list, download or build. Names and logos belong to their owners and are used only to say what is what."),
    ("PortWatch data", "Discover reads the public data of portwatch-vi.xyz. PortWatch VI does not run, review or support this launcher. The figures are community reports and may be wrong or out of date."),
    ("Third-party software", "Listed projects are written and published by other people. They are not checked, audited or recommended. A matching checksum only shows that the file is the one the publisher uploaded, not that it is safe."),
    ("No game content", "The launcher contains no game files, code or assets. You are responsible for owning any game you use and for following the law and the game's terms where you live."),
    ("Takedowns", "Projects removed after a copyright notice are marked and cannot be installed or built from here. Rights holders can open an issue on the project page."),
    ("No warranty", "Provided as is, without warranty of any kind. You use it, and anything it downloads, at your own risk. The launcher's own code is under the MIT license."),
];

fn toggle(ui: &mut Ui, on: &mut bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(46.0, 26.0), Sense::click());
    let flipped = resp.clicked();
    if flipped {
        *on = !*on;
    }
    let k = ui.ctx().animate_bool_with_time(resp.id, *on, 0.18);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(13), lerp_color(Color32::from_white_alpha((26.0 + 10.0 * hov) as u8), PINK, k));
    let x = r.left() + 13.0 + (r.width() - 26.0) * k;
    p.circle_filled(pos2(x, r.center().y + 1.0), 9.5, Color32::from_black_alpha(60));
    p.circle_filled(pos2(x, r.center().y), 9.5, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    flipped
}

fn module(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    glass().show(ui, |ui| {
        ui.set_width(ui.available_width() - 4.0);
        label(ui, &title.to_uppercase(), 10.5, MUTED);
        ui.add_space(8.0);
        add(ui);
    });
    ui.add_space(12.0);
}

fn rule(ui: &mut Ui) {
    ui.add_space(6.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_white_alpha(14));
    ui.add_space(10.0);
}

/// One setting: its name and a line of explanation on the left, the control on the right.
fn row(ui: &mut Ui, title: &str, desc: &str, add: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((w - 240.0).max(260.0));
            strong(ui, title, 14.5);
            if !desc.is_empty() {
                label(ui, desc, 12.0, MUTED);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}

impl App {
    pub fn page_settings(&mut self, ui: &mut Ui, t: f32) {
        strong(ui, "Settings", 30.0);
        label(ui, "Everything is stored on this PC. Nothing is sent anywhere.", 14.0, MUTED);
        ui.add_space(14.0);
        let mut changed = false;
        let mut save = false;
        let mut check = false;
        let mut tour = false;
        let mut restore = false;
        let h = ui.available_height();
        ui.horizontal_top(|ui| {
            // section rail
            ui.vertical(|ui| {
                ui.set_width(196.0);
                for (n, (name, sub)) in SECS.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(196.0, 52.0), Sense::click());
                    let active = self.set_sec == n;
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                    let act = ui.ctx().animate_bool_with_time(resp.id.with("a"), active, 0.2);
                    let p = ui.painter();
                    p.rect_filled(r, CornerRadius::same(12), Color32::from_white_alpha((14.0 * act + 8.0 * hov * (1.0 - act)) as u8));
                    p.rect_filled(Rect::from_min_size(r.left_top() + vec2(0.0, 12.0 + (1.0 - act) * 14.0), vec2(3.0, 28.0 * act)), CornerRadius::same(2), PINK);
                    p.text(r.left_top() + vec2(18.0, 17.0), Align2::LEFT_CENTER, *name, bold(14.5), lerp_color(MUTED, TEXT, act.max(hov * 0.6)));
                    p.text(r.left_top() + vec2(18.0, 35.0), Align2::LEFT_CENTER, *sub, FontId::proportional(11.0), MUTED);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !active {
                        self.set_sec = n;
                        self.set_t0 = t;
                    }
                    ui.add_space(4.0);
                }
            });
            ui.add_space(14.0);
            // modules for the chosen section
            let k = ease_out((t - self.set_t0) / 0.3);
            ui.vertical(|ui| {
                ui.multiply_opacity(k);
                ui.add_space((1.0 - k) * 10.0);
                let mut area = egui::ScrollArea::vertical().id_salt(("set_scroll", self.set_sec)).max_height(h).auto_shrink([false, false]);
                if let Some(off) = std::env::var("GTA6_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
                    area = area.vertical_scroll_offset(off);
                }
                area.show(ui, |ui| {
                    ui.set_width(ui.available_width() - 10.0);
                    match self.set_sec {
                        0 => {
                            module(ui, "Game folder", |ui| {
                                label(ui, "The folder that holds the game's .exe. It is the working folder for builds that need it. Nothing in it is changed.", 12.5, MUTED);
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    let w = (ui.available_width() - 250.0).max(200.0);
                                    if ui.add(egui::TextEdit::singleline(&mut self.cfg.game_dir).desired_width(w).font(FontId::proportional(14.0))).changed() {
                                        changed = true;
                                    }
                                    if button(ui, "Browse", vec2(100.0, 34.0), Kind::Ghost, true).clicked() {
                                        if let Some(p) = rfd::FileDialog::new().set_directory(&self.cfg.game_dir).pick_folder() {
                                            self.cfg.game_dir = p.to_string_lossy().to_string();
                                            changed = true;
                                        }
                                    }
                                    if button(ui, "Open", vec2(80.0, 34.0), Kind::Ghost, self.game.dir_ok).clicked() {
                                        open_path(std::path::Path::new(&self.cfg.game_dir));
                                    }
                                });
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if self.game.dir_ok { chip(ui, "Folder found", GOOD) } else { chip(ui, "Folder not found", BAD) }
                                    if let Some(e) = &self.game.exe {
                                        chip(ui, e, GOOD);
                                    }
                                });
                            });
                            module(ui, "Backdrop", |ui| {
                                row(ui, "Your own pictures", "By default the game's own splash art is the home backdrop. Drop jpg, png or webp screenshots into the folder to fade through them instead. Restart after adding.", |ui| {
                                    if button(ui, "Open folder", vec2(130.0, 34.0), Kind::Ghost, true).clicked() {
                                        let dirs = background_dirs();
                                        let dir = dirs.iter().find(|d| d.is_dir()).cloned().unwrap_or_else(|| dirs[2].clone());
                                        let _ = std::fs::create_dir_all(&dir);
                                        open_path(&dir);
                                    }
                                });
                            });
                        }
                        1 => {
                            module(ui, "Updates", |ui| {
                                row(ui, "Update installed builds automatically", "A newer release of a build you use is installed on start and on Refresh, with its SHA-256 checked.", |ui| {
                                    if toggle(ui, &mut self.cfg.auto_update_builds) {
                                        save = true;
                                    }
                                });
                                if self.cfg.auto_update_builds {
                                    rule(ui);
                                    row(ui, "Also rebuild your source builds", "If you built a project yourself, its newest commit is compiled without asking. That runs the project's own build commands with your user rights, so only turn this on for projects you trust.", |ui| {
                                        if toggle(ui, &mut self.cfg.auto_rebuild) {
                                            save = true;
                                        }
                                    });
                                }
                            });
                            if !self.cfg.removed.is_empty() {
                                module(ui, "Deleted builds", |ui| {
                                    row(ui, "Bring back the built-in builds", "Projects that ship with the launcher and that you deleted.", |ui| {
                                        if button(ui, "Restore", vec2(110.0, 34.0), Kind::Ghost, true).clicked() {
                                            restore = true;
                                        }
                                    });
                                });
                            }
                            module(ui, "Source builds", |ui| {
                                label(ui, "Building the newest commit runs the project's own build commands with your user rights, so the launcher asks before every build unless you turn on automatic rebuilding above. It needs Git, Rust and the Visual Studio C++ build tools, about 10 GB of free space and 10 to 30 minutes.", 12.5, MUTED);
                                ui.add_space(6.0);
                                label(ui, "Per-build launch arguments, roll back and clean-up live on each build's card on the Builds page.", 12.5, MUTED);
                            });
                        }
                        2 => {
                            module(ui, "Startup", |ui| {
                                let mut play = !self.cfg.skip_intro;
                                row(ui, "Play the start animation", "The short film when the launcher opens. Click or press Esc to skip it any time.", |ui| {
                                    if toggle(ui, &mut play) {
                                        save = true;
                                    }
                                });
                                self.cfg.skip_intro = !play;
                                rule(ui);
                                row(ui, "Start animation", "Cinematic is the new scene-by-scene film. Classic is the earlier sunset one. Applies from the next start.", |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if compact(ui, "Classic", self.cfg.intro_classic, true).clicked() && !self.cfg.intro_classic {
                                        self.cfg.intro_classic = true;
                                        save = true;
                                    }
                                    if compact(ui, "Cinematic", !self.cfg.intro_classic, true).clicked() && self.cfg.intro_classic {
                                        self.cfg.intro_classic = false;
                                        save = true;
                                    }
                                });
                                rule(ui);
                                row(ui, "Start with Windows", "Adds or removes one entry in your own startup list. Nothing else changes.", |ui| {
                                    let mut on = self.cfg.autostart;
                                    if toggle(ui, &mut on) {
                                        match extras::set_autostart(on) {
                                            Ok(_) => {
                                                self.cfg.autostart = on;
                                                save = true;
                                            }
                                            Err(e) => self.toast(format!("Could not change it: {e}")),
                                        }
                                    }
                                });
                            });
                            module(ui, "Help", |ui| {
                                row(ui, "Guided tour", "An animated pointer shows where everything is and what each page does.", |ui| {
                                    if button(ui, "Replay", vec2(110.0, 34.0), Kind::Ghost, true).clicked() {
                                        tour = true;
                                    }
                                });
                                rule(ui);
                                strong(ui, "Keyboard shortcuts", 14.5);
                                ui.add_space(4.0);
                                for (k, v) in [("1 to 6", "Play, Builds, Discover, Live stats, Benchmark, Settings"), ("Enter", "Launch the active build from Play"), ("Esc", "Skip the animation or close the tour")] {
                                    ui.horizontal(|ui| {
                                        chip(ui, k, TEXT);
                                        label(ui, v, 12.5, MUTED);
                                    });
                                }
                            });
                        }
                        3 => {
                            module(ui, "How downloads are handled", |ui| {
                                let lines = [
                                    ("Only listed projects", "Release downloads come only from the GitHub projects on the Builds page."),
                                    ("Checked before use", "A file is deleted if its SHA-256 differs from the one the publisher gives."),
                                    ("Asked before building", "Building from source runs the project's own commands, so it asks first."),
                                    ("Read-only tracker", "Discover reads public data from portwatch-vi.xyz and downloads nothing."),
                                    ("Unsigned builds", "Windows SmartScreen may warn on the first start of a build."),
                                ];
                                for (n, (a, b)) in lines.iter().enumerate() {
                                    if n > 0 {
                                        rule(ui);
                                    }
                                    ui.horizontal_top(|ui| {
                                        let (dr, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                                        ui.painter().circle_filled(dr.center(), 4.0, GOOD);
                                        ui.vertical(|ui| {
                                            strong(ui, a, 14.0);
                                            label(ui, b, 12.0, MUTED);
                                        });
                                    });
                                }
                            });
                            module(ui, "Your data", |ui| {
                                row(ui, "Data folder", "Settings, installed builds, logs and the cache live here, under your user profile.", |ui| {
                                    if button(ui, "Open folder", vec2(130.0, 34.0), Kind::Ghost, true).clicked() {
                                        let _ = std::fs::create_dir_all(cfg::data_dir());
                                        open_path(&cfg::data_dir());
                                    }
                                });
                                rule(ui);
                                row(ui, "Cache", "Saved copies of GitHub and tracker answers. Safe to clear, it refills itself.", |ui| {
                                    if button(ui, "Clear cache", vec2(130.0, 34.0), Kind::Ghost, true).clicked() {
                                        let _ = std::fs::remove_dir_all(cfg::data_dir().join("cache"));
                                        self.toasts.push(("Cache cleared".into(), self.now));
                                    }
                                });
                            });
                        }
                        _ => {
                            module(ui, "GTA VI Launcher", |ui| {
                                row(ui, &format!("Version {}", env!("CARGO_PKG_VERSION")), "An unofficial community tool.", |ui| {
                                    if button(ui, if self.checking { "Checking..." } else { "Check for updates" }, vec2(170.0, 34.0), Kind::Ghost, !self.checking).clicked() {
                                        check = true;
                                    }
                                });
                                rule(ui);
                                row(ui, "Project page", "Source code, releases and the issue tracker on GitHub.", |ui| {
                                    if button(ui, "Open", vec2(110.0, 34.0), Kind::Ghost, true).clicked() {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://github.com/{}/{}", net::UPDATE_OWNER, net::UPDATE_REPO)));
                                    }
                                });
                            });
                            module(ui, "Legal", |ui| {
                                label(ui, "Independent and unofficial. Not affiliated with, endorsed by or connected to PortWatch VI, Rockstar Games, Take-Two, Microsoft, NVIDIA, AMD, GitHub or any project listed in this launcher.", 12.5, TEXT);
                                ui.add_space(6.0);
                                let id = Id::unique("legal_open");
                                let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                                if open {
                                    for (head, body) in LEGAL {
                                        ui.add_space(8.0);
                                        strong(ui, head, 13.0);
                                        label(ui, body, 12.0, MUTED);
                                    }
                                    ui.add_space(6.0);
                                }
                                if quiet(ui, if open { "Show less" } else { "Read more" }, PINK, true).clicked() {
                                    open = !open;
                                    ui.ctx().data_mut(|d| d.insert_temp(id, open));
                                }
                            });
                        }
                    }
                });
            });
        });
        if save {
            self.cfg.save();
        }
        if restore {
            for id in self.cfg.removed.clone() {
                if let Some(r) = repos::all().iter().find(|r| r.id == id).cloned() {
                    self.add_repo(&r.owner, &r.repo, &r.title, &r.tagline);
                }
            }
            self.toast("Built-in builds restored");
        }
        if tour {
            self.start_tour(t);
        }
        if check && !self.checking {
            self.checking = true;
            let tx = self.tx.clone();
            self.toast("Checking for updates");
            std::thread::spawn(move || match net::check_update_now() {
                Ok(Some(u)) => {
                    let _ = tx.send(Msg::Update(Some(u)));
                }
                Ok(None) => {
                    let _ = tx.send(Msg::Toast(format!("You are on the latest version ({})", env!("CARGO_PKG_VERSION"))));
                }
                Err(e) => {
                    let _ = tx.send(Msg::Toast(format!("Update check failed: {e}")));
                }
            });
        }
        if changed {
            load_game_art(self.tx.clone(), self.cfg.game_dir.clone());
            self.game = check_game(&self.cfg.game_dir);
            self.cfg.save();
        }
    }
}
