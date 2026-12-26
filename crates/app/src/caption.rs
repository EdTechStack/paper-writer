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

/// A window button the page draws off the Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CaptionButton {
    Minimize,
    Maximize,
    Close,
}

/// The desktop's button layout (`gtk-decoration-layout`): each side in drawing order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "window://caption-layout")]
pub struct CaptionLayout {
    pub left: Vec<CaptionButton>,
    pub right: Vec<CaptionButton>,
}

/// GTK's default when no settings daemon sets the layout.
#[cfg(target_os = "linux")]
const DEFAULT_DECORATION_LAYOUT: &str = "menu:minimize,maximize,close";

/// Parse `gtk-decoration-layout` (e.g. `icon,menu:minimize,maximize,close`).
/// Names are comma-separated; `:` separates left from right. Unknown names
/// (menu, icon, …) are not drawn by the page and are ignored.
pub fn parse_decoration_layout(raw: &str) -> CaptionLayout {
    let (left, right) = match raw.split_once(':') {
        Some((left, right)) => (left, right),
        None => ("", raw),
    };
    CaptionLayout { left: parse_decoration_side(left), right: parse_decoration_side(right) }
}

fn parse_decoration_side(raw: &str) -> Vec<CaptionButton> {
    let mut buttons = Vec::new();
    for name in raw.split(',') {
        let button = match name.trim().to_ascii_lowercase().as_str() {
            "minimize" => Some(CaptionButton::Minimize),
            "maximize" => Some(CaptionButton::Maximize),
            "close" => Some(CaptionButton::Close),
            _ => None,
        };
        if let Some(button) = button
            && !buttons.contains(&button)
        {
            buttons.push(button);
        }
    }
    buttons
}

/// What a double click on the title bar does (`gtk-titlebar-double-click`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlebarDoubleClick {
    Maximize,
    Minimize,
    None,
}

pub fn parse_titlebar_double_click(raw: &str) -> TitlebarDoubleClick {
    match raw.trim().to_ascii_lowercase().as_str() {
        "minimize" => TitlebarDoubleClick::Minimize,
        "none" => TitlebarDoubleClick::None,
        _ => TitlebarDoubleClick::Maximize,
    }
}

/// Window state the page needs: tiled windows keep the 1 px edge; a composited
/// screen can blend the RGBA window's rounded corners, an uncomposited one
/// cannot (the page falls back to square corners and the line).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CaptionWindowState {
    pub maximized: bool,
    pub tiled: bool,
    pub fullscreen: bool,
    pub composited: bool,
}

/// `window://composited`: the desktop compositor appeared or went away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "window://composited")]
pub struct CompositedChanged {
    pub composited: bool,
}

#[cfg(target_os = "linux")]
fn gtk_decoration_layout() -> Option<String> {
    use gtk::prelude::*;
    gtk::Settings::default().and_then(|s| s.gtk_decoration_layout()).map(|s| s.to_string())
}

/// Current layout. Off Linux (dev previews with `VITE_TW_PLATFORM=linux`) use
/// GNOME's default so the board 17A matches.
pub fn current_layout() -> CaptionLayout {
    #[cfg(target_os = "linux")]
    {
        parse_decoration_layout(gtk_decoration_layout().as_deref().unwrap_or(DEFAULT_DECORATION_LAYOUT))
    }
    #[cfg(not(target_os = "linux"))]
    {
        parse_decoration_layout(":close")
    }
}

