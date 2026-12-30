//! Installing Octoscode, and the Octos server it needs, for one account on a Linux server.
//!
//! The person reads the whole script first. Arcnix then puts it in a private file in the account's
//! home folder and types the line that runs it into a terminal; only the person starts it. It needs
//! no sudo, and nothing in it comes from a server's answer but which of the fixed packages apply.
//!
//! - Packages are fixed to the publisher's releases or a bundled Octos build, with these SHA-256
//!   digests. Nothing is unpacked or run before its digest matches.
//! - Everything is checked and tried in a folder of its own first.
//! - Files are put in place as hard links, which the system refuses to make over anything that is
//!   there, whenever it appeared. If one can't be made, those that were are taken back, and only
//!   those: a file is removed only while it is still the very file this script made.
//! - Each program put in place gets a record in [`records::FOLDER`], which is how Arcnix later
//!   knows its own from others. The records come last: a program is never left with a record that
//!   is not true, and an installation that cannot be recorded is taken back.
//! - A record that is there already is replaced only if it is one Arcnix wrote, for this account,
//!   of a package it knows, and that package is gone. Anything else there stops the installation
//!   before it begins, as do folders for the records that are links, another account's, or open to
//!   everyone.
//! - What was there and cannot be put back when an installation is taken back is kept, and named.
//! - One installation at a time per account, whichever window or computer started it. The lock is a
//!   folder; one that was left behind is never removed on a guess.
//! - The line that is typed runs the script only if it is still the one that was read, and ends
//!   with the script's own exit status.
use anyhow::{Context, Result, ensure};
use semver::Version;

use super::octoscode::{Backend, Found, PATH_MAX_BYTES, valid_path};
use super::octoscode_bundle as bundle;
use super::octoscode_records::{self as records, Component, RELEASES, Release};
use crate::automation::remote_tasks::quote;
use crate::automation::script_bundles::hash;
use crate::connection::remote::RemoteSession;

pub const OCTOSCODE_VERSION: Version = Version::new(0, 3, 1);
pub const OCTOS_VERSION: Version = Version::new(2, 0, 3);

/// The glibc each program was linked against, as its required symbol versions say.
const OCTOSCODE_GLIBC: (u32, u32) = (2, 35);
const OCTOS_GLIBC: (u32, u32) = (2, 38);
/// What downloading and unpacking takes, in KiB, with some to spare.
const OCTOSCODE_SPACE: u32 = 100_000;
const OCTOS_SPACE: u32 = 600_000;

/// The package of `component` that Arcnix installs on `machine`: the one that was reviewed last.
pub(super) fn package(component: Component, machine: &str) -> Option<&'static Release> {
    let version = match component {
        Component::Octoscode => OCTOSCODE_VERSION,
        Component::Octos => OCTOS_VERSION,
    }
    .to_string();
    RELEASES.iter().find(|release| {
        release.component == component && release.machine == machine && release.version == version
    })
}

/// What an installation needs of the server. The script checks the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requirements {
    pub glibc: (u32, u32),
    /// Free space, in KiB.
    pub space_kib: u32,
    /// The programs it calls that a server may lack, other than curl or wget.
    pub tools: &'static [&'static str],
}

impl Requirements {
    /// For putting these two in place, one of them at least.
    pub(super) fn new(octoscode: bool, octos: bool) -> Self {
        Self {
            glibc: if octos { OCTOS_GLIBC } else { OCTOSCODE_GLIBC },
            space_kib: match (octoscode, octos) {
                (true, true) => OCTOSCODE_SPACE + OCTOS_SPACE,
                (true, false) => OCTOSCODE_SPACE,
                _ => OCTOS_SPACE,
            },
            tools: match (octoscode, octos) {
                (true, true) => &["tar", "gzip", "xz"],
                (true, false) => &["tar", "xz"],
                _ => &["tar", "gzip"],
            },
        }
    }
}

/// Why Arcnix offers no installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Both are there.
    Nothing,
    /// No package for this system or processor.
    Platform,
    /// The system's glibc is older than the packages need, or is not glibc.
    Glibc,
    /// The Octos that is there is known to be too old, and is never replaced.
    OldOctos,
    /// Another installation is running, or was cut off.
    Unfinished,
    /// So is a change of what is installed. See [`Found::leftover`].
    Interrupted,
    /// Something Arcnix does not know is where its records go. See [`Found::blocked`].
    Records,
}

/// The script that installs what is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    pub script: String,
    pub octoscode: bool,
    pub octos: bool,
}

impl Installation {
    pub fn bundled(&self) -> bool {
        bundle::payload(&self.script).is_some()
    }
}

/// Parts of the scripts that are the same in all of them. Each script has a `fail` of its own.
pub(super) const FETCH: &str = r#"# Downloads an address to a file and checks its SHA-256 digest.
fetch() {
    echo "Downloading $1"
    if command -v curl >/dev/null; then
        curl -fL --proto =https --max-time 1800 -o "$3" "$1" || fail "the download did not finish"
    else
        wget -O "$3" "$1" || fail "the download did not finish"
    fi
    echo "$2  $3" | sha256sum -c - || fail "the download is not the expected file"
}
"#;
const CHECK_FOLDER: &str = r#"# Whether the folder $1 for the records is a plain one of this account, and not open to everyone.
check_folder() {
    if [ -L "$HOME/$1" ]; then fail "$HOME/$1 is a link"; fi
    if [ -d "$HOME/$1" ]; then
        [ -O "$HOME/$1" ] || fail "$HOME/$1 belongs to another account"
        [ -z "$(find "$HOME/$1" -prune -perm -0002)" ] || fail "everyone can change $HOME/$1"
    fi
}
"#;
pub(super) const RECORD_SUM: &str = r#"# The digest of what Arcnix wrote for this account, a record or the journal of a change, without what
# differs from one to the next: its name, the account and the step. Nothing for a file that is none
# of this account's. A line without a name, an account or a step is none of Arcnix's.
record_sum() {
    if [ -L "$1" ] || [ ! -f "$1" ] || [ ! -O "$1" ]; then return 1; fi
    sum=$(sed -e '/^  "install_id": "",$/d' -e '/^  "uid": ,$/d' -e '/^  "step": ""$/d' \
        -e 's/^  "install_id": "[A-Za-z0-9]\{1,\}",$/  "install_id": "",/' \
        -e 's/^  "step": "[a-z-]\{1,\}"$/  "step": ""/' \
        -e "s/^  \"uid\": $(id -u),\$/  \"uid\": ,/" "$1" | sha256sum) || return 1
    echo "${sum%% *}"
}
"#;

/// `{store}` stands for [`records::FOLDER`].
const START: &str = r#"set -eu
umask 077
store="$HOME/{store}"
work='' made='' locked='' complete=''
fail() { echo "Not installed: $*" >&2; exit 1; }

