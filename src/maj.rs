//! Mise à jour de Rotulus par Velopack.
//!
//! Au démarrage, une recherche en arrière-plan regarde s'il existe une version plus récente sur le
//! dépôt public de Rotulus (aucune clé d'accès n'est nécessaire). Rien n'est
//! téléchargé sans un clic. Une fois la version téléchargée, elle s'installe à la fermeture de
//! Rotulus, ou tout de suite par « Redémarrer maintenant ».
//!
//! La recherche du démarrage se tait quand il n'y a rien à proposer, hors connexion, ou quand
//! Rotulus n'a pas été installé par `Rotulus-Setup.exe` (exe lancé depuis `target`). Celle du
//! bouton « Rechercher une mise à jour » donne toujours son résultat.

use eframe::egui::{self, Ui};
use std::sync::mpsc::{Receiver, Sender, channel};
use velopack::sources::{AutoSource, GithubSource, UpdateSource};
use velopack::{UpdateCheck, UpdateInfo, UpdateManager};

/// Dépôt des versions publiées par `scripts/publier.ps1`. Jusqu'à la 0.1.3, il s'appelait
/// `rotulus-versions` : GitHub redirige l'ancien nom, à ne jamais redonner à un autre dépôt.
const DEPOT_VERSIONS: &str = "https://github.com/venaciteam/rotulus";
/// Pour les essais : dossier de paquets (sortie de `vpk pack`) ou adresse à la place du dépôt.
const SOURCE_ESSAI: &str = "ROTULUS_MAJ_SOURCE";
const VERSION: &str = env!("CARGO_PKG_VERSION");

enum Etat {
    /// Rien à dire : à jour, hors ligne, pas installé par Velopack, ou proposition écartée.
    Rien,
    Recherche,
    AJour,
    Disponible { version: String, taille: u64 },
    Telechargement { version: String, pourcent: i16 },
    /// Téléchargée : installée à la fermeture, ou tout de suite sur demande.
    Prete { version: String },
    Erreur(String),
}

enum Message {
    AJour,
    Trouvee(Box<UpdateInfo>),
    RechercheEchouee(String),
    Progression(i16),
    Telechargee,
    Echec(String),
}

pub struct Maj {
    etat: Etat,
    info: Option<Box<UpdateInfo>>,
    rx: Option<Receiver<Message>>,
    /// Recherche demandée par un clic : son résultat s'affiche, même s'il n'y a rien de nouveau.
    demandee: bool,
    /// L'installation est déjà confiée à Velopack (ne pas la relancer à la fermeture).
    confiee: bool,
}

fn source() -> Box<dyn UpdateSource> {
    match std::env::var(SOURCE_ESSAI) {
        Ok(s) if !s.trim().is_empty() => Box::new(AutoSource::new(s.trim())),
        // Une bêta (0.2.0-beta.1) cherche aussi les bêtas ; une version normale, non.
        _ => Box::new(GithubSource::new(DEPOT_VERSIONS, None, VERSION.contains('-'))),
    }
}

fn manager() -> Result<UpdateManager, velopack::Error> {
    UpdateManager::new_boxed(source(), None, None)
}

/// Cherche une version plus récente.
fn chercher() -> Message {
    match manager().and_then(|m| m.check_for_updates()) {
        Ok(UpdateCheck::UpdateAvailable(info)) => Message::Trouvee(info),
        Ok(UpdateCheck::NoUpdateAvailable) => Message::AJour,
        Ok(UpdateCheck::RemoteIsEmpty) => Message::RechercheEchouee("aucune version trouvée sur GitHub".into()),
        Err(e) => Message::RechercheEchouee(raison(&e)),
    }
}

/// Ce qui a échoué, dit en français quand la cause est connue.
fn raison(e: &velopack::Error) -> String {
    match e {
        velopack::Error::NotInstalled(_) => "Rotulus doit d'abord être installé avec Rotulus-Setup.exe".into(),
        velopack::Error::Network(_) => "connexion à GitHub impossible".into(),
        e => e.to_string(),
    }
}