/// Live layout changes from the desktop's settings daemon.
pub fn install_layout_listener<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        use tauri_specta::Event;
        if let Some(settings) = gtk::Settings::default() {
            let app = app.clone();
            settings.connect_gtk_decoration_layout_notify(move |settings| {
                let raw = settings.gtk_decoration_layout();
                let layout = parse_decoration_layout(raw.as_deref().unwrap_or(DEFAULT_DECORATION_LAYOUT));
                if let Err(e) = layout.emit(&app) {
                    tracing::warn!("emit window://caption-layout failed: {e}");
                }
            });
        }
        if let Some(screen) = gtk::gdk::Screen::default() {
            let app = app.clone();
            screen.connect_composited_changed(move |screen| {
                let event = CompositedChanged { composited: screen.is_composited() };
                if let Err(e) = event.emit(&app) {
                    tracing::warn!("emit window://composited failed: {e}");
                }
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
    }
}

/// Run a GTK call on the main thread and wait for its result.
#[cfg(target_os = "linux")]
fn on_main_thread<R: Send + 'static>(
    schedule: impl FnOnce(Box<dyn FnOnce() + Send>) -> tauri::Result<()>,
    f: impl FnOnce() -> R + Send + 'static,
) -> AppResult<R> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    schedule(Box::new(move || {
        let _ = tx.send(f());
    }))
    .map_err(|e| tw_core::AppError::internal("Could not reach the window").with_detail(e.to_string()))?;
    rx.recv().map_err(|e| tw_core::AppError::internal("Could not reach the window").with_detail(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn caption_layout(app: tauri::AppHandle) -> AppResult<CaptionLayout> {
    #[cfg(target_os = "linux")]
    {
        on_main_thread(|f| app.run_on_main_thread(f), current_layout)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        Ok(current_layout())
    }
}

#[tauri::command]
#[specta::specta]
pub async fn caption_double_click(window: tauri::WebviewWindow) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        if !window.is_resizable().unwrap_or(true) {
            return Ok(());
        }
        let raw = on_main_thread(
            |f| window.run_on_main_thread(f),
            || {
                use gtk::prelude::*;
                gtk::Settings::default()
                    .and_then(|s| s.gtk_titlebar_double_click())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "maximize".into())
            },
        )?;
        let result = match parse_titlebar_double_click(&raw) {
            TitlebarDoubleClick::Minimize => window.minimize(),
            TitlebarDoubleClick::Maximize => {
                if window.is_fullscreen().unwrap_or(false) {
                    Ok(())
                } else if window.is_maximized().unwrap_or(false) {
                    window.unmaximize()
                } else {
                    window.maximize()
                }
            }
            TitlebarDoubleClick::None => Ok(()),
        };
        result
            .map_err(|e| tw_core::AppError::internal("Could not change the window state").with_detail(e.to_string()))?;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = window;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn caption_window_state(window: tauri::WebviewWindow) -> AppResult<CaptionWindowState> {
    let maximized = window.is_maximized().unwrap_or(false);
    let fullscreen = window.is_fullscreen().unwrap_or(false);
    #[cfg(target_os = "linux")]
    let (tiled, composited) = {
        let target = window.clone();
        on_main_thread(
            |f| window.run_on_main_thread(f),
            move || {
                use gtk::prelude::*;
                let gtk_window = target.gtk_window().ok();
                let tiled = gtk_window
                    .as_ref()
                    .and_then(|w| w.window().map(|g| g.state().contains(gtk::gdk::WindowState::TILED)))
                    .unwrap_or(false);
                let composited = gtk_window
                    .as_ref()
                    .and_then(|w| gtk::prelude::WidgetExt::screen(w).map(|screen| screen.is_composited()))
                    .unwrap_or(false);
                (tiled, composited)
            },
        )?
    };
    #[cfg(not(target_os = "linux"))]
    let (tiled, composited) = (false, true);
    Ok(CaptionWindowState { maximized, tiled, fullscreen, composited })
}

/// Paint gate for the RGBA Linux window: hidden start (opacity 0) and a white
/// opaque fallback while there is no compositor; revealed once the page painted.
#[tauri::command]
#[specta::specta]
pub async fn caption_window_surface(window: tauri::WebviewWindow, opacity: f64, transparent: bool) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        let target = window.clone();
        on_main_thread(
            |f| window.run_on_main_thread(f),
            move || {
                use gtk::prelude::*;
                if let Ok(gtk_window) = target.gtk_window() {
                    gtk_window.set_opacity(opacity.clamp(0.0, 1.0));
                }
            },
        )?;
        let color =
            if transparent { tauri::webview::Color(0, 0, 0, 0) } else { tauri::webview::Color(255, 255, 255, 255) };
        window.set_background_color(Some(color)).map_err(|e| {
            tw_core::AppError::internal("Could not change the window surface").with_detail(e.to_string())
        })?;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (window, opacity, transparent);
    Ok(())
}