# Runs however the script ends, and keeps its exit status.
finish() {
    status=$?
    set +e
    trap '' HUP INT PIPE TERM
    if [ -n "$work" ]; then
        if [ -z "$complete" ]; then take_back; fi
        if [ -z "$complete" ] && [ -n "$(ls -A "$work/old" 2>/dev/null)" ]; then
            echo "What was in $store could not be put back. It is kept in $work/old" >&2
            rm -rf "${work:?}/octos" "${work:?}/octoscode" "${work:?}/records"
            rm -f "${work:?}/octos.tar.gz" "${work:?}/octoscode.tar.xz"
        else
            rm -rf "${work:?}"
        fi
    fi
    if [ -n "$locked" ]; then rmdir "${store:?}/lock"; fi
    # The folders it made, the innermost first, if they are empty.
    if [ -z "$complete" ]; then
        for name in $made; do rmdir "${HOME:?}/${name:?}" 2>/dev/null; done
    fi
    exit "$status"
}
# Removes what this script put in place: only files that are still its own.
take_back() {
    for file in "$work/octos"/*; do
        name=${file##*/}
        remove_own "$HOME/.octos/bin/$name" "$file"
    done
    remove_own "$HOME/.local/bin/octoscode" "$work/octoscode/octoscode"
    for name in octoscode octos; do
        remove_own "$store/$name.json" "$work/records/$name.json"
        # Back as it was, unless something else is there by now.
        if [ -f "$work/old/$name.json" ] && ln -T "$work/old/$name.json" "$store/$name.json"; then
            rm -f "${work:?}/old/${name:?}.json"
        fi
    done
}
remove_own() {
    if [ "$1" -ef "$2" ]; then
        rm -f "${1:?}" || echo "$1 could not be removed. This installation put it there" >&2
    fi
}
trap finish EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 141' PIPE
trap 'exit 143' TERM
work=$(mktemp -d "$HOME/.octoscode-install.XXXXXX")
mkdir "$work/octos" "$work/octoscode" "$work/records" "$work/old"
install_id=${work##*.}

{fetch}# Makes a folder in the home folder, unless it is there.
folder() {
    if [ ! -d "$HOME/$1" ]; then
        mkdir "$HOME/$1" || fail "$HOME/$1 cannot be made"
        made="$1 $made"
    fi
}
# Links each file of a folder into another. A link is never made over something that is there.
put() {
    for file in "$1"/*; do
        ln -T "$file" "$2/${file##*/}" || fail "$2/${file##*/} cannot be put in place. What was there is unchanged"
    done
}
{check_folder}{record_sum}# Whether the file $2 is a record that Arcnix wrote for $1 and this account: one of those of the
# packages there were.
known_record() {
    sum=$(record_sum "$2") || return 1
    case "$1 $sum" in
{known}        return 0 ;;
    esac
    return 1
}
# Whether a record for $1 can be written. One that is there is of a program that is gone, or
# check_free would have stopped already. If Arcnix did not write it, it is not Arcnix's to replace.
check_record() {
    if [ -e "$store/$1.json" ] || [ -L "$store/$1.json" ]; then
        known_record "$1" "$store/$1.json" ||
            fail "$store/$1.json is not a record this script knows. It is unchanged"
    fi
}
# Puts a program's record in place.
record() {
    check_record "$1"
    if [ -e "$store/$1.json" ]; then
        mv "$store/$1.json" "$work/old/$1.json" || fail "$store/$1.json cannot be replaced"
        known_record "$1" "$work/old/$1.json" || fail "$store/$1.json was changed meanwhile"
    fi
    ln -T "$work/records/$1.json" "$store/$1.json" || fail "$store/$1.json cannot be written"
}
# Whether nothing is where the programs go. Asked before downloading, and again after.
check_free() {
"#;

impl Release {
    pub(super) fn minimum_glibc(&self) -> (u32, u32) {
        if self.component == Component::Octos && !self.bundled() {
            OCTOS_GLIBC
        } else {
            OCTOSCODE_GLIBC
        }
    }
}

impl Found {
    /// Preserve the publisher's package where it works. On glibc 2.35–2.37 only,
    /// a client carrying the pinned build can also install the server.
    pub fn install_package(&self, component: Component) -> Option<&'static Release> {
        self.select_package(component, bundle::available)
    }

    fn select_package(
        &self,
        component: Component,
        available: impl FnOnce(&str) -> Option<&'static Release>,
    ) -> Option<&'static Release> {
        if self.system != "Linux" {
            return None;
        }
        if component == Component::Octos
            && self.glibc.is_some_and(|v| v < OCTOS_GLIBC)
            && let Some(release) = available(&self.machine)
        {
            return Some(release);
        }
        package(component, &self.machine)
    }

    /// What installing the missing programs needs; `None` when none is missing.
    pub fn requirements(&self) -> Option<Requirements> {
        let (octoscode, octos) = (self.octoscode.is_none(), self.octos.is_none());
        (octoscode || octos).then(|| {
            let mut needs = Requirements::new(octoscode, octos);
            if octos && let Some(runtime) = self.install_package(Component::Octos) {
                needs.glibc = runtime.minimum_glibc();
            }
            needs
        })
    }

    /// The installation of what is missing here, or why there is none.
    pub fn installation(&self) -> Result<Installation, Refusal> {
        let (octoscode, octos) = (self.octoscode.is_none(), self.octos.is_none());
        if !octoscode && !octos {
            return Err(Refusal::Nothing);
        }
        if self.backend() == Backend::Old {
            return Err(Refusal::OldOctos);
        }
        let package = |component| self.install_package(component).ok_or(Refusal::Platform);
        let packages = (package(Component::Octoscode)?, package(Component::Octos)?);
        let needed = if octos {
            packages.1.minimum_glibc()
        } else {
            packages.0.minimum_glibc()
        };
        if self.glibc.is_none_or(|glibc| glibc < needed) {
            return Err(Refusal::Glibc);
        }
        if self.leftover.is_some() {
            return Err(Refusal::Interrupted);
        }
        if self.unfinished {
            return Err(Refusal::Unfinished);
        }
        if self.blocked {
            return Err(Refusal::Records);
        }
        Ok(Installation {
            script: script(octoscode.then_some(packages.0), octos.then_some(packages.1)),
            octoscode,
            octos,
        })
    }
}

/// Where a package is downloaded from.
pub(super) fn address(release: &Release) -> String {
    let (version, target) = (release.version, records::target(release.machine));
    let file = match release.component {
        Component::Octos => {
            format!("octos/releases/download/v{version}/octos-bundle-{target}.tar.gz")
        }
        Component::Octoscode => {
            format!("octoscode/releases/download/v{version}/octoscode-{target}.tar.xz")
        }
    };
    format!("https://github.com/octos-org/{file}")
}

