//! Fenêtre du prompteur : affichage du script et position de lecture.

use crate::asr;
use crate::deps;
use crate::glide::{self, Glide};
#[cfg(target_os = "macos")]
use crate::mac::Awake;
use crate::maj::Maj;
#[cfg(windows)]
use crate::veille::Awake;
use std::sync::Mutex;
use std::sync::mpsc::Receiver;
use crate::script::{self, Kind, Script};
use crate::tracker::Tracker;
use std::collections::VecDeque;
use eframe::egui::{
    self, Align2, CentralPanel, Color32, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Frame, Key, Modifiers, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
    ViewportCommand,
    emath::GuiRounding as _,
    epaint::{Mesh, RectShape, Vertex},
    text::{LayoutJob, TextFormat},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

// Couleurs
const BG: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x12);
const TEXT: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
const READ: Color32 = Color32::from_rgb(0x55, 0x55, 0x63);
const HEAD: Color32 = Color32::from_rgb(0xb4, 0x8c, 0xff);
const SCREEN: Color32 = Color32::from_rgb(0xe8, 0xa9, 0x4e);
const VOICE: Color32 = Color32::from_rgb(0xff, 0x7a, 0xa8);
const DIDA: Color32 = Color32::from_rgb(0xc0, 0x8f, 0xb0);
const NOTE: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x99);
/// Bandeau éclairci derrière la ligne en cours.
const LINE_BG: Color32 = Color32::from_rgb(0x23, 0x27, 0x38);
/// Pendant le suivi, on passe à la ligne suivante quand il ne reste que ce
/// nombre de mots : la reconnaissance a environ deux mots de retard.
const LINE_LEAD: usize = 2;
/// Force du grisé : texte déjà lu, texte à venir.
const READ_FADE: f32 = 0.6;
const AHEAD_FADE: f32 = 0.2;
/// Hauteur d'une ligne, en part de la taille des lettres.
const LINE_HEIGHT: f32 = 1.32;
/// Plus grand déplacement montré, en hauteurs de fenêtre : au-delà (changement de partie), le
/// texte défilerait trop vite pour l'œil.
const MAX_REACH: f32 = 1.5;
const MARKER: Color32 = Color32::from_rgb(0x3a, 0x7b, 0xff);

const DEFAULT_FONT: f32 = 46.0;

/// Ce qui ne se dit pas pareil sous Windows et sur Mac.
struct Words {
    open: &'static str,
    fullscreen: &'static str,
    help: &'static str,
    editor: &'static str,
}

const WORDS: Words = if cfg!(target_os = "macos") {
    Words {
        open: "Ouvrir un script… (⌘ O)",
        fullscreen: "Plein écran (⌃ ⌘ F)",
        help: "Flèches : mot / paragraphe · fn + flèches : partie · Clic : se placer · Défilement : regarder plus loin · ⌃ ⌘ F : plein écran",
        editor: "TextEdit (Format › Convertir au format Texte)",
    }
} else {
    Words {
        open: "Ouvrir un script… (Ctrl + O)",
        fullscreen: "Plein écran (F11)",
        help: "Flèches : mot / paragraphe · Pages : partie · Clic : se placer · Molette : regarder plus loin · F11 : plein écran",
        editor: "le Bloc-notes",
    }
};
const STORAGE_KEY: &str = "reglages";

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    font_size: f32,
    /// Largeur de la colonne de texte, en part de la fenêtre.
    column: f32,
    /// Hauteur de la ligne de lecture, en part de la fenêtre.
    reading_line: f32,
    /// Suivre aussi les répliques des autres voix (enregistrement à plusieurs).
    follow_other: bool,
    /// Noms des autres voix, reconnus en étiquette (`**[NOM]**`) en plus de « VOIX 2 ».
    voices: Vec<String>,
    last_file: Option<PathBuf>,
    /// Micro choisi (nom affiché par Windows) ; aucun = celui par défaut.
    mic: Option<String>,
    /// Dernière position (rang du mot) par fichier.
    positions: HashMap<String, usize>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font_size: DEFAULT_FONT,
            column: 0.8,
            reading_line: 0.33,
            follow_other: false,
            voices: Vec::new(),
            last_file: None,
            mic: None,
            positions: HashMap::new(),
        }
    }
}

struct Doc {
    path: PathBuf,
    script: Script,
    modified: Option<SystemTime>,
}

/// Bloc mis en page pour l'image en cours.
struct Placed {
    galley: Arc<egui::Galley>,
    /// Coin haut gauche du texte, en coordonnées du contenu.
    origin: Vec2,
    /// Zone cliquable du bloc (encart compris), en coordonnées du contenu.
    area: Rect,
}

