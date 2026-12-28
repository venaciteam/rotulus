//! Passage d'un écran à l'autre quand leurs zooms Windows diffèrent (125 % et
//! 100 %, par exemple).
//!
//! Contournement d'un bug de winit 0.30.13 (bibliothèque de fenêtres d'egui) :
//! pendant un glissement, à l'arrivée du message WM_DPICHANGED, winit ignore le
//! rectangle proposé par Windows, recalcule le sien, puis « pousse » la fenêtre
//! vers l'écran qu'il croit être le bon, alors que Windows le donne encore pour
//! l'ancien. La fenêtre repasse d'un écran à l'autre, change de taille à chaque
//! fois, quitte le curseur, et peut sortir de tous les écrans.
//! Signalé : rust-windowing/winit#4600 ; corrigé dans winit 0.31 (#4341) ;
//! report sur la 0.30 proposé (#4694), pas encore accepté (2026-12-07).
//!
//! Contournement : on laisse winit traiter le message (il prévient egui du
//! nouveau zoom), mais, pendant un glissement, la position qu'il donne ensuite
//! à la fenêtre est remplacée par le rectangle proposé par Windows, comme le
//! fait une application Windows ordinaire.
//!
//! À retirer quand eframe passera à winit 0.31 ou que le report sera publié.

#[cfg(windows)]
mod imp {
    use std::cell::Cell;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, GWLP_WNDPROC, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, WINDOWPOS,
        WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_NCDESTROY, WM_WINDOWPOSCHANGING,
        WNDPROC,
    };

    thread_local! {
        /// Procédure de fenêtre de winit, appelée pour tout le reste.
        static ORIGINE: Cell<isize> = const { Cell::new(0) };
        /// Fenêtre en cours de déplacement (ou de redimensionnement) à la souris.
        static GLISSEMENT: Cell<bool> = const { Cell::new(false) };
        /// Rectangle proposé par Windows, pendant le traitement de WM_DPICHANGED.
        static PROPOSE: Cell<Option<RECT>> = const { Cell::new(None) };
    }

    pub fn installer(hwnd: isize) {
        let hwnd = hwnd as HWND;
        let ancienne = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, procedure as *const () as isize) };
        ORIGINE.with(|o| o.set(ancienne));
    }

    fn suivante(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let origine = ORIGINE.with(Cell::get);
        if origine == 0 {
            return unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        // SAFETY : `origine` est la procédure que SetWindowLongPtrW a rendue.
        let proc: WNDPROC = unsafe { std::mem::transmute::<isize, WNDPROC>(origine) };
        unsafe { CallWindowProcW(proc, hwnd, msg, wparam, lparam) }
    }

    unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_ENTERSIZEMOVE => GLISSEMENT.with(|g| g.set(true)),
            WM_EXITSIZEMOVE => GLISSEMENT.with(|g| g.set(false)),
            WM_DPICHANGED if GLISSEMENT.with(Cell::get) && lparam != 0 => {
                // SAFETY : pour WM_DPICHANGED, lparam pointe sur un RECT valable le temps du message.
                let rect = unsafe { *(lparam as *const RECT) };
                PROPOSE.with(|p| p.set(Some(rect)));
                let r = suivante(hwnd, msg, wparam, lparam);
                PROPOSE.with(|p| p.set(None));
                return r;
            }
            WM_WINDOWPOSCHANGING if lparam != 0 => {
                if let Some(rect) = PROPOSE.with(Cell::get) {
                    // SAFETY : pour WM_WINDOWPOSCHANGING, lparam pointe sur un WINDOWPOS modifiable.
                    let wp = unsafe { &mut *(lparam as *mut WINDOWPOS) };
                    wp.x = rect.left;
                    wp.y = rect.top;
                    wp.cx = rect.right - rect.left;
                    wp.cy = rect.bottom - rect.top;
                    wp.flags &= !(SWP_NOMOVE | SWP_NOSIZE);
                }
            }
            WM_NCDESTROY => {
                let r = suivante(hwnd, msg, wparam, lparam);
                let origine = ORIGINE.with(Cell::get);
                unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, origine) };
                return r;
            }
            _ => {}
        }
        let msg = crate::clavier::message(hwnd, msg, wparam, lparam);
        suivante(hwnd, msg, wparam, lparam)
    }
}

/// À appeler une fois, avec la fenêtre principale, depuis le fil de l'interface.
pub fn installer(cc: &eframe::CreationContext<'_>) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = cc.window_handle()
            && let RawWindowHandle::Win32(w) = h.as_raw()
        {
            imp::installer(w.hwnd.get());
        }
    }
    #[cfg(not(windows))]
    let _ = cc;
}
