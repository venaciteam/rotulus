//! Écran gardé allumé sous Windows pendant le suivi (sur Mac : `mac::Awake`).

use std::marker::PhantomData;
use windows_sys::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, EXECUTION_STATE, SetThreadExecutionState,
};

/// Tant qu'il existe, l'écran ne s'éteint pas : pendant une lecture, personne ne touche au clavier.
///
/// Windows attache la demande au fil qui la fait : elle se retire depuis ce même fil, d'où
/// l'interdiction de déplacer cette valeur dans un autre (`*const ()` n'est pas `Send`).
pub struct Awake(PhantomData<*const ()>);

impl Awake {
    pub fn new() -> Self {
        if demander(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) == 0 {
            crate::asr::log("Écran : Windows a refusé de le garder allumé");
        }
        Self(PhantomData)
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        demander(ES_CONTINUOUS);
    }
}

/// Rend l'état précédent du fil, ou 0 si Windows refuse.
fn demander(etat: EXECUTION_STATE) -> EXECUTION_STATE {
    // SAFETY : aucun pointeur, seulement des drapeaux.
    unsafe { SetThreadExecutionState(etat) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ce que ce fil demande à Windows (relu en le remplaçant par lui-même).
    fn demande() -> EXECUTION_STATE {
        let avant = demander(ES_CONTINUOUS);
        demander(avant | ES_CONTINUOUS);
        avant & (ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
    }

    #[test]
    fn ecran_garde_allume_pendant_le_suivi_seulement() {
        assert_eq!(demande(), 0);
        let garde = Awake::new();
        assert_eq!(demande(), ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        drop(garde);
        // Écran et mise en veille du PC : tout est rendu.
        assert_eq!(demande(), 0);
    }
}