pub struct App {
    settings: Settings,
    doc: Option<Doc>,
    /// Rang, dans `script.words`, du prochain mot à dire.
    pos: usize,
    scroll: f32,
    /// Défilement libre à la molette, jusqu'au prochain recalage.
    free_scroll: Option<f32>,
    /// Vitesse du défilement libre : le retour à la ligne de lecture repart de là.
    free_speed: Option<f32>,
    /// Mouvement du texte vers la ligne en cours.
    glide: Glide,
    /// Mouvement du bandeau dans le texte : le même que `glide` pendant la lecture, le bandeau
    /// reste donc immobile à l'écran et c'est le texte qui passe dessous.
    band: Glide,
    /// Changement de hauteur du bandeau, quand les lignes n'ont pas la même.
    band_height: Glide,
    /// Place et hauteur de la ligne en cours à l'image précédente.
    last_line: (f32, f32),
    /// Mise en page de l'image précédente. Quand elle change (fenêtre, taille des lettres,
    /// script), le texte reprend sa place sans mouvement.
    last_page: Option<[f32; 5]>,
    message: Option<String>,
    last_check: f64,
    fullscreen: bool,
    tracker: Option<Tracker>,
    /// Position telle que le suivi la connaît (pour repérer les recalages à la main).
    tracker_pos: usize,
    listener: Option<asr::Listener>,
    /// Suivi actif (sinon les mots entendus sont ignorés).
    following: bool,
    asr_status: String,
    heard: VecDeque<String>,
    mics: Vec<String>,
    /// Ce qu'il faut pour suivre la voix (premier lancement).
    deps: deps::Status,
    show_setup: bool,
    setup_job: Option<(Arc<Mutex<deps::Progress>>, Receiver<Result<(), String>>)>,
    setup_error: Option<String>,
    /// Fenêtre des noms des autres voix.
    show_voices: bool,
    voice_input: String,
    /// Un nom est en cours de saisie : les raccourcis du prompteur (Espace, flèches…) attendent.
    voice_typing: bool,
    /// Nouvelle version de Rotulus (recherche au démarrage, installation sur accord).
    maj: Maj,
    /// Écran maintenu allumé pendant le suivi.
    #[cfg(any(target_os = "macos", windows))]
    awake: Option<Awake>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, file: Option<PathBuf>) -> Self {
        install_fonts(&cc.egui_ctx);
        #[cfg(target_os = "macos")]
        crate::mac::french_menu();
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, STORAGE_KEY))
            .unwrap_or_default();
        let mut app = Self {
            settings,
            doc: None,
            pos: 0,
            scroll: 0.0,
            free_scroll: None,
            free_speed: None,
            glide: Glide::default(),
            band: Glide::default(),
            band_height: Glide::default(),
            last_line: (0.0, 0.0),
            last_page: None,
            message: None,
            last_check: 0.0,
            fullscreen: false,
            tracker: None,
            tracker_pos: 0,
            listener: None,
            following: false,
            asr_status: String::new(),
            heard: VecDeque::new(),
            mics: asr::input_names(),
            deps: deps::status(),
            show_setup: false,
            setup_job: None,
            setup_error: None,
            show_voices: false,
            voice_input: String::new(),
            voice_typing: false,
            maj: Maj::demarrer(&cc.egui_ctx),
            #[cfg(any(target_os = "macos", windows))]
            awake: None,
        };
        if let Some(path) = file.or_else(|| app.settings.last_file.clone()) {
            app.open(&cc.egui_ctx, &path);
        }
        // Premier lancement sur une machine équipée : proposer la préparation.
        app.show_setup = app.deps.gpu == deps::Gpu::Ok && !app.deps.ready();
        app
    }

    fn open(&mut self, ctx: &egui::Context, path: &Path) {
        self.remember_position();
        match load(path, &self.settings.voices) {
            Ok(doc) => {
                let key = path.to_string_lossy().to_string();
                let saved = self.settings.positions.get(&key).copied().unwrap_or(0);
                self.message = hidden(&doc.script.stats);
                self.pos = saved.min(doc.script.words.len());
                self.doc = Some(doc);
                self.settings.last_file = Some(path.to_path_buf());
                self.free_scroll = None;
                self.last_page = None;
                self.pos = self.snap(self.pos, 1);
                self.rebuild_tracker();
                let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                ctx.send_viewport_cmd(ViewportCommand::Title(format!("Rotulus · {name}")));
            }
            Err(e) => self.message = Some(format!("Impossible d'ouvrir {} : {e}", path.display())),
        }
    }

    /// Relit le fichier s'il a changé (modifié dans Obsidian pendant la lecture).
    fn reload_if_changed(&mut self) {
        let Some(doc) = &self.doc else { return };
        let modified = std::fs::metadata(&doc.path).and_then(|m| m.modified()).ok();
        if modified.is_some() && modified != doc.modified {
            if let Ok(new) = load(&doc.path, &self.settings.voices) {
                self.pos = self.pos.min(new.script.words.len());
                self.message = hidden(&new.script.stats);
                self.doc = Some(new);
                self.pos = self.snap(self.pos, 1);
                self.rebuild_tracker();
            }
        }
    }

    /// Relit le script après un changement des noms de voix, sans perdre la place : le rang des
    /// mots change quand une étiquette devient, ou cesse d'être, une autre voix.
    fn voices_changed(&mut self) {
        let Some(doc) = &self.doc else { return };
        let here = doc.script.words.get(self.pos).map(|w| (w.block, w.start));
        match load(&doc.path, &self.settings.voices) {
            Ok(new) => {
                let words = &new.script.words;
                self.pos = here
                    .and_then(|h| words.iter().position(|w| (w.block, w.start) >= h))
                    .unwrap_or(words.len());
                self.doc = Some(new);
                self.pos = self.snap(self.pos, 1);
                self.rebuild_tracker();
            }
            Err(e) => self.message = Some(format!("Impossible de relire le script : {e}")),
        }
    }

    /// Fenêtre des noms des autres voix : liste, ajout, retrait.
    fn voices_window(&mut self, ctx: &egui::Context) {
        self.voice_typing = false;
        if !self.show_voices {
            return;
        }
        // Étiquettes du script ouvert qui ne sont pas reconnues : un clic suffit pour les ajouter.
        let mut found: Vec<String> = Vec::new();
        for b in self.doc.iter().flat_map(|d| &d.script.blocks) {
            if let Kind::Note(label) = &b.kind {
                if !found.iter().any(|f| script::same_label(f, label)) {
                    found.extend(script::voice_name(label));
                }
            }
        }
        let mut open = true;
        let mut add: Option<String> = None;
        let mut remove: Option<usize> = None;
        egui::Window::new("Autres voix")
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.style_mut().override_font_id = Some(FontId::proportional(17.0));
                ui.label("Un paragraphe qui commence par l'un de ces noms, comme **[NOM]**, est lu par une autre personne : il s'affiche à part et le suivi ne l'attend pas.");
                ui.weak("« VOIX 2 », « VOIX 3 »… sont toujours reconnus. Les majuscules ne comptent pas.");
                ui.label("Dans le script :");
                ui.label("•  le nom se répète après chaque retour à la ligne de la réplique ;");
                ui.label("•  il s'écrit avec ses crochets et ses étoiles, **[NOM]** ;");
                ui.label("•  votre propre texte s'écrit sans nom, sinon le suivi ne l'attend pas.");
                ui.separator();
                for (i, name) in self.settings.voices.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("Retirer").clicked() {
                            remove = Some(i);
                        }
                        ui.colored_label(VOICE, name);
                    });
                }
                if self.settings.voices.is_empty() {
                    ui.weak("Aucun nom pour l'instant.");
                }
                ui.horizontal(|ui| {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.voice_input)
                            // Identifiant fixe : sinon il change avec la longueur de la liste, le curseur
                            // passe sur « Retirer » après un ajout, et Entrée retire un nom.
                            .id(egui::Id::unique("nom-de-voix"))
                            .hint_text("Nom d'une voix")
                            .desired_width(300.0),
                    );
                    self.voice_typing = field.has_focus();
                    let name = script::voice_name(&self.voice_input);
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let clicked = ui.add_enabled(name.is_some(), egui::Button::new("Ajouter")).clicked();
                    if (enter || clicked) && name.is_some() {
                        add = name;
                        self.voice_input.clear();
                        field.request_focus();
                    }
                });
                if !found.is_empty() {
                    ui.separator();
                    ui.label("Autres étiquettes de ce script :");
                    ui.horizontal_wrapped(|ui| {
                        for name in &found {
                            if ui.button(format!("Ajouter « {name} »")).clicked() {
                                add = Some(name.clone());
                            }
                        }
                    });
                }
            });
        let mut changed = false;
        if let Some(i) = remove {
            self.settings.voices.remove(i);
            changed = true;
        }
        if let Some(name) = add {
            if !self.settings.voices.iter().any(|v| script::same_label(v, &name)) {
                self.settings.voices.push(name);
                changed = true;
            }
        }
        if changed {
            self.voices_changed();
        }
        self.show_voices = open;
        self.voice_typing &= open;
    }

    fn rebuild_tracker(&mut self) {
        self.tracker = self.doc.as_ref().map(|d| {
            let follow_other = self.settings.follow_other;
            let words = &d.script.words;
            let mut t = Tracker::new(&d.script, |i| !words[i].other || follow_other);
            t.set_word(self.pos);
            t
        });
        self.tracker_pos = self.pos;
    }

    /// Démarre ou met en pause le suivi à la voix.
    fn toggle_following(&mut self, ctx: &egui::Context) {
        if self.following {
            self.pause();
            return;
        }
        if !self.deps.ready() {
            self.show_setup = true;
            return;
        }
        self.following = true;
        if self.listener.is_none() {
            let ctx = ctx.clone();
            self.listener = Some(asr::start(move || ctx.request_repaint()));
        }
        self.listen();
        if let Some(t) = &mut self.tracker {
            t.set_word(self.pos);
        }
    }

    fn start_setup(&mut self, ctx: &egui::Context) {
        let progress = Arc::new(Mutex::new(deps::Progress::default()));
        let (tx, rx) = std::sync::mpsc::channel();
        let (p, ctx) = (progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = deps::install(&p).map_err(|e| format!("{e:#}"));
            if let Err(e) = &r {
                asr::log(&format!("ERREUR (préparation) : {e}"));
            }
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.setup_error = None;
        self.setup_job = Some((progress, rx));
    }

    /// Fenêtre de préparation : ce qui manque pour suivre la voix, et son téléchargement.
    fn setup_window(&mut self, ctx: &egui::Context) {
        if let Some((_, rx)) = &self.setup_job {
            if let Ok(r) = rx.try_recv() {
                self.setup_job = None;
                self.deps = deps::status();
                match r {
                    Ok(()) if self.deps.ready() => {
                        self.show_setup = false;
                        self.asr_status = "Prêt : Espace pour suivre la voix".into();
                    }
                    Ok(()) => self.setup_error = Some("Il manque encore un élément : réessayez.".into()),
                    Err(e) => self.setup_error = Some(e),
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        if !self.show_setup {
            return;
        }
        let mut open = true;
        let mut start = false;
        let mut later = false;
        egui::Window::new("Préparer le suivi à la voix")
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.style_mut().override_font_id = Some(FontId::proportional(17.0));
                match &self.deps.gpu {
                    deps::Gpu::NoNvidia => {
                        ui.label("Le suivi à la voix demande une carte graphique NVIDIA, absente de cet ordinateur (ou sans son pilote).");
                        ui.label("Le prompteur reste utilisable à la main : flèches, clic sur un mot, molette.");
                        return;
                    }
                    deps::Gpu::OldCard(name, _) => {
                        ui.label(format!(
                            "Le suivi à la voix demande une carte NVIDIA RTX 30 ou plus récente ; celle-ci ({name}) est d'une génération plus ancienne."
                        ));
                        ui.label("Le prompteur reste utilisable à la main : flèches, clic sur un mot, molette.");
                        return;
                    }
                    deps::Gpu::OldDriver(v) => {
                        ui.label(format!(
                            "Le pilote de la carte NVIDIA est trop ancien (il gère CUDA {}.{}, il faut au moins 12.9).",
                            v / 1000,
                            v % 1000 / 10
                        ));
                        ui.label("Installez un pilote récent depuis le site de NVIDIA (ou l'application NVIDIA), puis relancez Rotulus.");
                        return;
                    }
                    deps::Gpu::Ok => {}
                }
                if let Some((progress, _)) = &self.setup_job {
                    let p = progress.lock().map(|p| p.clone()).unwrap_or_default();
                    ui.label(if p.step.is_empty() { "Connexion…".to_string() } else { p.step.clone() });
                    let f = if p.total > 0 { p.done as f32 / p.total as f32 } else { 0.0 };
                    ui.add(
                        egui::ProgressBar::new(f)
                            .desired_width(540.0)
                            .text(format!("{} sur {}", deps::human(p.done), deps::human(p.total))),
                    );
                    ui.weak("La préparation continue si cette fenêtre est fermée.");
                    return;
                }
                if self.deps.cuda_missing.is_empty() && self.deps.model_missing.is_empty() {
                    ui.label("Pour suivre la voix, Rotulus adapte une seule fois son modèle à ce Mac (quelques secondes, 1,2 Go sur le disque).");
                } else {
                    ui.label("Pour suivre la voix, Rotulus a besoin d'éléments téléchargés une seule fois :");
                }
                if !self.deps.cuda_missing.is_empty() {
                    ui.label(format!(
                        "•  les bibliothèques de calcul NVIDIA ({}, depuis le site de NVIDIA) ;",
                        deps::human(self.deps.cuda_bytes())
                    ));
                }
                if !self.deps.model_missing.is_empty() {
                    ui.label(format!(
                        "•  le modèle de reconnaissance vocale Kyutai ({}, depuis Hugging Face).",
                        deps::human(self.deps.model_bytes())
                    ));
                }
                ui.label("Ensuite, tout reste sur cet ordinateur : la reconnaissance fonctionne sans connexion et aucun son ne sort de la machine.");
                if let Some(e) = &self.setup_error {
                    ui.colored_label(VOICE, format!("Échec : {e}"));
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let total = self.deps.cuda_bytes() + self.deps.model_bytes();
                    let label = match total {
                        _ if self.setup_error.is_some() => "Réessayer".to_string(),
                        0 => "Préparer".to_string(),
                        _ => format!("Télécharger ({})", deps::human(total)),
                    };
                    if ui.add(egui::Button::new(egui::RichText::new(label).strong()).fill(Color32::from_rgb(0x1d, 0x48, 0x94))).clicked() {
                        start = true;
                    }
                    if ui.button("Plus tard").clicked() {
                        later = true;
                    }
                });
            });
        if start {
            self.start_setup(ctx);
        }
        if later || !open {
            self.show_setup = false;
        }
    }

    /// Ouvre le micro choisi.
    fn listen(&mut self) {
        if let Some(l) = &self.listener {
            self.asr_status = "Démarrage de l'écoute…".into();
            l.listen(self.settings.mic.clone());
        }
    }

    /// Arrête le suivi et ferme le micro. Le modèle reste chargé, pour reprendre sans attendre.
    fn pause(&mut self) {
        self.following = false;
        self.heard.clear();
        if let Some(l) = &self.listener {
            l.pause();
        }
    }

    fn poll_asr(&mut self) {
        let Some(l) = &self.listener else { return };
        let mut words = Vec::new();
        let mut failed = false;
        while let Ok(ev) = l.events.try_recv() {
            match ev {
                asr::Event::Status(m) => self.asr_status = m,
                asr::Event::Ready(m) => self.asr_status = format!("À l'écoute : {m}"),
                asr::Event::Word(w) => words.push(w),
                asr::Event::Paused => self.asr_status = "En pause, micro fermé".into(),
                asr::Event::Mic(e) => {
                    self.asr_status = format!("Micro indisponible : {e}");
                    self.following = false;
                }
                asr::Event::Error(e) => {
                    self.asr_status = format!("Écoute arrêtée : {e}");
                    failed = true;
                }
            }
        }
        if failed {
            self.listener = None;
            self.following = false;
        }
        // Derniers mots d'avant la pause : trop tard.
        if !self.following {
            return;
        }
        for w in words {
            self.heard.push_back(w.clone());
            if self.heard.len() > 8 {
                self.heard.pop_front();
            }
            if let Some(t) = &mut self.tracker {
                t.hear(&w);
                let p = t.word();
                if p != self.pos {
                    self.pos = p;
                    self.tracker_pos = p;
                    self.free_scroll = None;
                }
            }
        }

    }

    fn remember_position(&mut self) {
        if let Some(doc) = &self.doc {
            let key = doc.path.to_string_lossy().to_string();
            self.settings.positions.insert(key, self.pos);
        }
    }

    fn pick_file(&mut self, ctx: &egui::Context) {
        let mut dialog = rfd::FileDialog::new().add_filter("Scripts (.md, .txt)", &["md", "markdown", "txt"]);
        // Dossier du dernier script ; au premier lancement, celui que propose le système.
        if let Some(dir) = self.settings.last_file.as_ref().and_then(|p| p.parent()).filter(|d| d.exists()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            self.open(ctx, &path);
        }
    }

    /// Enregistre le script d'exemple là où la personne le choisit, puis l'ouvre. Un `.txt` : un
    /// double-clic l'ouvre dans le Bloc-notes ou TextEdit, alors qu'un `.md` n'a souvent aucun logiciel attitré.
    fn create_example(&mut self, ctx: &egui::Context) {
        let dialog = rfd::FileDialog::new()
            .set_title("Enregistrer le script d'exemple")
            .add_filter("Fichier texte (.txt)", &["txt"])
            .add_filter("Markdown (.md)", &["md"])
            .set_file_name("Mon premier script.txt");
        if let Some(path) = dialog.save_file() {
            self.write_example(ctx, &path);
        }
    }

    fn write_example(&mut self, ctx: &egui::Context, path: &Path) {
        // Fins de ligne du système, quelles que soient celles du dépôt.
        let mut text = script::EXAMPLE.replace("\r\n", "\n");
        if cfg!(windows) {
            text = text.replace('\n', "\r\n");
        }
        match std::fs::write(path, text) {
            Ok(()) => self.open(ctx, path),
            Err(e) => self.message = Some(format!("Impossible d'enregistrer {} : {e}", path.display())),
        }
    }

    fn tracked(&self, i: usize) -> bool {
        self.doc
            .as_ref()
            .and_then(|d| d.script.words.get(i))
            .is_some_and(|w| !w.other || self.settings.follow_other)
    }

    fn word_count(&self) -> usize {
        self.doc.as_ref().map_or(0, |d| d.script.words.len())
    }

    /// Premier mot suivi à partir de `i`, dans le sens `dir` (+1 ou -1).
    fn snap(&self, mut i: usize, dir: i32) -> usize {
        let n = self.word_count();
        loop {
            if i >= n {
                return if dir > 0 { n } else { self.snap(n.saturating_sub(1), -1).min(n) };
            }
            if self.tracked(i) {
                return i;
            }
            if dir < 0 {
                if i == 0 {
                    return self.snap(0, 1);
                }
                i -= 1;
            } else {
                i += 1;
            }
        }
    }

    fn step_words(&mut self, k: i32) {
        let mut p = self.pos;
        for _ in 0..k.unsigned_abs() {
            p = if k > 0 { self.snap(p + 1, 1) } else if p == 0 { 0 } else { self.snap(p - 1, -1) };
        }
        self.pos = p;
    }

    /// Début du paragraphe suivant (+1), ou du paragraphe en cours / précédent (-1).
    fn step_block(&mut self, dir: i32) {
        let Some(doc) = &self.doc else { return };
        let words = &doc.script.words;
        let cur_block = words.get(self.pos).map_or(usize::MAX, |w| w.block);
        let starts: Vec<usize> = (0..words.len())
            .filter(|&i| self.tracked(i) && (i == 0 || words[i - 1].block != words[i].block))
            .collect();
        let target = if dir > 0 {
            starts.iter().copied().find(|&i| words[i].block > cur_block)
        } else {
            starts.iter().copied().rev().find(|&i| i < self.pos)
        };
        self.pos = target.unwrap_or(if dir > 0 { words.len() } else { 0 });
        self.pos = self.snap(self.pos, 1);
    }

    /// Début de la partie suivante (+1), ou de la partie en cours / précédente (-1).
    fn step_heading(&mut self, dir: i32) {
        let Some(doc) = &self.doc else { return };
        let words = &doc.script.words;
        let n = words.len();
        let cur_block = words.get(self.pos).map_or(usize::MAX, |w| w.block);
        let first_after = |h: usize| (0..n).find(|&i| words[i].block > h && self.tracked(i));
        let headings: Vec<usize> = doc
            .script
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| matches!(b.kind, Kind::Heading(_)))
            .map(|(i, _)| i)
            .collect();
        self.pos = if dir > 0 {
            headings.iter().find(|&&h| h > cur_block).and_then(|&h| first_after(h)).unwrap_or(n)
        } else {
            headings.iter().rev().filter_map(|&h| first_after(h)).find(|&i| i < self.pos).unwrap_or(0)
        };
        self.pos = self.snap(self.pos, 1);
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        const KEYS: &[(Modifiers, Key, &str)] = &[
            (Modifiers::NONE, Key::ArrowRight, "w+"),
            (Modifiers::NONE, Key::ArrowLeft, "w-"),
            (Modifiers::COMMAND, Key::ArrowRight, "w+5"),
            (Modifiers::COMMAND, Key::ArrowLeft, "w-5"),
            (Modifiers::NONE, Key::ArrowDown, "b+"),
            (Modifiers::NONE, Key::ArrowUp, "b-"),
            (Modifiers::NONE, Key::PageDown, "h+"),
            (Modifiers::NONE, Key::PageUp, "h-"),
            (Modifiers::NONE, Key::Home, "home"),
            (Modifiers::COMMAND, Key::Home, "home"),
            (Modifiers::NONE, Key::End, "end"),
            (Modifiers::COMMAND, Key::End, "end"),
            (Modifiers::COMMAND, Key::Plus, "f+"),
            (Modifiers::COMMAND, Key::Equals, "f+"),
            (Modifiers::COMMAND, Key::Minus, "f-"),
            (Modifiers::COMMAND, Key::Num0, "f0"),
            (Modifiers::COMMAND, Key::O, "open"),
            (Modifiers::NONE, Key::F5, "reload"),
            (Modifiers::NONE, Key::F11, "full"),
            (Modifiers::NONE, Key::Escape, "esc"),
            (Modifiers::NONE, Key::Space, "listen"),
        ];
        // Les raccourcis habituels du Mac, en plus.
        const MAC_KEYS: &[(Modifiers, Key, &str)] =
            &[(Modifiers::COMMAND.plus(Modifiers::CTRL), Key::F, "full"), (Modifiers::COMMAND, Key::W, "close")];
        let actions: Vec<&str> = ctx.input_mut(|i| {
            let mac = if cfg!(target_os = "macos") { MAC_KEYS } else { &[] };
            mac.iter().chain(KEYS).filter(|(m, k, _)| i.consume_key(*m, *k)).map(|(_, _, a)| *a).collect()
        });
        for a in actions {
            match a {
                "w+" => self.step_words(1),
                "w-" => self.step_words(-1),
                "w+5" => self.step_words(5),
                "w-5" => self.step_words(-5),
                "b+" => self.step_block(1),
                "b-" => self.step_block(-1),
                "h+" => self.step_heading(1),
                "h-" => self.step_heading(-1),
                "home" => self.pos = self.snap(0, 1),
                "end" => self.pos = self.word_count(),
                "f+" => self.zoom(1.1),
                "f-" => self.zoom(1.0 / 1.1),
                "f0" => self.settings.font_size = DEFAULT_FONT,
                "open" => self.pick_file(ctx),
                "reload" => {
                    if let Some(path) = self.doc.as_ref().map(|d| d.path.clone()) {
                        self.open(ctx, &path);
                    }
                }
                "full" => self.set_fullscreen(ctx, !self.fullscreen),
                "esc" if self.fullscreen => self.set_fullscreen(ctx, false),
                "close" => ctx.send_viewport_cmd(ViewportCommand::Close),
                "listen" => self.toggle_following(ctx),
                _ => {}
            }
            if !a.starts_with('f') && a != "esc" && a != "listen" {
                self.free_scroll = None;
            }
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
    }

    fn zoom(&mut self, factor: f32) {
        self.settings.font_size = (self.settings.font_size * factor).clamp(18.0, 140.0);
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let label = if self.following { "Mettre en pause (Espace)" } else { "Suivre ma voix (Espace)" };
            let fill = if self.following {
                Color32::from_rgb(0x1d, 0x48, 0x94)
            } else {
                ui.visuals().widgets.inactive.weak_bg_fill
            };
            if ui.add(egui::Button::new(egui::RichText::new(label).strong()).fill(fill)).clicked() {
                self.toggle_following(ui.ctx());
            }
            let current = self.settings.mic.clone().unwrap_or_else(|| "Micro par défaut".into());
            let mut chosen: Option<Option<String>> = None;
            egui::ComboBox::from_id_salt("micro").selected_text(current).width(220.0).show_ui(ui, |ui| {
                if ui.selectable_label(self.settings.mic.is_none(), "Micro par défaut").clicked() {
                    chosen = Some(None);
                }
                for m in &self.mics {
                    if ui.selectable_label(self.settings.mic.as_deref() == Some(m.as_str()), m).clicked() {
                        chosen = Some(Some(m.clone()));
                    }
                }
            });
            if let Some(c) = chosen {
                if c != self.settings.mic {
                    self.settings.mic = c;
                    if self.following {
                        self.listen();
                    }
                }
            }
            // Vide en pause, mais toujours là : la barre ne se décale pas.
            if let Some(l) = &self.listener {
                let level = if self.following { l.level.lock().map(|v| *v).unwrap_or(0.0) } else { 0.0 };
                let (r, _) = ui.allocate_exact_size(Vec2::new(60.0, 10.0), Sense::hover());
                ui.painter().rect_filled(r, 3.0, Color32::from_gray(40));
                let mut f = r;
                f.set_width(r.width() * level.clamp(0.0, 1.0).sqrt());
                let c = if level > 0.9 { VOICE } else { Color32::from_rgb(0x3a, 0xb0, 0x6a) };
                ui.painter().rect_filled(f, 3.0, c);
            }
            ui.separator();
            if ui.button("Ouvrir un script…").clicked() {
                self.pick_file(ui.ctx());
            }
            if let Some(doc) = &self.doc {
                let name = doc.path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                ui.label(egui::RichText::new(name).strong());
            }
            ui.separator();
            ui.label("Texte");
            if ui.button("Plus petit").clicked() {
                self.zoom(1.0 / 1.1);
            }
            if ui.button("Plus grand").clicked() {
                self.zoom(1.1);
            }
            ui.separator();
            ui.label("Largeur");
            ui.add(egui::Slider::new(&mut self.settings.column, 0.4..=1.0).show_value(false));
            ui.label("Ligne de lecture");
            ui.add(egui::Slider::new(&mut self.settings.reading_line, 0.15..=0.6).show_value(false));
            ui.separator();
            if ui
                .checkbox(&mut self.settings.follow_other, "Suivre aussi les autres voix")
                .changed()
            {
                self.pos = self.snap(self.pos, 1);
                self.rebuild_tracker();
            }
            if ui.button("Noms des voix…").clicked() {
                self.show_voices = !self.show_voices;
            }
            ui.separator();
            if ui.button(WORDS.fullscreen).clicked() {
                self.set_fullscreen(ui.ctx(), true);
            }
            if ui.button("Rechercher une mise à jour").clicked() {
                self.maj.rechercher(ui.ctx());
            }
            // Seulement si elle tient sur la ligne : dans une petite fenêtre, la recherche la donne aussi.
            let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
            let font = egui::TextStyle::Body.resolve(ui.style());
            let largeur = ui.painter().layout_no_wrap(version.into(), font, NOTE).size().x;
            if ui.available_size_before_wrap().x >= largeur {
                ui.weak(version);
            }
        });
    }

    fn status(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let n = self.word_count();
            if let Some(doc) = &self.doc {
                let part = doc
                    .script
                    .words
                    .get(self.pos.min(n.saturating_sub(1)))
                    .and_then(|w| {
                        doc.script.blocks[..=w.block]
                            .iter()
                            .rev()
                            .find(|b| matches!(b.kind, Kind::Heading(_)))
                    })
                    .map(|b| b.text())
                    .unwrap_or_default();
                let pct = if n == 0 { 0 } else { self.pos * 100 / n };
                ui.label(format!("{part} · mot {} sur {n} · {pct} %", self.pos.min(n)));
            }
            if !self.asr_status.is_empty() {
                ui.separator();
                ui.label(&self.asr_status);
            }
            if !self.heard.is_empty() {
                ui.separator();
                let h: Vec<&str> = self.heard.iter().map(String::as_str).collect();
                ui.weak(format!("Entendu : {}", h.join(" ")));
            }
            if let Some(m) = &self.message {
                ui.separator();
                ui.label(m);
            }
            // Rappel des commandes, seulement s'il tient à côté du reste.
            let font = egui::TextStyle::Body.resolve(ui.style());
            let largeur = ui.painter().layout_no_wrap(WORDS.help.into(), font, NOTE).size().x;
            if ui.available_width() > largeur + 16.0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.weak(WORDS.help));
            }
        });
    }

    /// Met en page tout le script (les mises en page sont mises en cache par egui).
    fn layout(&self, ui: &Ui, width: f32) -> (Vec<Placed>, f32) {
        let Some(doc) = &self.doc else { return (Vec::new(), 0.0) };
        let s = &doc.script;
        let base = self.settings.font_size;
        let painter = ui.painter();
        let ppp = ui.pixels_per_point();

        let mut placed = Vec::with_capacity(s.blocks.len());
        let mut y = 0.0;
        for (bi, block) in s.blocks.iter().enumerate() {
            let (size, color, family_bold) = match &block.kind {
                Kind::Heading(l) => (base * if *l <= 1 { 1.0 } else { 0.85 }, HEAD, true),
                Kind::Text => (base, TEXT, false),
                Kind::Voice(_) => (base * 0.78, VOICE, false),
                Kind::Screen => (base * 0.52, SCREEN, false),
                Kind::Note(_) => (base * 0.52, NOTE, false),
            };
            let gap = match block.kind {
                Kind::Heading(_) if bi > 0 => base * 1.3,
                _ if bi == 0 => 0.0,
                _ => base * 0.5,
            };
            y += gap;

            let (indent, pad, label) = match &block.kind {
                Kind::Screen => (0.0, base * 0.35, Some(("À L’ÉCRAN".to_string(), SCREEN))),
                Kind::Voice(v) => (base * 0.7, 0.0, Some((v.clone(), VOICE))),
                Kind::Note(n) => (base * 0.7, 0.0, Some((n.to_uppercase(), NOTE))),
                _ => (0.0, 0.0, None),
            };
            let top = y;
            y += pad;
            if label.is_some() {
                y += base * 0.42;
            }
            let wrap = (width - indent - 2.0 * pad).max(50.0);

            let mut job = LayoutJob { wrap: egui::text::TextWrapping::wrap_at_width(wrap), ..Default::default() };
            job.halign = egui::Align::LEFT;
            for sp in &block.spans {
                let fam = match (sp.bold || family_bold, sp.italic) {
                    (true, true) => "bi",
                    (true, false) => "b",
                    (false, true) => "i",
                    _ => "r",
                };
                let (sz, color) = if sp.dida { (size * 0.62, DIDA) } else { (size, color) };
                job.append(
                    &sp.text,
                    0.0,
                    TextFormat {
                        font_id: FontId::new(sz, FontFamily::Name(fam.into())),
                        color,
                        line_height: Some(sz * LINE_HEIGHT),
                        ..Default::default()
                    },
                );
            }
            let galley = painter.layout_job(job);
            // Sur les pixels de l'écran : le texte est net dès qu'il est posé.
            let origin = Vec2::new(indent + pad, y).round_to_pixels(ppp);
            y += galley.size().y + pad;
            let area = Rect::from_min_max(Pos2::new(0.0, top), Pos2::new(width, y));
            placed.push(Placed { galley, origin, area });
            let _ = label;
        }
        (placed, y)
    }

    /// Ligne en cours : (bloc, rang de la ligne dans le bloc).
    fn reading_row(&self, placed: &[Placed]) -> Option<(usize, usize)> {
        let words = &self.doc.as_ref()?.script.words;
        let w = words.get(self.pos)?;
        let (row, end) = row_of(&placed[w.block].galley, w.start);
        if self.following {
            // Mots qui restent sur cette ligne, à partir du mot attendu.
            let left = words[self.pos..].iter().take_while(|x| x.block == w.block && x.start < end).count();
            if left <= LINE_LEAD {
                if let Some(nw) = words.get(self.snap(self.pos + left, 1)) {
                    return Some((nw.block, row_of(&placed[nw.block].galley, nw.start).0));
                }
            }
        }
        Some((w.block, row))
    }

    /// Aucun script ouvert : ouvrir, ou partir de l'exemple.
    fn welcome(&mut self, ui: &mut Ui, full: Rect) {
        let width = (full.width() - 40.0).min(620.0);
        let top = (full.center().y - 130.0).max(full.top() + 16.0);
        let area = Rect::from_min_max(Pos2::new(full.center().x - width / 2.0, top), Pos2::new(full.center().x + width / 2.0, full.bottom()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                let size = Vec2::new(300.0, 38.0);
                let text = |s: &str| egui::RichText::new(s).size(17.0);
                ui.label(egui::RichText::new("Glisser un script dans cette fenêtre, ou commencer ici").size(22.0).color(TEXT));
                ui.add_space(4.0);
                let open = egui::Button::new(text(WORDS.open).strong()).fill(Color32::from_rgb(0x1d, 0x48, 0x94));
                if ui.add_sized(size, open).clicked() {
                    self.pick_file(ui.ctx());
                }
                if ui.add_sized(size, egui::Button::new(text("Créer un script d'exemple…"))).clicked() {
                    self.create_example(ui.ctx());
                }
                ui.add_space(4.0);
                ui.label(text(&format!("Un script est un simple fichier texte (.txt ou .md), écrit avec {} ou un autre logiciel. L'exemple montre les signes que Rotulus reconnaît, et se modifie comme n'importe quel texte.", WORDS.editor)).color(NOTE));
            });
        });
    }

    fn reader(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let response = ui.interact(full, ui.scope_id().with("lecture"), Sense::click());
        let painter = ui.painter_at(full);
        painter.rect_filled(full, 0.0, BG);

        if self.doc.is_none() {
            self.welcome(ui, full);
            return;
        }

        let ppp = ui.pixels_per_point();
        let base = self.settings.font_size;
        let width = (full.width() * self.settings.column).min(full.width() - 2.0 * base).max(200.0).round_to_pixels(ppp);
        let left = (full.center().x - width / 2.0).round_to_pixels(ppp);
        let (placed, total) = self.layout(ui, width);

        // Position voulue : la ligne en cours sur la ligne de lecture, sur les pixels de l'écran.
        let line_y = full.height() * self.settings.reading_line;
        let sharp = |scroll: f32| full.top() - (full.top() - scroll).round_to_pixels(ppp);
        let (target, height) = match self.reading_row(&placed) {
            Some((b, ri)) => {
                let p = &placed[b];
                let row = p.galley.rows[ri].rect();
                (sharp(p.origin.y + row.center().y - line_y), row.height())
            }
            None => (sharp(total - line_y + base), 0.0),
        };

        // Changement de ligne : le texte et le bandeau partent ensemble.
        let reach = MAX_REACH * full.height();
        let page = Some([width, base, line_y, total, ppp]);
        let same_page = std::mem::replace(&mut self.last_page, page) == page;
        let last = std::mem::replace(&mut self.last_line, (target, height));
        let free_speed = self.free_speed.take();
        let delta = last.0 - target;
        if same_page && last != (target, height) {
            let time = glide::time(self.band.gap() + delta, base * LINE_HEIGHT);
            shift(&mut self.band, delta, time, reach);
            self.band_height.push(last.1 - height, time);
            if free_speed.is_none() {
                shift(&mut self.glide, delta, time, reach);
            }
        }

        // Molette : regarder ailleurs sans perdre sa place.
        let (wheel, zoom, dt) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.stable_dt));
        // Une image en retard ralentit le mouvement au lieu de le faire sauter.
        let dt = dt.min(1.0 / 30.0);
        if zoom != 1.0 {
            self.zoom(zoom);
        } else if wheel != 0.0 && response.hovered() {
            let from = self.free_scroll.unwrap_or(self.scroll);
            self.free_scroll = Some((from - wheel).clamp(-line_y, total));
        }
        self.band.advance(dt);
        self.band_height.advance(dt);
        if let Some(goal) = self.free_scroll.map(sharp) {
            self.glide.stop();
            let step = (goal - self.scroll) * (1.0 - (-dt * 10.0).exp());
            self.free_speed = Some(if dt > 0.0 { step / dt } else { 0.0 });
            self.scroll = if (goal - self.scroll).abs() > 0.1 { self.scroll + step } else { goal };
            if self.scroll != goal {
                ui.ctx().request_repaint();
            }
        } else {
            if let Some(speed) = free_speed.filter(|_| same_page) {
                // Fin du défilement libre : retour à la ligne de lecture.
                let gap = self.scroll - target;
                let speed = if gap.abs() > reach { 0.0 } else { speed };
                self.glide.start(gap.clamp(-reach, reach), speed, glide::time(gap, base * LINE_HEIGHT));
            }
            self.glide.advance(dt);
            self.scroll = target + self.glide.gap();
        }
        if self.glide.moving() || self.band.moving() || self.band_height.moving() {
            ui.ctx().request_repaint();
        }

        let offset = Vec2::new(left, full.top() - self.scroll);
        let doc = self.doc.as_ref().unwrap();
        let view = full.translate(-offset);
        let blocks = &doc.script.blocks;
        // Bandeau de la ligne en cours, sur toute la largeur de la colonne.
        let height = height + self.band_height.gap();
        let middle = target + line_y + self.band.gap();
        if height > 0.5 {
            // Écart à la ligne de lecture : nul pendant la lecture, le bandeau ne tremble pas.
            let y = full.top() + line_y + (target - self.scroll + self.band.gap());
            let band = Rect::from_x_y_ranges(left - base * 0.35..=left + width + base * 0.35, y - height * 0.545..=y + height * 0.545);
            painter.add(RectShape::filled(band, CornerRadius::same((base * 0.18) as u8), LINE_BG).with_round_to_pixels(false));
        }
        let mut ink = Ink::new(ui.ctx());
        for (bi, p) in placed.iter().enumerate() {
            if p.area.max.y < view.min.y || p.area.min.y > view.max.y {
                continue;
            }
            let area = p.area.translate(offset);
            // Encarts et répliques : grisés à mesure que le bandeau les quitte.
            let left_behind = ((middle - height / 2.0 - p.area.max.y) / height.max(1.0) + 1.0).clamp(0.0, 1.0);
            let faded = READ_FADE * left_behind;
            let label = |text: String, color: Color32| {
                painter.layout_no_wrap(text, FontId::new(base * 0.3, FontFamily::Name("b".into())), color)
            };
            match &blocks[bi].kind {
                Kind::Screen => {
                    let c = fade(SCREEN, faded);
                    let frame = RectShape::new(
                        area,
                        CornerRadius::same((base * 0.2) as u8),
                        c.gamma_multiply(0.08),
                        Stroke::new(1.5, c.gamma_multiply(0.5)),
                        StrokeKind::Inside,
                    );
                    painter.add(frame.with_round_to_pixels(false));
                    let at = (p.area.min.to_vec2() + Vec2::new(base * 0.35, base * 0.3)).round_to_pixels(ppp);
                    ink.text(&label("À L’ÉCRAN".into(), SCREEN), at + offset, 1.0 - faded);
                }
                Kind::Voice(v) | Kind::Note(v) => {
                    let color = if matches!(blocks[bi].kind, Kind::Voice(_)) { VOICE } else { NOTE };
                    let c = fade(color, faded);
                    let bar = Rect::from_min_max(
                        area.left_top() + Vec2::new(base * 0.2 - 1.5, base * 0.1),
                        area.left_bottom() + Vec2::new(base * 0.2 + 1.5, 0.0),
                    );
                    painter.add(RectShape::filled(bar, CornerRadius::ZERO, c.gamma_multiply(0.7)).with_round_to_pixels(false));
                    let at = (p.area.min.to_vec2() + Vec2::new(base * 0.7, base * 0.05)).round_to_pixels(ppp);
                    ink.text(&label(v.to_uppercase(), color), at + offset, 1.0 - faded);
                }
                _ => {}
            }
            // Les titres ne se lisent pas à voix haute : jamais grisés.
            let read = if matches!(blocks[bi].kind, Kind::Heading(_)) { 0.0 } else { READ_FADE };
            for row in &p.galley.rows {
                let place = row.rect().translate(p.origin);
                if place.max.y < view.min.y || place.min.y > view.max.y {
                    continue;
                }
                // Chaque ligne s'éclaire et se grise selon la part que le bandeau en couvre.
                let covered = (place.max.y.min(middle + height / 2.0) - place.min.y.max(middle - height / 2.0)).max(0.0);
                let lit = (covered / place.height().min(height).max(1.0)).min(1.0);
                let lit = lit * lit * (3.0 - 2.0 * lit);
                let faded = if place.center().y < middle { read } else { AHEAD_FADE };
                ink.row(row, p.origin + offset, 1.0 - faded * (1.0 - lit));
            }
        }
        painter.add(ink.mesh);

        // Repère de la ligne de lecture.
        let my = full.top() + line_y;
        let mx = left - base * 0.9;
        let s = base * 0.22;
        painter.add(egui::Shape::convex_polygon(
            vec![Pos2::new(mx, my - s), Pos2::new(mx + s * 1.2, my), Pos2::new(mx, my + s)],
            if self.free_scroll.is_some() { READ } else { MARKER },
            Stroke::NONE,
        ));

        // Clic : se placer sur ce mot.
        if response.clicked() {
            if let Some(pt) = response.interact_pointer_pos() {
                let c = pt.to_vec2() - offset;
                if let Some((bi, p)) = placed.iter().enumerate().find(|(_, p)| p.area.contains(c.to_pos2())) {
                    let ch = p.galley.cursor_from_pos(c - p.origin).index.0;
                    let words = &doc.script.words;
                    let hit = words
                        .iter()
                        .position(|w| w.block == bi && ch < w.end)
                        .or_else(|| words.iter().position(|w| w.block > bi));
                    self.pos = self.snap(hit.unwrap_or(words.len()), 1);
                    self.free_scroll = None;
                }
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Fichier glissé dans la fenêtre.
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| { let p = f.path(); (!p.as_os_str().is_empty()).then(|| p.to_path_buf()) })) {
            self.open(&ctx, &path);
        }
        let now = ctx.input(|i| i.time);
        if now - self.last_check > 1.0 {
            self.last_check = now;
            self.reload_if_changed();
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));

        self.poll_asr();
        self.maj.suivre();
        #[cfg(any(target_os = "macos", windows))]
        if self.following != self.awake.is_some() {
            self.awake = self.following.then(Awake::new);
        }
        if !self.voice_typing {
            self.handle_keys(&ctx);
        }
        self.fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(self.fullscreen));

        if !self.fullscreen {
            egui::Panel::top("barre").show(ui, |ui| {
                ui.add_space(4.0);
                self.toolbar(ui);
                ui.add_space(4.0);
            });
            egui::Panel::bottom("etat").show(ui, |ui| {
                ui.add_space(2.0);
                if self.maj.visible() {
                    self.maj.ligne(ui);
                    ui.separator();
                }
                self.status(ui);
                ui.add_space(2.0);
            });
        }
        // Avant le texte : une lettre nouvelle peut agrandir l'image des polices, dont `Ink` lit la taille.
        self.setup_window(&ctx);
        self.voices_window(&ctx);
        CentralPanel::no_frame().frame(Frame::NONE.fill(BG)).show(ui, |ui| self.reader(ui));

        // Recalage à la main (clavier, clic) : le suivi repart de là.
        if self.pos != self.tracker_pos {
            if let Some(t) = &mut self.tracker {
                t.set_word(self.pos);
            }
            self.tracker_pos = self.pos;
        }
        if self.following {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.remember_position();
        eframe::set_value(storage, STORAGE_KEY, &self.settings);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.maj.a_la_fermeture();
    }
}

