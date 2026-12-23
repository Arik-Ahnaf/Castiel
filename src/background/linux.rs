//! The desktop's D-Bus services: a name that only one copy of the app can own, the tray
//! icon, and the shortcut through the desktop portal. This works on Wayland and X11.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use zbus::blocking::{Connection, Proxy, connection};
use zbus::fdo::RequestNameFlags;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

use super::{AlreadyRunning, Remote, Request};
use crate::shortcut::Shortcut;

/// The same as the name of the `.desktop` file, by which the desktop knows the app.
const APP_ID: &str = "castiel";
const NAME: &str = "io.github.arik_ahnaf.Castiel";
const PATH: &str = "/io/github/arik_ahnaf/Castiel";
const APPLICATION: &str = "org.freedesktop.Application";

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

type Options<'a> = HashMap<&'a str, Value<'a>>;
type Answer = HashMap<String, OwnedValue>;

pub struct Platform {
    /// Owns the app's name while it is open.
    _connection: Connection,
    shortcut: Mutex<Option<ActiveShortcut>>,
}

/// A shortcut, and the thread that waits for it.
struct ActiveShortcut {
    connection: Connection,
    shortcut: Shortcut,
    replaced: Arc<AtomicBool>,
}

impl ActiveShortcut {
    fn remove(self) {
        self.replaced.store(true, Ordering::Relaxed);
        std::thread::spawn(move || {
            let _ = self.connection.close();
            forget_shortcut(self.shortcut);
        });
    }
}

impl Platform {
    /// `None` if there is no D-Bus, so that nothing could show a hidden window.
    pub fn start(remote: &Remote) -> Result<Option<Self>, AlreadyRunning> {
        let application = Application(remote.clone());
        let connection = connection::Builder::session()
            .and_then(|builder| builder.serve_at(PATH, application)?.build())
            .and_then(|connection| {
                // Without the flag, this copy would wait for the name instead of failing.
                connection.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into())?;
                Ok(connection)
            });
        let connection = match connection {
            Ok(connection) => connection,
            Err(zbus::Error::NameTaken) => {
                // If the other copy doesn't answer, a second window wouldn't help either.
                let _ = Connection::session().and_then(|connection| {
                    let options = Options::new();
                    connection.call_method(
                        Some(NAME),
                        PATH,
                        Some(APPLICATION),
                        "Activate",
                        &options,
                    )
                });
                return Err(AlreadyRunning);
            }
            Err(_) => return Ok(None),
        };

        let tray = Tray(remote.clone());
        std::thread::spawn(move || {
            // Desktops without a tray may get one later. The app works without it.
            if let Err(error) = tray.assume_sni_available(true).spawn() {
                eprintln!("No tray icon: {error}");
            }
        });
        Ok(Some(Self {
            _connection: connection,
            shortcut: Mutex::default(),
        }))
    }

    pub fn set_shortcut(&self, remote: &Remote, shortcut: Option<Shortcut>) {
        let mut active = self.shortcut.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = active.take() {
            last.remove();
        }
        let Some(shortcut) = shortcut else { return };
        let connection = match Connection::session() {
            Ok(connection) => connection,
            Err(error) => {
                eprintln!("No global shortcut: {error}");
                remote.refuse();
                return;
            }
        };
        let replaced = Arc::new(AtomicBool::new(false));
        *active = Some(ActiveShortcut {
            connection: connection.clone(),
            shortcut,
            replaced: replaced.clone(),
        });
        let remote = remote.clone();
        std::thread::spawn(move || {
            let result = listen_for_shortcut(connection, &remote, shortcut, &replaced);
            if let Err(error) = result
                && !replaced.load(Ordering::Relaxed)
            {
                eprintln!("No global shortcut: {error}");
                forget_shortcut(shortcut);
                remote.refuse();
            }
        });
    }
}

struct Application(Remote);

/// The standard interface for activating an app that is running.
#[zbus::interface(name = "org.freedesktop.Application")]
impl Application {
    fn activate(&self, _platform_data: HashMap<String, OwnedValue>) {
        self.0.send(Request::Show);
    }
}

struct Tray(Remote);

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        APP_ID.to_owned()
    }

    fn title(&self) -> String {
        "Castiel".to_owned()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let icon = super::icon();
        let (width, height) = (icon.width() as i32, icon.height() as i32);
        let mut data = icon.into_raw();
        for pixel in data.as_chunks_mut::<4>().0 {
            // From RGBA to ARGB.
            pixel.rotate_right(1);
        }
        vec![ksni::Icon {
            width,
            height,
            data,
        }]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.0.send(Request::Show);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let item = |label: &str, request| {
            StandardItem {
                label: label.to_owned(),
                activate: Box::new(move |tray: &mut Self| tray.0.send(request)),
                ..Default::default()
            }
            .into()
        };
        vec![
            item("Open Castiel", Request::Show),
            item("Quit", Request::Quit),
        ]
    }
}

/// A session with the desktop's service for shortcuts.
struct Session {
    connection: Connection,
    portal: Proxy<'static>,
    handle: ObjectPath<'static>,
}

