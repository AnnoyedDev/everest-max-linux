use super::*;

impl App {
    pub(super) fn binding_editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, name: &'static str) {
        if keys::by_name(name).is_some_and(|k| k.dll == 0) {
            ui.label(RichText::new(t("Cette touche ne peut pas encore être remappée : son identifiant n'est pas connu.")).color(DIM));
            return;
        }
        let kinds = binding_kinds();
        let cur = binding_kind(self.cfg.bindings.entry(name.to_string()).or_default());
        let size = Vec2::new(((ui.available_width() - 5.0 * GAP) / 6.0).floor(), 64.0);
        ui.horizontal(|ui| {
            for (i, (icon, label, make)) in kinds.iter().enumerate() {
                if theme::tile(ui, &mut self.icons, icon, label, cur == i, size).clicked() && cur != i {
                    self.cfg.bindings.insert(name.to_string(), make());
                    if let Some(d) = DISPLAY_KEY_NAMES.iter().position(|d| *d == name).filter(|_| i >= 2) {
                        if self.cfg.display_keys[d].action != Action::Aucune {
                            self.cfg.display_keys[d].action = Action::Aucune;
                            self.say(tf!("{} : cette fonction remplace l'action ordinateur", name), true);
                        }
                    }
                }
            }
        });
        ui.add_space(GAP);
        let layout = self.layout();
        let key_combo = |ui: &mut egui::Ui, id: &str, v: &mut String| {
            egui::ComboBox::from_id_salt(id).selected_text(keys::label(&layout, v)).height(420.0).show_ui(ui, |ui| {
                for k in keys::keys() {
                    ui.selectable_value(v, k.name.clone(), keys::label(&layout, &k.name));
                }
            });
        };
        let icons = &mut self.icons;
        let recorder = &mut self.recorder;
        let mut message = None;
        let b = self.cfg.bindings.get_mut(name).unwrap();
        match b {
            Binding::Touche { target } => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Envoie la touche")).color(DIM));
                    key_combo(ui, "target", target);
                });
            }
            Binding::Raccourci { key, mods } => {
                ui.horizontal(|ui| {
                    let bits = [p::MOD_CTRL, p::MOD_SHIFT, p::MOD_ALT, p::MOD_WIN];
                    if let Some(i) = theme::seg(ui, icons, &[("", "Ctrl"), ("", t("Maj")), ("", "Alt"), ("", "Super")], |i| *mods & bits[i] != 0) {
                        *mods ^= bits[i];
                    }
                    ui.label(RichText::new("+").font(theme::title_font(T_BIG)).color(ACCENT));
                    key_combo(ui, "shortcut", key);
                });
            }
            Binding::Fonction { value, label } => {
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    let mut group = "";
                    for f in keys::functions() {
                        if f.group != group {
                            group = &f.group;
                            let (icon, title) = group_label(group);
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add(icons.image(ctx, icon, I_S, ACCENT));
                                ui.label(RichText::new(title.to_uppercase()).font(theme::title_font(T_MICRO)).color(ACCENT));
                            });
                        }
                        if ui.selectable_label(*value == f.value, format!("    {}", f.label)).clicked() {
                            *value = f.value;
                            *label = f.label.clone();
                        }
                    }
                });
            }
            Binding::Macro { mode, events } => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Lecture")).color(DIM));
                    let modes = [1u8, 4, 3];
                    if let Some(i) = theme::seg(ui, icons, &[("", t("Une fois")), ("", t("Tant que maintenue")), ("", t("En boucle"))], |i| *mode == modes[i]) {
                        *mode = modes[i];
                    }
                });
                let mut remove = None;
                let mut swap = None;
                let count = events.len();
                theme::well(ui, LINE, |ui| {
                    if events.is_empty() {
                        ui.label(RichText::new(t("Aucun événement pour l'instant, ajoute des touches ci-dessous")).color(DIM));
                    }
                    egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                        for (i, ev) in events.iter_mut().enumerate() {
                            ui.push_id(i, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format!("{:02}", i + 1)).font(theme::title_font(T_MICRO)).color(DIM));
                                    let mouse = ["", t("Clic gauche"), t("Clic droit"), t("Clic milieu")];
                                    let shown = if ev.page == 1 {
                                        match ev.key {
                                            1..=3 => mouse[ev.key as usize].to_string(),
                                            49 => t("Molette ↑").into(),
                                            _ => t("Molette ↓").into(),
                                        }
                                    } else {
                                        keys::keys().iter().find(|k| k.dll == ev.key).map(|k| keys::label(&layout, &k.name)).unwrap_or_default()
                                    };
                                    egui::ComboBox::from_id_salt("k").selected_text(shown).width(150.0).height(420.0).show_ui(ui, |ui| {
                                        for (k, n) in [(1u8, t("Clic gauche")), (2, t("Clic droit")), (3, t("Clic milieu")), (49, t("Molette ↑")), (48, t("Molette ↓"))] {
                                            if ui.selectable_label(ev.page == 1 && ev.key == k, n).clicked() {
                                                *ev = MacroEvent { key: k, page: 1, action: if k >= 48 { 3 } else { ev.action.clamp(1, 2) }, delay: ev.delay };
                                            }
                                        }
                                        ui.separator();
                                        for k in keys::keys() {
                                            if ui.selectable_label(ev.page == 0 && ev.key == k.dll, keys::label(&layout, &k.name)).clicked() {
                                                *ev = MacroEvent { key: k.dll, page: 0, action: if ev.action == 3 { 2 } else { ev.action }, delay: ev.delay };
                                            }
                                        }
                                    });
                                    if ev.action != 3 {
                                        if let Some(a) = theme::seg(ui, icons, &[("arrow-down", t("Appui")), ("arrow-up", t("Relâche"))], |a| ev.action == [2, 1][a]) {
                                            ev.action = [2, 1][a];
                                        }
                                    }
                                    ui.add(egui::DragValue::new(&mut ev.delay).range(0..=65535).suffix(" ms").speed(5));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if close_button(ui, icons) {
                                            remove = Some(i);
                                        }
                                        if ui.add_enabled_ui(i + 1 < count, |ui| theme::tool_button(ui, icons, "arrow-down", t("Descendre"))).inner.clicked() {
                                            swap = Some((i, i + 1));
                                        }
                                        if ui.add_enabled_ui(i > 0, |ui| theme::tool_button(ui, icons, "arrow-up", t("Monter"))).inner.clicked() {
                                            swap = Some((i, i.saturating_sub(1)));
                                        }
                                    });
                                });
                            });
                        }
                    });
                });
                if let Some(i) = remove {
                    events.remove(i);
                }
                if let Some((a, b)) = swap {
                    events.swap(a, b);
                }
                ui.horizontal(|ui| {
                    let finished = recorder.as_ref().filter(|r| r.key == name).and_then(|r| {
                        let mut g = r.rec.lock().unwrap();
                        g.done.take().map(|d| (d, std::mem::take(&mut g.events)))
                    });
                    match (finished, recorder.as_ref().filter(|r| r.key == name)) {
                        (Some((Ok(()), ev)), _) => {
                            if !ev.is_empty() {
                                *events = ev;
                            }
                            *recorder = None;
                        }
                        (Some((Err(e), _)), _) => {
                            message = Some(e);
                            *recorder = None;
                        }
                        (None, Some(r)) => {
                            ui.add(egui::Spinner::new().color(BAD));
                            ui.label(RichText::new(tf!("Enregistrement… {} événements", r.rec.lock().unwrap().events.len())).color(BAD));
                            if theme::icon_button(ui, icons, "stop", t("Arrêter"), true).clicked() {
                                r.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                        (None, None) => {
                            if recorder.is_none() && theme::icon_button(ui, icons, "record", t("Enregistrer en direct"), false).clicked() {
                                let r = Recorder { key: name, stop: Default::default(), rec: Default::default() };
                                let (stop, rec, c) = (r.stop.clone(), r.rec.clone(), ctx.clone());
                                std::thread::spawn(move || record_macro(stop, rec, c));
                                *recorder = Some(r);
                            }
                        }
                    }
                    if theme::icon_button(ui, icons, "plus", t("Touche (appui + relâche)"), false).clicked() {
                        events.push(MacroEvent { key: 31, page: 0, action: 2, delay: 30 });
                        events.push(MacroEvent { key: 31, page: 0, action: 1, delay: 30 });
                    }
                    if theme::icon_button(ui, icons, "plus", t("Événement"), false).clicked() {
                        events.push(MacroEvent { key: 31, page: 0, action: 2, delay: 50 });
                    }
                });
                ui.label(RichText::new(t("L'enregistrement capte les touches du clavier avec leurs délais, pas la souris")).small().color(DIM));
            }
            _ => {}
        }
        if let Some(e) = message {
            self.say(e, false);
        }
    }

    pub(super) fn page_keys(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::page_header(ui, t("Touches & macros"), t("Remappage, raccourcis, fonctions et macros stockés dans le clavier : ils marchent partout, même sans ce logiciel"));
        let img = self.ic(ctx, "keyboard");
        let mut quick = self.layout();
        theme::card_hint(ui, img, t("Clavier"), t("Clique une touche"), |ui| Self::layout_menu(ui, &mut quick), |ui| {
            let layout = self.layout();
            let bindings = self.cfg.bindings.clone();
            let dk: Vec<bool> = self.cfg.display_keys.iter().map(|d| d.action != Action::Aucune).collect();
            if self.show_heat && self.heat.0.elapsed() > Duration::from_secs(2) {
                self.heat = (Instant::now(), crate::input::load_heatmap());
                ctx.request_repaint_after(Duration::from_secs(2));
            }
            let (heat, max) = (&self.heat.1, self.heat.1.values().copied().max().unwrap_or(1).max(1) as f32);
            let show_heat = self.show_heat;
            let fill = |n: &str, _: f32, _: f32| {
                if !show_heat {
                    return binding_color(bindings.get(n));
                }
                let v = (*heat.get(n).unwrap_or(&0) as f32 / max).sqrt();
                c32(if v < 0.5 { mix([16, 32, 64], [95, 180, 255], v * 2.0) } else { mix([95, 180, 255], [255, 80, 60], v * 2.0 - 1.0) })
            };
            let badge = |n: &str| DISPLAY_KEY_NAMES.iter().position(|d| *d == n).is_some_and(|i| dk[i]);
            if let Some(k) = keyboard(ui, &layout, &fill, &badge, self.selected, false, false) {
                self.selected = Some(k);
            }
            ui.horizontal_wrapped(|ui| {
                for (c, l) in [
                    (binding_color(None), t("Par défaut")),
                    (binding_color(Some(&Binding::Desactivee)), t("Désactivée")),
                    (binding_color(Some(&Binding::Touche { target: String::new() })), t("Autre touche")),
                    (binding_color(Some(&Binding::Raccourci { key: String::new(), mods: 0 })), t("Raccourci")),
                    (binding_color(Some(&Binding::Fonction { value: 0, label: String::new() })), t("Fonction")),
                    (binding_color(Some(&Binding::Macro { mode: 0, events: vec![] })), t("Macro")),
                ] {
                    theme::chip(ui, c, l);
                }
                theme::chip_dot(ui, HOST, t("Action ordinateur"));
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                theme::toggle(ui, &mut self.cfg.heatmap, t("Compter les frappes"));
                theme::toggle(ui, &mut self.show_heat, t("Afficher la carte de chaleur"));
                if self.show_heat {
                    ui.label(RichText::new(tf!("{} frappes", self.heat.1.values().sum::<u64>())).color(DIM));
                    if ui.button(t("Remettre à zéro")).clicked() {
                        let _ = std::fs::write(crate::input::heatmap_path(), "{}");
                        self.heat.1.clear();
                    }
                }
            });
            if self.cfg.heatmap {
                ui.label(RichText::new(t("Le service compte seulement combien de fois chaque touche est pressée, rien d'autre, et ça reste sur ton ordinateur.")).small().color(DIM));
            }
        });
        if quick != self.layout() {
            self.cfg.layout = quick;
        }
        ui.add_space(GAP);
        let img = self.ic(ctx, "bolt");
        let title = match self.selected {
            Some(n) => tf!("Fonction de la touche {}", n),
            None => t("Fonction de la touche").into(),
        };
        theme::card(ui, img, &title, |ui| {
            let Some(name) = self.selected else {
                ui.label(RichText::new(t("Sélectionne une touche sur le clavier ci-dessus.")).color(DIM));
                return;
            };
            if let Some(i) = DISPLAY_KEY_NAMES.iter().position(|d| *d == name) {
                if self.cfg.display_keys[i].action != Action::Aucune {
                    theme::warning(ui, &mut self.icons, t("Cette touche écran a une action ordinateur (onglet Touches écran). Choisir une fonction ici la remplacera."));
                }
            }
            self.binding_editor(ui, ctx, name);
            ui.add_space(GAP);
            ui.horizontal(|ui| {
                let b = self.cfg.bindings.get(name).cloned().unwrap_or_default();
                let (profile, slot) = (self.cfg.profile, p::slot(self.cfg.effect.effect));
                if theme::icon_button(ui, &mut self.icons, "send", t("Envoyer cette touche"), true).clicked() {
                    self.job(&tf!("Touche {}", name), move |d, _| {
                        d.transact(&p::switch_profile(profile, slot))?;
                        apply::binding(d, name, &b)
                    });
                }
                if theme::icon_button(ui, &mut self.icons, "upload", t("Envoyer toutes les touches"), false).clicked() {
                    let cfg = self.cfg.clone();
                    self.job(t("Toutes les touches"), move |d, _| apply::all_bindings(d, &cfg));
                }
            });
        });
    }
}
