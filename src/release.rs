//! The newest release of a program: found without GitHub's API, whose limit for people who are not signed in is soon
//! reached, and trusted only after its proof is checked.

use std::time::Duration;

use mochi_windows::{crypto, http};

use crate::products::{Product, Proof};

const LOOK: Duration = Duration::from_secs(20);
const DOWNLOAD: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub sha256: [u8; 32],
}

/// Looks for the newest release. Blocks: never call it on the interface thread.
pub fn latest(product: &Product) -> Result<Release, String> {
    let repo = format!("https://github.com/{}", product.repo);
    let get = |url: &str| http::get_bytes(url, LOOK).map_err(|e| format!("GitHub does not answer: {e}"));
    match &product.proof {
        Proof::Signed { manifest, key } => {
            let address = format!("{repo}/releases/latest/download/{manifest}");
            let (text, signature) = (get(&address)?, get(&format!("{address}.sig"))?);
            signed(&text, &signature, key, &repo)
        }
        Proof::Sums(sums) => {
            // The list has no version, and with it in the address the list and the setup are of the same release.
            let feed = get(&format!("{repo}/releases.atom"))?;
            let version = newest(&String::from_utf8_lossy(&feed)).ok_or("There is no release yet")?;
            let folder = format!("{repo}/releases/download/v{version}");
            let list = get(&format!("{folder}/{sums}"))?;
            let sha256 = sum_of(&String::from_utf8_lossy(&list), product.setup)
                .ok_or_else(|| format!("{sums} of version {version} does not name {}", product.setup))?;
            Ok(Release { version, url: format!("{folder}/{}", product.setup), sha256 })
        }
    }
}

impl Release {
    /// Downloads the setup program. Blocks: never call it on the interface thread.
    pub fn download(&self) -> Result<Vec<u8>, String> {
        let bytes = http::get_bytes(&self.url, DOWNLOAD).map_err(|e| format!("The download failed: {e}"))?;
        if self.is(&bytes) { Ok(bytes) } else { Err("The download is damaged: its checksum is wrong".into()) }
    }

    /// Whether `program` is this release's, to the last byte.
    pub fn is(&self, program: &[u8]) -> bool {
        crypto::sha256(program) == self.sha256
    }
}

/// The release a manifest of `key=value` lines names, when `signature` is of exactly these bytes and by `key`.
fn signed(manifest: &[u8], signature: &[u8], key: &str, repo: &str) -> Result<Release, String> {
    let key = hex::<64>(key).ok_or("This installer has no valid key for the program")?;
    let signature = std::str::from_utf8(signature).ok().and_then(|text| hex::<64>(text.trim()));
    if !signature.is_some_and(|signature| crypto::verify(&key, manifest, &signature)) {
        return Err("The newest release is not signed with the program's key".into());
    }
    let text = std::str::from_utf8(manifest).map_err(|_| "The newest release's manifest is no text")?;
    let value = |name: &str| {
        let found = text.lines().find_map(|line| line.split_once('=').filter(|(key, _)| key.trim() == name));
        found.map(|(_, value)| value.trim()).ok_or_else(|| format!("The newest release's manifest has no `{name}`"))
    };
    let url = value("url")?;
    if !url.starts_with(&format!("{repo}/releases/download/")) {
        return Err(format!("The newest release is at an unexpected address: {url}"));
    }
    let sha256 = hex(value("sha256")?).ok_or("The newest release's checksum is none")?;
    Ok(Release { version: value("version")?.into(), url: url.into(), sha256 })
}

/// The highest version among the tags in a repository's feed of releases. Previews do not count.
fn newest(feed: &str) -> Option<String> {
    let tags = feed.split("/releases/tag/v").skip(1).filter_map(|rest| rest.split('"').next());
    tags.filter_map(|tag| Some((numbers(tag)?, tag))).max().map(|(_, tag)| tag.into())
}

/// The sum of `file` in a list as `sha256sum` writes it.
fn sum_of(list: &str, file: &str) -> Option<[u8; 32]> {
    let mut lines = list.lines().filter_map(|line| line.split_once(char::is_whitespace));
    lines.find(|(_, name)| name.trim().trim_start_matches('*') == file).and_then(|(sum, _)| hex(sum))
}

