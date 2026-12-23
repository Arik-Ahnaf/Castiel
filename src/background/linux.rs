//! The desktop's D-Bus services: a name that only one copy of the app can own, the tray
//! icon, and the shortcut through the desktop portal. This works on Wayland and X11.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use zbus::blocking::{Connection, Proxy, connection};
use zbus::fdo::RequestNameFlags;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

use super::{AlreadyRunning, Remote, Request};

/// The same as the name of the `.desktop` file, by which the desktop knows the app.
const APP_ID: &str = "castiel";
const NAME: &str = "io.github.arik_ahnaf.Castiel";
const PATH: &str = "/io/github/arik_ahnaf/Castiel";
const APPLICATION: &str = "org.freedesktop.Application";

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

type Options<'a> = HashMap<&'a str, Value<'a>>;

pub struct Platform {
    /// Owns the app's name while it is open.
    _connection: Connection,
    /// Waits before it asks for the shortcut.
    shortcut: std::thread::Thread,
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
        let remote = remote.clone();
        let shortcut = std::thread::spawn(move || {
            // The desktop may show a dialog, which must not end up behind the window.
            std::thread::park();
            if let Err(error) = listen_for_shortcut(&remote) {
                eprintln!("No global shortcut: {error}");
            }
        });
        let shortcut = shortcut.thread().clone();
        Ok(Some(Self {
            _connection: connection,
            shortcut,
        }))
    }

    pub fn window_is_shown(&self) {
        self.shortcut.unpark();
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

/// Asks the desktop for the shortcut, and waits for it to be pressed. Some desktops show
/// a dialog the first time.
fn listen_for_shortcut(remote: &Remote) -> zbus::Result<()> {
    let connection = Connection::session()?;
    // Only works if the app's `.desktop` file is installed. Otherwise the desktop takes
    // the app for the program that started it, such as a terminal.
    let registry = Some("org.freedesktop.host.portal.Registry");
    let arguments = (APP_ID, Options::new());
    let _ = connection.call_method(Some(PORTAL), PORTAL_PATH, registry, "Register", &arguments);

    let interface = "org.freedesktop.portal.GlobalShortcuts";
    let portal = Proxy::new(&connection, PORTAL, PORTAL_PATH, interface)?;
    let session = respond(&connection, |token| {
        let options = Options::from([
            ("handle_token", token.into()),
            ("session_handle_token", "castiel".into()),
        ]);
        portal.call_method("CreateSession", &options)
    })?;
    let session = session
        .get("session_handle")
        .and_then(|handle| handle.downcast_ref::<String>().ok())
        .ok_or_else(|| zbus::Error::Failure("the portal gave no session".to_owned()))?;
    let session = ObjectPath::try_from(session)?;

    let presses = portal.receive_signal("Activated")?;
    remote.asking.store(true, Ordering::Relaxed);
    let answer = respond(&connection, |token| {
        let shortcut = Options::from([
            ("description", "Open Castiel".into()),
            ("preferred_trigger", "CTRL+ALT+m".into()),
        ]);
        let shortcuts = [("open", shortcut)];
        let options = Options::from([("handle_token", token.into())]);
        portal.call_method("BindShortcuts", &(&session, &shortcuts[..], "", options))
    });
    remote.asking.store(false, Ordering::Relaxed);
    answer?;
    // There is only one shortcut, so it doesn't matter which one was pressed.
    for _ in presses {
        remote.send(Request::Show);
    }
    Ok(())
}

/// Calls a method of the portal, which gets a token, and waits for the portal's response.
fn respond(
    connection: &Connection,
    call: impl FnOnce(&'static str) -> zbus::Result<zbus::Message>,
) -> zbus::Result<HashMap<String, OwnedValue>> {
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
    let (code, results): (u32, HashMap<String, OwnedValue>) = response.body().deserialize()?;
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