impl Session {
    fn open(connection: Connection) -> zbus::Result<Self> {
        // Only works if the app's `.desktop` file is installed. Otherwise the desktop takes
        // the app for the program that started it, such as a terminal.
        let registry = Some("org.freedesktop.host.portal.Registry");
        let arguments = (APP_ID, Options::new());
        let _ = connection.call_method(Some(PORTAL), PORTAL_PATH, registry, "Register", &arguments);

        let interface = "org.freedesktop.portal.GlobalShortcuts";
        let portal = Proxy::new(&connection, PORTAL, PORTAL_PATH, interface)?;
        let answer = respond(&connection, |token| {
            let options = Options::from([
                ("handle_token", token.into()),
                ("session_handle_token", "castiel".into()),
            ]);
            portal.call_method("CreateSession", &options)
        })?;
        let handle = answer
            .get("session_handle")
            .and_then(|handle| handle.downcast_ref::<String>().ok())
            .ok_or_else(|| zbus::Error::Failure("the portal gave no session".to_owned()))?;
        let handle = ObjectPath::try_from(handle)?;
        Ok(Self {
            connection,
            portal,
            handle,
        })
    }

    /// Asks for one shortcut, or for none.
    fn bind(&self, shortcut: Option<Shortcut>) -> zbus::Result<Answer> {
        let id = shortcut.map(shortcut_id).unwrap_or_default();
        let shortcuts = shortcut.map(|shortcut| {
            let description = Options::from([
                ("description", "Open Castiel".into()),
                ("preferred_trigger", shortcut.xdg().into()),
            ]);
            (id.as_str(), description)
        });
        respond(&self.connection, |token| {
            let options = Options::from([("handle_token", token.into())]);
            let arguments = (&self.handle, shortcuts.as_slice(), "", options);
            self.portal.call_method("BindShortcuts", &arguments)
        })
    }
}

/// The desktop remembers the keys for each id, so other keys need another one.
fn shortcut_id(shortcut: Shortcut) -> String {
    format!("open-{}", shortcut.xdg().to_lowercase().replace('+', "-"))
}

/// Lets the desktop forget a shortcut, so that its keys are free, and so that the desktop asks
/// again the next time. Otherwise it even remembers a refusal.
fn forget_shortcut(shortcut: Shortcut) {
    let result = Connection::session().and_then(|connection| {
        let session = Session::open(connection)?;
        let known = respond(&session.connection, |token| {
            let options = Options::from([("handle_token", token.into())]);
            let arguments = (&session.handle, options);
            session.portal.call_method("ListShortcuts", &arguments)
        })?;
        if find_shortcut(&known, shortcut).is_some() {
            // KDE only removes what was set in the same session. It doesn't ask here, because
            // it knows the shortcut.
            session.bind(Some(shortcut))?;
            session.bind(None)?;
        }
        Ok(())
    });
    if let Err(error) = result {
        eprintln!("The desktop may still list the shortcut: {error}");
    }
}

/// Asks the desktop for the shortcut, and waits for it to be pressed. Some desktops show
/// a dialog the first time.
fn listen_for_shortcut(
    connection: Connection,
    remote: &Remote,
    shortcut: Shortcut,
    replaced: &AtomicBool,
) -> zbus::Result<()> {
    let session = Session::open(connection)?;
    let presses = session.portal.receive_signal("Activated")?;
    remote.asking.store(true, Ordering::Relaxed);
    let answer = session.bind(Some(shortcut));
    if replaced.load(Ordering::Relaxed) {
        return Ok(());
    }
    remote.asking.store(false, Ordering::Relaxed);
    // The user may have refused the shortcut before, or removed its keys.
    let keys = find_shortcut(&answer?, shortcut)
        .and_then(|details| details.get("trigger_description")?.downcast_ref().ok());
    if keys.is_some_and(|keys: String| keys.is_empty()) {
        return Err(zbus::Error::Failure("it has no keys".to_owned()));
    }
    // There is only one shortcut, so it doesn't matter which one was pressed.
    for _ in presses {
        if replaced.load(Ordering::Relaxed) {
            break;
        }
        remote.send(Request::Show);
    }
    Ok(())
}

/// What the desktop says about the shortcut in its answer.
fn find_shortcut(answer: &Answer, shortcut: Shortcut) -> Option<Answer> {
    let shortcuts = answer.get("shortcuts")?.clone();
    let shortcuts = Vec::<(String, Answer)>::try_from(shortcuts).ok()?;
    let id = shortcut_id(shortcut);
    let mut shortcuts = shortcuts.into_iter();
    Some(shortcuts.find(|(name, _)| *name == id)?.1)
}

/// Calls a method of the portal, which gets a token, and waits for the portal's response.
fn respond(
    connection: &Connection,
    call: impl FnOnce(&'static str) -> zbus::Result<zbus::Message>,
) -> zbus::Result<Answer> {
    const TOKEN: &str = "castiel";
    let sender = connection
        .unique_name()
        .map(|name| name.trim_start_matches(':').replace('.', "_"))
        .unwrap_or_default();
    let path = format!("{PORTAL_PATH}/request/{sender}/{TOKEN}");
    let request = Proxy::new(connection, PORTAL, path, "org.freedesktop.portal.Request")?;
    let mut responses = request.receive_signal("Response")?;
    call(TOKEN)?;
    let response = responses
        .next()
        .ok_or_else(|| zbus::Error::Failure("the portal is gone".to_owned()))?;
    let (code, results): (u32, Answer) = response.body().deserialize()?;
    if code == 0 {
        Ok(results)
    } else {
        Err(zbus::Error::Failure("it wasn't allowed".to_owned()))
    }
}

/// Wayland doesn't tell, and there dropping files on the window doesn't work anyway.
pub fn mouse_is_down() -> bool {
    false
}
