//! Reading releases from GitHub, and downloading and verifying their files.

use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::Deserialize;
use ureq::Agent;

use super::install::Install;

/// The newest release that is published and not a prerelease.
pub const LATEST_RELEASE: &str = "https://api.github.com/repos/Arik-Ahnaf/Castiel/releases/latest";
const RELEASES_PAGE: &str = "https://github.com/Arik-Ahnaf/Castiel/releases";

/// Far more than any package needs. Keeps a wrong file from filling the memory.
const MAX_PACKAGE_SIZE: u64 = 300 * 1024 * 1024;
const MAX_TEXT_SIZE: u64 = 4 * 1024 * 1024;
const MAX_NOTES: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// What's new, one line each.
    pub notes: Vec<String>,
    /// The release's page on GitHub.
    pub page: String,
    /// The file for this installation, if the app can install it by itself.
    pub package: Option<Package>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub url: String,
    pub signature_url: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// How far a download is. Shared with the thread that downloads.
#[derive(Default)]
pub struct Progress {
    received: AtomicU64,
    canceled: AtomicBool,
}

impl Progress {
    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::Relaxed);
    }

    fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Relaxed)
    }

    /// From 0 to 1.
    pub fn fraction(&self, size: u64) -> f32 {
        let received = self.received.load(Ordering::Relaxed);
        (received as f32 / size.max(1) as f32).min(1.0)
    }
}

/// Connects to `url` and to nothing less secure.
fn agent(url: &str) -> Agent {
    Agent::config_builder()
        .https_only(url.starts_with("https:"))
        .user_agent("Castiel")
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(30 * 60)))
        .build()
        .into()
}

/// Returns the latest release if it is newer than `current`. `install` finds out how the
/// app was installed, and is only called when there is one.
pub fn find_newer(
    url: &str,
    current: &Version,
    install: impl FnOnce() -> Install,
) -> Result<Option<Release>, ureq::Error> {
    let response = agent(url)
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call();
    let mut response = match response {
        // There are no releases yet.
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        response => response?,
    };
    let text = response
        .body_mut()
        .with_config()
        .limit(MAX_TEXT_SIZE)
        .read_to_string()?;
    Ok(parse_newer(&text, current, install))
}

fn parse_newer(
    json: &str,
    current: &Version,
    install: impl FnOnce() -> Install,
) -> Option<Release> {
    let release: ApiRelease = serde_json::from_str(json).ok()?;
    let version = release.tag_name.strip_prefix('v')?;
    let version = Version::parse(version).ok()?;
    let stable = !release.draft && !release.prerelease && version.pre.is_empty();
    if !stable || version <= *current {
        return None;
    }

    let package = install()
        .package_suffix()
        .and_then(|suffix| find_package(&release.assets, &version, suffix));
    let page = if release.html_url.starts_with(RELEASES_PAGE) {
        release.html_url
    } else {
        RELEASES_PAGE.to_owned()
    };
    Some(Release {
        notes: notes(&release.body.unwrap_or_default()),
        version,
        page,
        package,
    })
}

/// Finds a file such as `castiel-1.1.0-windows-x64-setup.exe` that has a signature.
fn find_package(assets: &[ApiAsset], version: &Version, suffix: &str) -> Option<Package> {
    let prefix = format!("castiel-{version}-");
    let package = assets
        .iter()
        .find(|asset| asset.name.starts_with(&prefix) && asset.name.ends_with(suffix))?;
    let signature = format!("{}.minisig", package.name);
    let signature = assets.iter().find(|asset| asset.name == signature)?;
    Some(Package {
        name: package.name.clone(),
        url: package.browser_download_url.clone(),
        signature_url: signature.browser_download_url.clone(),
        size: package.size,
    })
}

