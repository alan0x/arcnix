//! Octoscode on a server (Octos M3a): finding an installed one, and the command that opens it in a
//! terminal there.
//!
//! Octoscode is a coding agent with a terminal interface. It runs on the server, with its account's
//! rights, its own permission settings and its own provider key. It is not Arcnix's copilot: none
//! of the copilot's approvals, redaction or records apply to it, and it gets nothing from Arcnix
//! but the command line made here.
//!
//! - Looking for it ([`find`]) finds paths, and runs nothing it finds. The account's login shell is
//!   asked first where it finds programs, because that is what the terminal will be.
//! - Their versions are read ([`check`]) only when the person asks for it, by running `--version`
//!   of exactly the paths they were shown. What Arcnix installed is compared with its record then.
//! - The command never lets Octoscode download the Octos server it needs on its own, and holds no
//!   key, no address and nothing else of this computer's.
use anyhow::{Context, Result, ensure};
use semver::Version;

use crate::automation::remote_tasks::quote;
use crate::connection::host::HostOs;
use crate::connection::remote::RemoteSession;
use crate::software::octoscode_management::Leftover;
use crate::software::octoscode_records::{self as records, Component, Owner};

/// The oldest Octos server Octoscode 0.3 works with (its `MIN_OCTOS_VERSION`).
pub const OLDEST_OCTOS: Version = Version::new(1, 1, 0);
/// Keeps Octoscode from downloading and running an Octos server when it finds none.
const NO_DOWNLOAD: &str = "OCTOSCODE_NO_AUTO_INSTALL=1";

const HEADER: &str = "ARCNIX_OCTOSCODE_V1";
const FOOTER: &str = "ARCNIX_OCTOSCODE_END";
pub(super) const PATH_MAX_BYTES: usize = 4096;

