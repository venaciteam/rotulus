//! Mise à jour de Rotulus sur Mac (sous Windows : `maj.rs`, par Velopack).
//!
//! Même fonctionnement que sous Windows : au démarrage, une recherche en arrière-plan regarde la
//! dernière version publiée sur GitHub ; rien n'est téléchargé sans un clic ; la nouvelle version
//! prend la place de l'ancienne à la fermeture, ou tout de suite par « Redémarrer maintenant ».
//!
//! Le fichier reçu n'est utilisé que si son empreinte est celle donnée par GitHub et s'il contient
//! bien Rotulus, dans la version annoncée, avec une signature intacte.

use anyhow::{Context, Result, anyhow, bail};
use eframe::egui::{self, Ui};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const FLUX: &str = "https://api.github.com/repos/venaciteam/rotulus/releases/latest";
/// Fichier envoyé par `scripts/publier.sh`. Les copies installées ne connaissent que ce nom.
const FICHIER: &str = "Rotulus-macOS.zip";
const IDENTIFIANT: &str = "city.vena.rotulus";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Dossier de travail, à côté de l'application : la remplacer est alors un simple renommage.
const TRAVAIL: &str = ".Rotulus-maj";

#[derive(serde::Deserialize)]
struct Publication {
    tag_name: String,
    assets: Vec<Fichier>,
}

#[derive(serde::Deserialize, Clone)]
struct Fichier {
    name: String,
    size: u64,
    browser_download_url: String,
    /// `sha256:…`, calculé par GitHub à l'envoi du fichier.
    digest: Option<String>,
}

#[derive(Clone)]
struct Trouvee {
    version: String,
    fichier: Fichier,
}

enum Etat {
    /// Rien à dire : à jour, hors ligne, ou proposition écartée.
    Rien,
    Recherche,
    AJour,
    Disponible(Trouvee),
    Telechargement { trouvee: Trouvee, fait: u64 },
    /// Téléchargée et vérifiée : installée à la fermeture, ou tout de suite sur demande.
    Prete { version: String, neuve: PathBuf },
    /// Ce qui a échoué, et la version à redemander s'il y en a une.
    Erreur(String, Option<Trouvee>),
}

enum Message {
    AJour,
    Trouvee(Trouvee),
    RechercheEchouee(String),
    Progression(u64),
    Prete(PathBuf),
    Echec(String),
}

pub struct Maj {
    etat: Etat,
    rx: Option<Receiver<Message>>,
    /// Recherche demandée par un clic : son résultat s'affiche, même s'il n'y a rien de nouveau.
    demandee: bool,
}

/// Dossier `Rotulus.app` en cours, s'il peut se remplacer lui-même.
fn application() -> Option<PathBuf> {
    let app = std::env::current_exe().ok()?.ancestors().nth(3)?.to_path_buf();
    let parent = app.parent()?;
    let possible = app.extension().is_some_and(|e| e == "app")
        // Ouvert sans avoir été rangé : macOS le lance depuis un dossier provisoire.
        && !app.components().any(|c| c.as_os_str() == "AppTranslocation")
        && !app.starts_with("/Volumes")
        && ecriture_possible(parent);
    possible.then_some(app)
}

fn ecriture_possible(dossier: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(dossier.as_os_str().as_bytes())
        .is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0)
}

fn numeros(version: &str) -> Option<[u64; 3]> {
    let mut n = version.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let v = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(v)
}

fn plus_recente(version: &str, que: &str) -> bool {
    matches!((numeros(version), numeros(que)), (Some(a), Some(b)) if a > b)
}

fn flux() -> String {
    #[cfg(feature = "essai-maj")]
    if let Ok(adresse) = std::env::var("ROTULUS_MAJ_SOURCE") {
        return adresse;
    }
    FLUX.into()
}

fn client() -> ureq::Agent {
    ureq::AgentBuilder::new().user_agent("Rotulus").timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30)).build()
}

