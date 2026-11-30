use super::*;

impl App {
    pub(super) fn checklist(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, with_fix: bool) {
        let checks = self.checks.clone();
        for c in &checks {
            theme::well(ui, if c.ok { LINE } else { WARN.gamma_multiply(0.5) }, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(self.icons.image(ctx, c.icon, I_L, if c.ok { ACCENT } else { WARN }));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if c.ok {
                                ui.add(self.icons.image(ctx, "check", I_L, OK));
                            } else if with_fix && c.item != setup::Item::Device && !self.setup_running {
                                if theme::icon_button(ui, &mut self.icons, "bolt", t("Corriger"), false).clicked() {
                                    self.run_fix(Some(c.item));
                                }
                            } else {
                                ui.add(self.icons.image(ctx, "warn", I_L, WARN));
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(c.title).strong());
                                    ui.label(RichText::new(&c.detail).small().color(DIM));
                                });
                            });
                        });
                    });
                });
        }
    }

    pub(super) fn run_fix(&mut self, item: Option<setup::Item>) {
        self.setup_running = true;
        let mut cfg = self.cfg.clone();
        let out = self.setup_result.clone();
        std::thread::spawn(move || {
            let errors = match item {
                Some(i) => setup::fix(i, &mut cfg).err().into_iter().collect(),
                None => setup::fix_all(&mut cfg),
            };
            *out.lock().unwrap() = Some((cfg, errors));
        });
    }

    pub(super) fn poll_fix(&mut self) {
        let result = self.setup_result.lock().unwrap().take();
        if let Some((cfg, errors)) = result {
            self.cfg.bindings = cfg.bindings;
            self.setup_running = false;
            self.refresh();
            if errors.is_empty() {
                self.say(t("Configuration terminée"), true);
            } else {
                self.say(errors.join(" · "), false);
            }
            if self.checks.iter().all(|c| c.ok || c.item == setup::Item::Device) {
                self.show_setup = false;
            }
            if std::mem::take(&mut self.update_pending) {
                self.update_info = setup::update_needed();
                self.show_setup = self.update_info.is_none() && !self.cfg.skip_setup && self.checks.iter().any(|c| !c.ok && c.item != setup::Item::Device);
            }
        }
    }

    pub(super) fn page_system(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::page_header(ui, t("Système"), t("Installation, service d'arrière-plan et touches à action ordinateur"));
        ui.columns(2, |cols| {
            let img = self.ic(ctx, "shield");
            theme::card(&mut cols[0], img, t("État de l'installation"), |ui| {
                self.checklist(ui, ctx, true);
                ui.add_space(GAP);
                ui.horizontal(|ui| {
                    if self.setup_running {
                        ui.add(egui::Spinner::new().color(ACCENT));
                        ui.label(t("Configuration en cours…"));
                    } else if theme::icon_button(ui, &mut self.icons, "bolt", t("Tout corriger"), true).clicked() {
                        self.run_fix(None);
                    }
                    if theme::icon_button(ui, &mut self.icons, "reboot", t("Revérifier"), false).clicked() {
                        self.refresh();
                    }
                });
            });
            let img = self.ic(ctx, "keyboard");
            theme::card(&mut cols[1], img, t("Disposition du clavier"), |ui| {
                let cur = self.layout();
                let shown = keys::LAYOUTS.iter().find(|l| l.0 == cur).map_or(cur.as_str(), |l| l.1);
                egui::ComboBox::from_id_salt("layout").selected_text(shown).width(240.0).show_ui(ui, |ui| {
                    for (code, name) in keys::LAYOUTS {
                        ui.selectable_value(&mut self.cfg.layout, code.to_string(), name);
                    }
                });
                ui.label(RichText::new(t("Change seulement l'affichage des touches dans l'appli, pas le clavier lui-même.")).small().color(DIM));
            });
            cols[1].add_space(GAP);
            let img = self.ic(ctx, "settings");
            theme::card(&mut cols[1], img, t("Service"), |ui| {
                ui.horizontal(|ui| {
                    theme::status_dot(ui, self.service_on);
                    ui.label(if self.service_on { t("Actif") } else { t("Arrêté") });
                    if self.service_on {
                        ui.label(RichText::new(t("exécute les actions et synchronise le dock")).color(DIM));
                    }
                });
                ui.horizontal(|ui| {
                    if theme::icon_button(ui, &mut self.icons, "play", t("Installer / redémarrer"), false).clicked() {
                        match setup::install_service() {
                            Ok(()) => self.say(t("Service démarré"), true),
                            Err(e) => self.say(tf!("Service : {}", e), false),
                        }
                        self.refresh();
                    }
                    if theme::icon_button(ui, &mut self.icons, "stop", t("Arrêter"), false).clicked() {
                        setup::stop_service();
                        self.refresh();
                    }
                });
                theme::toggle(ui, &mut self.cfg.dark_when_locked, t("Éteindre l'éclairage quand la session est verrouillée"));
                theme::toggle(ui, &mut self.cfg.openrgb, t("Serveur OpenRGB"));
                if self.cfg.openrgb {
                    ui.label(RichText::new(tf!("Dans OpenRGB : onglet Client, ajoute 127.0.0.1 port {}. Tant qu'OpenRGB est connecté, il pilote les couleurs du clavier.", crate::openrgb::PORT)).small().color(DIM));
                }
            });
            cols[1].add_space(GAP);
            let img = self.ic(ctx, "profile");
            theme::card(&mut cols[1], img, t("Profils du clavier"), |ui| {
                match self.profiles_enabled() {
                    Some(en) => {
                        ui.label(RichText::new(t("Les profils actifs défilent avec la touche profil du clavier.")).small().color(DIM));
                        ui.horizontal(|ui| {
                            for n in 1..=5u8 {
                                let mut on = en[n as usize - 1];
                                if theme::toggle(ui, &mut on, &n.to_string()).changed() {
                                    self.set_profile_enabled(n, on);
                                }
                            }
                        });
                    }
                    None => {
                        ui.label(RichText::new(t("Lecture du clavier…")).color(DIM));
                    }
                }
                ui.add_space(GAP);
                let cur = self.cfg.profile;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tf!("Nom du profil {}", cur)).color(DIM));
                    let snap = self.cfg.snapshot();
                    let entry = self.cfg.profiles.entry(cur).or_insert(snap);
                    ui.add(egui::TextEdit::singleline(&mut entry.name).hint_text(tf!("Profil {}", cur)).desired_width(160.0));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Copier vers")).color(DIM));
                    for n in (1..=5u8).filter(|&n| n != cur) {
                        if ui.button(n.to_string()).on_hover_text(t("Remplace l'éclairage, les touches et les touches écran de ce profil")).clicked() {
                            self.cfg.copy_profile_to(n);
                            self.say(tf!("Profil {} copié vers le profil {}", cur, n), true);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if theme::icon_button(ui, &mut self.icons, "upload", t("Exporter"), false).clicked() {
                        if let Some(f) = save_file(t("Exporter le profil"), &format!("everest-profil-{cur}.json")) {
                            let r = std::fs::write(&f, serde_json::to_string_pretty(&self.cfg.snapshot()).unwrap());
                            let ok = r.is_ok();
                            self.say(match r { Ok(()) => tf!("Profil exporté dans {}", f), Err(e) => e.to_string() }, ok);
                        }
                    }
                    if theme::icon_button(ui, &mut self.icons, "folder", t("Importer"), false).clicked() {
                        if let Some(f) = pick_file(t("Importer un profil"), false) {
                            match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str::<crate::config::Profile>(&s).map_err(|e| e.to_string())) {
                                Ok(p) => {
                                    self.cfg.profiles.entry(cur).or_default().name = p.name.clone();
                                    self.cfg.restore(p);
                                    self.say(t("Profil importé, pense à l'envoyer au clavier"), true);
                                }
                                Err(e) => self.say(tf!("Fichier de profil invalide : {}", e), false),
                            }
                        }
                    }
                });
            });
            cols[1].add_space(GAP);
            let img = self.ic(ctx, "record");
            theme::card(&mut cols[1], img, t("OBS Studio"), |ui| {
                ui.label(RichText::new(t("Dans OBS : Outils → Paramètres du serveur WebSocket, active le serveur et copie le mot de passe ici.")).small().color(DIM));
                egui::Grid::new("obs").num_columns(2).spacing(Vec2::new(GAP_L, GAP)).show(ui, |ui| {
                    ui.label(RichText::new(t("Port")).color(DIM));
                    ui.add(egui::DragValue::new(&mut self.cfg.obs_port).range(1..=65535));
                    ui.end_row();
                    ui.label(RichText::new(t("Mot de passe")).color(DIM));
                    ui.add(egui::TextEdit::singleline(&mut self.cfg.obs_password).password(true).desired_width(200.0));
                    ui.end_row();
                });
                if theme::icon_button(ui, &mut self.icons, "check", t("Tester la connexion"), false).clicked() {
                    // off the UI thread: an unreachable OBS takes two seconds to time out
                    let (port, password, state, c) = (self.cfg.obs_port, self.cfg.obs_password.clone(), self.state.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        let r = crate::obs::scenes(port, &password);
                        let mut s = state.lock().unwrap();
                        s.ok = Some(r.is_ok());
                        s.done = false;
                        s.message = match r {
                            Ok(scenes) => tf!("OBS connecté, scènes : {}", scenes.join(", ")),
                            Err(e) => e,
                        };
                        c.request_repaint();
                    });
                }
            });
            cols[1].add_space(GAP);
            let img = self.ic(ctx, "image");
            theme::card(&mut cols[1], img, t("Icônes PNG"), |ui| {
                ui.label(RichText::new(tf!("{} icônes 72×72 prêtes pour les touches écran.", icons::LIBRARY.len())).color(DIM));
                if theme::icon_button(ui, &mut self.icons, "folder", t("Exporter et ouvrir le dossier"), false).clicked() {
                    let dir = setup::icons_dir();
                    match images::export_library(&dir) {
                        Ok(n) => self.say(tf!("{} icônes dans {}", n, dir.display()), true),
                        Err(e) => self.say(e, false),
                    }
                    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                }
            });
            cols[1].add_space(GAP);
            let img = self.ic(ctx, "target");
            theme::card(&mut cols[1], img, t("Autres touches à action ordinateur"), |ui| {
                ui.label(RichText::new(t("Apprends une touche puis donne-lui une action. Désactive-la dans « Touches & macros » pour couper sa frappe.")).small().color(DIM));
                let learned = self.learning.as_ref().map(|l| l.lock().unwrap().take());
                match learned {
                    Some(Some(Ok((byte, bit)))) => {
                        if self.learning_fn {
                            self.cfg.fn_key = Some((byte, bit));
                        } else {
                            self.cfg.host_keys.push(HostKey { name: tf!("Touche {}.{}", byte, bit), byte, bit, action: Action::Aucune, fn_action: Action::Aucune });
                        }
                        self.learning = None;
                    }
                    Some(Some(Err(e))) => {
                        self.say(e, false);
                        self.learning = None;
                    }
                    Some(None) => {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().color(ACCENT));
                            ui.label(t("Appuie sur la touche…"));
                        });
                    }
                    None => {
                        let mut start = None;
                        ui.horizontal(|ui| {
                            if theme::icon_button(ui, &mut self.icons, "target", t("Apprendre une touche"), false).clicked() {
                                start = Some(false);
                            }
                            if theme::icon_button(ui, &mut self.icons, "layers", t("Choisir la touche Fn"), false).clicked() {
                                start = Some(true);
                            }
                        });
                        if let Some(is_fn) = start {
                            let slot = Arc::new(Mutex::new(None));
                            let (s2, c2) = (slot.clone(), ctx.clone());
                            std::thread::spawn(move || {
                                *s2.lock().unwrap() = Some(learn_key());
                                c2.request_repaint();
                            });
                            self.learning = Some(slot);
                            self.learning_fn = is_fn;
                        }
                    }
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Touche Fn logicielle")).color(DIM));
                    match self.cfg.fn_key {
                        Some((b, n)) => {
                            ui.label(tf!("Touche {}.{}", b, n));
                            if close_button(ui, &mut self.icons) {
                                self.cfg.fn_key = None;
                            }
                        }
                        None => {
                            ui.label(RichText::new(t("aucune")).color(DIM));
                        }
                    }
                });
                ui.label(RichText::new(t("Maintenue, elle fait faire leur action « avec Fn » aux touches apprises.")).small().color(DIM));
                let mut remove = None;
                for (i, hk) in self.cfg.host_keys.iter_mut().enumerate() {
                    ui.push_id(("hk", i), |ui| {
                        egui::Frame::default().stroke(Stroke::new(1.0_f32, LINE)).corner_radius(4).inner_margin(8).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut hk.name).desired_width(160.0));
                                if close_button(ui, &mut self.icons) {
                                    remove = Some(i);
                                }
                            });
                            Self::action_editor(ui, &mut self.icons, ctx, &mut hk.action, &self.sinks, &[], 0);
                            if self.cfg.fn_key.is_some() {
                                ui.push_id("fn", |ui| {
                                    ui.label(RichText::new(t("AVEC FN")).font(theme::title_font(T_MICRO)).color(DIM));
                                    Self::action_editor(ui, &mut self.icons, ctx, &mut hk.fn_action, &self.sinks, &[], 0);
                                });
                            }
                        });
                    });
                }
                if let Some(i) = remove {
                    self.cfg.host_keys.remove(i);
                }
            });
        });
    }

    pub(super) fn update_modal(&mut self, ctx: &egui::Context) {
        let Some(running) = self.update_info.clone() else { return };
        theme::modal(ctx, t("MISE À JOUR DU PROGRAMME"), 560.0, |ui| {
                ui.horizontal(|ui| {
                    ui.add(self.icons.image(ctx, "download", I_L, ACCENT));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(tf!("L'application est en version {}.", env!("CARGO_PKG_VERSION"))).strong());
                        ui.label(RichText::new(tf!("Version installée : {}.", running)).color(DIM));
                    });
                });
                ui.add_space(GAP);
                ui.label(t("Veux-tu remplacer le programme installé dans ~/.local/bin (celui du menu des applications) par cette version ? Le service sera redémarré s'il tourne. Quelques secondes, sans mot de passe."));
                ui.add_space(12.0);
                if self.setup_running {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(ACCENT));
                        ui.label(t("Mise à jour en cours…"));
                    });
                    return;
                }
                if !self.update_confirm {
                    ui.horizontal(|ui| {
                        if theme::icon_button(ui, &mut self.icons, "download", t("Remplacer et mettre à jour"), true).clicked() {
                            self.update_pending = true;
                            self.run_fix(Some(setup::Item::Update));
                        }
                        if ui.button(t("Ne pas mettre à jour")).clicked() {
                            self.update_confirm = true;
                        }
                    });
                } else {
                    egui::Frame::default().fill(Color32::from_rgba_premultiplied(60, 12, 12, 140)).stroke(Stroke::new(1.0_f32, BAD)).corner_radius(4).inner_margin(10).show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.add(self.icons.image(ctx, "warn", I_L, BAD));
                            ui.add(egui::Label::new(RichText::new(t("Sans mise à jour, certaines fonctions de cette application peuvent ne pas marcher (effets animés, dock, touches écran), et l'ancien service peut écrire des réglages incompatibles et corrompre ta configuration.")).color(BAD)).wrap());
                        });
                    });
                    ui.add_space(GAP);
                    ui.horizontal(|ui| {
                        if theme::danger_button(ui, &mut self.icons, "warn", t("Continuer sans mettre à jour")).clicked() {
                            self.update_info = None;
                            self.update_confirm = false;
                            self.show_setup = !self.cfg.skip_setup
                                && self.checks.iter().any(|c| !c.ok && !matches!(c.item, setup::Item::Device | setup::Item::Binary | setup::Item::Service));
                            self.say(t("Service non mis à jour"), false);
                        }
                        if theme::icon_button(ui, &mut self.icons, "download", t("Finalement, mettre à jour"), true).clicked() {
                            self.update_confirm = false;
                            self.update_pending = true;
                            self.run_fix(Some(setup::Item::Update));
                        }
                    });
                }
            });
    }

    pub(super) fn translate_modal(&mut self, ctx: &egui::Context) {
        let mut open = self.show_translate;
        egui::Window::new(theme::window_title(t("AUTRES LANGUES")))
            .open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(self.icons.image(ctx, "globe", I_L, ACCENT));
                    ui.label(RichText::new(t("Tu parles une autre langue ? La traduction se fait sur GitHub")).strong());
                });
                ui.add_space(GAP);
                if theme::icon_button(ui, &mut self.icons, "link", t("Ouvrir GitHub"), true).clicked() {
                    let _ = std::process::Command::new("xdg-open").arg("https://github.com/AnnoyedDev/everest-max-linux").spawn();
                }
            });
        self.show_translate = open;
    }

    pub(super) fn setup_modal(&mut self, ctx: &egui::Context) {
        if !self.show_setup {
            return;
        }
        theme::modal(ctx, t("CONFIGURATION INITIALE"), 580.0, |ui| {
                ui.label(t("Quelques éléments manquent pour que tout fonctionne. Je peux m'en occuper ; le mot de passe administrateur est demandé une seule fois, pour la règle udev."));
                ui.add_space(GAP);
                self.checklist(ui, ctx, false);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if self.setup_running {
                        ui.add(egui::Spinner::new().color(ACCENT));
                        ui.label(t("Configuration en cours…"));
                    } else {
                        if theme::icon_button(ui, &mut self.icons, "bolt", t("Tout configurer"), true).clicked() {
                            self.run_fix(None);
                        }
                        if ui.button(t("Plus tard")).clicked() {
                            self.show_setup = false;
                        }
                        theme::toggle(ui, &mut self.cfg.skip_setup, t("Ne plus demander"));
                    }
                });
            });
    }
}