/// Turns the Markdown of a release into plain lines. Leaves out headings, and what GitHub
/// adds to the notes it generates.
fn notes(markdown: &str) -> Vec<String> {
    let lines = markdown.lines().map(str::trim).filter(|line| {
        !line.is_empty()
            && !line.starts_with('#')
            && !line.starts_with("<!--")
            && !line.starts_with("**Full Changelog**")
            && !line.contains(" made their first contribution in ")
    });
    let lines = lines.map(|line| {
        let bullet = ["- ", "* ", "+ "]
            .iter()
            .find_map(|bullet| line.strip_prefix(bullet));
        let text = bullet.unwrap_or(line);
        // "Add a color picker by @someone in https://github.com/..."
        let text = match text.rsplit_once(" by @") {
            Some((title, rest)) if rest.contains(" in https://") => title,
            _ => text,
        };
        let text = without_links(text).replace("**", "").replace('`', "");
        if bullet.is_some() {
            format!("- {text}")
        } else {
            text
        }
    });
    lines.take(MAX_NOTES).collect()
}

/// Replaces `[text](address)` with `text`.
fn without_links(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, link)) = rest.split_once('[') {
        result.push_str(before);
        let parts = link
            .split_once("](")
            .and_then(|(label, tail)| Some((label, tail.split_once(')')?.1)));
        match parts {
            Some((label, tail)) => {
                result.push_str(label);
                rest = tail;
            }
            None => {
                result.push('[');
                rest = link;
            }
        }
    }
    result + rest
}

/// Downloads a package and checks its signature. Returns `None` if it was canceled.
///
/// The package stays in memory until it is verified, so an interrupted download leaves
/// nothing behind.
pub fn download(
    package: &Package,
    key: &PublicKey,
    progress: &Progress,
) -> Result<Option<Vec<u8>>, String> {
    let failed = |_| "The download failed. Check your connection.".to_owned();
    if package.size > MAX_PACKAGE_SIZE {
        return Err("The update is too large.".to_owned());
    }
    let agent = agent(&package.url);
    let signature = agent
        .get(&package.signature_url)
        .call()
        .and_then(|mut response| response.body_mut().read_to_string())
        .map_err(failed)?;

    let response = agent.get(&package.url).call().map_err(failed)?;
    let body = response.into_body().into_reader();
    // One byte more, to notice a file that is larger than announced.
    let mut body = body.take(package.size + 1);
    let mut bytes = Vec::new();
    let mut chunk = vec![0; 64 * 1024];
    loop {
        if progress.is_canceled() {
            return Ok(None);
        }
        let count = body
            .read(&mut chunk)
            .map_err(|error| failed(ureq::Error::Io(error)))?;
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..count]);
        progress
            .received
            .store(bytes.len() as u64, Ordering::Relaxed);
    }
    if (bytes.len() as u64) < package.size {
        return Err("The download was interrupted.".to_owned());
    }
    if !is_genuine(&bytes, &signature, &package.name, key) {
        return Err("The update isn't signed by Castiel, so it was discarded.".to_owned());
    }
    Ok(Some(bytes))
}