fn load(path: &Path, voices: &[String]) -> std::io::Result<Doc> {
    let src = script::read(path)?;
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    Ok(Doc { path: path.to_path_buf(), script: script::parse(&src, voices), modified })
}

/// Ce que le tri du script a retiré, pour la barre du bas.
fn hidden(st: &script::Stats) -> Option<String> {
    let mut parts = Vec::new();
    if st.comments > 0 {
        parts.push(format!("{} commentaire{}", st.comments, if st.comments > 1 { "s" } else { "" }));
    }
    if st.callouts > 0 {
        parts.push(format!("{} encadré{}", st.callouts, if st.callouts > 1 { "s" } else { "" }));
    }
    if st.rest_cut {
        parts.push("tout ce qui suit la ligne « --- »".into());
    } else if st.sources_cut {
        parts.push("les sources".into());
    }
    let word = if parts.len() == 1 && st.rest_cut { "Masqué" } else { "Masqués" };
    (!parts.is_empty()).then(|| format!("{word} : {}", parts.join(", ")))
}

/// Ligne d'une mise en page qui contient le caractère `ch` : (rang, fin de la ligne).
fn row_of(g: &egui::Galley, ch: usize) -> (usize, usize) {
    let mut start = 0;
    for (i, r) in g.rows.iter().enumerate() {
        let end = start + r.char_count_including_newline().0;
        if ch < end || i + 1 == g.rows.len() {
            return (i, end);
        }
        start = end;
    }
    (0, 0)
}