/// Downloads a package next to the folder `to`, which is there and empty, checks it, unpacks it
/// there and tries its program. The files are checked against the digests that go into the record.
pub(super) fn unpack(release: &Release, to: &str) -> String {
    let (version, archive) = (release.version, release.archive);
    let target = records::target(release.machine);
    let files = release.digests();
    let checked = format!(
        "(cd \"{to}\" && sha256sum -c - >/dev/null) <<'END' || fail \"the unpacked files are not the expected ones\"\n{files}END\n"
    );
    match release.component {
        Component::Octos => {
            let source = if release.bundled() {
                format!(
                    r#"{}
cat > "{to}.tar.gz" || fail "the Octos package could not be read"
echo "{archive}  {to}.tar.gz" | sha256sum -c - || fail "the bundled Octos package is not the expected file""#,
                    bundle::marker(release)
                )
            } else {
                format!(
                    "fetch {} \\\n    {archive} \\\n    \"{to}.tar.gz\"",
                    address(release)
                )
            };
            let check = if release.bundled() {
                format!("grep -Fx \"octos {version}\"")
            } else {
                format!("grep -F \"octos {version} \"")
            };
            format!(
                r#"
# The Octos server and its tools.
{source}
tar -xzf "{to}.tar.gz" -C "{to}" --no-same-owner
{checked}"{to}/octos" --version | {check} || fail "Octos does not run here"
"#
            )
        }
        Component::Octoscode => format!(
            r#"
# Octoscode.
fetch {address} \
    {archive} \
    "{to}.tar.xz"
tar -xJf "{to}.tar.xz" -C "{to}" --no-same-owner --strip-components=1 octoscode-{target}/octoscode
{checked}"{to}/octoscode" --version | grep -F "octoscode {version} " || fail "Octoscode does not run here"
"#,
            address = address(release)
        ),
    }
}

pub(super) fn script(octoscode: Option<&Release>, octos: Option<&Release>) -> String {
    let titles: Vec<String> = [octoscode, octos]
        .into_iter()
        .flatten()
        .map(Release::title)
        .collect();
    let what = titles.join(" and ");
    let needs = Requirements::new(octoscode.is_some(), octos.is_some());
    // Those of every package there was: what is gone may have been an older one.
    let known: Vec<String> = RELEASES
        .iter()
        .chain(bundle::BUNDLES.iter())
        .filter(|release| {
            [octoscode, octos]
                .into_iter()
                .flatten()
                .any(|installed| installed.component == release.component)
        })
        .map(|release| {
            format!(
                "    \"{} {}\"",
                release.component.name(),
                release.record_digest()
            )
        })
        .collect();
    let mut out = format!(
        "#!/bin/sh\n# Installs {what} for this account only. No sudo, no service, no change to a\n# shell profile. Nothing that is already there is replaced, but for a record of Arcnix's own whose\n# program is gone.\n{}",
        START
            .replace("{fetch}", FETCH)
            .replace("{check_folder}", CHECK_FOLDER)
            .replace("{record_sum}", RECORD_SUM)
            .replace("{store}", records::FOLDER)
            .replace("{known}", &format!("{})\n", known.join(" | \\\n")))
    );
    if octoscode.is_some() {
        out += r#"    if [ -e "$HOME/.local/bin/octoscode" ] || [ -L "$HOME/.local/bin/octoscode" ]; then
        fail "$HOME/.local/bin/octoscode is already there"
    fi
"#;
    }
    if octos.is_some() {
        out += r#"    if [ -n "$(ls -A "$HOME/.octos/bin" 2>/dev/null)" ]; then
        fail "$HOME/.octos/bin already has files"
    fi
"#;
    }
    let folders = records::folders();
    for folder in &folders {
        out += &format!("    check_folder {folder}\n");
    }
    for release in [octoscode, octos].into_iter().flatten() {
        out += &format!("    check_record {}\n", release.component.name());
    }
    out += "}\n\n# Where Arcnix keeps its records for this account. One installation at a time.\n";
    for folder in &folders {
        out += &format!("check_folder {folder}\nfolder {folder}\n");
    }
    out += r#"# What a change of what is installed left is needed to finish it, and is not in the way after.
if [ -e "$store/transaction.json" ] || [ -L "$store/transaction.json" ]; then
    fail "a change of what is installed was not finished. In Arcnix, choose Look again"
fi
mkdir "$store/lock" || fail "another installation may be running. Keep $store/lock until you have checked for running operations and inspected the installation records."
locked=yes

# Before anything is downloaded.
check_free
"#;
    if octoscode.is_some() || !octos.is_some_and(Release::bundled) {
        out += "command -v curl >/dev/null || command -v wget >/dev/null || fail \"curl or wget is needed\"\n";
    }
    out += &format!(
        "for tool in {}; do command -v \"$tool\" >/dev/null || fail \"$tool is needed\"; done\n",
        needs.tools.join(" ")
    );
    out += &format!(
        "free=$(df -Pk \"$HOME\" | awk 'NR == 2 {{ print $4 }}')\n[ \"$free\" -ge {} ] || fail \"{} KiB of free space is needed\"\n",
        needs.space_kib, needs.space_kib
    );
    // Each is tried before either is put in place.
    for release in [octos, octoscode].into_iter().flatten() {
        let name = release.component.name();
        out += &unpack(release, &format!("$work/{name}"));
    }
    let releases: Vec<&Release> = [octos, octoscode].into_iter().flatten().collect();
    out += "\n# What is installed, for Arcnix to know it by later. Nothing in it is secret.\n";
    for release in &releases {
        out += &format!(
            "cat > \"$work/records/{}.json\" <<END\n{}END\n",
            release.component.name(),
            release.record()
        );
    }
    out += "\n# Put in place: all of it, or none. This takes a moment, and is not interrupted.\ntrap '' HUP INT PIPE TERM\ncheck_free\n";
    for release in &releases {
        let folder = release.component.folder();
        let parent = folder.split('/').next().unwrap_or(folder);
        out += &format!(
            "folder {parent}\nfolder {folder}\nput \"$work/{}\" \"$HOME/{folder}\"\n",
            release.component.name()
        );
    }
    for release in &releases {
        out += &format!("record {}\n", release.component.name());
    }
    out += &format!(
        "complete=yes\necho \"Installed {what}.\"\necho \"Go back to Arcnix and choose Look again.\"\n"
    );
    out
}