/// `1.2.3` as numbers; None for anything else.
fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// Whether `candidate` is a later version than `current`. A preview comes before the version it leads to.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let read = |version: &str| {
        let (plain, preview) = version.split_once('-').map_or((version, false), |(plain, _)| (plain, true));
        numbers(plain).map(|numbers| (numbers, !preview))
    };
    match (read(candidate), read(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        // What is installed cannot be told: offer the release.
        (candidate, _) => candidate.is_some(),
    }
}

/// Exactly `N` bytes from their hex digits.
fn hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; N];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::products::PRODUCTS;

    const REPO: &str = "https://github.com/barttob/mochi";

    fn text(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn only_a_manifest_signed_for_this_repository_counts() {
        let (private, public) = crypto::generate_key().unwrap();
        let key = text(&public);
        let read = |manifest: &str, signed_text: &str, key: &str| {
            let signature = text(&crypto::sign(&private, signed_text.as_bytes()).unwrap());
            signed(manifest.as_bytes(), format!("{signature}\n").as_bytes(), key, REPO)
        };
        let sum = "ab".repeat(32);
        let good = format!(
            "version=0.2.0\nurl={REPO}/releases/download/v0.2.0/MochiShellSetup.exe\nsize=3\nsha256={sum}\nnotes=a=b\n"
        );
        let release = read(&good, &good, &key).unwrap();
        assert_eq!((release.version.as_str(), release.sha256), ("0.2.0", [0xab; 32]));
        assert!(release.url.ends_with("/v0.2.0/MochiShellSetup.exe"));

        let changed = good.replace("sha256=ab", "sha256=ac");
        assert!(read(&changed, &good, &key).unwrap_err().contains("not signed"));
        let other = text(&crypto::generate_key().unwrap().1);
        assert!(read(&good, &good, &other).unwrap_err().contains("not signed"));
        assert!(signed(good.as_bytes(), b"Not Found", &key, REPO).unwrap_err().contains("not signed"));
        let elsewhere = good.replace("barttob/mochi/", "barttob/mochi-evil/");
        assert!(read(&elsewhere, &elsewhere, &key).unwrap_err().contains("unexpected address"));
        let short = good.replace("version=", "v=");
        assert!(read(&short, &short, &key).unwrap_err().contains("no `version`"));
    }

    #[test]
    fn the_newest_plain_version_is_taken_from_the_feed() {
        let link = |tag: &str| format!("<link href=\"{REPO}/releases/tag/{tag}\"/>\n");
        let feed: String = ["preview-52029299316-1", "v0.9.1", "v0.10.0", "v0.11.0-beta", "v0.2.0"].map(link).concat();
        assert_eq!(newest(&feed).as_deref(), Some("0.10.0"));
        assert_eq!(newest(&link("preview-1-1")), None);
    }

    #[test]
    fn sums_are_found_by_name() {
        let (a, b) = ("aa".repeat(32), "bb".repeat(32));
        let list = format!("{a}  Other.exe\r\n{b} *Setup.exe\r\n");
        assert_eq!(sum_of(&list, "Setup.exe"), Some([0xbb; 32]));
        assert_eq!(sum_of(&list, "setup"), None);
        assert_eq!(sum_of(&format!("{}  Setup.exe", &a[1..]), "Setup.exe"), None);
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(is_newer("0.10.0", "0.9.0") && is_newer("0.2.0", "0.2.0-preview.4") && is_newer("0.2.0", "?"));
        assert!(!is_newer("0.2.0", "0.2.0") && !is_newer("0.2.0", "0.2.1-preview.51") && !is_newer("0.1.9", "0.2.0"));
    }

    /// Finds a key, a file name or a way of releasing that changed in one of the three repositories.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn every_program_has_a_release_this_installer_accepts() {
        for product in &PRODUCTS {
            let release = latest(product).unwrap_or_else(|e| panic!("{}: {e}", product.name));
            let setup = release.download().unwrap_or_else(|e| panic!("{}: {e}", product.name));
            assert!(setup.starts_with(b"MZ"), "{}", product.name);
            println!("{} {}: {} bytes", product.name, release.version, setup.len());
        }
    }
}
