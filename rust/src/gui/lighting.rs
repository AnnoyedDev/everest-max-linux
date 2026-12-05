use super::*;

impl App {
    pub(super) fn page_lighting(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::page_header(ui, t("Éclairage"));
        let now = self.start.elapsed().as_secs_f32();
        let eff = self.cfg.effect.effect;
        let custom = eff == p::CUSTOM;
        let soft = fx::soft_index(eff).is_some();
        if soft && !self.service_on {
            theme::warning(ui, &mut self.icons, t("Cet effet est animé par le service, qui est arrêté. Démarre-le dans Système."));
        }
        let layout = self.layout();
        let img = self.ic(ctx, if custom { "brush" } else { "eye" });
        let (title, hint) = if custom { (t("Dessin"), t("Clique ou glisse sur les touches")) } else { (t("Aperçu en direct"), "") };
        let mut quick = layout.clone();
        theme::card_hint(ui, img, title, hint, |ui| Self::layout_menu(ui, &mut quick), |ui| {
            let e = self.cfg.effect.clone();
            let c = self.cfg.custom.clone();
            let frame = soft.then(|| fx::frame(eff, &e, now, &fx::demo_inputs(now)));
            let fill = |n: &str, x: f32, y: f32| {
                let m = keys::by_name(n).map(|k| k.matrix).unwrap_or(255);
                match &frame {
                    Some(f) if (m as usize) < p::CUSTOM_KEYS => c32(f[m as usize]),
                    Some(_) => Color32::from_rgb(6, 18, 32),
                    None => preview(&e, &c, m, x, y, now),
                }
            };
            if let Some(name) = keyboard(ui, &layout, &fill, &|_| false, None, custom, true) {
                if let Some(k) = keys::by_name(name).filter(|k| (k.matrix as usize) < p::CUSTOM_KEYS) {
                    if self.erase {
                        self.cfg.custom.remove(&k.matrix);
                    } else {
                        self.cfg.custom.insert(k.matrix, self.brush);
                    }
                }
            }
            if custom {
                ui.horizontal(|ui| {
                    for c in [ACCENT_RGB, [0xFF, 0xFF, 0xFF], [0xFF, 0x3B, 0x3B], [0xFF, 0x9F, 0x1C], [0xFF, 0xE0, 0x3B], [0x3B, 0xFF, 0x7A], [0x3B, 0xE8, 0xFF], [0x7A, 0x3B, 0xFF], [0xFF, 0x3B, 0xC8]] {
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                        ui.painter().rect_filled(r, 4.0, c32(c));
                        if self.brush == c && !self.erase {
                            ui.painter().rect_stroke(r.expand(2.0), 5.0, Stroke::new(2.0_f32, INK), egui::StrokeKind::Outside);
                        }
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.brush = c;
                            self.erase = false;
                        }
                    }
                    theme::color_button(ui, &mut self.brush);
                    ui.separator();
                    if theme::icon_button(ui, &mut self.icons, "eraser", t("Gomme"), self.erase).clicked() {
                        self.erase = !self.erase;
                    }
                    if theme::icon_button(ui, &mut self.icons, "fill", t("Tout remplir"), false).clicked() {
                        for k in keys::keys().iter().filter(|k| (k.matrix as usize) < p::CUSTOM_KEYS) {
                            self.cfg.custom.insert(k.matrix, self.brush);
                        }
                    }
                    if theme::icon_button(ui, &mut self.icons, "trash", t("Tout effacer"), false).clicked() {
                        self.cfg.custom.clear();
                    }
                });
            }
        });
        if quick != layout {
            self.cfg.layout = quick;
        }
        if fx::caps(eff).animated {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        ui.add_space(GAP);
        ui.columns(2, |cols| {
            let img = self.ic(ctx, "palette");
            theme::card(&mut cols[0], img, t("Effet"), |ui| {
                // as many tiles as fit across the card, each wide enough for the longest name
                let names = p::EFFECTS.iter().map(|e| e.0).chain(fx::SOFT.iter().map(|e| e.0));
                let widest = names.map(|n| ui.painter().layout_no_wrap(t(n).to_string(), egui::FontId::proportional(12.0), INK).size().x).fold(88.0, f32::max);
                let n = ((ui.available_width() + 6.0) / (widest + 16.0 + 6.0)).floor().max(2.0);
                let size = Vec2::new(((ui.available_width() - (n - 1.0) * 6.0) / n).floor(), 60.0);
                let n = n as usize;
                theme::two_tone(ui, t("Intégrés au clavier"), t("marchent sans l'ordinateur"));
                egui::Grid::new("fx").spacing(Vec2::splat(6.0)).show(ui, |ui| {
                    for (i, (name, _, _)) in p::EFFECTS.iter().enumerate() {
                        if theme::tile(ui, &mut self.icons, EFFECT_ICONS[i], t(name), eff == i, size).clicked() {
                            self.cfg.effect.effect = i;
                        }
                        if i % n == n - 1 {
                            ui.end_row();
                        }
                    }
                });
                ui.add_space(4.0);
                theme::two_tone(ui, t("Animés par l'ordinateur"), t("le service doit tourner"));
                egui::Grid::new("fx-soft").spacing(Vec2::splat(6.0)).show(ui, |ui| {
                    for (i, (name, icon)) in fx::SOFT.iter().enumerate() {
                        let id = p::FIRMWARE_EFFECTS + i;
                        if theme::tile(ui, &mut self.icons, icon, t(name), eff == id, size).clicked() {
                            self.cfg.effect.effect = id;
                        }
                        if i % n == n - 1 {
                            ui.end_row();
                        }
                    }
                });
            });
            let img = self.ic(ctx, "settings");
            theme::card(&mut cols[1], img, t("Réglages"), |ui| {
                Self::effect_settings(ui, &mut self.icons, &mut self.cfg.effect);
                if fx::uses_audio(self.cfg.effect.effect) {
                    ui.add_space(GAP);
                    ui.label(RichText::new(t("Écouter")).color(DIM));
                    let sel = &mut self.cfg.audio_sources;
                    let mut all = sel.is_empty() || sel.iter().any(|s| s == audio::ALL_SOUNDS);
                    if theme::toggle(ui, &mut all, t("Tous les sons (sortie par défaut)")).changed() {
                        sel.retain(|s| s != audio::ALL_SOUNDS);
                        if all {
                            sel.push(audio::ALL_SOUNDS.to_string());
                        }
                    }
                    ui.vertical(|ui| {
                        for (output, title, icon) in [(true, t("Sorties"), "headphones"), (false, t("Entrées"), "mic")] {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add(self.icons.image(ctx, icon, I_S, DIM));
                                ui.label(RichText::new(title).small().color(DIM));
                            });
                            for src in self.audio_list.iter().filter(|s| s.output == output) {
                                let mut on = sel.contains(&src.name);
                                if theme::toggle(ui, &mut on, &src.label).changed() {
                                    if on {
                                        sel.push(src.name.clone());
                                        if sel.len() == 1 || !all {
                                            sel.retain(|s| s != audio::ALL_SOUNDS);
                                        }
                                    } else {
                                        sel.retain(|s| s != &src.name);
                                    }
                                }
                            }
                        }
                    });
                    let sel = &mut self.cfg.audio_sources;
                    if sel.iter().all(|s| s == audio::ALL_SOUNDS) {
                        sel.clear();
                    }
                }
                if fx::soft_index(self.cfg.effect.effect) == Some(11) {
                    let (iface, max) = self.cfg.net().resolve();
                    ui.label(RichText::new(tf!("Interface {}, 100 % = {} Mbit/s (réglable dans Dock média)", iface, max)).small().color(DIM));
                }
                ui.add_space(GAP);
                ui.horizontal(|ui| {
                    if fx::soft_index(self.cfg.effect.effect).is_none() {
                        theme::toggle(ui, &mut self.save_flash, t("Mémoriser dans le clavier"));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::icon_button(ui, &mut self.icons, "send", t("Appliquer"), true).clicked() {
                            let (cfg, save) = (self.cfg.clone(), self.save_flash);
                            self.job(t("Éclairage"), move |d, _| apply::lighting(d, &cfg, save));
                            if self.cfg.sync_devices {
                                self.sync_devices(save);
                            }
                        }
                    });
                });
                theme::toggle(ui, &mut self.cfg.sync_devices, t("Appliquer aussi au MacroPad et à la couleur des menus du dock"));
            });
        });
    }

    pub(super) fn sync_devices(&mut self, save: bool) {
        let e = self.cfg.effect.clone();
        if e.effect < p::FIRMWARE_EFFECTS && e.effect != p::CUSTOM {
            self.cfg.macropad.effect = Effect { variant: 0, ..e.clone() };
            if pad::connected(Kind::MacroPad) {
                let (m, c) = (self.cfg.macropad.effect.clone(), self.cfg.macropad.colors);
                self.job_on(Some(Kind::MacroPad), t("Éclairage du MacroPad"), move |d, _| pad::macropad_lighting(d, &m, &c, save));
            }
        }
        let ext = self.ext.clone();
        if let Some(ed) = self.dock_edit.as_mut() {
            ed.color = e.color;
        }
        self.job(t("Couleur des menus"), move |d, _| {
            *ext.lock().unwrap() = Some(apply::set_menu_color(d, e.color)?);
            Ok(())
        });
    }

    pub(super) fn effect_settings(ui: &mut egui::Ui, icons: &mut Icons, e: &mut Effect) {
        let caps = fx::caps(e.effect);
        if !caps.rainbow {
            e.rainbow = false;
        }
        egui::Grid::new("fxs").num_columns(2).spacing(Vec2::new(GAP_L, GAP)).show(ui, |ui| {
            ui.label(RichText::new(t("Luminosité")).color(DIM));
            ui.add(egui::Slider::new(&mut e.brightness, 0..=100).suffix(" %"));
            ui.end_row();
            if caps.rainbow {
                ui.label(RichText::new(t("Arc-en-ciel")).color(DIM));
                theme::toggle(ui, &mut e.rainbow, "");
                ui.end_row();
            }
            if caps.colors && !e.rainbow {
                ui.label(RichText::new(t("Couleurs")).color(DIM));
                ui.horizontal(|ui| {
                    theme::color_button(ui, &mut e.color);
                    if caps.color2 {
                        let mut two = e.color2.is_some();
                        if theme::toggle(ui, &mut two, t("Couleur 2")).changed() {
                            e.color2 = two.then_some([255, 255, 255]);
                        }
                        if let Some(c) = e.color2.as_mut() {
                            theme::color_button(ui, c);
                        }
                    }
                });
                ui.end_row();
            }
            if caps.background {
                ui.label(RichText::new(t("Fond")).color(DIM));
                theme::color_button(ui, &mut e.background);
                ui.end_row();
            }
            if caps.speed {
                ui.label(RichText::new(t("Vitesse")).color(DIM));
                ui.add(egui::Slider::new(&mut e.speed, 0..=100));
                ui.end_row();
            }
            let dirs: &[(u8, &str, &str)] = match caps.dirs {
                4 => &[(0, "arrow-right", t("Vers la droite")), (1, "arrow-left", t("Vers la gauche")), (2, "arrow-down", t("Vers le bas")), (3, "arrow-up", t("Vers le haut"))],
                2 => &[(0, "reboot", t("Sens horaire")), (1, "undo", t("Sens antihoraire"))],
                _ => &[],
            };
            if !dirs.is_empty() {
                ui.label(RichText::new(t("Sens")).color(DIM));
                let items: Vec<(&str, &str)> = dirs.iter().map(|d| (d.1, d.2)).collect();
                if let Some(i) = theme::seg_with(ui, icons, &items, |i| e.direction == dirs[i].0, true, 0.0) {
                    e.direction = dirs[i].0;
                }
                ui.end_row();
            }
        });
    }
}
