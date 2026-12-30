//! Who installed Octoscode and Octos for an account: the records Arcnix's own installation leaves,
//! and what can be told from them.
//!
//! Each of the two has a record of its own in [`FOLDER`], so one can be Arcnix's while the other is
//! not. A record is a hint and no proof: the account can write anything there. It counts only if it
//! says, word for word, what this version of Arcnix knows it installs; no path, digest or command
//! is ever taken from it. A program without a record belongs to someone else, wherever it is and
//! whatever its version, and nothing here ever makes it Arcnix's.
use serde::Deserialize;

use crate::automation::script_bundles::hash;

/// In the account's home folder. Only the installation script writes there.
pub const FOLDER: &str = ".arcnix/user-apps/octoscode";
/// The oldest and only layout of a record. A record with another one is not understood.
const SCHEMA: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    Octoscode,
    Octos,
}

impl Component {
    pub const ALL: [Self; 2] = [Self::Octoscode, Self::Octos];

    /// Its program's name, and its record's.
    pub fn name(self) -> &'static str {
        match self {
            Self::Octoscode => "octoscode",
            Self::Octos => "octos",
        }
    }

    /// Where Arcnix installs it, in the home folder.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Octoscode => ".local/bin",
            Self::Octos => ".octos/bin",
        }
    }

    /// [`Self::folder`] and the folders it is in, the outermost first.
    pub(super) fn folders(self) -> Vec<&'static str> {
        with_parents(self.folder())
    }

    /// Its program, in the home folder.
    pub fn program(self) -> String {
        format!("{}/{}", self.folder(), self.name())
    }
}

/// [`FOLDER`] and the folders it is in, the outermost first.
pub(super) fn folders() -> Vec<&'static str> {
    with_parents(FOLDER)
}