/// Runs the script in the file `$1` if its SHA-256 digest is `$2`. The file is read once: what was
/// checked is what runs, whatever becomes of the file. It ends with the script's exit status.
const RUN: &str = r#"script=$(cat "$1"); if [ "$(printf "%s\n" "$script" | sha256sum)" != "$2  -" ]; then echo "Nothing was changed: $1 is not the script you read, and was not run." >&2; exit 1; fi; rm -f "$1"; exec sh -c "$script""#;

/// Puts the reviewed script in a new file only this account can read, and gives the line that
/// checks the file, removes it and runs what was checked. Nothing is changed by this.
pub fn stage(remote: &RemoteSession, script: &str) -> Result<String> {
    if let Some(release) = bundle::payload(script) {
        return bundle::stage(remote, script, release);
    }
    let command = format!(
        "# arcnix:octoscode:stage\nsh -c {}",
        quote(&format!(
            "set -eu; umask 077; file=$(mktemp \"$HOME/.arcnix-octoscode.XXXXXX\"); printf %s {} > \"$file\"; printf %s \"$file\"",
            quote(script)
        ))
    );
    let output = remote.exec_without_input(&command)?;
    ensure!(
        output.exit_code == 0,
        "Cannot write the script: {}",
        output.stderr.trim()
    );
    run_line(&output.stdout, script).context("Invalid script path")
}

pub(super) fn valid_stage_path(path: &str) -> bool {
    let named = path
        .rsplit_once('/')
        .is_some_and(|(_, name)| name.starts_with(".arcnix-octoscode."));
    named && valid_path(path) && path.len() < PATH_MAX_BYTES / 2
}

