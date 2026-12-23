//! The tray icon and the shortcut on Windows. Both need a thread that handles window
//! messages, so they get their own.

use std::ptr::null;
use std::sync::Arc;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, DispatchMessageW, GetMessageW, MSG, TranslateMessage,
};
use windows_sys::w;

use super::{AlreadyRunning, Remote, Request};

pub struct Platform;

impl Platform {
    pub fn start(remote: &Remote) -> Result<Option<Self>, AlreadyRunning> {
        // The first copy creates this event, and the others only set it. It lasts until the
        // process ends.
        // SAFETY: the name is a valid string, and the other arguments are optional.
        let (event, error) = unsafe {
            let event = CreateEventW(null(), 0, 0, w!("Local\\Castiel-show"));
            (event, GetLastError())
        };
        if event.is_null() {
            return Ok(None);
        }
        if error == ERROR_ALREADY_EXISTS {
            // SAFETY: the event was opened above. The user just started this copy, so it
            // may let the other one come to the front.
            unsafe {
                AllowSetForegroundWindow(ASFW_ANY);
                SetEvent(event);
            }
            return Err(AlreadyRunning);
        }

        let event = Event(event);
        let starts = remote.clone();
        std::thread::spawn(move || {
            while event.wait() {
                starts.send(Request::Show);
            }
        });
        let remote = remote.clone();
        std::thread::spawn(move || {
            // They disappear when they are dropped.
            let _shortcut = register_shortcut(&remote)
                .inspect_err(|error| eprintln!("No global shortcut: {error}"));
            let _tray =
                add_tray_icon(&remote).inspect_err(|error| eprintln!("No tray icon: {error}"));
            handle_messages();
        });
        Ok(Some(Self))
    }

    pub fn window_is_shown(&self) {}
}

struct Event(HANDLE);

// SAFETY: events can be used from any thread.
unsafe impl Send for Event {}

impl Event {
    /// Waits until another copy of the app is started.
    fn wait(&self) -> bool {
        // SAFETY: the event is never closed.
        unsafe { WaitForSingleObject(self.0, INFINITE) == WAIT_OBJECT_0 }
    }
}

fn register_shortcut(remote: &Remote) -> global_hotkey::Result<GlobalHotKeyManager> {
    let manager = GlobalHotKeyManager::new()?;
    let shortcut = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyM);
    manager.register(shortcut)?;
    let remote = remote.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            remote.send(Request::Show);
        }
    }));
    Ok(manager)
}

fn add_tray_icon(remote: &Remote) -> Result<tray_icon::TrayIcon, Box<dyn std::error::Error>> {
    let open = MenuItem::new("Open Castiel", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::with_items(&[&open, &quit])?;
    let quit = quit.id().clone();
    let chosen = remote.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        chosen.send(if event.id == quit {
            Request::Quit
        } else {
            Request::Show
        });
    })));
    let clicked = remote.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            clicked.send(Request::Show);
        }
    }));
    let icon = super::icon();
    let (width, height) = icon.dimensions();
    let tray = TrayIconBuilder::new()
        .with_tooltip("Castiel")
        .with_icon(Icon::from_rgba(icon.into_raw(), width, height)?)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;
    Ok(tray)
}

fn handle_messages() {
    let mut message = MSG::default();
    // SAFETY: the message is only used after it was filled in.
    unsafe {
        while GetMessageW(&raw mut message, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

pub fn mouse_is_down() -> bool {
    [VK_LBUTTON, VK_RBUTTON]
        .into_iter()
        // SAFETY: this has no requirements. The highest bit says that the button is down.
        .any(|button| unsafe { GetAsyncKeyState(i32::from(button)) } < 0)
}