/// Rapproche une couleur du fond (`f` = 0 : intacte, 1 : fond).
fn fade(c: Color32, f: f32) -> Color32 {
    let [r, g, b, _] = c.to_array();
    let [br, bg, bb, _] = BG.to_array();
    let mix = |v: u8, bgv: u8| (v as f32 * (1.0 - f) + bgv as f32 * f) as u8;
    Color32::from_rgb(mix(r, br), mix(g, bg), mix(b, bb))
}

/// Décale un mouvement, sans montrer plus de `reach`.
fn shift(glide: &mut Glide, delta: f32, time: f32, reach: f32) {
    let gap = glide.gap() + delta;
    if gap.abs() > reach {
        glide.start(reach.copysign(gap), 0.0, time);
    } else {
        glide.push(delta, time);
    }
}

/// Texte posé à sa place exacte. egui l'arrondit au pixel : un mouvement lent avancerait par crans.
struct Ink {
    mesh: Mesh,
    /// Taille d'un pixel de l'image des polices.
    texel: Vec2,
    /// Un demi-pixel de l'écran.
    half: f32,
}

impl Ink {
    fn new(ctx: &egui::Context) -> Self {
        let [w, h] = ctx.fonts(|f| f.font_image_size());
        Self {
            mesh: Mesh::default(),
            texel: Vec2::new(1.0 / w as f32, 1.0 / h as f32),
            half: 0.5 / ctx.pixels_per_point(),
        }
    }