/// Whether the signature is ours, and was made for a file with this name. The name holds
/// the version, so an old package can't be passed off as a new one.
fn is_genuine(bytes: &[u8], signature: &str, name: &str, key: &PublicKey) -> bool {
    let Ok(signature) = Signature::decode(signature) else {
        return false;
    };
    let file = format!("file:{name}");
    let named = signature
        .trusted_comment()
        .split_whitespace()
        .any(|field| field == file);
    named && key.verify(bytes, &signature, false).is_ok()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use minisign::{KeyAlgorithm, KeyPair};
    use std::io::{BufRead, BufReader, Cursor, Write};
    use std::net::TcpListener;

    const NAME: &str = "castiel-1.1.0-windows-x64-setup.exe";

    /// Answers requests for these paths, and with "not found" for others. The number is the
    /// length to announce.
    pub fn serve(files: Vec<(&'static str, Vec<u8>, usize)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let request = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                let path = request.split(' ').nth(1).unwrap();
                let file = files.iter().find(|(name, ..)| *name == path);
                let (status, body, length) = match file {
                    Some((_, body, length)) => ("200 OK", body.as_slice(), *length),
                    None => ("404 Not Found", &[][..], 0),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        address
    }

    pub fn sign(keys: &KeyPair, bytes: &[u8], comment: &str) -> Vec<u8> {
        let signature =
            minisign::sign(None, &keys.sk, Cursor::new(bytes), Some(comment), None).unwrap();
        signature.into_string().into_bytes()
    }

    pub fn public_key(keys: &KeyPair) -> PublicKey {
        PublicKey::from_base64(&keys.pk.to_base64()).unwrap()
    }

    fn package(address: &str, size: usize) -> Package {
        Package {
            name: NAME.to_owned(),
            url: format!("{address}/setup"),
            signature_url: format!("{address}/setup.minisig"),
            size: size as u64,
        }
    }

    /// Downloads `served` with the signature `signature`.
    fn try_download(
        keys: &KeyPair,
        served: &[u8],
        signature: Vec<u8>,
    ) -> Result<Option<Vec<u8>>, String> {
        let length = signature.len();
        let address = serve(vec![
            ("/setup", served.to_vec(), served.len()),
            ("/setup.minisig", signature, length),
        ]);
        let package = package(&address, served.len());
        download(&package, &public_key(keys), &Progress::default())
    }

    #[test]
    fn only_correctly_signed_packages_are_accepted() {
        let keys = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        let bytes = vec![7; 200_000];
        let comment = format!("timestamp:1\tfile:{NAME}\thashed");

        let good = try_download(&keys, &bytes, sign(&keys, &bytes, &comment));
        assert_eq!(good.unwrap().unwrap(), bytes);

        let mut changed = bytes.clone();
        changed[1000] = 8;
        let other_keys = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        for (what, served, signature) in [
            ("changed file", &changed, sign(&keys, &bytes, &comment)),
            ("other key", &bytes, sign(&other_keys, &bytes, &comment)),
            (
                "older version",
                &bytes,
                sign(&keys, &bytes, "file:castiel-1.0.0-windows-x64-setup.exe"),
            ),
            ("not a signature", &bytes, b"hello".to_vec()),
        ] {
            let error = try_download(&keys, served, signature).unwrap_err();
            assert!(error.contains("isn't signed"), "{what}: {error}");
        }

        // The signed comment can't be changed either.
        let old = sign(&keys, &bytes, "file:castiel-1.0.0-windows-x64-setup.exe");
        let forged = String::from_utf8(old).unwrap().replace("1.0.0", "1.1.0");
        assert!(try_download(&keys, &bytes, forged.into_bytes()).is_err());
    }

    /// A signature made with the private key that signs the releases.
    #[test]
    fn the_built_in_key_belongs_to_the_release_key() {
        let signature = "untrusted comment: signature from rsign secret key\n\
            RUQu3gaKYJEFJszwWd8xjgVum2nrIjCpt3FQ4brdzA4QRObLBqS2ESZcBsE5mujGMUW/YQcuZ8DAlSWlOlB9A9SPDEO8hNMGIww=\n\
            trusted comment: file:castiel-0.0.0-test\n\
            h2cYO1PGg9BnKOVkd+znK2g9X0pBO09IB4zxzQIkUaEtbo9Zzq7d/WRGlgPto+FZlkI+KHGjcw5AO3BhkyOkAQ==";
        let key = PublicKey::from_base64(crate::update::PUBLIC_KEY).unwrap();
        let name = "castiel-0.0.0-test";
        assert!(is_genuine(b"Castiel", signature, name, &key));
        assert!(!is_genuine(b"castiel", signature, name, &key));
    }

    #[test]
    fn interrupted_and_canceled_downloads_give_nothing() {
        let keys = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        let bytes = vec![7; 200_000];
        let signature = sign(&keys, &bytes, &format!("file:{NAME}"));
        let length = signature.len();
        let address = serve(vec![
            ("/setup", bytes[..90_000].to_vec(), bytes.len()),
            ("/setup.minisig", signature, length),
        ]);
        let package = package(&address, bytes.len());
        let progress = Progress::default();
        assert!(download(&package, &public_key(&keys), &progress).is_err());

        progress.cancel();
        let canceled = download(&package, &public_key(&keys), &progress);
        assert_eq!(canceled, Ok(None));
    }

    fn json(tag: &str, extra: &str) -> String {
        format!(
            r###"{{"tag_name": "{tag}", "html_url": "{RELEASES_PAGE}/tag/{tag}",
                "body": "## What's new\r\n- New color picker\r\n- Bug fixes",
                "assets": [
                    {{"name": "castiel-1.1.0-windows-x64-setup.exe", "browser_download_url": "https://e/1", "size": 5}},
                    {{"name": "castiel-1.1.0-windows-x64-setup.exe.minisig", "browser_download_url": "https://e/2", "size": 6}},
                    {{"name": "castiel-1.1.0-x86_64.AppImage", "browser_download_url": "https://e/3", "size": 7}}
                ]{extra}}}"###
        )
    }

    fn newer(tag: &str, extra: &str, install: Install) -> Option<Release> {
        parse_newer(&json(tag, extra), &Version::new(1, 0, 9), || install)
    }

    #[test]
    fn only_newer_stable_releases_are_offered() {
        let release = newer("v1.1.0", "", Install::Windows).unwrap();
        assert_eq!(release.version, Version::new(1, 1, 0));
        assert_eq!(release.notes, ["- New color picker", "- Bug fixes"]);
        assert_eq!(release.package.unwrap().signature_url, "https://e/2");

        assert!(newer("v1.0.10", "", Install::Windows).is_some());
        assert_eq!(newer("v1.0.9", "", Install::Windows), None);
        assert_eq!(newer("v0.9.0", "", Install::Windows), None);
        assert_eq!(newer("v1.1.0-beta.1", "", Install::Windows), None);
        assert_eq!(newer("nightly", "", Install::Windows), None);
        for extra in [r#", "prerelease": true"#, r#", "draft": true"#] {
            assert_eq!(newer("v1.1.0", extra, Install::Windows), None);
        }
        let not_json = parse_newer("<html>", &Version::new(1, 0, 0), || Install::Windows);
        assert_eq!(not_json, None);
    }

    #[test]
    fn a_package_needs_a_signature_and_the_right_system() {
        let release = newer("v1.1.0", "", Install::Manual).unwrap();
        assert_eq!(release.package, None);
        assert!(release.page.ends_with("/tag/v1.1.0"));

        // The AppImage in the release isn't signed.
        let install = Install::AppImage("castiel.AppImage".into());
        assert_eq!(newer("v1.1.0", "", install).unwrap().package, None);
        // The files are for another version.
        assert_eq!(newer("v1.2.0", "", Install::Windows).unwrap().package, None);
    }

    #[test]
    fn checking_reads_the_api() {
        let body = json("v1.1.0", "").into_bytes();
        let length = body.len();
        let address = serve(vec![("/latest", body, length)]);
        let current = Version::new(1, 0, 0);
        let check =
            |path: &str| find_newer(&format!("{address}{path}"), &current, || Install::Manual);
        assert!(check("/latest").unwrap().is_some());
        assert!(check("/no-releases").unwrap().is_none());
        assert!(find_newer("http://127.0.0.1:1/", &current, || Install::Manual).is_err());
    }

    #[test]
    fn notes_lose_their_markdown() {
        let markdown = "<!-- Release notes generated -->\n## What's Changed\n\
            * feat: **bold** `code` by @a-b in https://github.com/x/y/pull/1\n\
            A [link](https://example.com) and [brackets]\n\n\
            ## New Contributors\n* @a-b made their first contribution in https://e\n\
            **Full Changelog**: https://github.com/x";
        assert_eq!(
            notes(markdown),
            ["- feat: bold code", "A link and [brackets]"]
        );
    }
}
