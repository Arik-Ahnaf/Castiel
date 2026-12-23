//! What keeps the app reachable while its window is hidden: the tray icon, the shortcut,
//! and starting the app a second time.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui::Context;
use image::RgbaImage;

use crate::shortcut::Shortcut;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(windows)]
use windows as platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Show the window.
    Show,
    /// Close the app, and don't just hide its window.
    Quit,
}

/// Another copy of the app is running already. It was asked to show its window.
#[derive(Debug)]
pub struct AlreadyRunning;

pub struct Background {
    remote: Remote,
    receiver: Receiver<Request>,
    /// Whether the window can be opened again after it was hidden.
    can_hide: bool,
    platform: Option<platform::Platform>,
}

impl Background {
    pub fn start() -> Result<Self, AlreadyRunning> {
        let (sender, receiver) = channel();
        let remote = Remote {
            sender,
            window: Arc::default(),
            asking: Arc::default(),
            refused: Arc::default(),
        };
        let platform = platform::Platform::start(&remote)?;
        Ok(Self {
            can_hide: platform.is_some(),
            platform,
            remote,
            receiver,
        })
    }

    /// Lets tests hide the window, without anything that could open it again.
    #[doc(hidden)]
    pub fn for_tests() -> Self {
        let (sender, receiver) = channel();
        Self {
            can_hide: true,
            platform: None,
            remote: Remote {
                sender,
                window: Arc::default(),
                asking: Arc::default(),
                refused: Arc::default(),
            },
            receiver,
        }
    }

    pub fn can_hide(&self) -> bool {
        self.can_hide
    }

    /// Whether the desktop may be asking the user something, in a dialog that takes the focus.
    pub fn is_asking(&self) -> bool {
        self.remote.asking.load(Ordering::Relaxed)
    }

    /// Sets the system's shortcut that shows the window, instead of the last one.
    pub fn set_shortcut(&self, shortcut: Option<Shortcut>) {
        self.remote.asking.store(false, Ordering::Relaxed);
        self.remote.refused.store(false, Ordering::Relaxed);
        if let Some(platform) = &self.platform {
            platform.set_shortcut(&self.remote, shortcut);
        }
    }

    /// Whether the last shortcut couldn't be set. Only says so once.
    pub fn was_refused(&self) -> bool {
        self.remote.refused.swap(false, Ordering::Relaxed)
    }

    /// Sets the window that has to handle the requests from now on.
    pub fn set_window(&self, ctx: &Context) {
        *self.remote.window() = Some(ctx.clone());
    }

    /// The next request, if there is one.
    pub fn poll(&self) -> Option<Request> {
        self.receiver.try_recv().ok()
    }

    /// Waits for the next request while there is no window.
    pub fn wait(&self) -> Request {
        *self.remote.window() = None;
        self.receiver.recv().unwrap_or(Request::Quit)
    }
}

/// Sends requests to the window from other threads.
#[derive(Clone)]
struct Remote {
    sender: Sender<Request>,
    window: Arc<Mutex<Option<Context>>>,
    /// Whether the desktop is asking the user to allow the shortcut.
    asking: Arc<AtomicBool>,
    /// Whether the shortcut couldn't be set.
    refused: Arc<AtomicBool>,
}

impl Remote {
    fn window(&self) -> std::sync::MutexGuard<'_, Option<Context>> {
        self.window.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&self, request: Request) {
        // This only fails when the app is closing.
        let _ = self.sender.send(request);
        self.wake();
    }

    fn refuse(&self) {
        self.refused.store(true, Ordering::Relaxed);
        self.wake();
    }

    fn wake(&self) {
        if let Some(ctx) = &*self.window() {
            ctx.request_repaint();
        }
    }
}

/// The logo in the size of a tray icon.
fn icon() -> RgbaImage {
    let logo = image::load_from_memory(include_bytes!("../../assets/icons/logo.png"))
        .expect("the logo is a valid image")
        .into_rgba8();
    image::imageops::thumbnail(&logo, 64, 64)
}

/// Whether a mouse button is held down, which may be a drag from another window.
pub fn mouse_is_down() -> bool {
    platform::mouse_is_down()
}