/// Right click on the title bar: ask the desktop for its window menu. Wayland
/// compositors and some X11 WMs do not offer one; this is best-effort.
#[tauri::command]
#[specta::specta]
pub async fn caption_window_menu(window: tauri::WebviewWindow, x: f64, y: f64) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        let target = window.clone();
        let _ = on_main_thread(
            |f| window.run_on_main_thread(f),
            move || {
                use gtk::glib::translate::*;
                use gtk::prelude::*;
                if let Ok(gtk_window) = target.gtk_window()
                    && let Some(gdk_window) = gtk_window.window()
                {
                    let mut event = gtk::gdk::Event::new(gtk::gdk::EventType::ButtonPress);
                    // SAFETY: ButtonPress is a GdkEventButton; GDK takes the window ref when the event is freed.
                    unsafe {
                        let raw = <gtk::gdk::Event as gtk::glib::translate::ToGlibPtrMut<
                            '_,
                            *mut gtk::gdk::ffi::GdkEvent,
                        >>::to_glib_none_mut(&mut event)
                        .0;
                        let ptr = raw as *mut gtk::gdk::ffi::GdkEventButton;
                        let win = gdk_window.to_glib_none().0;
                        gtk::glib::gobject_ffi::g_object_ref(win as *mut _);
                        (*ptr).window = win;
                        if let Some(pointer) = gtk_window.display().default_seat().and_then(|seat| seat.pointer()) {
                            let device = pointer.to_glib_none().0;
                            gtk::glib::gobject_ffi::g_object_ref(device as *mut _);
                            (*ptr).device = device;
                        }
                        (*ptr).send_event = 1;
                        (*ptr).time = 0;
                        (*ptr).button = 3;
                        (*ptr).x = x;
                        (*ptr).y = y;
                        // GDK counts in logical pixels, as the page does.
                        let (x_root, y_root) = gdk_window.root_coords(x as i32, y as i32);
                        (*ptr).x_root = x_root.into();
                        (*ptr).y_root = y_root.into();
                    }
                    let _ = gdk_window.show_window_menu(&mut event);
                }
            },
        );
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (window, x, y);
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(left: &[CaptionButton], right: &[CaptionButton]) -> CaptionLayout {
        CaptionLayout { left: left.to_vec(), right: right.to_vec() }
    }

    #[test]
    fn parses_gtk_decoration_layouts() {
        use CaptionButton::{Close, Maximize, Minimize};
        // GNOME: close only, on the right.
        assert_eq!(parse_decoration_layout(":close"), layout(&[], &[Close]));
        // Custom left layout.
        assert_eq!(parse_decoration_layout("close:"), layout(&[Close], &[]));
        // Split, as on elementary OS.
        assert_eq!(parse_decoration_layout("close:maximize"), layout(&[Close], &[Maximize]));
        // KDE: icon and menu are not page buttons.
        assert_eq!(
            parse_decoration_layout("icon,menu:minimize,maximize,close"),
            layout(&[], &[Minimize, Maximize, Close])
        );
        // No buttons (tiling desktops) and no colon means the right side.
        assert_eq!(parse_decoration_layout(""), layout(&[], &[]));
        assert_eq!(parse_decoration_layout("minimize,close"), layout(&[], &[Minimize, Close]));
        // Unknown names, duplicates and spacing are ignored.
        assert_eq!(parse_decoration_layout(" icon , menu : close, banana, close "), layout(&[], &[Close]));
    }

    #[test]
    fn parses_titlebar_double_click() {
        assert_eq!(parse_titlebar_double_click("maximize"), TitlebarDoubleClick::Maximize);
        assert_eq!(parse_titlebar_double_click("minimize"), TitlebarDoubleClick::Minimize);
        assert_eq!(parse_titlebar_double_click("none"), TitlebarDoubleClick::None);
        assert_eq!(parse_titlebar_double_click("something-new"), TitlebarDoubleClick::Maximize);
    }
}