/// Dernière version publiée, si elle est plus récente et qu'elle existe pour Mac.
fn chercher() -> Result<Option<Trouvee>> {
    let reponse = client().get(&flux()).set("Accept", "application/vnd.github+json").call().map_err(|e| match e {
        ureq::Error::Status(code, _) => anyhow!("GitHub a répondu {code}"),
        ureq::Error::Transport(_) => anyhow!("connexion à GitHub impossible"),
    })?;
    let publication: Publication = serde_json::from_reader(reponse.into_reader()).context("réponse de GitHub illisible")?;
    if !plus_recente(&publication.tag_name, VERSION) {
        return Ok(None);
    }
    let version = publication.tag_name.trim_start_matches('v').to_string();
    Ok(publication.assets.into_iter().find(|f| f.name == FICHIER).map(|fichier| Trouvee { version, fichier }))
}

fn lancer(programme: &str, arguments: &[&std::ffi::OsStr]) -> Result<String> {
    let sortie = Command::new(programme).args(arguments).output().with_context(|| programme.to_string())?;
    if !sortie.status.success() {
        bail!("{programme} : {}", String::from_utf8_lossy(&sortie.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&sortie.stdout).trim().to_string())
}

fn info(app: &Path, cle: &str) -> Result<String> {
    let plist = app.join("Contents/Info.plist");
    lancer("/usr/bin/plutil", &["-extract".as_ref(), cle.as_ref(), "raw".as_ref(), "-o".as_ref(), "-".as_ref(), plist.as_os_str()])
}

/// Télécharge la version, la vérifie, et rend l'application prête à prendre la place de l'actuelle.
fn telecharger(trouvee: &Trouvee, app: &Path, avancement: impl Fn(u64)) -> Result<PathBuf> {
    let travail = app.with_file_name(TRAVAIL);
    let _ = std::fs::remove_dir_all(&travail);
    std::fs::create_dir_all(&travail)?;
    let archive = travail.join(FICHIER);

    let attendue = trouvee.fichier.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).context("empreinte absente")?;
    let reponse = client().get(&trouvee.fichier.browser_download_url).call().map_err(|_| anyhow!("téléchargement impossible"))?;
    let mut source = reponse.into_reader();
    let mut sortie = std::fs::File::create(&archive)?;
    let (mut empreinte, mut tampon, mut fait) = (Sha256::new(), vec![0u8; 256 << 10], 0u64);
    loop {
        let n = source.read(&mut tampon).context("connexion coupée")?;
        if n == 0 {
            break;
        }
        empreinte.update(&tampon[..n]);
        sortie.write_all(&tampon[..n])?;
        fait += n as u64;
        avancement(fait);
    }
    drop(sortie);
    let recue: String = empreinte.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if recue != attendue {
        bail!("fichier abîmé pendant le téléchargement");
    }

    lancer("/usr/bin/ditto", &["-x".as_ref(), "-k".as_ref(), archive.as_os_str(), travail.as_os_str()])?;
    let _ = std::fs::remove_file(&archive);
    let neuve = travail.join("Rotulus.app");
    if info(&neuve, "CFBundleIdentifier")? != IDENTIFIANT || info(&neuve, "CFBundleShortVersionString")? != trouvee.version {
        bail!("le fichier reçu n'est pas Rotulus {}", trouvee.version);
    }
    lancer("/usr/bin/codesign", &["--verify".as_ref(), "--strict".as_ref(), neuve.as_os_str()]).context("signature")?;
    Ok(neuve)
}

/// Met la nouvelle version à la place de l'actuelle. En cas d'échec, l'actuelle est remise.
fn installer(neuve: &Path, app: &Path) -> Result<()> {
    let ancienne = app.with_file_name(TRAVAIL).join("ancienne.app");
    std::fs::rename(app, &ancienne).context("remplacement refusé par macOS")?;
    if let Err(e) = std::fs::rename(neuve, app) {
        let _ = std::fs::rename(&ancienne, app);
        return Err(e).context("remplacement impossible");
    }
    let _ = std::fs::remove_dir_all(app.with_file_name(TRAVAIL));
    Ok(())
}

/// Un petit script attend la fermeture de Rotulus, puis ouvre la nouvelle version.
fn relancer(app: &Path) -> std::io::Result<()> {
    Command::new("/bin/sh")
        .args(["-c", "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.2; done; /usr/bin/open \"$2\"", "rotulus"])
        .arg(std::process::id().to_string())
        .arg(app)
        .spawn()
        .map(drop)
}