    fn text(&mut self, galley: &egui::Galley, at: Vec2, opacity: f32) {
        for row in &galley.rows {
            self.row(row, at, opacity);
        }
    }

    /// Ajoute une ligne de texte, plus ou moins fondue dans le décor.
    fn row(&mut self, row: &egui::epaint::text::PlacedRow, at: Vec2, opacity: f32) {
        let at = at + row.pos.to_vec2();
        let first = self.mesh.vertices.len();
        let source = &row.visuals.mesh;
        self.mesh.indices.extend(source.indices.iter().map(|i| i + first as u32));
        self.mesh.vertices.extend(source.vertices.iter().map(|v| Vertex {
            pos: v.pos + at,
            uv: (v.uv.to_vec2() * self.texel).to_pos2(),
            color: v.color.gamma_multiply(opacity),
        }));
        // Entre deux pixels, le bord d'une lettre déborde d'un demi-pixel en haut et en bas.
        // Quatre coins par lettre : les deux du haut, puis les deux du bas.
        let (half, texel) = (self.half, 0.5 * self.texel.y);
        let letters = row.visuals.glyph_vertex_range.clone();
        for corner in (first + letters.start..first + letters.end).step_by(4) {
            for v in &mut self.mesh.vertices[corner + 2..corner + 4] {
                v.pos.y += half;
                v.uv.y += texel;
            }
            if self.mesh.vertices[corner].uv.y > texel {
                for v in &mut self.mesh.vertices[corner..corner + 2] {
                    v.pos.y -= half;
                    v.uv.y -= texel;
                }
                continue;
            }
            // Lettre collée au bord de l'image des polices : au-delà, la carte graphique répéterait
            // sa première rangée de pixels. Son bord est fondu à part, par la couleur.
            let strip = self.mesh.vertices.len() as u32;
            for i in corner..corner + 2 {
                let mut inside = self.mesh.vertices[i];
                let top = inside.pos.y;
                inside.pos.y = top + half;
                inside.uv.y += texel;
                let outside = Vertex { pos: Pos2::new(inside.pos.x, top - half), color: Color32::TRANSPARENT, ..inside };
                self.mesh.vertices[i] = inside;
                self.mesh.vertices.extend([outside, inside]);
            }
            self.mesh.indices.extend([0, 1, 2, 2, 1, 3].map(|i| strip + i));
        }
    }
}

