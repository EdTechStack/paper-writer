//! Native side of the window buttons the page draws off the Mac (16A,
//! `ui/src/shell/CaptionButtons.tsx`).
//!
//! Windows 11 opens its Snap Layouts only over a maximize button Windows knows about. The
//! page places a see-through child window exactly over its own button; that window answers
//! "maximize button" to the hit test and tells the page about hover, press and click. It is
//! the technique Windows Terminal uses for its title bar.

use serde::{Deserialize, Serialize};
use tw_core::AppResult;

/// The maximize button in physical pixels of the window's page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CaptionRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Puts the native maximize button at `rect` (Windows; nothing to do elsewhere).
pub fn place(window: &tauri::WebviewWindow, rect: CaptionRect) -> AppResult<()> {
    #[cfg(windows)]
    {
        let target = window.clone();
        window
            .run_on_main_thread(move || {
                if let Err(e) = win::place(&target, rect) {
                    tracing::warn!("placing the maximize button failed: {e}");
                }
            })
            .map_err(|e| {
                tw_core::AppError::internal("Could not place the window buttons").with_detail(e.to_string())
            })?;
    }
    #[cfg(not(windows))]
    let _ = (window, rect);
    Ok(())
}

#[cfg(windows)]
mod win {
    use std::cell::Cell;

    use tauri_specta::Event;
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};

    use super::CaptionRect;
    use crate::events::{CaptionEvent, CaptionState};

    const CLASS: PCWSTR = w!("PaperWriterMaximizeButton");
    /// Tauri's strip for resizing at the window's top edge; it must stay above the button.
    const RESIZE_CLASS: PCWSTR = w!("TAURI_DRAG_RESIZE_BORDERS");

    struct Button {
        window: tauri::WebviewWindow,
        state: Cell<CaptionState>,
    }

    impl Button {
        fn show(&self, state: CaptionState) {
            if self.state.replace(state) != state {
                self.send(state);
            }
        }
        fn send(&self, state: CaptionState) {
            if let Err(e) = (CaptionEvent { state }).emit_to(&self.window, self.window.label()) {
                tracing::warn!("emit window://caption failed: {e}");
            }
        }
    }

    pub fn place(window: &tauri::WebviewWindow, rect: CaptionRect) -> Result<(), String> {
        let parent = window.hwnd().map_err(|e| e.to_string())?;
        // SAFETY: called on the main thread, which owns `parent` and creates its children.
        unsafe {
            let button = match FindWindowExW(Some(parent), None, CLASS, None) {
                Ok(existing) => existing,
                Err(_) => create(parent, window).map_err(|e| e.to_string())?,
            };
            let below = FindWindowExW(Some(parent), None, RESIZE_CLASS, None).unwrap_or(HWND_TOP);
            SetWindowPos(button, Some(below), rect.x, rect.y, rect.width, rect.height, SWP_NOACTIVATE | SWP_SHOWWINDOW)
                .map_err(|e| e.to_string())
        }
    }

    unsafe fn create(parent: HWND, window: &tauri::WebviewWindow) -> windows::core::Result<HWND> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            // Registering the class again for the next window fails harmlessly.
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(button_proc),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: CLASS,
                ..Default::default()
            });
            let button = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP,
                CLASS,
                PCWSTR::null(),
                WS_CHILD | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(instance),
                None,
            )?;
            let data = Box::new(Button { window: window.clone(), state: Cell::new(CaptionState::None) });
            SetWindowLongPtrW(button, GWLP_USERDATA, Box::into_raw(data) as isize);
            SetLayeredWindowAttributes(button, COLORREF(0), 255, LWA_ALPHA)?;
            Ok(button)
        }
    }

    unsafe extern "system" fn button_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe {
            let data = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Button;
            if data.is_null() {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let button = &*data;
            match msg {
                WM_NCHITTEST => return LRESULT(HTMAXBUTTON as isize),
                WM_NCMOUSEMOVE => {
                    if button.state.get() == CaptionState::None {
                        let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE | TME_NONCLIENT,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        });
                        button.show(CaptionState::Hover);
                    }
                }
                WM_NCMOUSELEAVE | WM_MOUSELEAVE => button.show(CaptionState::None),
                // Handled here: the default would run Windows' own drawing of the old button.
                WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                    button.show(CaptionState::Pressed);
                    return LRESULT(0);
                }
                WM_NCLBUTTONUP => {
                    if button.state.get() == CaptionState::Pressed {
                        button.show(CaptionState::Hover);
                        button.send(CaptionState::Click);
                    }
                    return LRESULT(0);
                }
                WM_NCDESTROY => {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(data));
                }
                _ => {}
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}
