//! Touches tapées quand la fenêtre est au premier plan sans avoir le clavier.
//!
//! Windows envoie alors les touches à la fenêtre active sous leur forme
//! « système » (WM_SYSKEYDOWN, WM_SYSCHAR…), sans la touche Alt. winit 0.30 les
//! comprend, mais les rend ensuite à Windows, qui croit la touche refusée et
//! joue son son d'erreur : tout marche, avec un bruit à chaque touche.
//!
//! Ici, la fenêtre reprend le clavier, et la touche est donnée à winit sous sa
//! forme ordinaire. Les vraies combinaisons avec Alt ne changent pas.

use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_F10, VK_MENU};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    WM_CHAR, WM_DEADCHAR, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_SYSCHAR, WM_SYSDEADCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

/// Alt enfoncé (bit 29 de lparam).
const ALT: LPARAM = 1 << 29;

/// Message à donner à winit à la place de `msg`.
pub fn message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> u32 {
    let nouveau = ordinaire(msg, wparam, lparam);
    // Un clic dans la fenêtre ne lui rend pas le clavier quand elle est déjà active.
    if nouveau != msg || msg == WM_LBUTTONDOWN {
        // SAFETY : appelé depuis le fil de la fenêtre, pendant un de ses messages.
        unsafe {
            if GetFocus() != hwnd {
                SetFocus(hwnd);
                // Rare et jamais vu en direct : la trace sert à le reconnaître dans un signalement.
                crate::asr::log("Clavier repris : la fenêtre était active sans l'avoir");
            }
        }
    }
    nouveau
}

fn ordinaire(msg: u32, wparam: WPARAM, lparam: LPARAM) -> u32 {
    let touche = matches!(msg, WM_SYSKEYDOWN | WM_SYSKEYUP);
    // Alt et F10 arrivent toujours sous cette forme : ils ouvrent les menus.
    if lparam & ALT != 0 || (touche && (wparam == VK_MENU as WPARAM || wparam == VK_F10 as WPARAM)) {
        return msg;
    }
    match msg {
        WM_SYSKEYDOWN => WM_KEYDOWN,
        WM_SYSKEYUP => WM_KEYUP,
        WM_SYSCHAR => WM_CHAR,
        WM_SYSDEADCHAR => WM_DEADCHAR,
        _ => msg,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ESPACE: WPARAM = 0x20;

    #[test]
    fn touche_sans_clavier() {
        assert_eq!(ordinaire(WM_SYSKEYDOWN, ESPACE, 1), WM_KEYDOWN);
        assert_eq!(ordinaire(WM_SYSCHAR, ESPACE, 1), WM_CHAR);
        assert_eq!(ordinaire(WM_SYSDEADCHAR, '^' as WPARAM, 1), WM_DEADCHAR);
        assert_eq!(ordinaire(WM_SYSKEYUP, ESPACE, 0xC000_0001), WM_KEYUP);
    }

    #[test]
    fn combinaisons_avec_alt_intactes() {
        for msg in [WM_SYSKEYDOWN, WM_SYSCHAR, WM_SYSKEYUP] {
            assert_eq!(ordinaire(msg, ESPACE, 1 | ALT), msg);
        }
        // Alt relâché seul : Windows ne met plus le bit.
        assert_eq!(ordinaire(WM_SYSKEYUP, VK_MENU as WPARAM, 0xC000_0001), WM_SYSKEYUP);
        assert_eq!(ordinaire(WM_SYSKEYDOWN, VK_F10 as WPARAM, 1), WM_SYSKEYDOWN);
        // Un caractère qui a le même numéro que F10 (« y ») n'est pas F10.
        assert_eq!(ordinaire(WM_SYSCHAR, VK_F10 as WPARAM, 1), WM_CHAR);
    }

    #[test]
    fn reste_inchange() {
        for msg in [WM_KEYDOWN, WM_CHAR, WM_LBUTTONDOWN] {
            assert_eq!(ordinaire(msg, ESPACE, 1), msg);
        }
    }
}
