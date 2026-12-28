//! Ce que Rotulus demande à macOS : dossiers, autorisation du micro, écran qui reste allumé
//! pendant la lecture, menu en français.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, class, msg_send};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString, ns_string};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

fn library() -> Option<PathBuf> {
    std::env::home_dir().map(|h| h.join("Library"))
}

/// Réglages (écrits par eframe) et modèle de reconnaissance.
pub fn support_dir() -> Option<PathBuf> {
    library().map(|l| l.join("Application Support/Rotulus"))
}

pub fn log_dir() -> Option<PathBuf> {
    library().map(|l| l.join("Logs/Rotulus"))
}

/// Place libre sur le disque qui contient `dir` (ou son premier parent existant).
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let dir = dir.ancestors().find(|d| d.exists())?;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(path.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeAudio: &'static NSString;
}

pub enum Mic {
    Allowed,
    /// Refusé dans les réglages : macOS ne redemandera pas, et le micro ne rendrait que du silence.
    Denied,
    /// Première fois : macOS pose la question, la réponse arrivera ici.
    Asking(Receiver<bool>),
}

/// Accès au micro. Sans cette question, macOS ouvre quand même le micro, mais n'en donne que du silence.
pub fn mic() -> Mic {
    let device = class!(AVCaptureDevice);
    let status: isize = unsafe { msg_send![device, authorizationStatusForMediaType: AVMediaTypeAudio] };
    match status {
        3 => Mic::Allowed,
        0 => {
            let (tx, rx) = channel();
            let answer = RcBlock::new(move |ok: Bool| {
                let _ = tx.send(ok.as_bool());
            });
            unsafe {
                let _: () = msg_send![device, requestAccessForMediaType: AVMediaTypeAudio, completionHandler: &*answer];
            }
            Mic::Asking(rx)
        }
        _ => Mic::Denied,
    }
}

/// Tant qu'il existe, l'écran ne s'éteint pas : pendant une lecture, personne ne touche au clavier.
pub struct Awake(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Awake {
    pub fn new() -> Self {
        let options = NSActivityOptions::UserInitiated | NSActivityOptions::IdleDisplaySleepDisabled;
        Self(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, ns_string!("Suivi de la voix")))
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}

/// winit écrit le menu de l'application en anglais.
pub fn french_menu() {
    let Some(menu) = MainThreadMarker::new()
        .and_then(|m| NSApplication::sharedApplication(m).mainMenu())
        .and_then(|bar| bar.itemAtIndex(0))
        .and_then(|item| item.submenu())
    else {
        return;
    };
    for item in menu.itemArray() {
        let title = item.title().to_string();
        let french = match title.as_str() {
            "Hide Others" => "Masquer les autres",
            "Show All" => "Tout afficher",
            t if t.starts_with("About ") => "À propos de Rotulus",
            t if t.starts_with("Hide ") => "Masquer Rotulus",
            t if t.starts_with("Quit ") => "Quitter Rotulus",
            _ => continue,
        };
        item.setTitle(&NSString::from_str(french));
    }
}
