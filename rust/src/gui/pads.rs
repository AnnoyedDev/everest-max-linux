use super::*;

impl App {
    pub(super) fn page_names(&self) -> Vec<String> {
        std::iter::once(t("Principale").to_string()).chain(self.cfg.displaypad.pages.iter().map(|p| p.name.clone())).collect()
    }

    pub(super) fn page_tabs(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let names = self.page_names();
        self.pad_page = self.pad_page.min(names.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.add(self.icons.image(ctx, "layers", 16.0, ACCENT));
            ui.label(RichText::new(t("Pages")).color(DIM));
            for (i, n) in names.iter().enumerate() {
                if ui.selectable_label(self.pad_page == i, n).clicked() {
                    self.pad_page = i;
                }
            }
            if theme::icon_button(ui, &mut self.icons, "plus", t("Nouvelle page"), false).clicked() {
                let n = self.cfg.displaypad.pages.len() + 1;
                let mut page = crate::config::PadPage { name: tf!("Page {}", n), ..Default::default() };
                page.keys[0] = DisplayKey { icon: "undo".into(), text: t("Retour").into(), action: Action::Page { page: 0 }, ..Default::default() };
                self.cfg.displaypad.pages.push(page);
                self.pad_page = n;
            }
        });
        if self.pad_page > 0 {
            ui.horizontal(|ui| {
                ui.label(RichText::new(t("Nom de la page")).color(DIM));
                ui.add(egui::TextEdit::singleline(&mut self.cfg.displaypad.pages[self.pad_page - 1].name).desired_width(200.0));
                if theme::icon_button(ui, &mut self.icons, "trash", t("Supprimer la page"), false).clicked() {
                    self.cfg.displaypad.remove_page(self.pad_page);
                    self.pad_page -= 1;
                }
            });
            ui.label(RichText::new(t("Pour ouvrir cette page, donne à une touche l'action « Page du DisplayPad ».")).small().color(DIM));
        }
        ui.add_space(GAP);
    }

    pub(super) fn page_pads(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::page_header(ui, t("Pads"), t("MacroPad et DisplayPad : 12 touches, chacune avec une action exécutée par l'ordinateur"));
        let kind = self.pad_tab;
        let display = kind == Kind::DisplayPad;
        let on = self.status.0[2 + display as usize].load(Relaxed);
        ui.horizontal(|ui| {
            if let Some(i) = theme::seg(ui, &mut self.icons, &[("pad", "MacroPad"), ("screens", "DisplayPad")], |i| i == display as usize) {
                self.pad_tab = [Kind::MacroPad, Kind::DisplayPad][i];
                self.pad_sel = 0;
            }
            ui.add_space(12.0);
            theme::status_dot(ui, on);
            ui.label(RichText::new(if on { t("Branché") } else { t("Non détecté") }).color(if on { OK } else { DIM }));
        });
        ui.add_space(GAP);
        self.service_warning(ui, ctx);
        if display {
            self.page_tabs(ui, ctx);
        }
        let name = |i: usize| if display { format!("K{}", i + 1) } else { format!("M{}", i + 1) };
        let e = self.cfg.macropad.effect.clone();
        let custom = e.effect == p::CUSTOM;
        let now = self.start.elapsed().as_secs_f32();
        let img = self.ic(ctx, "pad");
        theme::card(ui, img, kind.name(), |ui| {
            egui::Grid::new("padgrid").spacing(Vec2::splat(GAP)).show(ui, |ui| {
                for i in 0..p::PAD_KEYS {
                    let tex = if display { self.art_preview(ctx, 4 + i) } else { None };
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(92.0), Sense::click());
                    let painter = ui.painter();
                    painter.rect_filled(r, 10.0, KEYBED);
                    if let Some(tex) = tex {
                        painter.image(tex, r.shrink(5.0), UV, Color32::WHITE);
                    } else {
                        let c = if custom { c32(self.cfg.macropad.colors[i]) } else { preview(&e, &BTreeMap::new(), 255, (i % 6) as f32 / 5.0, (i / 6) as f32, now) };
                        painter.rect_filled(r.shrink(6.0), 8.0, c.gamma_multiply(0.45));
                        painter.text(r.center(), egui::Align2::CENTER_CENTER, name(i), theme::title_font(T_BIG), INK);
                    }
                    let sel = self.pad_sel == i;
                    painter.rect_stroke(r, 10.0, Stroke::new(if sel { 2.5_f32 } else { 1.0 }, if sel { ACCENT } else { LINE }), egui::StrokeKind::Inside);
                    let has = if display { self.cfg.displaypad.page(self.pad_page)[i].action != Action::Aucune } else { self.cfg.macropad.actions[i] != Action::Aucune };
                    if has {
                        painter.circle_filled(r.right_top() + Vec2::new(-10.0, 10.0), 4.0, OK);
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.pad_sel = i;
                    }
                    if i % 6 == 5 {
                        ui.end_row();
                    }
                }
            });
        });
        if !display && fx::caps(e.effect).animated {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        ui.add_space(GAP);
        let sel = self.pad_sel;
        ui.columns(2, |cols| {
            let img = self.ic(ctx, if display { "screens" } else { "keyboard" });
            theme::card(&mut cols[0], img, &tf!("Touche {}", name(sel)), |ui| {
                if display {
                    self.art_editor(ui, ctx, 4 + sel);
                    ui.add_space(GAP);
                }
                ui.label(RichText::new(t("ACTION À L'APPUI")).font(theme::title_font(T_MICRO)).color(DIM));
                let names = if display { self.page_names() } else { Vec::new() };
                let a = if display { &mut self.cfg.displaypad.page_mut(self.pad_page)[sel].action } else { &mut self.cfg.macropad.actions[sel] };
                Self::action_editor(ui, &mut self.icons, ctx, a, &self.sinks, &names, 0);
                if *a != Action::Aucune && theme::icon_button(ui, &mut self.icons, "play", t("Tester l'action"), false).clicked() {
                    let a = a.clone();
                    std::thread::spawn(move || actions::Runner::new().run(&a));
                }
                if !display && custom {
                    ui.add_space(GAP);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t("Couleur de la touche")).color(DIM));
                        theme::color_button(ui, &mut self.cfg.macropad.colors[sel]);
                        if theme::icon_button(ui, &mut self.icons, "fill", t("Tout remplir"), false).clicked() {
                            self.cfg.macropad.colors = [self.cfg.macropad.colors[sel]; p::PAD_KEYS];
                        }
                    });
                }
            });
            if display {
                let img = self.ic(ctx, "sun");
                theme::card(&mut cols[1], img, t("Écrans du DisplayPad"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t("Luminosité")).color(DIM));
                        let levels = [0u8, 25, 50, 75, 100];
                        if let Some(i) = theme::seg(ui, &mut self.icons, &[("", "0 %"), ("", "25 %"), ("", "50 %"), ("", "75 %"), ("", "100 %")], |i| self.cfg.displaypad.brightness == levels[i]) {
                            self.cfg.displaypad.brightness = levels[i];
                        }
                    });
                    ui.add_space(GAP);
                    if theme::icon_button(ui, &mut self.icons, "image", t("Une image sur les 12 touches"), false).clicked() {
                        if let Some(f) = pick_file(t("Image à découper"), true) {
                            match pad::split(&f, self.pad_page) {
                                Ok(paths) => {
                                    for (k, path) in self.cfg.displaypad.page_mut(self.pad_page).iter_mut().zip(paths) {
                                        k.image = path;
                                        k.icon.clear();
                                    }
                                }
                                Err(e) => self.say(e, false),
                            }
                        }
                    }
                    ui.label(RichText::new(t("Un GIF animé sur une touche est joué par le service.")).small().color(DIM));
                    ui.add_space(GAP);
                    if self.service_on {
                        ui.label(RichText::new(t("Le service tient le DisplayPad à jour tout seul : les changements s'affichent en une seconde, et il renvoie tout à chaque branchement.")).small().color(OK));
                    } else {
                        let (keys, b) = (self.cfg.displaypad.page(self.pad_page).clone(), self.cfg.displaypad.brightness);
                        if theme::icon_button(ui, &mut self.icons, "upload", t("Envoyer au DisplayPad"), true).clicked() {
                            self.job_on(Some(Kind::DisplayPad), t("Images du DisplayPad"), move |d, prog| pad::push_display(d, &keys, b, prog));
                        }
                    }
                });
            } else {
                let img = self.ic(ctx, "palette");
                theme::card(&mut cols[1], img, t("Éclairage"), |ui| {
                    let size = Vec2::new(((ui.available_width() - 2.0 * GAP) / 3.0).floor(), 64.0);
                    egui::Grid::new("padfx").spacing(Vec2::splat(GAP)).show(ui, |ui| {
                        for (i, (n, _, _)) in p::EFFECTS.iter().enumerate() {
                            if theme::tile(ui, &mut self.icons, EFFECT_ICONS[i], t(n), self.cfg.macropad.effect.effect == i, size).clicked() {
                                self.cfg.macropad.effect.effect = i;
                            }
                            if i % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
                    if p::EFFECTS[self.cfg.macropad.effect.effect.min(p::FIRMWARE_EFFECTS - 1)].1 == 3 {
                        ui.add_space(GAP);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(t("Variante")).color(DIM));
                            if let Some(v) = theme::seg(ui, &mut self.icons, &[("", "A"), ("", "B"), ("", "C")], |v| self.cfg.macropad.effect.variant as usize == v) {
                                self.cfg.macropad.effect.variant = v as u8;
                            }
                        });
                    }
                    ui.add_space(GAP);
                    Self::effect_settings(ui, &mut self.icons, &mut self.cfg.macropad.effect);
                    ui.add_space(GAP);
                    ui.horizontal(|ui| {
                        theme::toggle(ui, &mut self.save_flash, t("Mémoriser dans le pad"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::icon_button(ui, &mut self.icons, "send", t("Appliquer"), true).clicked() {
                                let (e, c, save) = (self.cfg.macropad.effect.clone(), self.cfg.macropad.colors, self.save_flash);
                                self.job_on(Some(Kind::MacroPad), t("Éclairage du MacroPad"), move |d, _| pad::macropad_lighting(d, &e, &c, save));
                            }
                        });
                    });
                });
            }
        });
    }
}