/// Finds paths only: nothing it finds is run. The login shell is given a few seconds where the
/// server has `timeout`; the read as a whole ends with the SSH command's own limit. Octoscode
/// itself looks for Octos on the `PATH` and then in `~/.octos/bin`, so the same places are looked
/// at here. Arcnix's own installation records are read as they are, up to a size none of them has.
const FIND: &str = r#"
LC_ALL=C; export LC_ALL
limit() {
    if command -v timeout >/dev/null 2>&1; then timeout 4 "$@"; else "$@"; fi
}
in_shell=$(limit "${SHELL:-/bin/sh}" -lc 'command -v octoscode; command -v octos' </dev/null 2>/dev/null)
report() {
    name=$1; shift
    found=$(printf '%s\n' "$in_shell" | grep "^/.*/$name\$" | tail -n 1)
    for path in "$found" "$@"; do
        if [ -n "$path" ] && [ -f "$path" ] && [ -x "$path" ]; then
            printf '%s\t%s\n' "$name" "$path"
            return
        fi
    done
}
printf 'ARCNIX_OCTOSCODE_V1\n'
printf 'user\t%s\n' "$(id -u)"
printf 'account\t%s\n' "$(id -un 2>/dev/null)"
printf 'home\t%s\n' "$HOME"
printf 'system\t%s\nmachine\t%s\n' "$(uname -s)" "$(uname -m)"
printf 'libc\t%s\n' "$(getconf GNU_LIBC_VERSION 2>/dev/null)"
report octoscode "$HOME/.local/bin/octoscode" "$HOME/.cargo/bin/octoscode" /usr/local/bin/octoscode \
    /opt/homebrew/bin/octoscode /home/linuxbrew/.linuxbrew/bin/octoscode "$HOME"/.nvm/versions/node/*/bin/octoscode
report octos "$HOME/.octos/bin/octos"
store=$HOME/.arcnix/user-apps/octoscode
usable=yes
for folder in "$HOME/.arcnix" "$HOME/.arcnix/user-apps" "$store"; do
    if [ -L "$folder" ]; then usable=; fi
    if [ -e "$folder" ] && { [ ! -d "$folder" ] || [ ! -O "$folder" ]; }; then usable=; fi
done
if [ -z "$usable" ]; then
    printf 'store\tunusable\n'
else
    for name in octoscode octos; do
        record=$store/$name.json
        if [ -f "$record" ] && [ ! -L "$record" ]; then
            printf '%s-record\t%s\n' "$name" "$(head -c 16384 "$record" | tr -d '\t\r\n')"
        elif [ -e "$record" ] || [ -L "$record" ]; then
            printf '%s-record\t\n' "$name"
        fi
    done
    if [ -e "$store/lock" ] || [ -L "$store/lock" ]; then printf 'unfinished\tyes\n'; fi
    journal=$store/transaction.json
    if [ -f "$journal" ] && [ ! -L "$journal" ]; then
        printf 'leftover\t%s\n' "$(head -c 4096 "$journal" | tr -d '\t\r\n')"
    elif [ -e "$journal" ] || [ -L "$journal" ]; then
        printf 'leftover\t\n'
    fi
fi
printf 'ARCNIX_OCTOSCODE_END\n'
"#;

/// Runs `--version` of the paths it is given, after their names, and nothing else. Its folder is on
/// the `PATH` for a program that is a script, such as npm's.
const CHECK: &str = r#"
LC_ALL=C; OCTOSCODE_NO_AUTO_INSTALL=1; export LC_ALL OCTOSCODE_NO_AUTO_INSTALL
limit() {
    if command -v timeout >/dev/null 2>&1; then timeout 4 "$@"; else "$@"; fi
}
printf 'ARCNIX_OCTOSCODE_V1\n'
while [ $# -ge 2 ]; do
    version=$(PATH="${2%/*}:$PATH" limit "$2" --version </dev/null 2>/dev/null | head -n 1 | cut -c 1-200)
    printf '%s\t%s\n' "$1" "$version"
    shift 2
done
printf 'ARCNIX_OCTOSCODE_END\n'
"#;

/// Reads the SHA-256 digests of the files it is given, in the home folder. Runs none of them. A
/// file that is there and cannot be read is told apart from one that is gone or no file, and one
/// that is reached through anything but plain folders of this account is not read at all.
const DIGESTS: &str = r#"
LC_ALL=C; export LC_ALL
plain() {
    folder=$1
    while [ "$folder" != "${folder%/*}" ]; do
        folder=${folder%/*}
        if [ -L "$HOME/$folder" ] || [ ! -O "$HOME/$folder" ]; then return 1; fi
        [ -z "$(find "$HOME/$folder" -prune -perm -0002)" ] || return 1
    done
}
printf 'ARCNIX_OCTOSCODE_V1\n'
for file do
    sum=
    if [ -e "$HOME/$file" ] && ! plain "$file"; then printf 'elsewhere\t%s\n' "$file"; continue; fi
    if [ -f "$HOME/$file" ] && [ ! -L "$HOME/$file" ]; then
        sum=$(sha256sum <"$HOME/$file") || { printf 'unread\t%s\n' "$file"; continue; }
    fi
    printf 'file\t%s %s\n' "${sum%% *}" "$file"
done
printf 'ARCNIX_OCTOSCODE_END\n'
"#;

/// A program on the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub path: String,
    /// `None` until it is checked, and when it did not say.
    pub version: Option<Version>,
    pub owner: Owner,
}

/// The Octos server Octoscode needs, as far as it can be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Ready,
    /// Older than [`OLDEST_OCTOS`].
    Old,
    /// It may still work: its version is not known.
    Unknown,
    /// Not found. Octoscode then opens only if its settings name a server.
    Missing,
}

/// What a server has of Octoscode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Whether the account is root, by its user id; `None` when the server did not say.
    pub root: Option<bool>,
    /// The account's name and home folder, as the server says them. Empty when it did not.
    pub account: String,
    pub home: String,
    /// As `uname -s` and `uname -m` say them, such as `Linux` and `x86_64`.
    pub system: String,
    pub machine: String,
    /// `None` when the system does not use glibc, or did not say.
    pub glibc: Option<(u32, u32)>,
    /// Whether the versions were checked: until then, nothing found here has been run.
    pub checked: bool,
    pub octoscode: Option<Program>,
    pub octos: Option<Program>,
    /// Arcnix has a record for an Octoscode it installed, or something is where that would be. The
    /// one that was found may be another, which comes first in the account's `PATH`.
    pub recorded: bool,
    /// An installation holds its lock: it is running, or was ended without a chance to clean up.
    pub unfinished: bool,
    /// A change of what is installed is running, or was cut off.
    pub leftover: Option<Leftover>,
    /// Where the record of a missing program would go, there is something this version of Arcnix
    /// did not write, or the folders for it are not plain folders of this account.
    pub blocked: bool,
}

impl Found {
    pub fn program(&self, component: Component) -> Option<&Program> {
        match component {
            Component::Octoscode => self.octoscode.as_ref(),
            Component::Octos => self.octos.as_ref(),
        }
    }

    /// An Octos that was seen to be too old stays so while it is found at the same path, until it
    /// is checked again: looking for it does not show that it was replaced.
    pub fn after(mut self, before: Option<&Self>) -> Self {
        if let Some(before) = before
            && !self.checked
            && before.backend() == Backend::Old
            && let (Some(octos), Some(old)) = (&mut self.octos, &before.octos)
            && octos.path == old.path
        {
            octos.version = old.version.clone();
        }
        self
    }

    /// This search with what a check of it found out: the versions, and whose the files are. Where
    /// the programs are, and everything else, only a search says. `None` if the check was of
    /// programs in other places, or of another installation of Arcnix's.
    pub fn with_check(&self, check: &Self) -> Option<Self> {
        let mut merged = self.clone();
        for (program, seen) in [
            (&mut merged.octoscode, &check.octoscode),
            (&mut merged.octos, &check.octos),
        ] {
            match (program, seen) {
                (None, None) => {}
                (Some(program), Some(seen)) if program.path == seen.path => {
                    let ours = (program.owner.installed(), seen.owner.installed());
                    if matches!(ours, (Some(now), Some(then)) if now != then) {
                        return None;
                    }
                    program.clone_from(seen);
                }
                _ => return None,
            }
        }
        merged.checked = check.checked;
        Some(merged)
    }

    pub fn backend(&self) -> Backend {
        match &self.octos {
            None => Backend::Missing,
            Some(octos) => match &octos.version {
                None => Backend::Unknown,
                Some(version) if *version < OLDEST_OCTOS => Backend::Old,
                Some(_) => Backend::Ready,
            },
        }
    }

    /// The command that opens Octoscode, for the account's shell. `env` sets the variable the same
    /// way in every shell.
    pub fn command(&self) -> Result<String> {
        let octoscode = self
            .octoscode
            .as_ref()
            .context("Octoscode was not found on this server")?;
        ensure!(valid_path(&octoscode.path), "Invalid Octoscode path");
        Ok(format!("env {NO_DOWNLOAD} {}", quote(&octoscode.path)))
    }
}

pub(super) fn valid_path(path: &str) -> bool {
    path.starts_with('/') && path.len() <= PATH_MAX_BYTES && !path.chars().any(char::is_control)
}

/// The version in a `--version` line, such as `octoscode 0.3.1 (abc1234 2026-10-12)`.
fn version(line: &str) -> Option<Version> {
    line.split_whitespace()
        .find_map(|word| Version::parse(word.trim_start_matches('v')).ok())
}

/// The version in `getconf GNU_LIBC_VERSION`, such as `glibc 2.39`.
fn glibc(text: &str) -> Option<(u32, u32)> {
    let (major, minor) = text.strip_prefix("glibc ")?.split_once('.')?;
    let minor = minor.split('.').next()?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The tab-separated names and values a script printed. A login shell's profile may print anything
/// before them.
fn fields(output: &str) -> Result<impl Iterator<Item = (&str, &str)>> {
    let (_, body) = output
        .split_once(&format!("{HEADER}\n"))
        .context("Incomplete Octoscode response")?;
    let (body, _) = body
        .split_once(&format!("{FOOTER}\n"))
        .context("Incomplete Octoscode response")?;
    Ok(body.lines().filter_map(|line| line.split_once('\t')))
}

fn parse(output: &str) -> Result<Found> {
    let mut found = Found {
        root: None,
        account: String::new(),
        home: String::new(),
        system: String::new(),
        machine: String::new(),
        glibc: None,
        checked: false,
        octoscode: None,
        octos: None,
        recorded: false,
        unfinished: false,
        leftover: None,
        blocked: false,
    };
    let mut leftover = None;
    let (mut uid, mut octoscode_record, mut octos_record) = (None, None, None);
    for (name, value) in fields(output)? {
        let program = || {
            valid_path(value).then(|| Program {
                path: value.to_owned(),
                version: None,
                owner: Owner::External,
            })
        };
        match name {
            "user" => uid = value.parse::<u32>().ok(),
            "account" if !value.chars().any(char::is_control) => found.account = value.to_owned(),
            "home" if valid_path(value) => found.home = value.to_owned(),
            "system" => found.system = value.to_owned(),
            "machine" => found.machine = value.to_owned(),
            "libc" => found.glibc = glibc(value),
            "octoscode" => found.octoscode = program(),
            "octos" => found.octos = program(),
            "octoscode-record" => octoscode_record = Some(value),
            "octos-record" => octos_record = Some(value),
            "unfinished" => found.unfinished = true,
            "leftover" => leftover = Some(value),
            "store" => found.blocked = true,
            _ => {}
        }
    }
    found.root = uid.map(|id| id == 0);
    found.recorded = octoscode_record.is_some();
    found.leftover = leftover.map(|journal| Leftover::read(journal, uid));
    let home = (!found.home.is_empty()).then_some(found.home.as_str());
    for (component, program, record) in [
        (Component::Octoscode, &mut found.octoscode, octoscode_record),
        (Component::Octos, &mut found.octos, octos_record),
    ] {
        if let Some(program) = program {
            program.owner = records::owner(component, &program.path, home, uid, record);
        } else if record.is_some_and(|record| records::known(component, uid, record).is_none()) {
            found.blocked = true;
        }
    }
    Ok(found)
}

fn check_command(found: &Found) -> String {
    let mut command = format!("sh -c {} arcnix", quote(CHECK));
    for component in Component::ALL {
        let Some(program) = found.program(component) else {
            continue;
        };
        command += &format!(" {} {}", component.name(), quote(&program.path));
    }
    command
}

fn parse_versions(found: &Found, output: &str) -> Result<Found> {
    let mut checked = Found {
        checked: true,
        ..found.clone()
    };
    for (name, value) in fields(output)? {
        let program = match name {
            "octoscode" => &mut checked.octoscode,
            "octos" => &mut checked.octos,
            _ => continue,
        };
        if let Some(program) = program {
            program.version = version(value);
        }
    }
    Ok(checked)
}

/// Reads the files of what Arcnix has a record for; `None` when there is no such record.
fn digests_command(found: &Found) -> Option<String> {
    let mut command = format!("sh -c {} arcnix", quote(DIGESTS));
    let mut any = false;
    for release in Component::ALL
        .into_iter()
        .filter_map(|component| found.program(component)?.owner.release())
    {
        for (file, _) in release.files {
            command += &format!(" {}/{file}", release.component.folder());
            any = true;
        }
    }
    any.then_some(command)
}

/// Whether the files are still what Arcnix installed, by the digests the server read. A file the
/// server could not read shows neither.
fn compare(found: &mut Found, output: &str) -> Result<()> {
    let named = |wanted: &str| -> Result<std::collections::HashSet<&str>> {
        Ok(fields(output)?
            .filter_map(|(name, value)| (name == wanted).then_some(value))
            .collect())
    };
    let (files, unread, elsewhere) = (named("file")?, named("unread")?, named("elsewhere")?);
    for program in [&mut found.octoscode, &mut found.octos] {
        if let Some(program) = program
            && let Some(installed) = program.owner.installed()
        {
            let release = installed.release;
            let folder = release.component.folder();
            let any = |said: &std::collections::HashSet<&str>| {
                let mut names = release.files.iter().map(|(file, _)| file);
                names.any(|file| said.contains(&*format!("{folder}/{file}")))
            };
            if any(&elsewhere) {
                program.owner = Owner::Elsewhere;
                continue;
            }
            if any(&unread) {
                continue;
            }
            let same = release
                .files
                .iter()
                .all(|(file, sha256)| files.contains(&*format!("{sha256} {folder}/{file}")));
            program.owner = if same {
                Owner::Managed(installed)
            } else {
                Owner::Mismatch
            };
        }
    }
    Ok(())
}

/// Looks for Octoscode and Octos on the server. Runs nothing it finds, and changes nothing.
pub fn find(remote: &RemoteSession) -> Result<Found> {
    ensure!(
        matches!(remote.host_os()?, HostOs::Linux | HostOs::MacOs),
        "Arcnix opens Octoscode on Linux and macOS servers"
    );
    let command = format!("# arcnix:octoscode:find\nsh -c {}", quote(FIND));
    let output = remote.exec_without_input(&command)?;
    parse(&output.stdout)
}

/// Runs `--version` of the programs in `found`, at exactly those paths, and compares the files of
/// those Arcnix has a record for. Only when the person asks.
pub fn check(remote: &RemoteSession, found: &Found) -> Result<Found> {
    let command = format!("# arcnix:octoscode:check\n{}", check_command(found));
    let output = remote.exec_without_input(&command)?;
    let mut checked = parse_versions(found, &output.stdout)?;
    if let Some(command) = digests_command(&checked) {
        // A few hundred MB. A server too slow for it leaves them as recorded, not compared; the
        // versions are known all the same.
        let command = format!("# arcnix:octoscode:digests\n{command}");
        if let Ok(output) = remote.exec_without_input(&command) {
            let _ = compare(&mut checked, &output.stdout);
        }
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(path: &str, version: Option<Version>) -> Option<Program> {
        Some(Program {
            path: path.into(),
            version,
            owner: Owner::External,
        })
    }

    fn installed(release: &'static records::Release) -> records::Installed {
        let id = records::Id::new("x").unwrap();
        records::Installed { release, id }
    }

    #[test]
    fn reads_what_was_found() {
        let found = parse(
            "Welcome!\nARCNIX_OCTOSCODE_V1\nuser\t1000\nsystem\tLinux\nmachine\tx86_64\nlibc\tglibc 2.39\n\
             octoscode\t/home/a b/.cargo/bin/octoscode\noctos\t/home/a b/.octos/bin/octos\nARCNIX_OCTOSCODE_END\n",
        )
        .unwrap();
        assert_eq!((found.root, found.checked), (Some(false), false));
        assert_eq!((&*found.system, &*found.machine), ("Linux", "x86_64"));
        assert_eq!(found.glibc, Some((2, 39)));
        assert_eq!(glibc("glibc 2.35.1"), Some((2, 35)));
        assert_eq!((glibc(""), glibc("musl 1.2")), (None, None));
        assert_eq!(
            found.octoscode,
            program("/home/a b/.cargo/bin/octoscode", None)
        );
        assert_eq!(found.backend(), Backend::Unknown, "until it is checked");

        let versions = "ARCNIX_OCTOSCODE_V1\noctoscode\toctoscode 0.3.1 (91e4006 2026-10-12)\noctos\toctos v2.0.3\nARCNIX_OCTOSCODE_END\n";
        let checked = parse_versions(&found, versions).unwrap();
        assert!(checked.checked);
        let new = Some(Version::new(0, 3, 1));
        assert_eq!(
            checked.octoscode,
            program("/home/a b/.cargo/bin/octoscode", new)
        );
        assert_eq!(checked.backend(), Backend::Ready);
        let old = versions.replace("2.0.3", "1.0.9");
        let old = parse_versions(&found, &old).unwrap();
        assert_eq!(old.backend(), Backend::Old);
        let silent = parse_versions(&found, &versions.replace("octos v2.0.3", "")).unwrap();
        assert_eq!(silent.backend(), Backend::Unknown);

        let nothing = parse("ARCNIX_OCTOSCODE_V1\nuser\t0\nARCNIX_OCTOSCODE_END\n").unwrap();
        assert_eq!((nothing.root, &nothing.octoscode), (Some(true), &None));
        assert_eq!(nothing.backend(), Backend::Missing);
        assert!(nothing.command().is_err());

        for cut in ["", "ARCNIX_OCTOSCODE_V1\nuser\t0\n", "user\t0\n"] {
            assert!(parse(cut).is_err(), "{cut:?}");
            assert!(parse_versions(&nothing, cut).is_err(), "{cut:?}");
        }
        let odd = "ARCNIX_OCTOSCODE_V1\nuser\t\noctoscode\trelative\nARCNIX_OCTOSCODE_END\n";
        let odd = parse(odd).unwrap();
        assert_eq!((odd.root, odd.octoscode), (None, None));
    }

    /// Whose each program is, told apart for each of the two; and that nothing about a record that
    /// is not Arcnix's own hides the program.
    #[test]
    fn each_program_has_its_own_owner() {
        let record = |component: Component| {
            let release = records::RELEASES
                .iter()
                .find(|release| release.component == component && release.machine == "x86_64")
                .unwrap();
            let text = release.record().replace("$install_id", "x");
            (release, text.replace("$(id -u)", "7").replace('\n', ""))
        };
        let (octoscode, octoscode_record) = record(Component::Octoscode);
        let (octos, octos_record) = record(Component::Octos);
        let find = |more: &str| {
            parse(&format!(
                "ARCNIX_OCTOSCODE_V1\nuser\t7\naccount\tdev\nhome\t/home/dev\noctoscode\t/home/dev/.local/bin/octoscode\n\
                 octos\t/home/dev/.octos/bin/octos\n{more}ARCNIX_OCTOSCODE_END\n"
            ))
            .unwrap()
        };
        let owners = |found: &Found| {
            let owner = |component| found.program(component).unwrap().owner;
            (owner(Component::Octoscode), owner(Component::Octos))
        };
        let none = find("");
        assert_eq!((&*none.account, &*none.home), ("dev", "/home/dev"));
        assert_eq!(owners(&none), (Owner::External, Owner::External));
        assert!(digests_command(&none).is_none() && !none.unfinished);

        let one = find(&format!(
            "octoscode-record\t{octoscode_record}\nunfinished\tyes\n"
        ));
        assert_eq!(
            owners(&one),
            (Owner::Recorded(installed(octoscode)), Owner::External)
        );
        assert!(one.recorded && !none.recorded);
        // Another copy comes first in the `PATH`. Arcnix's is there still.
        let other =
            "ARCNIX_OCTOSCODE_V1\nuser\t7\nhome\t/home/dev\noctoscode\t/usr/bin/octoscode\n";
        let end = format!("octoscode-record\t{octoscode_record}\nARCNIX_OCTOSCODE_END\n");
        let other = parse(&format!("{other}{end}")).unwrap();
        assert!(other.recorded && other.octoscode.unwrap().owner == Owner::External);
        assert!(one.unfinished);
        assert!(!digests_command(&one).unwrap().contains(".octos/bin"));

        let mut both = find(&format!(
            "octoscode-record\t{octoscode_record}\noctos-record\t{octos_record}\n"
        ));
        let digests = |release: &records::Release| -> String {
            let folder = release.component.folder();
            let line = |(file, sha256): &records::File| format!("file\t{sha256} {folder}/{file}\n");
            release.files.iter().map(line).collect()
        };
        // A file of Octos was changed; Octoscode's is as it was.
        let answer = format!("{}{}", digests(octoscode), digests(octos));
        // One that could not be read is no difference, and no match.
        let (path, last) = (octos.component.folder(), octos.files[0]);
        let unread = answer.replace(
            &format!("file\t{} {path}/{}\n", last.1, last.0),
            &format!("unread\t{path}/{}\n", last.0),
        );
        assert_ne!(unread, answer);
        let mut some = both.clone();
        compare(&mut some, &format!("{HEADER}\n{unread}{FOOTER}\n")).unwrap();
        assert_eq!(
            owners(&some),
            (
                Owner::Managed(installed(octoscode)),
                Owner::Recorded(installed(octos))
            )
        );
        let changed = answer.replace(octos.files[1].1, &"0".repeat(64));
        let mut other = both.clone();
        compare(&mut other, &format!("{HEADER}\n{changed}{FOOTER}\n")).unwrap();
        assert_eq!(
            owners(&other),
            (Owner::Managed(installed(octoscode)), Owner::Mismatch)
        );
        assert!(compare(&mut both, "cut off").is_err());
        assert_eq!(
            owners(&both),
            (
                Owner::Recorded(installed(octoscode)),
                Owner::Recorded(installed(octos))
            ),
            "not compared"
        );
        compare(&mut both, &format!("{HEADER}\n{answer}{FOOTER}\n")).unwrap();
        assert_eq!(
            owners(&both),
            (
                Owner::Managed(installed(octoscode)),
                Owner::Managed(installed(octos))
            )
        );
    }

    /// The comparison's own script, on real files: only what is there and is a file has a digest.
    #[cfg(unix)]
    #[test]
    fn the_digests_are_those_of_the_files_themselves() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let tools = home.path().join("tools");
        std::fs::create_dir(&tools).unwrap();
        if cfg!(target_os = "macos") {
            // Not every macOS has it. The packages are for Linux, which does.
            let tool = tools.join("sha256sum");
            std::fs::write(&tool, "#!/bin/sh\nexec shasum -a 256\n").unwrap();
            std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let release = |component| {
            let mut all = records::RELEASES.iter();
            all.find(|release| release.component == component && release.machine == "x86_64")
                .unwrap()
        };
        let (octoscode, octos) = (release(Component::Octoscode), release(Component::Octos));
        let owned = |owner| {
            Some(Program {
                path: "/x".into(),
                version: None,
                owner,
            })
        };
        let mut found = parse("ARCNIX_OCTOSCODE_V1\nARCNIX_OCTOSCODE_END\n").unwrap();
        found.octoscode = owned(Owner::Recorded(installed(octoscode)));
        found.octos = owned(Owner::Recorded(installed(octos)));

        let at = |component: Component, file: &str| format!("{}/{file}", component.folder());
        let put = |path: &str| {
            let path = home.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "abc").unwrap();
        };
        let program = at(Component::Octoscode, octoscode.files[0].0);
        let first = at(Component::Octos, octos.files[0].0);
        let link = at(Component::Octos, octos.files[1].0);
        let gone = at(Component::Octos, octos.files[2].0);
        put(&program);
        put(&first);
        std::os::unix::fs::symlink(home.path().join(&first), home.path().join(&link)).unwrap();
        let command = digests_command(&found).unwrap();
        let run = || {
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", &command])
                .env_clear()
                .env("HOME", home.path())
                .env("PATH", format!("{}:/usr/bin:/bin", tools.display()))
                .output()
                .unwrap();
            String::from_utf8(output.stdout).unwrap()
        };
        let said = run();
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        for (path, sha256) in [(&program, abc), (&first, abc), (&link, ""), (&gone, "")] {
            assert!(said.contains(&format!("file\t{sha256} {path}\n")), "{said}");
        }
        let files = octoscode.files.len() + octos.files.len();
        assert_eq!(said.matches("file\t").count(), files);
        compare(&mut found, &said).unwrap();
        assert_eq!(found.octoscode.as_ref().unwrap().owner, Owner::Mismatch);
        assert_eq!(found.octos.as_ref().unwrap().owner, Owner::Mismatch);

        // The same files behind a link, or where others can put theirs, are not looked at.
        let shell = |command: &str| {
            let mut sh = std::process::Command::new("/bin/sh");
            let sh = sh.args(["-c", command]).env("HOME", home.path());
            assert!(sh.status().unwrap().success());
        };
        for (away, back) in [
            (
                "mv \"$HOME/.local\" \"$HOME/l\"; ln -s l \"$HOME/.local\"",
                "rm \"$HOME/.local\"; mv \"$HOME/l\" \"$HOME/.local\"",
            ),
            (
                "mv \"$HOME/.local/bin\" \"$HOME/b\"; ln -s ../b \"$HOME/.local/bin\"",
                "rm \"$HOME/.local/bin\"; mv \"$HOME/b\" \"$HOME/.local/bin\"",
            ),
            (
                "chmod 777 \"$HOME/.local/bin\"",
                "chmod 755 \"$HOME/.local/bin\"",
            ),
        ] {
            shell(away);
            let said = run();
            assert!(said.contains(&format!("elsewhere\t{program}\n")), "{said}");
            assert!(said.contains(&format!("file\t{abc} {first}\n")), "{said}");
            found.octoscode = owned(Owner::Recorded(installed(octoscode)));
            compare(&mut found, &said).unwrap();
            assert_eq!(found.octoscode.as_ref().unwrap().owner, Owner::Elsewhere);
            shell(back);
        }

        // A digest that can't be made says nothing about the file.
        let tool = tools.join("sha256sum");
        std::fs::write(&tool, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let said = run();
        assert!(said.contains(&format!("unread\t{program}\n")), "{said}");
        found.octoscode = owned(Owner::Recorded(installed(octoscode)));
        found.octos = None;
        compare(&mut found, &said).unwrap();
        assert_eq!(
            found.octoscode.unwrap().owner,
            Owner::Recorded(installed(octoscode))
        );
    }

    /// A record that is in the way of an installation is known before one is offered: one of a
    /// program that is missing, and that Arcnix did not write.
    #[test]
    fn a_record_it_does_not_know_is_in_the_way_only_of_its_own_program() {
        let good = records::RELEASES[0]
            .record()
            .replace("$install_id", "x")
            .replace("$(id -u)", "7")
            .replace('\n', "");
        let blocked = |more: &str| {
            let text = format!("{HEADER}\nuser\t7\nhome\t/home/dev\n{more}{FOOTER}\n");
            parse(&text).unwrap().blocked
        };
        let there = "octoscode\t/usr/local/bin/octoscode\n";
        assert!(!blocked("") && !blocked(there));
        assert!(!blocked(&format!("octoscode-record\t{good}\n")), "stale");
        for bad in ["", "old", &good.replace("0.3.1", "0.4.0")] {
            let record = format!("octoscode-record\t{bad}\n");
            assert!(blocked(&record), "{bad}");
            assert!(!blocked(&format!("{there}{record}")), "{bad}");
        }
        assert!(blocked(&format!("{there}store\tunusable\n")));
    }

    /// Looking again does not make an Octos that is too old look usable.
    #[test]
    fn an_old_octos_stays_old_until_it_is_checked_or_replaced() {
        let at = |octos: &str| {
            parse(&format!(
                "ARCNIX_OCTOSCODE_V1\noctoscode\t/b/octoscode\noctos\t{octos}\nARCNIX_OCTOSCODE_END\n"
            ))
            .unwrap()
        };
        let checked = |version: Version| {
            let mut found = at("/a/octos");
            found.checked = true;
            found.octos.as_mut().unwrap().version = Some(version);
            found
        };
        let old = checked(Version::new(1, 0, 0));
        let again = at("/a/octos").after(Some(&old));
        assert_eq!((again.backend(), again.checked), (Backend::Old, false));
        assert_eq!(at("/c/octos").after(Some(&old)).backend(), Backend::Unknown);
        let new = checked(Version::new(2, 0, 3));
        assert_eq!(new.clone().after(Some(&old)).backend(), Backend::Ready);
        // A good version is not carried over: the program may have changed since.
        assert_eq!(at("/a/octos").after(Some(&new)).backend(), Backend::Unknown);
        assert_eq!(at("/a/octos").after(None).backend(), Backend::Unknown);
    }

    /// One line for any shell, quoted, that keeps Octoscode from downloading its server and holds
    /// nothing else.
    #[test]
    fn the_command_is_the_program_and_nothing_downloaded() {
        let command = |path: &str| {
            Found {
                octoscode: program(path, None),
                ..parse("ARCNIX_OCTOSCODE_V1\nARCNIX_OCTOSCODE_END\n").unwrap()
            }
            .command()
        };
        assert_eq!(
            command("/home/a b/it's/octoscode").unwrap(),
            r"env OCTOSCODE_NO_AUTO_INSTALL=1 '/home/a b/it'\''s/octoscode'"
        );
        assert!(command("octoscode").is_err());
        assert!(command("/a\n/octoscode").is_err());
        assert!(command(&format!("/{}", "a".repeat(PATH_MAX_BYTES))).is_err());
    }

    /// The search and the check themselves, against a home folder made for them: the login shell's
    /// `PATH` first, then the usual places, in order. The programs note every time they are run.
    #[cfg(unix)]
    #[test]
    fn the_search_runs_nothing_it_finds_and_the_check_only_what_was_shown() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let put = |path: &str, text: &str| {
            let path = home.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let says = |line: &str| {
            format!(
                "#!/bin/sh\necho \"$0 $* $OCTOSCODE_NO_AUTO_INSTALL\" >> \"$HOME/ran\"\n{line}\n"
            )
        };
        let run = |command: &str| {
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", command])
                .env_clear()
                .env("HOME", home.path())
                .env("SHELL", "/bin/sh")
                .env("PATH", "/usr/bin:/bin")
                .output()
                .unwrap();
            String::from_utf8(output.stdout).unwrap()
        };
        let search = || parse(&run(FIND)).unwrap();
        let ran = || std::fs::read_to_string(home.path().join("ran")).unwrap_or_default();
        let at = |path: &str| -> String { home.path().join(path).to_str().unwrap().into() };

        assert_eq!(search().octoscode, None);
        put(
            ".cargo/bin/octoscode",
            &says("echo 'octoscode 0.3.1 (x y)'"),
        );
        put(".octos/bin/octos", &says("echo 'octos 2.0.3'"));
        let usual = search();
        assert!(usual.root.is_some());
        assert_eq!(usual.octoscode, program(&at(".cargo/bin/octoscode"), None));
        put("it's tools/octoscode", &says("exit 1"));
        put(
            ".profile",
            "echo Hello\nPATH=\"$HOME/it's tools:$PATH\"\nexport PATH\n",
        );
        let first = search();
        let shell = at("it's tools/octoscode");
        assert_eq!(first.octoscode, program(&shell, None), "the shell's own");
        assert_eq!(ran(), "", "nothing found was run");

        // Records are read as they are, on one line; a link in their place is not followed.
        let store = home.path().join(records::FOLDER);
        std::fs::create_dir_all(store.join("lock")).unwrap();
        std::fs::write(store.join("octoscode.json"), "{\n\t\"a\": 1\n}\n").unwrap();
        std::os::unix::fs::symlink("octoscode.json", store.join("octos.json")).unwrap();
        let said = run(FIND);
        assert!(said.contains("\noctoscode-record\t{\"a\": 1}\noctos-record\t\nunfinished\tyes\n"));
        assert!(said.contains(&format!("\nhome\t{}\n", home.path().display())));
        assert_eq!(ran(), "");

        // So is the journal of a change that did not end.
        assert_eq!(search().leftover, None);
        let journal = store.join("transaction.json");
        std::fs::write(&journal, "{\n\t\"a\": 1\n}\n").unwrap();
        assert!(run(FIND).contains("\nunfinished\tyes\nleftover\t{\"a\": 1}\n"));
        assert_eq!(search().leftover, Some(Leftover::Unknown));
        std::fs::remove_file(&journal).unwrap();
        std::os::unix::fs::symlink("nowhere", &journal).unwrap();
        assert!(run(FIND).contains("\nleftover\t\n"));
        assert_eq!(search().leftover, Some(Leftover::Unknown));
        std::fs::remove_file(&journal).unwrap();

        // Nothing is read through a folder that is a link, or no folder: it is not Arcnix's.
        let away = home.path().join("away");
        for (part, name) in [(".arcnix", "a"), (".arcnix/user-apps", "b")] {
            let real = home.path().join(part);
            std::fs::rename(&real, &away).unwrap();
            std::os::unix::fs::symlink(&away, &real).unwrap();
            let said = run(FIND);
            assert!(said.contains("\nstore\tunusable\nARCNIX"), "{name}: {said}");
            assert!(!said.contains("-record") && parse(&said).unwrap().blocked);
            std::fs::remove_file(&real).unwrap();
            std::fs::write(&real, "").unwrap();
            assert!(run(FIND).contains("\nstore\tunusable\nARCNIX"));
            std::fs::remove_file(&real).unwrap();
            std::fs::rename(&away, &real).unwrap();
        }
        assert!(!run(FIND).contains("\nstore\t"));

        let checked = parse_versions(&usual, &run(&check_command(&usual))).unwrap();
        assert_eq!(checked.backend(), Backend::Ready);
        let version = Some(Version::new(0, 3, 1));
        assert_eq!(
            checked.octoscode,
            program(&at(".cargo/bin/octoscode"), version)
        );
        let expected = |octoscode: &str| {
            format!(
                "{octoscode} --version 1\n{} --version 1\n",
                at(".octos/bin/octos")
            )
        };
        assert_eq!(ran(), expected(&at(".cargo/bin/octoscode")));
        // One that says nothing is still there.
        std::fs::remove_file(home.path().join("ran")).unwrap();
        let checked = parse_versions(&first, &run(&check_command(&first))).unwrap();
        assert_eq!(checked.octoscode, program(&shell, None));
        assert_eq!(ran(), expected(&shell));
    }
}
