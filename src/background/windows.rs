//! The tray icon and the shortcut on Windows. Both need a thread that handles window
//! messages, so they get their own.

use std::ptr::null;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentThreadId, INFINITE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, DispatchMessageW, GetMessageW, MSG, PostThreadMessageW,
    TranslateMessage, WM_QUIT,
};
use windows_sys::w;

use super::{AlreadyRunning, Remote, Request};
use crate::shortcut::Shortcut;

#[derive(Default)]
pub struct Platform {
    shortcut: Mutex<Option<ActiveShortcut>>,
}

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
            // It disappears when it is dropped.
            let _tray =
                add_tray_icon(&remote).inspect_err(|error| eprintln!("No tray icon: {error}"));
            handle_messages();
        });
        Ok(Some(Self::default()))
    }

    pub fn set_shortcut(&self, remote: &Remote, shortcut: Option<Shortcut>) {
        let mut active = self.shortcut.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = active.take() {
            last.remove();
        }
        let Some(shortcut) = shortcut else { return };
        *active = ActiveShortcut::set(remote, shortcut);
        if active.is_none() {
            remote.refuse();
        }
    }
}

/// A shortcut, and the thread that handles its messages.
struct ActiveShortcut {
    thread: JoinHandle<()>,
    thread_id: u32,
}

impl ActiveShortcut {
    /// `None` if the shortcut can't be set, for example because another app uses it.
    fn set(remote: &Remote, shortcut: Shortcut) -> Option<Self> {
        let remote = remote.clone();
        let (sender, receiver) = channel();
        let thread = std::thread::spawn(move || match register_shortcut(&remote, shortcut) {
            Ok(_manager) => {
                // SAFETY: this has no requirements.
                let _ = sender.send(unsafe { GetCurrentThreadId() });
                handle_messages();
            }
            Err(error) => eprintln!("No global shortcut: {error}"),
        });
        // Without an id, the thread has ended.
        let thread_id = receiver.recv().ok()?;
        Some(Self { thread, thread_id })
    }

    /// Returns when the shortcut is free again.
    fn remove(self) {
        // SAFETY: the thread has a message queue, because it made a window for the shortcut.
        unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        let _ = self.thread.join();
    }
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

fn register_shortcut(
    remote: &Remote,
    shortcut: Shortcut,
) -> Result<GlobalHotKeyManager, Box<dyn std::error::Error>> {
    let manager = GlobalHotKeyManager::new()?;
    manager.register(shortcut.hotkey().parse::<HotKey>()?)?;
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