fn run_line(path: &str, script: &str) -> Option<String> {
    valid_stage_path(path).then(|| {
        format!(
            "sh -c {} octoscode-install {} {}",
            quote(RUN),
            quote(path),
            hash(script.as_bytes())
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::software::octoscode::Program;
    use crate::software::octoscode_management::Leftover;

    fn found(machine: &str, glibc: Option<(u32, u32)>) -> Found {
        Found {
            root: Some(false),
            account: "a".into(),
            home: "/home/a".into(),
            unfinished: false,
            leftover: None,
            recorded: false,
            blocked: false,
            checked: false,
            system: "Linux".into(),
            machine: machine.into(),
            glibc,
            octoscode: None,
            octos: None,
        }
    }

    fn program() -> Option<Program> {
        Some(Program {
            path: "/usr/bin/x".into(),
            version: None,
            owner: Default::default(),
        })
    }

    #[test]
    fn jammy_uses_only_a_matching_bundled_runtime() {
        let available = |machine: &str| bundle::BUNDLES.iter().find(|r| r.machine == machine);
        for machine in ["x86_64", "aarch64"] {
            for minor in [35, 36, 37, 38, 39] {
                let f = found(machine, Some((2, minor)));
                let code = f.select_package(Component::Octoscode, available).unwrap();
                let runtime = f.select_package(Component::Octos, available).unwrap();
                assert_eq!(runtime.machine, machine);
                assert_eq!(runtime.bundled(), minor < 38);
                assert!(!code.bundled());
                let script = script(Some(code), Some(runtime));
                assert_eq!(bundle::payload(&script), (minor < 38).then_some(runtime));
                assert_eq!(script.contains("octos-bundle-"), minor >= 38);
                assert!(script.contains(runtime.archive));
                assert!(!script.contains("octos/releases/download/v2.1.0"));
                assert_eq!(
                    runtime.minimum_glibc(),
                    if minor < 38 { (2, 35) } else { (2, 38) }
                );
                assert_eq!(
                    f.select_package(Component::Octos, |_| None)
                        .unwrap()
                        .minimum_glibc(),
                    (2, 38)
                );
            }
        }
        assert!(
            found("armv7l", Some((2, 35)))
                .select_package(Component::Octos, available)
                .is_none()
        );
        assert_eq!(
            found("x86_64", Some((2, 34))).installation(),
            Err(Refusal::Glibc)
        );
    }

    #[test]
    fn only_what_is_missing_and_what_can_run_here() {
        let new = Some((2, 39));
        let all = found("x86_64", new).installation().unwrap();
        assert!(all.script.contains(" -ge 700000 ]"));
        assert!(all.octoscode && all.octos);
        let only = |octoscode, octos, glibc| {
            Found {
                octoscode,
                octos,
                ..found("aarch64", glibc)
            }
            .installation()
        };
        let octoscode = only(None, program(), Some((2, 35))).unwrap();
        assert!(octoscode.script.contains(" -ge 100000 ]"));
        assert!(octoscode.octoscode && !octoscode.octos);
        assert!(!octoscode.script.contains("octos-bundle"));
        let octos = only(program(), None, new).unwrap();
        assert!(octos.script.contains(" -ge 600000 ]"));
        assert!(!octos.octoscode && octos.octos);
        assert!(!octos.script.contains("octoscode-aarch64"));

        assert_eq!(only(program(), program(), new), Err(Refusal::Nothing));
        // One that is too old is not worked around, and never replaced.
        let old = program().map(|octos| Program {
            version: Some(Version::new(1, 0, 9)),
            ..octos
        });
        assert_eq!(only(None, old, new), Err(Refusal::OldOctos));
        // Ubuntu 22.04 runs Octoscode's package, but not Octos's.
        assert_eq!(only(None, None, Some((2, 35))), Err(Refusal::Glibc));
        assert_eq!(only(None, program(), Some((2, 34))), Err(Refusal::Glibc));
        assert_eq!(only(None, None, None), Err(Refusal::Glibc), "musl");
        // It would be refused on the server: not offered.
        let locked = Found {
            unfinished: true,
            ..found("x86_64", new)
        };
        assert_eq!(locked.installation(), Err(Refusal::Unfinished));
        let blocked = Found {
            blocked: true,
            ..found("x86_64", new)
        };
        assert_eq!(blocked.installation(), Err(Refusal::Records));
        for machine in ["armv7l", "riscv64", ""] {
            assert_eq!(found(machine, new).installation(), Err(Refusal::Platform));
        }
        let mac = Found {
            system: "Darwin".into(),
            ..found("aarch64", new)
        };
        assert_eq!(mac.installation(), Err(Refusal::Platform));
    }

    /// The script downloads the two fixed packages for the machine, over HTTPS and from their
    /// publisher, and holds nothing that asks for more rights, keeps running or needs a key.
    #[test]
    fn the_script_is_fixed_and_modest() {
        for machine in ["x86_64", "aarch64"] {
            let script = found(machine, Some((2, 39))).installation().unwrap().script;
            let addresses: Vec<&str> = script
                .split_whitespace()
                .filter(|word| word.contains("://"))
                .collect();
            assert_eq!(addresses.len(), 2);
            for address in addresses {
                assert!(address.starts_with("https://github.com/octos-org/octos"));
                assert!(address.contains(machine));
            }
            for component in Component::ALL {
                let release = package(component, machine).unwrap();
                assert!(release.archive.len() == 64 && script.contains(release.archive));
                for (file, sha256) in release.files {
                    assert!(script.contains(&format!("{sha256}  {file}\n")));
                }
            }
            let code: String = script
                .lines()
                .filter(|line| !line.starts_with('#'))
                .collect();
            for word in [
                "sudo",
                "systemctl",
                "profile",
                "API",
                "KEY",
                "nohup",
                "eval",
            ] {
                assert!(!code.contains(word), "{word}");
            }
        }
    }

    #[test]
    fn the_line_is_for_a_file_arcnix_named() {
        let line = run_line("/home/a b/.arcnix-octoscode.x1", "exit 0\n").unwrap();
        assert!(line.contains(" octoscode-install '/home/a b/.arcnix-octoscode.x1' "));
        assert!(!line.contains(char::is_control) && line.len() < 1000);
        for path in [
            "",
            "/etc/passwd",
            ".arcnix-octoscode.x1",
            "/a\n/.arcnix-octoscode.x1",
        ] {
            assert!(run_line(path, "exit 0\n").is_none(), "{path:?}");
        }
    }

    /// A home folder of its own, and stand-ins for what the script calls.
    #[cfg(unix)]
    struct Bench {
        root: tempfile::TempDir,
        home: std::path::PathBuf,
    }

    #[cfg(unix)]
    impl Bench {
        /// Downloads and digests are good, and the packages say the right versions.
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let home = root.path().join("home of a");
            std::fs::create_dir(&home).unwrap();
            std::fs::create_dir(root.path().join("tools")).unwrap();
            let bench = Self { root, home };
            bench.tool("xz", "exit 0");
            bench.space(900_000);
            bench.download("");
            bench.digests("exit 0");
            bench.link("");
            bench.tool(
                "tar",
                "case \"$1\" in\n\
                 -xzf) say='octos 2.0.3 (x)'; to=\"$4/octos\"; echo data > \"$4/clock\";;\n\
                 *) say='octoscode 0.3.1 (x)'; to=\"$4/octoscode\";;\n\
                 esac\n\
                 printf '#!/bin/sh\\necho \"%s\"\\n' \"$say\" > \"$to\"; chmod 755 \"$to\"",
            );
            bench
        }
        fn tool(&self, name: &str, text: &str) {
            use std::os::unix::fs::PermissionsExt;
            let path = self.root.path().join("tools").join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{text}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        /// `check` answers for the downloads, which are no packages. Other digests are real ones.
        fn digests(&self, check: &str) {
            let real = if cfg!(target_os = "macos") {
                "exec /usr/bin/shasum -a 256"
            } else {
                "PATH=/usr/bin:/bin exec sha256sum"
            };
            self.tool(
                "sha256sum",
                &format!("if [ $# -gt 0 ]; then cat > /dev/null; {check}; fi\n{real}"),
            );
        }
        /// A record as Arcnix writes it for this account.
        fn record_of(&self, component: Component, machine: &str) -> String {
            let (_, uid) = self.shell("id -u");
            let text = package(component, machine).unwrap().record();
            text.replace("$install_id", "aB3xyz")
                .replace("$(id -u)", uid.trim())
        }
        fn store(&self, name: &str) -> std::path::PathBuf {
            self.home.join(records::FOLDER).join(name)
        }
        fn space(&self, free: u32) {
            self.tool(
                "df",
                &format!("echo Filesystem; echo 'disk 9 9 {free} 1% /'"),
            );
        }
        /// `then` happens during each download.
        fn download(&self, then: &str) {
            self.tool(
                "curl",
                &format!("while [ $# -gt 1 ]; do [ \"$1\" = -o ] && echo data > \"$2\"; shift; done\n{then}"),
            );
        }
        /// `first` happens right before each link is made, by the real `ln`. macOS has no `-T`.
        fn link(&self, first: &str) {
            let real = if cfg!(target_os = "linux") {
                "PATH=/usr/bin:/bin exec ln \"$@\""
            } else {
                "[ ! -d \"$3\" ] && exec /bin/ln \"$2\" \"$3\""
            };
            self.tool("ln", &format!("{first}\n{real}"));
        }
        fn shell(&self, command: &str) -> (Option<i32>, String) {
            let tools = self.root.path().join("tools");
            // The `sh` of Debian and Ubuntu servers, where this computer has it.
            let dash = std::path::Path::new("/bin/dash");
            let sh = if dash.exists() {
                "/bin/dash"
            } else {
                "/bin/sh"
            };
            let output = std::process::Command::new(sh)
                .args(["-c", command])
                .env_clear()
                .env("HOME", &self.home)
                .env("PATH", format!("{}:/usr/bin:/bin", tools.display()))
                .output()
                .unwrap();
            let said = [output.stdout, output.stderr].concat();
            (output.status.code(), String::from_utf8(said).unwrap())
        }
        fn install(&self) -> (Option<i32>, String) {
            self.install_missing(found("x86_64", Some((2, 39))))
        }
        fn install_missing(&self, found: Found) -> (Option<i32>, String) {
            self.shell(&found.installation().unwrap().script)
        }
        fn json(&self, component: &str) -> serde_json::Value {
            let path = format!("{}/{component}.json", records::FOLDER);
            serde_json::from_str(&self.read(&path)).unwrap()
        }
        fn put(&self, path: &str, text: &str) {
            let path = self.home.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.home.join(path)).unwrap()
        }
        /// Every file and folder in the home folder.
        fn all(&self) -> Vec<String> {
            let (_, said) = self.shell("cd \"$HOME\" && find . -mindepth 1 | LC_ALL=C sort");
            said.lines().map(str::to_owned).collect()
        }
    }

    #[cfg(unix)]
    #[test]
    fn it_installs_all_or_leaves_nothing() {
        let bench = Bench::new();
        bench.digests("exit 1");
        let (code, said) = bench.install();
        assert_eq!(code, Some(1));
        assert!(said.contains("not the expected file"), "{said}");
        assert!(bench.all().is_empty(), "a wrong digest");
        bench.digests("exit 0");

        bench.download("kill -TERM $PPID");
        assert_eq!(bench.install().0, Some(143), "its own status when ended");
        assert!(bench.all().is_empty(), "ended while downloading");
        bench.download("");

        bench.space(5000);
        let (code, said) = bench.install();
        assert!(code == Some(1) && said.contains("free space"), "{said}");
        assert!(bench.all().is_empty());
        bench.space(900_000);

        let (code, said) = bench.install();
        assert_eq!(code, Some(0), "{said}");
        assert!(said.contains("Installed Octoscode 0.3.1 and Octos 2.0.3."));
        let installed = [
            "./.arcnix",
            "./.arcnix/user-apps",
            "./.arcnix/user-apps/octoscode",
            "./.arcnix/user-apps/octoscode/octos.json",
            "./.arcnix/user-apps/octoscode/octoscode.json",
            "./.local",
            "./.local/bin",
            "./.local/bin/octoscode",
            "./.octos",
            "./.octos/bin",
            "./.octos/bin/clock",
            "./.octos/bin/octos",
        ];
        assert_eq!(bench.all(), installed);
        let (_, private) = bench
            .shell("cd \"$HOME/.arcnix\"; find . -type d ! -perm 700; find . -type f ! -perm 600");
        assert_eq!(private, "", "only this account can read the records");
        let (_, uid) = bench.shell("id -u");
        for component in Component::ALL {
            let record = bench.json(component.name());
            assert_eq!(record["component"], component.name());
            assert_eq!(record["uid"].to_string(), uid.trim());
            assert!(
                record["install_id"]
                    .as_str()
                    .is_some_and(|id| !id.is_empty())
            );
        }
        let (code, said) = bench.install();
        assert!(code == Some(1) && said.contains("already there"), "{said}");
        assert_eq!(bench.all(), installed, "a second run changes nothing");
    }

    /// A file that appears while downloading, or in the last moment before it would be written
    /// over, stays as it is, and nothing is installed.
    #[cfg(unix)]
    #[test]
    fn a_file_that_appears_meanwhile_is_never_replaced() {
        for (path, folder) in [
            (".local/bin/octoscode", ".local/bin"),
            (".octos/bin/octos", ".octos/bin"),
        ] {
            let appears =
                format!("{{ mkdir -p \"$HOME/{folder}\"; echo mine > \"$HOME/{path}\"; }}");
            for last_moment in [false, true] {
                let bench = Bench::new();
                if last_moment {
                    // As its own link is about to be made, after every check.
                    bench.link(&format!("[ \"$3\" != \"$HOME/{path}\" ] || {appears}"));
                } else {
                    bench.download(&appears);
                }
                let (code, said) = bench.install();
                assert_eq!(code, Some(1), "{said}");
                assert_eq!(bench.read(path), "mine\n", "last moment: {last_moment}");
                let top = folder.split('/').next().unwrap();
                let left = [top, folder, path].map(|left| format!("./{left}"));
                assert_eq!(bench.all(), left, "last moment: {last_moment}");
            }
        }
        // A link that points nowhere is not written through.
        let bench = Bench::new();
        std::fs::create_dir_all(bench.home.join(".local/bin")).unwrap();
        std::os::unix::fs::symlink("../../away", bench.home.join(".local/bin/octoscode")).unwrap();
        assert_eq!(bench.install().0, Some(1));
        assert!(!bench.home.join("away").exists());
    }

    /// Octos is taken back when Octoscode can't be put in place. What was there, and what someone
    /// else added or replaced meanwhile, is not.
    #[cfg(unix)]
    #[test]
    fn a_partial_installation_is_taken_back_and_nothing_else() {
        let bench = Bench::new();
        bench.put(".local", "a file, not a folder");
        let (code, said) = bench.install();
        assert_eq!(code, Some(1), "{said}");
        assert!(said.contains("/.local cannot be made"), "{said}");
        assert_eq!(bench.all(), ["./.local"]);

        let bench = Bench::new();
        bench.put(".octos/profiles/mine.json", "mine");
        std::fs::create_dir(bench.home.join(".octos/bin")).unwrap();
        bench.link(
            "case \"$3\" in */octoscode)\n\
             echo theirs > \"$HOME/.octos/bin/theirs\"\n\
             echo theirs > \"$HOME/new\"; mv -f \"$HOME/new\" \"$HOME/.octos/bin/clock\"\n\
             echo mine > \"$3\";;\n\
             esac",
        );
        let (code, said) = bench.install();
        assert_eq!(code, Some(1), "{said}");
        let left = [
            "./.local",
            "./.local/bin",
            "./.local/bin/octoscode",
            "./.octos",
            "./.octos/bin",
            "./.octos/bin/clock",
            "./.octos/bin/theirs",
            "./.octos/profiles",
            "./.octos/profiles/mine.json",
        ];
        assert_eq!(bench.all(), left);
        assert_eq!(bench.read(".octos/bin/clock"), "theirs\n");
        assert_eq!(bench.read(".local/bin/octoscode"), "mine\n");
    }

    /// Only what this run installs is recorded, and a record is there only if the program is.
    #[cfg(unix)]
    #[test]
    fn only_what_it_installed_is_recorded() {
        // Octos is someone else's: Octoscode alone is recorded, and Octos is not touched.
        let bench = Bench::new();
        bench.put(".octos/bin/octos", "theirs");
        let (code, said) = bench.install_missing(Found {
            octos: program(),
            ..found("x86_64", Some((2, 35)))
        });
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(bench.read(".octos/bin/octos"), "theirs");
        let store = bench.home.join(records::FOLDER);
        assert!(store.join("octoscode.json").exists() && !store.join("octos.json").exists());

        // Octos added later: the record of the other one stays as it is.
        std::fs::remove_file(bench.home.join(".octos/bin/octos")).unwrap();
        let before = bench.read(&format!("{}/octoscode.json", records::FOLDER));
        let (code, said) = bench.install_missing(Found {
            octoscode: program(),
            ..found("x86_64", Some((2, 39)))
        });
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(
            bench.read(&format!("{}/octoscode.json", records::FOLDER)),
            before
        );
        assert_eq!(bench.json("octos")["version"], "2.0.3");

        // A record of Arcnix's own whose program is gone gives way to the new one, whichever
        // package it was of. Nothing else in the folder is touched.
        std::fs::remove_file(bench.home.join(".local/bin/octoscode")).unwrap();
        let octos_there = || Found {
            octos: program(),
            ..found("x86_64", Some((2, 39)))
        };
        let path = format!("{}/octoscode.json", records::FOLDER);
        bench.put(&path, &bench.record_of(Component::Octoscode, "aarch64"));
        bench.put(&format!("{}/other.json", records::FOLDER), "newer");
        let (code, said) = bench.install_missing(octos_there());
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(
            bench.json("octoscode")["target"],
            "x86_64-unknown-linux-gnu"
        );
        assert_ne!(bench.json("octoscode")["install_id"], "aB3xyz");
        let other = format!("{}/other.json", records::FOLDER);
        assert_eq!(bench.read(&other), "newer");
    }

    /// Whatever is where a record goes and is not one Arcnix wrote for this account, of a package
    /// it knows, stays as it is. It is known before anything is downloaded, and looked at again
    /// after.
    #[cfg(unix)]
    #[test]
    fn a_record_it_does_not_know_is_never_replaced() {
        let path = format!("{}/octoscode.json", records::FOLDER);
        let good = Bench::new().record_of(Component::Octoscode, "x86_64");
        let uid = good.lines().find(|line| line.contains("uid")).unwrap();
        for (why, text) in [
            ("malformed", "old".to_owned()),
            ("empty", String::new()),
            ("cut off", good[..good.len() / 2].to_owned()),
            (
                "a newer layout",
                good.replace("\"schema\": 1", "\"schema\": 2"),
            ),
            ("a newer version", good.replace("0.3.1", "0.4.0")),
            (
                "another account's",
                good.replace(uid, "  \"uid\": 4294967,"),
            ),
            ("no installation's", good.replace("aB3xyz", "")),
            ("no account's", good.replace(uid, "  \"uid\": ,")),
            ("a command in its name", good.replace("aB3xyz", "$(x)")),
            (
                "something more",
                good.replace("{\n  \"s", "{\n  \"x\": 1,\n  \"s"),
            ),
            (
                "another program's",
                Bench::new().record_of(Component::Octos, "x86_64"),
            ),
        ] {
            assert_ne!(text, good, "{why}");
            for meanwhile in [false, true] {
                if meanwhile && why != "malformed" {
                    continue;
                }
                let bench = Bench::new();
                if meanwhile {
                    bench.put("new", &text);
                    bench.download(&format!("cp \"$HOME/new\" \"$HOME/{path}\""));
                } else {
                    bench.put(&path, &text);
                    bench.download("echo downloaded");
                }
                let (code, said) = bench.install();
                assert_eq!(code, Some(1), "{why}: {said}");
                assert!(said.contains("is not a record this script knows"), "{said}");
                assert!(!said.contains("downloaded"), "{why}: {said}");
                assert_eq!(bench.read(&path), text, "{why}");
                assert!(!bench.home.join(".local").exists() && !bench.home.join(".octos").exists());
                assert!(!bench.store("lock").exists());
            }
        }

        // Not a file: a folder with something in it, a link to a good record, a link to nowhere,
        // and a pipe, which must not be waited for.
        for (make, kept) in [
            (
                "mkdir \"$1\"; echo mine > \"$1/mine\"",
                "[ -f \"$1/mine\" ]",
            ),
            (
                "ln -s ../../../good \"$1\"",
                "[ -L \"$1\" ] && [ -f \"$HOME/good\" ]",
            ),
            ("ln -s away \"$1\"", "[ -L \"$1\" ]"),
            ("mkfifo \"$1\"", "[ -p \"$1\" ]"),
        ] {
            let bench = Bench::new();
            bench.put("good", &good);
            bench.put(&format!("{}/other", records::FOLDER), "");
            let here = |command: &str| {
                bench.shell(&format!(
                    "PATH=/usr/bin:/bin; set -- \"$HOME/{path}\"; {command}"
                ))
            };
            assert_eq!(here(make).0, Some(0));
            let before = bench.all();
            let (code, said) = bench.install();
            assert_eq!(code, Some(1), "{make}: {said}");
            assert!(said.contains("is not a record this script knows"), "{said}");
            assert_eq!(bench.all(), before, "{make}");
            assert_eq!(here(kept).0, Some(0), "{make}");
        }
    }

    /// What cannot be recorded is not installed, and a record that was there comes back: the very
    /// file. If it can't, it is kept, and the person is told where.
    #[cfg(unix)]
    #[test]
    fn without_its_record_an_installation_is_taken_back() {
        use std::os::unix::fs::MetadataExt;
        let path = format!("{}/octoscode.json", records::FOLDER);
        let bench = Bench::new();
        let old = bench.record_of(Component::Octoscode, "x86_64");
        bench.put(&path, &old);
        let inode = || std::fs::metadata(bench.home.join(&path)).unwrap().ino();
        let (before, file) = (bench.all(), inode());
        // Only the new record can't be written.
        bench.link("case \"$2 $3\" in */records/*/octoscode.json) exit 1;; esac");
        let (code, said) = bench.install();
        assert_eq!(code, Some(1), "{said}");
        assert!(said.contains("octoscode.json cannot be written"), "{said}");
        assert_eq!(bench.all(), before);
        assert_eq!((bench.read(&path), inode()), (old.clone(), file));

        // Something else took its place: that stays, and the old record is not lost.
        bench.link(
            "case \"$2 $3\" in */records/*/octoscode.json) echo theirs > \"$3\"; exit 1;; esac",
        );
        let (code, said) = bench.install();
        assert_eq!(code, Some(1), "{said}");
        assert_eq!(bench.read(&path), "theirs\n");
        let (_, kept) = said.split_once("It is kept in ").expect(&said);
        let kept = std::path::Path::new(kept.lines().next().unwrap());
        assert_eq!(
            std::fs::read_to_string(kept.join("octoscode.json")).unwrap(),
            old
        );
        let work = kept.parent().unwrap();
        assert!(work.starts_with(&bench.home));
        assert_eq!(std::fs::read_dir(work).unwrap().count(), 1, "nothing else");
        assert!(!bench.home.join(".local").exists() && !bench.home.join(".octos").exists());
        assert!(!bench.store("lock").exists());
    }

    /// The records go only into plain folders that nobody else can change.
    #[cfg(unix)]
    #[test]
    fn the_folders_for_the_records_are_looked_at_one_by_one() {
        let mut folder = String::new();
        for part in records::FOLDER.split('/') {
            folder += part;
            let parent = std::path::Path::new(&folder).parent().unwrap();
            for (make, why) in [
                (
                    "mkdir \"$HOME/away\"; ln -s \"$HOME/away\" \"$1\"",
                    "is a link",
                ),
                ("ln -s nowhere \"$1\"", "is a link"),
                ("echo mine > \"$1\"", "cannot be made"),
                ("mkdir \"$1\"; chmod 777 \"$1\"", "everyone can change"),
            ] {
                let bench = Bench::new();
                bench.download("echo downloaded");
                std::fs::create_dir_all(bench.home.join(parent)).unwrap();
                let made = bench.shell(&format!(
                    "PATH=/usr/bin:/bin; set -- \"$HOME/{folder}\"; {make}"
                ));
                assert_eq!(made.0, Some(0));
                let before = bench.all();
                let (code, said) = bench.install();
                assert_eq!(code, Some(1), "{folder}, {make}: {said}");
                assert!(said.contains(why), "{folder}, {make}: {said}");
                assert!(!said.contains("downloaded"), "{said}");
                assert_eq!(bench.all(), before, "{folder}, {make}");
            }
            folder.push('/');
        }
        // One swapped for a link during the download is noticed too.
        let bench = Bench::new();
        bench.download(
            "cd \"$HOME\"; [ -L .arcnix ] || { mv .arcnix away; /bin/ln -s away .arcnix; }",
        );
        let (code, said) = bench.install();
        assert!(code == Some(1) && said.contains("is a link"), "{said}");
        assert!(!bench.home.join(".local").exists() && !bench.home.join(".octos").exists());
    }

    /// What the page says is needed is what the script asks for, for each thing that can be
    /// missing.
    #[cfg(unix)]
    #[test]
    fn it_needs_what_it_says_it_needs() {
        let new = Some((2, 39));
        for (octoscode, octos, glibc, tools, space) in [
            // Both are unpacked before either is put in place.
            (true, true, (2, 38), &["tar", "gzip", "xz"][..], 700_000),
            (true, false, (2, 35), &["tar", "xz"], 100_000),
            (false, true, (2, 38), &["tar", "gzip"], 600_000),
        ] {
            let found = |glibc| Found {
                octoscode: (!octoscode).then(program).flatten(),
                octos: (!octos).then(program).flatten(),
                ..found("x86_64", glibc)
            };
            let needs = found(new).requirements().unwrap();
            assert_eq!((needs.glibc, needs.tools), (glibc, tools));
            assert_eq!(needs.space_kib, space);
            assert!(found(Some(glibc)).installation().is_ok());
            let older = Some((glibc.0, glibc.1 - 1));
            assert_eq!(found(older).installation(), Err(Refusal::Glibc));

            let bench = Bench::new();
            bench.space(needs.space_kib - 1);
            let (code, said) = bench.install_missing(found(new));
            let space = format!("{} KiB of free space is needed", needs.space_kib);
            assert!(code == Some(1) && said.contains(&space), "{said}");
            bench.space(needs.space_kib);
            let script = found(new).installation().unwrap().script;
            assert!(script.contains(&format!("for tool in {}; do", tools.join(" "))));
            let (code, said) = bench.install_missing(found(new));
            assert_eq!(code, Some(0), "{said}");
        }
        let both = Found {
            octoscode: program(),
            octos: program(),
            ..found("x86_64", new)
        };
        assert_eq!(both.requirements(), None);

        // Without one of them, it ends before it downloads.
        let bench = Bench::new();
        let script = found("x86_64", new).installation().unwrap().script;
        let (code, said) = bench.shell(&script.replace("for tool in tar", "for tool in no-tar"));
        assert!(
            code == Some(1) && said.contains("no-tar is needed"),
            "{said}"
        );
        assert!(!said.contains("Downloading") && bench.all().is_empty());
    }

    /// Whoever read what it says went away, as when it is piped: it ends as after any other
    /// failure, without its folder or lock.
    #[cfg(unix)]
    #[test]
    fn it_cleans_up_when_nobody_reads_it() {
        let bench = Bench::new();
        bench.download("sleep 1; exit 1");
        bench.put(
            "script",
            &found("x86_64", Some((2, 39)))
                .installation()
                .unwrap()
                .script,
        );
        let command = r#"sh=/bin/dash; [ -x "$sh" ] || sh=/bin/sh; { "$sh" -c "$(cat "$HOME/script")" 2>&1; echo $? > "$HOME/status"; } | head -n 1"#;
        let (_, said) = bench.shell(command);
        assert_eq!(said.lines().count(), 1, "{said}");
        assert_eq!(bench.read("status"), "141\n");
        let mut left: Vec<_> = std::fs::read_dir(&bench.home)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["script", "status"]);
    }

    /// Another window's installation goes on undisturbed, and its lock stays.
    #[cfg(unix)]
    #[test]
    fn one_installation_at_a_time() {
        let bench = Bench::new();
        let lock = format!("{}/lock", records::FOLDER);
        std::fs::create_dir_all(bench.home.join(&lock)).unwrap();
        let before = bench.all();
        let (code, said) = bench.install();
        assert_eq!(code, Some(1));
        assert!(
            said.contains("another installation may be running"),
            "{said}"
        );
        assert!(
            said.contains(&lock) && said.contains("checked for running operations"),
            "{said}"
        );
        assert_eq!(bench.all(), before);

        // Its own is held while it downloads, and gone afterwards, however it ended.
        let bench = Bench::new();
        bench.download("[ -d \"$HOME/.arcnix/user-apps/octoscode/lock\" ] && echo held; exit 1");
        let (code, said) = bench.install();
        assert!(code == Some(1) && said.contains("held"), "{said}");
        assert!(bench.all().is_empty());
    }

    /// What was there may be needed to finish a change that was cut off: nothing takes its place.
    #[cfg(unix)]
    #[test]
    fn a_change_that_was_cut_off_comes_first() {
        let bench = Bench::new();
        bench.download("echo downloaded");
        bench.put(&format!("{}/transaction.json", records::FOLDER), "any");
        let before = bench.all();
        let (code, said) = bench.install();
        assert_eq!(code, Some(1));
        assert!(said.contains("was not finished"), "{said}");
        assert!(!said.contains("downloaded"));
        assert_eq!(bench.all(), before);
        let known = Found {
            leftover: Some(Leftover::Unknown),
            unfinished: true,
            ..found("x86_64", Some((2, 39)))
        };
        assert_eq!(known.installation(), Err(Refusal::Interrupted));
    }

    /// The staged line runs only the script that was read, once, and ends as it ends.
    #[cfg(unix)]
    #[test]
    fn the_line_runs_only_the_script_that_was_read() {
        let bench = Bench::new();
        // The real digest here.
        bench.tool(
            "sha256sum",
            if cfg!(target_os = "macos") {
                "exec /usr/bin/shasum -a 256 \"$@\""
            } else {
                "PATH=/usr/bin:/bin exec sha256sum \"$@\""
            },
        );
        let name = ".arcnix-octoscode.x1";
        let script = "echo \"it's 100% run\" >> \"$HOME/ran\"\nexit 17\n";
        let path = bench.home.join(name);
        let line = run_line(path.to_str().unwrap(), script).unwrap();

        for changed in [
            "",
            "exit 17\n",
            &script.replace("17", "18"),
            &format!("{script}echo\n"),
        ] {
            bench.put(name, changed);
            let (code, said) = bench.shell(&line);
            assert_eq!(code, Some(1), "{said}");
            assert!(said.contains("is not the script you read"), "{said}");
            assert_eq!(
                bench.all(),
                [format!("./{name}")],
                "not run, and left to look at"
            );
        }
        bench.put(name, script);
        assert_eq!(bench.shell(&line).0, Some(17), "the script's own status");
        assert_eq!(bench.all(), ["./ran"], "the script file is gone");
        assert_eq!(bench.read("ran"), "it's 100% run\n", "run once");
        assert_eq!(bench.shell(&line).0, Some(1), "and not again");
    }
}