fn with_parents(folder: &'static str) -> Vec<&'static str> {
    let parents = folder.match_indices('/').map(|(end, _)| &folder[..end]);
    parents.chain([folder]).collect()
}

/// One installed file: its name in [`Component::folder`], and its SHA-256 digest.
pub type File = (&'static str, &'static str);

/// The files of one published package, as they are once unpacked.
#[derive(Debug, PartialEq, Eq)]
pub struct Release {
    pub component: Component,
    pub version: &'static str,
    /// As `uname -m` says it.
    pub machine: &'static str,
    /// The digest of the archive that holds them.
    pub archive: &'static str,
    pub files: &'static [File],
}

/// Every package Arcnix installs or has installed. Keep the old ones when adding a version: without
/// them, what Arcnix installed before is no longer known to be its own.
pub static RELEASES: [Release; 4] = [
    Release {
        component: Component::Octoscode,
        version: "0.3.1",
        machine: "x86_64",
        archive: "5c8cb1fd208e991ab7299fd348a53ab2471f621d2418c4d58b964dd19ef3848e",
        files: &[(
            "octoscode",
            "e94df11791711547af0f8909fec9459a821ba20b6ed1431c75910143ae2742f4",
        )],
    },
    Release {
        component: Component::Octoscode,
        version: "0.3.1",
        machine: "aarch64",
        archive: "63a140b1a7e0ba441f34c348e684bfc6ba0c4ed93bf27796f712962fc78c7fc3",
        files: &[(
            "octoscode",
            "286691488afca8ad49cc962645134cb8b9994a83b1ba3577c27d21b28a9e7b5d",
        )],
    },
    Release {
        component: Component::Octos,
        version: "2.0.3",
        machine: "x86_64",
        archive: "89a361b16a41cffeb060363b65244e1c12543c0525e7ae7d1f09af9987d212cf",
        files: &[
            (
                "account_manager",
                "cccc05f4bb1f320404cff579ce23a25e8178521513ab81b4b98e69f9bc2dcc77",
            ),
            (
                "clock",
                "b9bbce16ad99ff0c78dae713412de5642bb8e730ea179f3ceaa30a4822f119d4",
            ),
            (
                "deep_crawl",
                "19677a9c8f24486e34372250cb70f3f44c185e97617fccd947abb0ada0c05807",
            ),
            (
                "deep-search",
                "06009dce657f5c8f0fe0ea29efb154337a80461d998c894c60bac413c2b2bab7",
            ),
            (
                "model_catalog.json",
                "a9033c584a001e0da9c5faea272306356403d450be6315bb8c0a509e6336ecf2",
            ),
            (
                "news_fetch",
                "0c57dd2052f7536892ef2114f19fcd8896531abc5776d27012d2f758865206cc",
            ),
            (
                "octos",
                "5892d56ac053eceb1474d4089450beacf6d5a2542cd1c55a33610032b37632e6",
            ),
            (
                "octos-sandbox",
                "6188d87046900e4e52fdf51067cc59f75c3a39f1e97f8525bcb29a8adbe23070",
            ),
            (
                "send_email",
                "d7b58e6a200f1a1c6e2cefe3dc5f87aa0d4326f3ebf08a684cbaf5a57e24ec64",
            ),
            (
                "smart_home",
                "7fe65875c3ef70acbeff5f14a59eb46c5f2fa9723e4294a970f6bdb6ea2af635",
            ),
            (
                "voice",
                "9f7d9f71cbd976395dee47dd77faefa638785f86cddc0b5b888b9f0595901495",
            ),
            (
                "weather",
                "dd33d29372e04e82ac5c990a66820e65e5e8f93aa6bd3a07b5b52eca339176c2",
            ),
        ],
    },
    Release {
        component: Component::Octos,
        version: "2.0.3",
        machine: "aarch64",
        archive: "0c1891bdc8c5c09fc5eb3c1e8479f7837be6c50cb32d8cb9bddb3315f786d411",
        files: &[
            (
                "account_manager",
                "5953ef94f04c89a4ed2756478e048278fdb9444d082eee7b8faf2092ea1d2077",
            ),
            (
                "clock",
                "d23b637c3ab5350fefea2b6fbe727e2c1a7b99d8c1456ab1254ea74da08d6291",
            ),
            (
                "deep_crawl",
                "fcdf11d1dc955a31a3bede59f42facd2fa5081f77376f375bd3049dcd2d0f1b3",
            ),
            (
                "deep-search",
                "195270dbbeb469c6abc431eb86c57c755bf42e9bd58140d7853e5db5c30d43b7",
            ),
            (
                "model_catalog.json",
                "a9033c584a001e0da9c5faea272306356403d450be6315bb8c0a509e6336ecf2",
            ),
            (
                "news_fetch",
                "cc68134aa354cef874465a72956b791e388ff458382856dca0cb3944722acd61",
            ),
            (
                "octos",
                "59821f175bae3139088cb6f98bcfc0cd00f29b00d0a2cfff23458bfe51780ca6",
            ),
            (
                "octos-sandbox",
                "a525d6ec0d9413099dcac31d62eb3e01f9e00219875099699fb9cf7076df4a20",
            ),
            (
                "send_email",
                "7a0dfc88f9654d91c2398672c4a01fedd7a5ef0e49754ddaed1edc24764ddd52",
            ),
            (
                "smart_home",
                "5e4b0ec3d85567c015edf19bc17559639cdb93bc281136df178c0e0d9040414a",
            ),
            (
                "voice",
                "b903369eb38c66ac9b78a4e400864c15bdc2e5ca3195eea511a95180e4b9c2c1",
            ),
            (
                "weather",
                "698aef2af1801546431264fb6dacdabaed39e4b9ac8297b234d2beda72efb28b",
            ),
        ],
    },
];

/// What a script named an installation, or a change. Each run of a script makes up another one, so
/// it tells two of the same version apart.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Id {
    /// Filled up with zeros.
    text: [u8; Self::MAX],
}

impl Id {
    /// Longer than any a script makes.
    const MAX: usize = 32;

    /// `None` unless it is one a script could have made. It goes into scripts as it is.
    pub fn new(name: &str) -> Option<Self> {
        let fits = (1..=Self::MAX).contains(&name.len());
        if !fits || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        let mut text = [0; Self::MAX];
        text[..name.len()].copy_from_slice(name.as_bytes());
        Some(Self { text })
    }

    pub fn as_str(&self) -> &str {
        let end = self.text.iter().position(|b| *b == 0);
        let text = &self.text[..end.unwrap_or(Self::MAX)];
        std::str::from_utf8(text).unwrap_or_default()
    }
}

impl std::fmt::Debug for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One installation of a package by Arcnix, as its record names it. Installed again, the same
/// package is another one: what a person agreed to for the first does not hold for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Installed {
    pub release: &'static Release,
    pub id: Id,
}