/// Taille à télécharger : les paquets partiels s'il y en a, sinon le paquet complet.
fn taille(info: &UpdateInfo) -> u64 {
    if info.DeltasToTarget.is_empty() {
        info.TargetFullRelease.Size
    } else {
        info.DeltasToTarget.iter().map(|d| d.Size).sum()
    }
}

impl Maj {
    /// Lance la recherche en arrière-plan (ne bloque pas l'interface).
    pub fn demarrer(ctx: &egui::Context) -> Self {
        let mut maj = Self { etat: Etat::Rien, info: None, rx: None, demandee: false, confiee: false };
        maj.lancer_recherche(ctx);
        maj
    }

    fn lancer_recherche(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(chercher());
            ctx.request_repaint();
        });
    }

    /// Recherche demandée par un clic.
    pub fn rechercher(&mut self, ctx: &egui::Context) {
        // Une version déjà trouvée ou en cours de téléchargement reste affichée.
        if matches!(self.etat, Etat::Disponible { .. } | Etat::Telechargement { .. } | Etat::Prete { .. } | Etat::Recherche) {
            return;
        }
        self.demandee = true;
        self.info = None;
        self.etat = Etat::Recherche;
        self.lancer_recherche(ctx);
    }

    /// Relève les nouvelles de la recherche ou du téléchargement (à chaque image).
    pub fn suivre(&mut self) {
        let Some(rx) = &self.rx else { return };
        while let Ok(m) = rx.try_recv() {
            match m {
                Message::Trouvee(info) => {
                    let version = info.TargetFullRelease.Version.clone();
                    self.etat = Etat::Disponible { version, taille: taille(&info) };
                    self.info = Some(info);
                }
                Message::AJour if self.demandee => self.etat = Etat::AJour,
                Message::RechercheEchouee(e) if self.demandee => self.etat = Etat::Erreur(e),
                // Au démarrage : rien à proposer, sans message.
                Message::AJour | Message::RechercheEchouee(_) => {}
                Message::Progression(p) => {
                    if let Etat::Telechargement { pourcent, .. } = &mut self.etat {
                        *pourcent = p.clamp(0, 100);
                    }
                }
                Message::Telechargee => self.etat = Etat::Prete { version: self.version() },
                Message::Echec(e) => {
                    crate::asr::log(&format!("ERREUR (mise à jour) : {e}"));
                    self.etat = Etat::Erreur(e);
                }
            }
        }
    }

    fn version(&self) -> String {
        self.info.as_ref().map(|i| i.TargetFullRelease.Version.clone()).unwrap_or_default()
    }

    fn telecharger(&mut self, ctx: &egui::Context) {
        let Some(info) = self.info.clone() else { return };
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.etat = Etat::Telechargement { version: self.version(), pourcent: 0 };
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let (ptx, prx) = channel::<i16>();
            let relais: Sender<Message> = tx.clone();
            let ctx2 = ctx.clone();
            let progression = std::thread::spawn(move || {
                for p in prx {
                    let _ = relais.send(Message::Progression(p));
                    ctx2.request_repaint();
                }
            });
            let fin = manager().and_then(|m| m.download_updates(&info, Some(ptx)));
            let _ = progression.join();
            let _ = tx.send(match fin {
                Ok(()) => Message::Telechargee,
                Err(e) => Message::Echec(raison(&e)),
            });
            ctx.request_repaint();
        });
    }

    /// Ferme Rotulus (réglages enregistrés comme d'habitude), installe la version et le relance.
    fn redemarrer(&mut self, ctx: &egui::Context) {
        let Some(info) = &self.info else { return };
        match manager().and_then(|m| m.wait_exit_then_apply_updates(&info.TargetFullRelease, false, true, Vec::<String>::new())) {
            Ok(()) => {
                self.confiee = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.etat = Etat::Erreur(raison(&e)),
        }
    }

    /// À la fermeture : une version téléchargée s'installe une fois Rotulus fermé, sans fenêtre.
    pub fn a_la_fermeture(&mut self) {
        if self.confiee {
            return;
        }
        if let (Etat::Prete { .. }, Some(info)) = (&self.etat, &self.info) {
            if manager().and_then(|m| m.wait_exit_then_apply_updates(&info.TargetFullRelease, true, false, Vec::<String>::new())).is_ok() {
                self.confiee = true;
            }
        }
    }

    /// « Plus tard » ou « Fermer » : la ligne disparaît.
    fn ecarter(&mut self) {
        self.etat = Etat::Rien;
        self.demandee = false;
    }

    pub fn visible(&self) -> bool {
        !matches!(self.etat, Etat::Rien)
    }

    /// Ligne discrète en bas de la fenêtre, seulement quand il y a quelque chose à dire.
    pub fn ligne(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| match &self.etat {
            Etat::Rien => {}
            Etat::Recherche => {
                ui.label("Recherche d'une mise à jour…");
            }
            Etat::AJour => {
                ui.label(format!("Rotulus {VERSION} est la dernière version."));
                if ui.button("Fermer").clicked() {
                    self.ecarter();
                }
            }
            Etat::Disponible { version, taille } => {
                ui.label(format!("Nouvelle version de Rotulus : {version} ({}). Version installée : {VERSION}.", crate::deps::human(*taille)));
                if ui.button("Télécharger").clicked() {
                    self.telecharger(&ctx);
                }
                if ui.button("Plus tard").clicked() {
                    self.ecarter();
                }
            }
            Etat::Telechargement { version, pourcent } => {
                ui.label(format!("Téléchargement de la version {version} : {pourcent} %"));
            }
            Etat::Prete { version } => {
                ui.label(format!("Version {version} téléchargée : elle s'installera à la fermeture de Rotulus."));
                if ui.button("Redémarrer maintenant").clicked() {
                    self.redemarrer(&ctx);
                }
            }
            Etat::Erreur(e) => {
                ui.label(format!("Mise à jour impossible : {e}. Version installée : {VERSION}."));
                if ui.button("Réessayer").clicked() {
                    // Une version trouvée se retélécharge ; sinon, c'est la recherche qui a échoué.
                    if self.info.is_some() {
                        self.telecharger(&ctx);
                    } else {
                        self.rechercher(&ctx);
                    }
                }
                if ui.button("Fermer").clicked() {
                    self.ecarter();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// État de la ligne après ce message, selon que la recherche vient d'un clic ou du démarrage.
    fn apres(message: Message, demandee: bool) -> Etat {
        let (tx, rx) = channel();
        let mut maj = Maj { etat: Etat::Rien, info: None, rx: Some(rx), demandee, confiee: false };
        tx.send(message).unwrap();
        maj.suivre();
        maj.etat
    }

    #[test]
    fn recherche_du_demarrage_silencieuse() {
        assert!(matches!(apres(Message::AJour, false), Etat::Rien));
        assert!(matches!(apres(Message::RechercheEchouee("hors ligne".into()), false), Etat::Rien));
    }

    #[test]
    fn recherche_demandee_toujours_suivie_d_un_resultat() {
        assert!(matches!(apres(Message::AJour, true), Etat::AJour));
        assert!(matches!(apres(Message::RechercheEchouee("hors ligne".into()), true), Etat::Erreur(e) if e == "hors ligne"));
    }

    #[test]
    fn programme_pas_installe_dit_quoi_faire() {
        // Les essais tournent depuis `target`, jamais installés par Velopack.
        assert!(matches!(chercher(), Message::RechercheEchouee(e) if e.contains("Rotulus-Setup.exe")));
    }
}