impl Maj {
    /// Lance la recherche en arrière-plan (ne bloque pas l'interface).
    pub fn demarrer(ctx: &egui::Context) -> Self {
        let mut maj = Self { etat: Etat::Rien, rx: None, demandee: false };
        if let Some(app) = application() {
            // Reste d'un téléchargement interrompu.
            let _ = std::fs::remove_dir_all(app.with_file_name(TRAVAIL));
            maj.lancer_recherche(ctx);
        }
        maj
    }

    fn lancer_recherche(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(match chercher() {
                Ok(Some(t)) => Message::Trouvee(t),
                Ok(None) => Message::AJour,
                Err(e) => Message::RechercheEchouee(format!("{e:#}")),
            });
            ctx.request_repaint();
        });
    }

    /// Recherche demandée par un clic.
    pub fn rechercher(&mut self, ctx: &egui::Context) {
        // Une version déjà trouvée ou en cours de téléchargement reste affichée.
        if matches!(self.etat, Etat::Disponible(_) | Etat::Telechargement { .. } | Etat::Prete { .. } | Etat::Recherche) {
            return;
        }
        self.demandee = true;
        if application().is_none() {
            self.etat = Etat::Erreur("Rotulus doit d'abord être rangé dans le dossier Applications, puis rouvert".into(), None);
            return;
        }
        self.etat = Etat::Recherche;
        self.lancer_recherche(ctx);
    }

    /// Relève les nouvelles de la recherche ou du téléchargement (à chaque image).
    pub fn suivre(&mut self) {
        let Some(rx) = &self.rx else { return };
        while let Ok(m) = rx.try_recv() {
            match m {
                Message::Trouvee(t) => self.etat = Etat::Disponible(t),
                Message::AJour if self.demandee => self.etat = Etat::AJour,
                Message::RechercheEchouee(e) if self.demandee => self.etat = Etat::Erreur(e, None),
                // Au démarrage : rien à proposer, sans message.
                Message::AJour | Message::RechercheEchouee(_) => {}
                Message::Progression(n) => {
                    if let Etat::Telechargement { fait, .. } = &mut self.etat {
                        *fait = n;
                    }
                }
                Message::Prete(neuve) => {
                    if let Etat::Telechargement { trouvee, .. } = &self.etat {
                        self.etat = Etat::Prete { version: trouvee.version.clone(), neuve };
                    }
                }
                Message::Echec(e) => {
                    crate::asr::log(&format!("ERREUR (mise à jour) : {e}"));
                    let trouvee = if let Etat::Telechargement { trouvee, .. } = &self.etat { Some(trouvee.clone()) } else { None };
                    self.etat = Etat::Erreur(e, trouvee);
                }
            }
        }
    }

    fn telecharger(&mut self, ctx: &egui::Context, trouvee: Trouvee) {
        let Some(app) = application() else { return };
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.etat = Etat::Telechargement { trouvee: trouvee.clone(), fait: 0 };
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let avancement = |tx: &Sender<Message>, n| {
                let _ = tx.send(Message::Progression(n));
                ctx.request_repaint();
            };
            let fin = telecharger(&trouvee, &app, |n| avancement(&tx, n));
            let _ = tx.send(match fin {
                Ok(neuve) => Message::Prete(neuve),
                Err(e) => {
                    let _ = std::fs::remove_dir_all(app.with_file_name(TRAVAIL));
                    Message::Echec(format!("{e:#}"))
                }
            });
            ctx.request_repaint();
        });
    }

    /// Installe la version, ferme Rotulus (réglages enregistrés comme d'habitude) et le rouvre.
    fn redemarrer(&mut self, ctx: &egui::Context, neuve: &Path) {
        let fin = application().context("dossier de l'application introuvable").and_then(|app| {
            installer(neuve, &app)?;
            Ok(relancer(&app)?)
        });
        match fin {
            Ok(()) => {
                self.etat = Etat::Rien;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.etat = Etat::Erreur(format!("{e:#}"), None),
        }
    }

    /// À la fermeture : une version téléchargée prend la place de l'actuelle.
    pub fn a_la_fermeture(&mut self) {
        if let (Etat::Prete { neuve, .. }, Some(app)) = (&self.etat, application())
            && let Err(e) = installer(neuve, &app)
        {
            crate::asr::log(&format!("ERREUR (mise à jour) : {e:#}"));
        }
    }

    pub fn visible(&self) -> bool {
        !matches!(self.etat, Etat::Rien)
    }

    /// Ligne discrète en bas de la fenêtre, seulement quand il y a quelque chose à dire.
    pub fn ligne(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        enum Action {
            Telecharger(Trouvee),
            Redemarrer(PathBuf),
            Rechercher,
            Fermer,
        }
        let mut action = None;
        ui.horizontal(|ui| match &self.etat {
            Etat::Rien => {}
            Etat::Recherche => {
                ui.label("Recherche d'une mise à jour…");
            }
            Etat::AJour => {
                ui.label(format!("Rotulus {VERSION} est la dernière version."));
                if ui.button("Fermer").clicked() {
                    action = Some(Action::Fermer);
                }
            }
            Etat::Disponible(t) => {
                let taille = crate::deps::human(t.fichier.size);
                ui.label(format!("Nouvelle version de Rotulus : {} ({taille}). Version installée : {VERSION}.", t.version));
                if ui.button("Télécharger").clicked() {
                    action = Some(Action::Telecharger(t.clone()));
                }
                if ui.button("Plus tard").clicked() {
                    action = Some(Action::Fermer);
                }
            }
            Etat::Telechargement { trouvee, fait } => {
                let pourcent = (fait * 100 / trouvee.fichier.size.max(1)).min(100);
                ui.label(format!("Téléchargement de la version {} : {pourcent} %", trouvee.version));
            }
            Etat::Prete { version, neuve } => {
                ui.label(format!("Version {version} téléchargée : elle s'installera à la fermeture de Rotulus."));
                if ui.button("Redémarrer maintenant").clicked() {
                    action = Some(Action::Redemarrer(neuve.clone()));
                }
            }
            Etat::Erreur(e, trouvee) => {
                ui.label(format!("Mise à jour impossible : {e}. Version installée : {VERSION}."));
                if ui.button("Réessayer").clicked() {
                    action = Some(trouvee.clone().map_or(Action::Rechercher, Action::Telecharger));
                }
                if ui.button("Fermer").clicked() {
                    action = Some(Action::Fermer);
                }
            }
        });
        match action {
            Some(Action::Telecharger(t)) => self.telecharger(&ctx, t),
            Some(Action::Redemarrer(neuve)) => self.redemarrer(&ctx, &neuve),
            Some(Action::Rechercher) => {
                self.etat = Etat::Rien;
                self.rechercher(&ctx);
            }
            Some(Action::Fermer) => {
                self.etat = Etat::Rien;
                self.demandee = false;
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_comparees_par_numero() {
        assert!(plus_recente("v0.1.10", "0.1.9"));
        assert!(plus_recente("v1.0.0", "0.9.9"));
        assert!(!plus_recente("v0.1.8", "0.1.8"));
        assert!(!plus_recente("v0.1.7", "0.1.8"));
        // Une étiquette inattendue ne propose rien.
        assert!(!plus_recente("v0.2.0-beta.1", "0.1.8"));
        assert!(!plus_recente("nouveautés", "0.1.8"));
    }

    #[test]
    fn remplacement_de_l_application() {
        let dossier = std::env::temp_dir().join(format!("rotulus-maj-{}", std::process::id()));
        let app = dossier.join("Rotulus.app");
        let neuve = dossier.join(TRAVAIL).join("Rotulus.app");
        for (d, texte) in [(&app, "ancienne"), (&neuve, "neuve")] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("v"), texte).unwrap();
        }
        installer(&neuve, &app).unwrap();
        assert_eq!(std::fs::read_to_string(app.join("v")).unwrap(), "neuve");
        assert!(!dossier.join(TRAVAIL).exists());
        // Rien à installer : l'application en place est remise.
        std::fs::create_dir_all(dossier.join(TRAVAIL)).unwrap();
        assert!(installer(&neuve, &app).is_err());
        assert_eq!(std::fs::read_to_string(app.join("v")).unwrap(), "neuve");
        std::fs::remove_dir_all(dossier).unwrap();
    }
}
