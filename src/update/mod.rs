//! Finding new versions on GitHub, and installing them after asking.
//!
//! The network and the installation are handled on other threads.

mod install;
mod modal;
mod release;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{Context, OpenUrl};
use minisign_verify::PublicKey;
use semver::Version;

pub use install::{Install, Restart};
use release::Progress;
pub use release::{Package, Release};

/// The minisign key that packages must be signed with. See PACKAGING.md.
const PUBLIC_KEY: &str = "RWQu3gaKYJEFJllDzdL+O+F0u9DaFECqr/t6V2uKKw2Vo4724BAKfIOZ";

/// Does nothing until it is started.
pub struct Updater {
    current: Version,
    started: bool,
    auto_update: bool,
    /// Don't offer this version again.
    skipped: Option<Version>,
    /// Where to look for the latest release.
    url: String,
    /// The key that packages must be signed with.
    key: PublicKey,
    install: Install,
    offer: Option<Offer>,
    installed: Option<Restart>,
    /// Whether the user asked to look for a new version, and there is no answer yet.
    checking: bool,
    /// What to tell the user after that, if there is no new version.
    answer: Option<Result<String, String>>,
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
    /// The answer after the user asked for a new version.
    Checked(Result<Option<(Release, Install)>, String>),
    Downloaded(Result<Option<Vec<u8>>, String>),
    Installed(Result<Restart, String>),
}

impl Default for Updater {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            current: Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo checks the version"),
            started: false,
            auto_update: true,
            skipped: None,
            url: release::LATEST_RELEASE.to_owned(),
            key: PublicKey::from_base64(PUBLIC_KEY).expect("the key is valid"),
            install: Install::Manual,
            offer: None,
            installed: None,
            checking: false,
            answer: None,
            sender,
            receiver,
        }
    }
}

impl Updater {
    /// Uses the saved settings, and checks for a new version if that is turned on.
    pub fn start(&mut self, ctx: &Context, auto_update: bool, skipped: Option<Version>) {
        self.started = true;
        self.auto_update = auto_update;
        self.skipped = skipped;
        if auto_update {
            self.check(ctx);
        }
    }

    pub fn set_auto_update(&mut self, ctx: &Context, on: bool) {
        if self.auto_update != on {
            self.auto_update = on;
            if on && self.started {
                self.check(ctx);
            }
        }
    }

    /// The version that the user doesn't want to be asked about again. The one in the example
    /// doesn't count.
    pub fn skipped(&self) -> Option<&Version> {
        self.skipped.as_ref().filter(|_| self.started)
    }

    /// Looks for a new version. Being offline is normal, so failures aren't shown.
    fn check(&self, ctx: &Context) {
        let find = self.find();
        self.run(ctx, move || {
            let (release, install) = find().ok()??;
            Some(Event::Found(release, install))
        });
    }

    /// Looks for a new version because the user asked for it. That also finds a skipped one,
    /// and works while auto update is off.
    pub fn check_now(&mut self, ctx: &Context) {
        if self.checking || self.is_open() {
            return;
        }
        self.checking = true;
        let find = self.find();
        self.run(ctx, move || Some(Event::Checked(find())));
    }

    pub fn is_checking(&self) -> bool {
        self.checking
    }

    /// What to tell the user after [`Self::check_now`], once.
    pub fn take_answer(&mut self) -> Option<Result<String, String>> {
        self.answer.take()
    }

    /// The job that looks for a new version on another thread.
    fn find(&self) -> impl FnOnce() -> Result<Option<(Release, Install)>, String> + Send + 'static {
        let (url, current) = (self.url.clone(), self.current.clone());
        move || {
            install::clean_up();
            let mut install = Install::Manual;
            let detect = || {
                install = Install::detect();
                install.clone()
            };
            let release = release::find_newer(&url, &current, detect);
            let release = release.map_err(|error| error.to_string())?;
            Ok(release.map(|release| (release, install)))
        }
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
            let skipped = self.skipped.as_ref() == Some(&release.version);
            if self.offer.is_none() && self.auto_update && !skipped {
                self.install = install;
                self.offer(release);
            }
            return;
        }
        if let Event::Checked(result) = event {
            self.checking = false;
            match result {
                Ok(Some((release, install))) if self.offer.is_none() => {
                    self.install = install;
                    self.offer(release);
                }
                Ok(Some(_)) => {}
                Ok(None) => self.answer = Some(Ok("Castiel is up to date".to_owned())),
                Err(error) => {
                    let text = format!("Couldn't check for updates: {error}");
                    self.answer = Some(Err(text));
                }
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
            self.skipped = Some(offer.release.version);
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

    #[test]
    fn asking_for_updates_always_gives_an_answer() {
        let json = r#"{"tag_name": "v9.0.0", "html_url": "", "body": "", "assets": []}"#;
        let api = serve(vec![("/latest", json.into(), json.len())]);
        let ask = |current: u64, url: String| {
            let version = Version::new(9, 0, 0);
            let updater = Updater {
                current: Version::new(current, 0, 0),
                url,
                auto_update: false,
                skipped: Some(version),
                ..Updater::default()
            };
            let mut harness = harness(updater, false);
            let ctx = harness.ctx.clone();
            harness.state_mut().check_now(&ctx);
            assert!(harness.state().is_checking());
            wait(&mut harness, |updater| !updater.is_checking());
            let answer = harness.state_mut().take_answer();
            (harness.state().is_open(), answer)
        };
        // Also when it was skipped, and with auto update turned off.
        assert_eq!(ask(1, format!("{api}/latest")), (true, None));
        let up_to_date = Some(Ok("Castiel is up to date".to_owned()));
        assert_eq!(ask(9, format!("{api}/latest")), (false, up_to_date));
        // Nothing listens there.
        let (open, answer) = ask(1, "http://127.0.0.1:1/latest".to_owned());
        assert!(!open && matches!(answer, Some(Err(_))), "{answer:?}");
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