/// Polices : celle du système, San Francisco (normal, gras, italique), avec repli sur celles
/// d'egui pour les symboles absents. Un seul fichier contient toutes les graisses.
#[cfg(target_os = "macos")]
fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let fallback = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // Le texte du script est grand (dessin « Display », 28) ; celui des barres, petit (17).
    let faces = [
        ("r", "SFNS.ttf", 400.0, 28.0),
        ("b", "SFNS.ttf", 700.0, 28.0),
        ("i", "SFNSItalic.ttf", 400.0, 28.0),
        ("bi", "SFNSItalic.ttf", 700.0, 28.0),
        ("barre", "SFNS.ttf", 400.0, 17.0),
    ];
    for (name, file, weight, size) in faces {
        let mut chain = Vec::new();
        if let Ok(bytes) = std::fs::read(Path::new("/System/Library/Fonts").join(file)) {
            let mut data = FontData::from_owned(bytes);
            data.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", weight), (b"opsz", size)]);
            defs.font_data.insert(name.into(), Arc::new(data));
            chain.push(name.to_string());
            if name == "barre" {
                defs.families.entry(FontFamily::Proportional).or_default().insert(0, name.into());
                continue;
            }
        }
        chain.extend(fallback.iter().cloned());
        defs.families.insert(FontFamily::Name(name.into()), chain);
    }
    ctx.set_fonts(defs);
}

/// Polices : Segoe UI de Windows (normal, gras, italique), avec repli sur
/// celles d'egui pour les symboles absents.
#[cfg(not(target_os = "macos"))]
fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let fallback = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let dir = std::env::var("WINDIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(r"C:\Windows")).join("Fonts");
    let files = [("r", "segoeui.ttf"), ("b", "segoeuib.ttf"), ("i", "segoeuii.ttf"), ("bi", "segoeuiz.ttf")];
    let regular_loaded = std::fs::read(dir.join("segoeui.ttf")).is_ok();
    for (fam, file) in files {
        let mut chain = Vec::new();
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            defs.font_data.insert(file.into(), Arc::new(FontData::from_owned(bytes)));
            chain.push(file.to_string());
        } else if regular_loaded {
            chain.push("segoeui.ttf".into());
        }
        chain.extend(fallback.iter().cloned());
        defs.families.insert(FontFamily::Name(fam.into()), chain);
    }
    if regular_loaded {
        defs.families.entry(FontFamily::Proportional).or_default().insert(0, "segoeui.ttf".into());
    }
    ctx.set_fonts(defs);
}
