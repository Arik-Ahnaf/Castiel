//! Finding new versions on GitHub, and installing them after asking.
//!
//! The network and the installation are handled on other threads.

mod install;
mod modal;
mod release;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{Context, OpenUrl};
use minisign_verify::PublicKey;
use semver::Version;
use serde::{Deserialize, Serialize};

pub use install::{Install, Restart};
use release::Progress;
pub use release::{Package, Release};

/// The minisign key that packages must be signed with. See PACKAGING.md.
const PUBLIC_KEY: &str = "RWQu3gaKYJEFJllDzdL+O+F0u9DaFECqr/t6V2uKKw2Vo4724BAKfIOZ";

/// What is remembered between starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    auto_update: bool,
    /// Don't offer this version again.
    skipped: Option<Version>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            auto_update: true,
            skipped: None,
        }
    }
}

/// Does nothing until it is started.
pub struct Updater {
    current: Version,
    preferences: Preferences,
    /// Where the preferences are saved. `None` until the updater is started.
    file: Option<PathBuf>,
    /// Where to look for the latest release.
    url: String,
    /// The key that packages must be signed with.
    key: PublicKey,
    install: Install,
    offer: Option<Offer>,
    installed: Option<Restart>,
    sender: Sender<Event>,
    receiver: Receiver<Event>,
}

/// A new version, as shown in the dialog.
struct Offer {
    release: Release,
    skip: bool,
    step: Step,
}

enum Step {
    Ask,
    Downloading(Arc<Progress>),
    /// Downloaded and verified. Asks before closing the app with an unsaved meme.
    Ready(Vec<u8>),
    Installing,
    Failed(String),
}

enum Event {
    Found(Release, Install),
    Downloaded(Result<Option<Vec<u8>>, String>),
    Installed(Result<Restart, String>),
}

impl Default for Updater {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            current: Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo checks the version"),
            preferences: Preferences::default(),
            file: None,
            url: release::LATEST_RELEASE.to_owned(),
            key: PublicKey::from_base64(PUBLIC_KEY).expect("the key is valid"),
            install: Install::Manual,
            offer: None,
            installed: None,
            sender,
            receiver,
        }
    }
}