/// Those, and in this crate's own tests the packages before them, to have something to update.
pub(super) fn releases() -> impl Iterator<Item = &'static Release> {
    #[cfg(test)]
    let earlier: &[Release] = &super::octoscode_earlier::RELEASES;
    #[cfg(not(test))]
    let earlier: &[Release] = &[];
    RELEASES
        .iter()
        .chain(super::octoscode_bundle::BUNDLES.iter())
        .chain(earlier)
}

/// Whose a program is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Owner {
    /// Not installed by Arcnix, as far as can be told.
    #[default]
    External,
    /// Arcnix's record is for this program. Whether the files are still those is not known.
    Recorded(Installed),
    /// Arcnix's record is for this program, and its files matched it when they were compared. That
    /// was then: whatever changes or removes them has to compare them again itself.
    Managed(Installed),
    /// Arcnix's record is for this program, and its files are not the ones in it.
    Mismatch,
    /// Arcnix's record is for this program, and a folder on the way to it is a link, another
    /// account's or open to everyone. What is there now may be another copy.
    Elsewhere,
    /// There is a record for this place that this version of Arcnix does not know.
    Unrecognized,
}

impl Owner {
    /// What the record says Arcnix installed there, unless the files are known to differ.
    pub fn release(self) -> Option<&'static Release> {
        self.installed().map(|installed| installed.release)
    }

    /// And which installation of it that is.
    pub fn installed(self) -> Option<Installed> {
        match self {
            Self::Recorded(installed) | Self::Managed(installed) => Some(installed),
            Self::External | Self::Mismatch | Self::Elsewhere | Self::Unrecognized => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    schema: u32,
    component: String,
    version: String,
    target: String,
    install_id: String,
    uid: u32,
    files: Vec<RecordedFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordedFile {
    path: String,
    sha256: String,
}

/// The digest of what a script writes, without what the shell fills in.
pub(super) fn digest(text: &str) -> String {
    let blank = ["$install_id", "$(id -u)", "$1"];
    let text = blank
        .iter()
        .fold(text.to_owned(), |text, name| text.replace(name, ""));
    hash(text.as_bytes())
}

pub(super) fn target(machine: &str) -> String {
    format!("{machine}-unknown-linux-gnu")
}

impl Release {
    /// Its name and version, for people.
    pub(super) fn title(&self) -> String {
        let name = match self.component {
            Component::Octoscode => "Octoscode",
            Component::Octos => "Octos",
        };
        format!("{name} {}", self.version)
    }

    /// The record of this package, for the installation script: a here-document in which the shell
    /// fills in the account's user id and `$install_id`.
    pub(super) fn record(&self) -> String {
        let folder = self.component.folder();
        let files: Vec<String> = self
            .files
            .iter()
            .map(|(name, sha256)| {
                format!("    {{\"path\": \"{folder}/{name}\", \"sha256\": \"{sha256}\"}}")
            })
            .collect();
        format!(
            "{{\n  \"schema\": {SCHEMA},\n  \"component\": \"{}\",\n  \"version\": \"{}\",\n  \"target\": \"{}\",\n  \"install_id\": \"$install_id\",\n  \"uid\": $(id -u),\n  \"files\": [\n{}\n  ]\n}}\n",
            self.component.name(),
            self.version,
            target(self.machine),
            files.join(",\n"),
        )
    }

    /// The digest of the record of this package without what differs from one installation to the
    /// next: the installation script compares a record that is there with it, byte for byte.
    pub(super) fn record_digest(&self) -> String {
        digest(&self.record())
    }

    /// Its files, for `sha256sum -c`.
    pub(super) fn digests(&self) -> String {
        let line = |(file, sha256): &File| format!("{sha256}  {file}\n");
        self.files.iter().map(line).collect()
    }

    fn matches(&self, record: &Record) -> bool {
        let folder = self.component.folder();
        record.component == self.component.name()
            && record.version == self.version
            && record.target == target(self.machine)
            && record.files.len() == self.files.len()
            && record
                .files
                .iter()
                .zip(self.files)
                .all(|(file, (name, sha256))| {
                    file.path == format!("{folder}/{name}") && file.sha256 == *sha256
                })
    }
}

/// Whose the program at `path` is, by the text of the record for `component`, if there is one.
/// `home` and `uid` are the account's, as the server said them.
pub(super) fn owner(
    component: Component,
    path: &str,
    home: Option<&str>,
    uid: Option<u32>,
    record: Option<&str>,
) -> Owner {
    let (Some(record), Some(home)) = (record, home) else {
        return Owner::External;
    };
    if path != format!("{}/{}", home.trim_end_matches('/'), component.program()) {
        // Another copy comes first. It is not the one the record is about.
        return Owner::External;
    }
    known(component, uid, record).map_or(Owner::Unrecognized, Owner::Recorded)
}

/// The installation a record is about, if Arcnix wrote it for this account and knows the package.
pub(super) fn known(component: Component, uid: Option<u32>, record: &str) -> Option<Installed> {
    let record: Record = serde_json::from_str(record).ok()?;
    if record.schema != SCHEMA || Some(record.uid) != uid {
        return None;
    }
    Some(Installed {
        id: Id::new(&record.install_id)?,
        release: releases()
            .find(|release| release.component == component && release.matches(&record))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(release: &Release, uid: u32) -> String {
        release
            .record()
            .replace("$install_id", "x1")
            .replace("$(id -u)", &uid.to_string())
    }

    #[test]
    fn the_releases_are_whole() {
        for release in releases() {
            let name = release.component.name();
            assert!(release.files.iter().any(|(file, _)| *file == name));
            for digest in release.files.iter().map(|(_, digest)| *digest) {
                assert_eq!(digest.len(), 64);
                assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
            }
            for (file, _) in release.files {
                // They go into a script and a here-document as they are.
                assert!(
                    file.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                );
                assert_eq!(release.files.iter().filter(|(f, _)| f == file).count(), 1);
            }
        }
    }

    /// Only Arcnix's own record, for this account and the program in use, makes it Arcnix's.
    #[test]
    fn only_a_faithful_record_makes_it_arcnixs() {
        let release = &RELEASES[0];
        let good = record(release, 1000);
        let path = "/home/a/.local/bin/octoscode";
        let of = |path: &str, uid, record: Option<&str>| {
            owner(Component::Octoscode, path, Some("/home/a"), uid, record)
        };
        let id = |name| Id::new(name).unwrap();
        let installed = |name| {
            Owner::Recorded(Installed {
                release,
                id: id(name),
            })
        };
        assert_eq!(of(path, Some(1000), Some(&good)), installed("x1"));
        // The same package, installed another time.
        let again = good.replace("\"x1\"", "\"nEw123\"");
        assert_eq!(of(path, Some(1000), Some(&again)), installed("nEw123"));
        assert_ne!(id("x1"), id("nEw123"));
        assert_eq!(id("nEw123").as_str(), "nEw123");
        for name in ["", "a b", "a\"", "$(id)", "a.b", "\u{e9}", &"a".repeat(33)] {
            assert_eq!(Id::new(name), None, "{name}");
            let odd = good.replace("\"x1\"", &format!("{name:?}"));
            assert_eq!(of(path, Some(1000), Some(&odd)), Owner::Unrecognized);
        }
        // The place, the name and the version are the same: still not Arcnix's.
        assert_eq!(of(path, Some(1000), None), Owner::External);
        assert_eq!(
            of("/usr/local/bin/octoscode", Some(1000), Some(&good)),
            Owner::External,
            "another copy comes first"
        );
        let other = record(&RELEASES[2], 1000);
        let digest = release.files[0].1;
        for (why, uid, record) in [
            ("another account's", Some(1001), good.clone()),
            ("an unknown account", None, good.clone()),
            ("another component's", Some(1000), other),
            (
                "a newer layout",
                Some(1000),
                good.replace("\"schema\": 1", "\"schema\": 2"),
            ),
            (
                "an unknown version",
                Some(1000),
                good.replace("0.3.1", "0.3.2"),
            ),
            (
                "another digest",
                Some(1000),
                good.replace(digest, &"0".repeat(64)),
            ),
            (
                "a path outside",
                Some(1000),
                good.replace(".local/bin/octoscode", "../b/.local/bin/octoscode"),
            ),
            (
                "an absolute path",
                Some(1000),
                good.replace(".local/bin/octoscode", "/etc/passwd"),
            ),
            (
                "a file more",
                Some(1000),
                good.replace(
                    "\"files\": [",
                    "\"files\": [{\"path\": \".ssh/id\", \"sha256\": \"\"},",
                ),
            ),
            (
                "something else in it",
                Some(1000),
                good.replace("\"schema\"", "\"run\": \"x\", \"schema\""),
            ),
            ("cut off", Some(1000), good[..good.len() / 2].to_owned()),
            ("empty", Some(1000), String::new()),
        ] {
            assert_eq!(of(path, uid, Some(&record)), Owner::Unrecognized, "{why}");
        }
    }
}