impl Updater {
    /// Loads the preferences, and checks for a new version if that is turned on. Returns
    /// whether it is.
    pub fn start(&mut self, ctx: &Context) -> bool {
        self.file = dirs::config_dir().map(|folder| folder.join("castiel").join("updates.json"));
        let text = self
            .file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok());
        self.preferences = text
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        if self.preferences.auto_update {
            self.check(ctx);
        }
        self.preferences.auto_update
    }

    pub fn set_auto_update(&mut self, ctx: &Context, on: bool) {
        if self.preferences.auto_update != on {
            self.preferences.auto_update = on;
            self.save();
            if on && self.file.is_some() {
                self.check(ctx);
            }
        }
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let text = serde_json::to_string_pretty(&self.preferences).expect("they are plain data");
        let folder = file.parent().expect("the file is in a folder");
        // Nothing depends on this. At worst, the app offers a skipped version again.
        let _ = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(file, text));
    }

    /// Looks for a new version. Being offline is normal, so failures aren't shown.
    fn check(&self, ctx: &Context) {
        let (url, current) = (self.url.clone(), self.current.clone());
        self.run(ctx, move || {
            install::clean_up();
            let mut install = Install::Manual;
            let detect = || {
                install = Install::detect();
                install.clone()
            };
            let release = release::find_newer(&url, &current, detect);
            Some(Event::Found(release.ok()??, install))
        });
    }

    fn run(&self, ctx: &Context, job: impl FnOnce() -> Option<Event> + Send + 'static) {
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Some(event) = job() {
                // This only fails when the app is closing.
                let _ = sender.send(event);
                ctx.request_repaint();
            }
        });
    }

    /// Opens the dialog for a release.
    pub fn offer(&mut self, release: Release) {
        self.offer = Some(Offer {
            release,
            skip: false,
            step: Step::Ask,
        });
    }

    /// Opens the dialog with the example from the design.
    pub fn demo(&mut self) {
        self.current = Version::new(1, 0, 0);
        self.offer(Release {
            version: Version::new(1, 1, 0),
            notes: [
                "- New color picker",
                "- Align text and layers",
                "- Bug fixes",
            ]
            .map(str::to_owned)
            .to_vec(),
            page: "https://github.com/Arik-Ahnaf/Castiel/releases".to_owned(),
            package: None,
        });
    }

    pub fn is_open(&self) -> bool {
        self.offer.is_some()
    }

    /// Whether an update is on its way, which ends with closing the app.
    pub fn is_updating(&self) -> bool {
        self.offer
            .as_ref()
            .is_some_and(|offer| !matches!(offer.step, Step::Ask | Step::Failed(_)))
    }

    /// Set once an update was installed. The app has to close now.
    pub fn installed(&self) -> Option<&Restart> {
        self.installed.as_ref()
    }

    /// Handles what other threads finished, and shows the dialog if there is something to
    /// ask. `unsaved` says whether closing the app would lose a meme.
    pub fn show(&mut self, ctx: &Context, unsaved: bool) {
        while let Ok(event) = self.receiver.try_recv() {
            self.handle(ctx, event, unsaved);
        }
        let Some(offer) = &mut self.offer else {
            return;
        };
        match modal::show(ctx, &self.current, offer) {
            Some(modal::Choice::Cancel) => self.cancel(),
            Some(modal::Choice::Update) => self.update(ctx),
            None => {}
        }
    }

    fn handle(&mut self, ctx: &Context, event: Event, unsaved: bool) {
        if let Event::Found(release, install) = event {
            let skipped = self.preferences.skipped.as_ref() == Some(&release.version);
            if self.offer.is_none() && self.preferences.auto_update && !skipped {
                self.install = install;
                self.offer(release);
            }
            return;
        }
        let Some(offer) = &mut self.offer else {
            return;
        };
        match (event, &offer.step) {
            (Event::Downloaded(Ok(Some(bytes))), Step::Downloading(_)) => {
                offer.step = Step::Ready(bytes);
                if !unsaved {
                    self.update(ctx);
                }
            }
            (Event::Downloaded(Err(error)), Step::Downloading(_))
            | (Event::Installed(Err(error)), Step::Installing) => {
                offer.step = Step::Failed(error);
            }
            (Event::Installed(Ok(restart)), Step::Installing) => {
                self.installed = Some(restart);
            }
            // From a download that was canceled.
            _ => {}
        }
    }

    fn cancel(&mut self) {
        let Some(offer) = self.offer.take() else {
            return;
        };
        if let Step::Downloading(progress) = &offer.step {
            progress.cancel();
        }
        if offer.skip {
            self.preferences.skipped = Some(offer.release.version);
            self.save();
        }
    }

    /// Takes the next step: download, install, or open the release in the browser.
    fn update(&mut self, ctx: &Context) {
        let Some(offer) = &mut self.offer else {
            return;
        };
        let Some(package) = offer.release.package.clone() else {
            ctx.open_url(OpenUrl::new_tab(&offer.release.page));
            self.offer = None;
            return;
        };
        if let Step::Ready(bytes) = &mut offer.step {
            let bytes = std::mem::take(bytes);
            offer.step = Step::Installing;
            let install = self.install.clone();
            self.run(ctx, move || {
                Some(Event::Installed(install.apply(&package.name, &bytes)))
            });
        } else {
            let key = self.key.clone();
            let progress = Arc::new(Progress::default());
            offer.step = Step::Downloading(progress.clone());
            self.run(ctx, move || {
                let result = release::download(&package, &key, &progress);
                Some(Event::Downloaded(result))
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::release::tests::{public_key, serve, sign};
    use super::*;
    use eframe::egui::Vec2;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use minisign::{KeyAlgorithm, KeyPair};
    use std::time::{Duration, Instant};

    /// The dialog on its own. The state says whether there is an unsaved meme.
    fn harness(updater: Updater, unsaved: bool) -> Harness<'static, Updater> {
        Harness::builder()
            .with_size(Vec2::splat(500.0))
            .with_max_steps(20)
            .build_ui_state(
                move |ui, updater: &mut Updater| {
                    egui_extras::install_image_loaders(ui.ctx());
                    updater.show(ui.ctx(), unsaved);
                },
                updater,
            )
    }

    /// Runs the dialog until `done`, while other threads work.
    fn wait(harness: &mut Harness<'_, Updater>, done: impl Fn(&Updater) -> bool) {
        let start = Instant::now();
        while !done(harness.state()) {
            assert!(start.elapsed() < Duration::from_secs(10), "took too long");
            std::thread::sleep(Duration::from_millis(5));
            harness.step();
        }
        harness.run_steps(4);
    }

    fn step(updater: &Updater) -> Option<&Step> {
        updater.offer.as_ref().map(|offer| &offer.step)
    }

    #[test]
    fn preferences_survive_a_restart_and_bad_files() {
        let skipped = Preferences {
            auto_update: false,
            skipped: Some(Version::new(1, 1, 0)),
        };
        let text = serde_json::to_string(&skipped).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&text).unwrap(), skipped);
        let empty = serde_json::from_str::<Preferences>("{}").unwrap();
        assert_eq!(empty, Preferences::default());
    }

    #[test]
    fn a_skipped_version_is_not_offered_again() {
        let mut updater = Updater::default();
        updater.demo();
        let release = updater.offer.as_ref().unwrap().release.clone();
        let mut harness = harness(updater, false);
        harness.run();
        harness.get_by_label("Skip this version").click();
        harness.run();
        harness.get_by_label("Cancel").click();
        harness.run();
        assert!(!harness.state().is_open());

        let ctx = harness.ctx.clone();
        let updater = harness.state_mut();
        updater.handle(&ctx, Event::Found(release.clone(), Install::Manual), false);
        assert!(!updater.is_open());
        let next = Release {
            version: Version::new(1, 2, 0),
            ..release
        };
        updater.handle(&ctx, Event::Found(next, Install::Manual), false);
        assert!(updater.is_open());
    }

    /// Finds, downloads, verifies and installs an update from a local server.
    #[test]
    fn an_update_is_installed_after_asking() {
        let keys = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::SlhDsa).unwrap();
        let folder = std::env::temp_dir().join(format!("castiel-update-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Castiel.AppImage");
        std::fs::write(&file, "old").unwrap();

        let name = "castiel-9.0.0-x86_64.AppImage";
        let bytes = b"new version".to_vec();
        let signature = sign(&keys, &bytes, &format!("file:{name}"));
        let (length, signature_length) = (bytes.len(), signature.len());
        let files = serve(vec![
            ("/app", bytes.clone(), length),
            ("/app.minisig", signature, signature_length),
        ]);
        let json = format!(
            r#"{{"tag_name": "v9.0.0", "html_url": "", "body": "- Faster", "assets": [
                {{"name": "{name}", "browser_download_url": "{files}/app", "size": {length}}},
                {{"name": "{name}.minisig", "browser_download_url": "{files}/app.minisig", "size": 1}}
            ]}}"#
        );
        let json_length = json.len();
        let api = serve(vec![("/latest", json.into_bytes(), json_length)]);

        let install = Install::AppImage(file.clone());
        let release = release::find_newer(&format!("{api}/latest"), &Version::new(1, 0, 0), || {
            install.clone()
        });
        let updater = Updater {
            key: public_key(&keys),
            ..Updater::default()
        };
        let mut harness = harness(updater, true);
        let ctx = harness.ctx.clone();
        let found = Event::Found(release.unwrap().unwrap(), install);
        harness.state_mut().handle(&ctx, found, true);
        harness.run_steps(4);

        // Nothing is downloaded before the user agrees, or installed before the meme is safe.
        assert!(matches!(step(harness.state()), Some(Step::Ask)));
        harness.get_by_label("Update").click();
        wait(&mut harness, |updater| {
            matches!(step(updater), Some(Step::Ready(_)))
        });
        assert_eq!(std::fs::read(&file).unwrap(), b"old");
        harness.get_by_label("Install").click();
        wait(&mut harness, |_| std::fs::read(&file).unwrap() == bytes);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    #[ignore = "needs a graphics driver and the Lovelo font"]
    fn render_every_step() {
        let steps = [
            ("downloading", Step::Downloading(Arc::default())),
            ("ready", Step::Ready(Vec::new())),
            ("installing", Step::Installing),
            (
                "failed",
                Step::Failed("The update isn't signed by Castiel, so it was discarded.".to_owned()),
            ),
        ];
        std::fs::create_dir_all("target/screens").unwrap();
        for (name, step) in steps {
            let mut updater = Updater::default();
            updater.demo();
            updater.offer.as_mut().unwrap().step = step;
            if name == "ready" {
                let notes = &mut updater.offer.as_mut().unwrap().release.notes;
                notes.push("- A note that is so long that it needs more than one line".to_owned());
                notes.extend((1..9).map(|number| format!("- Note {number}")));
            }
            let mut harness = harness(updater, true);
            crate::fonts::install(&harness.ctx, Default::default());
            crate::theme::ThemeChoice::Pastel
                .theme()
                .apply(&harness.ctx);
            harness.run_steps(20);
            let image = harness.render().unwrap();
            image
                .save(format!("target/screens/update-{name}.png"))
                .unwrap();
        }
    }
}
