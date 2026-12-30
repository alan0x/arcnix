//! Changing what Arcnix installed for an account: which of it has an update, and the scripts that
//! make a change and finish one that was cut off.
//!
//! Octoscode and Octos are looked at one by one: one can be Arcnix's while the other is not. Only
//! what Arcnix's record is for, and whose files matched it when they were compared, is ever offered
//! a change. Whatever else is there can be opened, and is updated the way it was installed.
//!
//! The version to update to is the one this Arcnix installs, which was reviewed with it. Nothing is
//! asked of the publisher, so nothing here says that a version is the newest there is. A version is
//! never replaced with the same one or an older one.
//!
//! A change is a script the person reads first and starts in a terminal, like the installation
//! (see [`super::octoscode_install`]). One change is about one program:
//!
//! - It holds the lock of the installations, and the kernel's lock on [`records::FOLDER`]. The
//!   second one ends with the last process of the script, however that ends, so it tells a change
//!   that is running from one that was cut off. Nothing is ever told from the time that passed.
//! - The record, every file and the running programs are looked at before anything is downloaded,
//!   and again right before anything is changed. If one is not as expected, nothing is changed.
//! - A script is for the very installation, or the very change, that the person read about, by the
//!   random name in its record or journal. The same version installed again is another one.
//! - Every folder on the way to the records and to the programs has to be a plain one of this
//!   account, each time something is looked at or moved. Behind a link, the same path is of other
//!   files, even if they are the same byte for byte.
//! - Each file gets a second name in `change/seen` and a copy in `change/old` first. The second
//!   name tells whether something is still that very file, and the digest whether its contents are
//!   the same: a file that is written into stays the same file, under all of its names. Only the
//!   copy is safe from that.
//! - A file is moved away to `change/out`, and looked at before and after. Nothing is written over
//!   or deleted in its place, whatever appears there meanwhile, and what was moved away is looked
//!   at once more before the change counts as done.
//! - `transaction.json` says how far it came ([`Step`]), before it goes on. The new record comes
//!   last. Until the last step is written, a change that ends in any way is undone; after it, it is
//!   done, and only its own files are cleared.
//! - Undoing puts back only what is missing, and takes away only what this change put there. For
//!   each file, everything there is of it is compared first, and if anything differs that file is
//!   left as it is. A recovery, which comes later and knows less, compares everything there is and
//!   changes nothing at all if anything differs. It can be repeated, and be cut off itself.
//! - In its folder, each thing has one place, one kind and the steps at which it can be there, and
//!   its contents are known, or how they begin where it was cut off while writing. Anything else is
//!   somebody's: then nothing is cleared. What is cleared goes file by file, each looked at once
//!   more, and a folder only when it is empty.
//! - What an update downloads and unpacks has no known contents until it is whole. So the script
//!   makes each of these files itself, empty and under a second name in `change/own`, and lists
//!   them by number in `change/made`, before anything is written into one. A recovery takes a file
//!   that is not whole for the change's own only if it is that very file. A name says nothing.
//! - Nothing that runs is changed. That is asked first of all, after the download, after the backup
//!   right before each file is moved, and once all are moved. A program that was started meanwhile
//!   goes on, and everything is put back.
//! - The copies and the journal go only once the account was seen to be as it was before, or as the
//!   whole change leaves it. Otherwise all of it stays, and the person is told what differs.
//! - What the server's files say never becomes part of a script: the journal of a change counts
//!   only if it is, word for word, one that this version of Arcnix writes.
//!
//! A removal is a change like an update, with nothing new to put in place. Arcnix removes only
//! Octoscode. Octos is a server that any program of the account may use, and nothing tells which
//! do, so no removal of it is offered.
use std::cmp::Ordering;

use semver::Version;
use serde::Deserialize;

use super::octoscode::{Backend, Found};
use super::octoscode_install::{Installation, RECORD_SUM, Requirements, address, package};
use super::octoscode_records::{self as records, Component, Id, Installed, Owner, Release};

/// The only layout of a journal so far.
const SCHEMA: u32 = 1;

/// A newer version for a program that Arcnix installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Update {
    pub from: Installed,
    pub to: &'static Release,
}

/// What is done to a program that Arcnix installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Update(Update),
    Removal(Installed),
}

/// Why Arcnix offers no change to a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// It is not there.
    Missing,
    /// Arcnix did not install it, as far as can be told.
    External,
    /// Arcnix's record is for it. Its files were not compared, or it did not say its version.
    Unverified,
    /// It is not what the record says.
    Mismatch,
    /// The way to it leads through a link, or a folder that others can change.
    Elsewhere,
    /// Its record is one this version of Arcnix does not know.
    Unrecognized,
    /// It is the version Arcnix installs.
    Current,
    /// Arcnix has no package for this system or processor.
    Platform,
    /// The newer version needs a newer glibc.
    Glibc,
    /// The newer Octoscode does not work with the Octos that is there.
    OldOctos,
    /// Something else changes what is installed, or was cut off.
    Unfinished,
}

/// How far a change came, as its journal says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Nothing that was installed is touched yet.
    Prepared,
    /// Everything it will move has its second name and its copy. Some of it may be moved.
    BackedUp,
    /// The program's files are as they will be: the new ones there, or none. The record is not.
    InPlace,
    /// It is done. Its own files may still be there.
    Committed,
}

/// A change that is running, or was cut off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interrupted {
    pub change: Change,
    pub step: Step,
    /// Which one: another run of the same change is not what the person read about.
    pub id: Id,
}

/// What there is of a change that did not end yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leftover {
    Known(Interrupted),
    /// This version of Arcnix did not write it, or not for this account.
    Unknown,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    schema: u32,
    operation: String,
    component: String,
    from: String,
    /// `null` for a removal.
    to: Option<String>,
    target: String,
    /// The installation it changes, as the record of that names it.
    installed: String,
    /// The change itself, and the installation it makes.
    install_id: String,
    uid: u32,
    step: Step,
}

impl Leftover {
    pub(super) fn read(journal: &str, uid: Option<u32>) -> Self {
        Self::known(journal, uid).map_or(Self::Unknown, Self::Known)
    }

    fn known(journal: &str, uid: Option<u32>) -> Option<Interrupted> {
        let journal: Journal = serde_json::from_str(journal).ok()?;
        if journal.schema != SCHEMA || Some(journal.uid) != uid {
            return None;
        }
        let release = |version: &str| {
            records::releases().find(|release| {
                release.component.name() == journal.component
                    && release.version == version
                    && records::target(release.machine) == journal.target
            })
        };
        let from = Installed {
            release: release(&journal.from)?,
            id: Id::new(&journal.installed)?,
        };
        let change = match (&*journal.operation, &journal.to) {
            ("update", Some(to)) => Change::Update(Update {
                from,
                to: release(to)?,
            }),
            ("remove", None) if from.release.component == Component::Octoscode => {
                Change::Removal(from)
            }
            _ => return None,
        };
        Some(Interrupted {
            change,
            step: journal.step,
            id: Id::new(&journal.install_id)?,
        })
    }
}

impl Release {
    fn version(&self) -> Option<Version> {
        Version::parse(self.version).ok()
    }
}

impl Component {
    fn requirements(self) -> Requirements {
        Requirements::new(self == Self::Octoscode, self == Self::Octos)
    }
}

impl Found {
    /// The program, as far as Arcnix installed it, its files are still those, and nothing else is
    /// changing it: what a change of any kind takes for granted. The change itself looks at all of
    /// it again.
    fn managed(&self, component: Component) -> Result<Installed, Hold> {
        let program = self.program(component).ok_or(Hold::Missing)?;
        let installed = match program.owner {
            Owner::External => return Err(Hold::External),
            Owner::Recorded(_) => return Err(Hold::Unverified),
            Owner::Mismatch => return Err(Hold::Mismatch),
            Owner::Elsewhere => return Err(Hold::Elsewhere),
            Owner::Unrecognized => return Err(Hold::Unrecognized),
            Owner::Managed(installed) => installed,
        };
        let release = installed.release;
        if release.component != component || release.machine != self.machine {
            return Err(Hold::Mismatch);
        }
        if self.unfinished || self.leftover.is_some() {
            return Err(Hold::Unfinished);
        }
        Ok(installed)
    }

    /// The removal Arcnix has for Octoscode, or why there is none. It goes by the files alone: one
    /// that does not start any more, and so says no version, can be removed too.
    pub fn removal(&self) -> Result<Installed, Hold> {
        self.managed(Component::Octoscode)
    }

    /// The update Arcnix has for this program, or why there is none.
    pub fn update(&self, component: Component) -> Result<Update, Hold> {
        let from = self.managed(component)?;
        let version = self.program(component).and_then(|p| p.version.as_ref());
        if version.ok_or(Hold::Unverified)? != &from.release.version().ok_or(Hold::Unrecognized)? {
            return Err(Hold::Mismatch);
        }
        // A compatibility build provides just the runtime, sandbox helper and catalog.
        // Never replace an existing full distribution (and its extra tools) with it.
        let to = package(component, &self.machine)
            .filter(|_| self.system == "Linux")
            .ok_or(Hold::Platform)?;
        if to.version().cmp(&from.release.version()) != Ordering::Greater {
            return Err(Hold::Current);
        }
        let needed = component.requirements().glibc;
        if self.glibc.is_none_or(|glibc| glibc < needed) {
            return Err(Hold::Glibc);
        }
        if component == Component::Octoscode && self.backend() == Backend::Old {
            return Err(Hold::OldOctos);
        }
        Ok(Update { from, to })
    }

    /// How the version Arcnix installs here compares with the one that is there, whoever installed
    /// that; `None` when either is not known.
    pub fn compared(&self, component: Component) -> Option<(&'static str, Ordering)> {
        let there = self.program(component)?.version.as_ref()?;
        let mut ours = package(component, &self.machine).filter(|_| self.system == "Linux")?;
        if let Some(installed) = self.program(component)?.owner.release()
            && installed.bundled()
            && installed.machine == self.machine
            && installed.version()? > ours.version()?
        {
            ours = installed;
        }
        Some((ours.version, ours.version()?.cmp(there)))
    }
}

/// What both scripts have, after their first lines. `{…}` is filled in by [`Change::fill`].
const COMMON: &str = r#"set -eu
umask 077
store="$HOME/{store}"
app="$HOME/{folder}"
record="$store/{name}.json"
journal="$store/transaction.json"
change="$store/change"
old='{old}'
new='{new}'
# What an update loads and unpacks.
loaded='{loaded}'
# What the installation you read about is named in its record, and what this change is in its journal.
installed='{installed}'
install_id='{id}'
# How far this came, as the journal says it. Nothing was begun while it is empty.
at='' draft='' locked='' careful=''
fail() { echo "{failed}: $*" >&2; exit 1; }
nothing() { [ ! -e "$1" ] && [ ! -L "$1" ]; }

# The files that were installed, and those of the new version, if there is one.
old_files() {
    cat <<'END'
{old_files}END
}
new_files() {
    cat <<'END'
{new_files}END
}
old_digests=$(old_files) new_digests=$(new_files)
line_break='
'
# What is wrong with the folders on the way to the records and to the programs, if anything: each has
# to be there, a plain folder of this account, and not open to everyone. Through a link, the same
# path would be of other files.
folders_fault() {
    for folder in {folders}; do
        if [ -L "$HOME/$folder" ]; then
            echo "$HOME/$folder is a link"
        elif [ ! -d "$HOME/$folder" ]; then
            echo "$HOME/$folder is gone"
        elif [ ! -O "$HOME/$folder" ]; then
            echo "$HOME/$folder belongs to another account"
        elif [ -n "$(find "$HOME/$folder" -prune -perm -0002)" ]; then
            echo "everyone can change $HOME/$folder"
        else
            continue
        fi
        return
    done
}
check_folders() {
    fault=$(folders_fault)
    [ -z "$fault" ] || fail "$fault. It has to be a plain folder of this account"
}
# The record of the new version, and the journal of this change at the step $1: how far it came, for
# finishing it if it is cut off. Nothing in them is secret.
new_record() {
    cat <<END
{new_record}END
}
entry() {
    cat <<END
{entry}END
}
{record_sum}# The same, if it is named $2.
named_sum() { grep -qxF "  \"install_id\": \"$2\"," "$1" 2>/dev/null && record_sum "$1"; }
# Whether $1 is this account's record of the very installation you read about, or of the new one that
# this change makes.
is_record() { [ "$(named_sum "$1" "$installed")" = {record} ]; }
is_new_record() { [ "$(named_sum "$1" "$install_id")" = {new_record_sum} ]; }
# Whether $1 is a plain file of this account with the contents that the file $2 was installed with,
# or that it has in the new version.
is_old() { sum=$(sum_of "$1") && has_line "$old_digests" "$sum  $2"; }
is_new() { sum=$(sum_of "$1") && has_line "$new_digests" "$sum  $2"; }
has_line() { case $line_break$1$line_break in *"$line_break$2$line_break"*) ;; *) return 1 ;; esac; }
sum_of() {
    if [ -L "$1" ] || [ ! -f "$1" ] || [ ! -O "$1" ]; then return 1; fi
    sum=$(sha256sum <"$1") || return 1
    echo "${sum%% *}"
}
# Moves $1 to $2, if it is the very file $3 and $4, one of the four above, says so of its contents.
# It is looked at before and after: what someone else put there, or wrote into it, goes back.
take() {
    [ -z "$(folders_fault)" ] && [ "$1" -ef "$3" ] && "$4" "$1" "$5" && nothing "$2" || return 1
    # Not onto what came there since. Some versions of `mv` say nothing of that.
    mv -T -n "$1" "$2" || return 1
    if [ "$2" -ef "$3" ] && "$4" "$2" "$5"; then return 0; fi
    if nothing "$1" && ln -T "$2" "$1"; then rm -f "$2"; fi
    return 1
}
# Copies $1 to $2, which is there only once it is whole and $3 says so of it. Not a second name: what
# is written into the one does not change the other.
copy() {
    drop copy || return 1
    # Not onto what came there since. Some versions of `cp` warn that others differ in this.
    cp -pn "$1" "$change/copy" 2>/dev/null && settle "$change/copy" &&
        "$3" "$change/copy" "$4" && ln -T "$change/copy" "$2" || :
    if [ "$change/copy" -ef "$2" ]; then
        rm -f "${change:?}/copy"
        return
    fi
    drop copy || :
    return 1
}
# Whether nothing runs these programs, by the files in the folders $@. A program goes on with the
# files it was started from, so one that runs now would be of another version than the rest.
check_idle() {
    [ -e /proc/self/exe ] || fail "this system does not say which programs are running"
    for process in /proc/[0-9]*; do
        for program in {all}; do
            for folder in "$@"; do
                if [ "$process/exe" -ef "$folder/$program" ]; then
                    fail "$app/$program is running (process ${process##*/}). End it first, then run this again"
                fi
            done
        done
    done
    # Of other accounts' processes only the command is told.
    for process in $(echo "$app/{name}" | grep -lzsFxf - /proc/[0-9]*/cmdline || :); do
        process=${process%/cmdline}
        if [ -d "$process" ] && [ ! -O "$process" ]; then
            fail "another account runs $app/{name} (process ${process##*/}). It has to end first"
        fi
    done
}
# Takes the kernel's lock on the folder of the records. It ends with this script and all it started.
take_lock() {
    check_folders
    command -v flock >/dev/null || fail "flock is needed"
    exec 9<"$store"
    flock -n 9 || case $? in
        1) fail "another change is still running" ;;
        *) fail "$store cannot be locked on this file system" ;;
    esac
}
# Has the system write files down, for a power loss. It is slower where files can't be named.
settle() { sync "$@" 2>/dev/null || sync || :; }

# Runs however the script ends, and keeps its exit status.
finish() {
    status=$?
    set +e
    trap '' HUP INT PIPE TERM
    if [ -n "$draft" ]; then
        if [ "$draft" -ef "$journal" ]; then at=prepared; fi
        if begins "$draft" entry prepared; then rm -f "$draft"; fi
    fi
    # What is said if all is as it should be, and before the list of what is not.
    well='' faults=''
    stuck="Not everything could be put back. This is not as it was:"
    case $at in
        '') if [ -n "$locked" ]; then rmdir "${store:?}/lock"; fi ;;
        prepared)
            well="{untouched}"
            stuck="Nothing that is installed was changed by this. But not all is as this left it, so nothing was cleared:"
            faults=$(faults_unchanged)
            ;;
        committed)
            well="{finished}"
            stuck="This was done, but it is not all there as this left it. Nothing was cleared:"
            faults=$(faults_done)
            ;;
        *)
            well="{undone}"
            if [ -n "$careful" ]; then faults=$(faults_to_undo); fi
            if [ -z "$faults" ]; then
                undo
                faults=$(faults_undone)
            fi
            ;;
    esac
    if [ -n "$faults" ]; then
        status=1
        echo "$stuck"
        echo "$faults" | sort -u | sed 's/^/  /'
        echo "Keep the journal at $journal, the backups in $change and the lock at $store/lock."
        echo "Only move a conflicting file if you know it is yours and separate from this operation. If unsure, stop here."
        echo "After resolving the conflict, choose Look again in Arcnix and review recovery."
    elif [ -n "$at" ]; then
        if [ -n "$well" ]; then echo "$well"; fi
        clean || status=1
    fi
    exit "$status"
}
# Each faults_* tells what is not as it should be, one in a line, and changes nothing.
tell() { if nothing "$1"; then echo "$1 (it is not there)"; else echo "$1"; fi; }
plain_file() { [ ! -L "$1" ] && [ -f "$1" ] && [ -O "$1" ]; }
plain_folder() { [ ! -L "$1" ] && [ -d "$1" ] && [ -O "$1" ]; }
# Whether $1 is one of the rest, and not only a part of them.
among() {
    wanted=$1
    shift
    for known in "$@"; do if [ "$known" = "$wanted" ]; then return 0; fi; done
    return 1
}
# Whether the file $1 has what the rest of this prints, or the beginning of it.
begins() {
    begun=$1
    shift
    whole=$(sum_of "$begun") && size=$(wc -c <"$begun") || return 1
    if [ "$size" -eq 0 ]; then return 0; fi
    start=$("$@" 2>/dev/null | head -c "$((size))" | sha256sum)
    [ "${start%% *}" = "$whole" ]
}
# Whether the file $1 has just what the rest of this prints.
has() {
    written=$1
    shift
    printed=$("$@" | sha256sum)
    [ "$(sum_of "$written")" = "${printed%% *}" ]
}
# Whether a copy was being written: the beginning of one of the files that are copied.
is_begun_copy() {
    for source in seen old; do
        for copied in $old; do
            if plain_file "$change/$source/$copied" && begins "$1" cat "$change/$source/$copied"; then return 0; fi
        done
        if plain_file "$change/$source.json" && begins "$1" cat "$change/$source.json"; then return 0; fi
    done
    return 1
}
# What an update loads and unpacks can't be told by its contents before it is whole. So each of these
# files is made here first, empty and with a second name in own, and made lists their numbers. Only
# then anything is written into them. As long as a file has that second name, no other has its number.
number_of() { ls -diL "$1" | awk '{ print $1 }'; }
made_list() {
    echo "$install_id"
    for own in $loaded; do echo "$own $(number_of "$change/own/$own")"; done
    echo end
}
# Whether the list is there, all of it.
is_listed() {
    plain_file "$change/made" &&
        [ "$(sed 's/ [0-9][0-9]*$//' "$change/made")" = "$(printf '%s\n' "$install_id" $loaded end)" ]
}
# Whether own/$1 is the file that was made then, and $2 is that very file.
is_own() {
    is_listed && plain_file "$change/own/$1" && [ "$2" -ef "$change/own/$1" ] &&
        has_number "$1" "$change/own/$1"
}
has_number() { grep -qxF "$1 $(number_of "$2")" "$change/made"; }
# Whether the download is there, all of it. Nothing is unpacked before that.
is_loaded() { [ "$(sum_of "$change/{archive_file}")" = {archive_sum} ]; }
{unpacked_file}# Whether all that is new is there. The record of it is written after that, and the copies after the
# record.
is_unpacked() {
    for unpacked in $new; do plain_file "$change/new/$unpacked" || return 1; done
}
# Whether $1, by its place in the folder of this change, is what this operation makes there by the
# step it is at, of that kind and with those contents. A removal has nothing that is new.
expected() {
    place=$1
    file=${place##*/}
    spot="$change/$place"
    case $place in
        */*/*) return 1 ;;
        new | new/* | gone | gone/* | own | own/* | made | new.* | record.json | gone.json)
            [ -n "$new" ] || return 1
            ;;
    esac
    case $at-$place in
        prepared-own | prepared-own/* | prepared-made) ;;
        *-own | *-own/* | *-made) return 1 ;;
        prepared-seen/* | prepared-old/* | prepared-seen.json | prepared-old.json | prepared-copy | prepared-step)
            [ -z "$new" ] || is_new_record "$change/record.json" || return 1
            ;;
    esac
    case $place in
        new/* | gone/*) among "$file" $new || return 1 ;;
        own/*) among "$file" $loaded || return 1 ;;
        */*) among "$file" $old || return 1 ;;
    esac
    case $place in
        new | seen | old | out | gone | own) plain_folder "$spot" ;;
        # Until the list is written, there is nothing in them.
        own/*) plain_file "$spot" && { is_own "$file" "$spot" || { ! is_listed && [ ! -s "$spot" ]; }; } ;;
        made) is_listed || { plain_folder "$change/own" && begins "$spot" made_list; } ;;
        {archive_file})
            [ -n "$new" ] && plain_file "$spot" && {
                { [ "$at" = prepared ] && is_own "$file" "$spot"; } || is_loaded
            }
            ;;
        # Whole, or the very file that was made for it: empty, or with the beginning of what belongs
        # there.
        new/*)
            if [ "$at" = prepared ]; then
                { plain_file "$change/{archive_file}" && is_new "$spot" "$file"; } ||
                    { is_own "$file" "$spot" && [ ! -s "$spot" ]; } ||
                    { is_own "$file" "$spot" && is_loaded && begins "$spot" unpacked_file "$file"; }
            else
                is_new "$spot" "$file"
            fi
            ;;
        record.json)
            is_new_record "$spot" || { [ "$at" = prepared ] && is_unpacked && begins "$spot" new_record; }
            ;;
        # Another name of what is still in place, whatever someone wrote into that.
        seen/*) is_old "$spot" "$file" ||
            { [ "$at" = prepared ] && plain_file "$spot" && [ "$spot" -ef "$app/$file" ]; } ;;
        seen.json) is_record "$spot" ||
            { [ "$at" = prepared ] && plain_file "$spot" && [ "$spot" -ef "$record" ]; } ;;
        old/*) is_old "$spot" "$file" ;;
        old.json) is_record "$spot" ;;
        out/*) [ "$at" != prepared ] && is_old "$spot" "$file" ;;
        out.json) among "$at" in-place committed && is_record "$spot" ;;
        gone/*) among "$at" backed-up in-place && is_new "$spot" "$file" ;;
        gone.json) [ "$at" = in-place ] && is_new_record "$spot" ;;
        copy) [ "$at" != committed ] && is_begun_copy "$spot" ;;
        step)
            case $at in
                prepared) begins "$spot" entry backed-up ;;
                backed-up) begins "$spot" entry in-place ;;
                in-place) begins "$spot" entry committed ;;
                *) return 1 ;;
            esac
            ;;
        *) return 1 ;;
    esac
}
# Of the folders, of the journal, and of all that is in the folder of this change. A name with a line break in it is none
# of this change's. It is told with a question mark there.
faults_work() {
    folders_fault
    nothing "$journal" || has "$journal" entry "$at" || tell "$journal"
    if nothing "$change"; then return; fi
    if ! plain_folder "$change"; then
        tell "$change"
        return
    fi
    find "$change" -mindepth 1 -name "*$line_break*" -exec \
        sh -c 'printf %s "$1" | tr "\n" "?"; echo' sh {} \; 2>/dev/null || :
    {
        find "$change" -mindepth 1 -name "*$line_break*" -prune -o -print 2>/dev/null ||
            echo "$change"
    } | while IFS= read -r found; do
        case $found in
            "$change"/*) expected "${found#"$change"/}" || tell "$found" ;;
            *) echo "$change (not all of it can be read)" ;;
        esac
    done
}
# Of what this keeps of the file $name, and of the record: each has to be whole, whichever are there.
faults_kept() {
    for kept in seen old out new gone; do
        nothing "$change/$kept/$name" || expected "$kept/$name" || tell "$change/$kept/$name"
    done
}
faults_kept_records() {
    for kept in seen old out record gone; do
        nothing "$change/$kept.json" || expected "$kept.json" || tell "$change/$kept.json"
    done
}
# Whether there is anything to put back: ending with $1, by any of its names or as the copy.
kept() { ! nothing "$change/out$1" || ! nothing "$change/seen$1" || ! nothing "$change/old$1"; }
was_there() { case " $old " in *" $name "*) ;; *) return 1 ;; esac; }
# Of the file $name, for undoing the change: what is in its place, and that there is something to put
# there. A file that was not there before and is someone else's now is none of this change's.
faults_to_undo_file() {
    path="$app/$name"
    if ! was_there; then
        [ "$path" -ef "$change/new/$name" ] || ! is_new "$path" "$name" || tell "$path"
    elif nothing "$path" || [ "$path" -ef "$change/new/$name" ]; then
        kept "/$name" || tell "$path"
    else
        is_old "$path" "$name" || tell "$path"
    fi
    [ ! "$path" -ef "$change/new/$name" ] || is_new "$path" "$name" || tell "$path"
}
faults_to_undo_record() {
    if nothing "$record" || [ "$record" -ef "$change/record.json" ]; then
        kept .json || tell "$record"
    else
        is_record "$record" || tell "$record"
    fi
    [ ! "$record" -ef "$change/record.json" ] || is_new_record "$record" || tell "$record"
}
faults_to_undo() {
    faults_work
    for name in {all}; do faults_to_undo_file; done
    faults_to_undo_record
}
# After undoing it: everything is as it was before.
faults_undone() {
    faults_to_undo
    for name in {all}; do
        path="$app/$name"
        if [ "$path" -ef "$change/new/$name" ] || { was_there && nothing "$path"; }; then tell "$path"; fi
    done
    if nothing "$record" || [ "$record" -ef "$change/record.json" ]; then tell "$record"; fi
}
# After all of it is done. Where a program was removed, whatever is there now is someone else's.
faults_done() {
    faults_work
    for name in $new; do is_new "$app/$name" "$name" || tell "$app/$name"; done
    if [ -n "$new" ]; then
        is_new_record "$record" || tell "$record"
    else
        nothing "$record" || tell "$record"
    fi
}
# While nothing was moved yet: what there are copies of already is still in its place, whatever became
# of it. Only then are the copies not needed.
faults_unchanged() {
    faults_work
    for name in $old; do
        if kept "/$name" && nothing "$app/$name"; then tell "$app/$name"; fi
    done
    if kept .json && nothing "$record"; then tell "$record"; fi
}
# Puts back what is missing and takes away what this change put there, file by file, if everything
# there is of that file is as it should be. It can be repeated.
undo() {
    [ -z "$(folders_fault)" ] || return 0
    for name in {all}; do
        [ -z "$(faults_kept && faults_to_undo_file)" ] || continue
        path="$app/$name"
        if [ "$path" -ef "$change/new/$name" ]; then
            take "$path" "$change/gone/$name" "$change/new/$name" is_new "$name" || continue
        fi
        if was_there; then put_back "$path" "/$name" is_old "$name"; fi
    done
    if [ -z "$(faults_kept_records && faults_to_undo_record)" ]; then
        if [ ! "$record" -ef "$change/record.json" ] ||
            take "$record" "$change/gone.json" "$change/record.json" is_new_record ''; then
            put_back "$record" .json is_record ''
        fi
    fi
    settle "$app" "$store"
}
# If nothing is at $1, puts there what was: the file that was moved away, by either of its names, or
# else its copy. Only one of which $3 says that its contents are the same.
put_back() {
    nothing "$1" || return 0
    for from in "$change/out$2" "$change/seen$2"; do
        if "$3" "$from" "$4"; then
            ln -T "$from" "$1"
            return
        fi
    done
    copy "$change/old$2" "$1" "$3" "$4"
}
# Clears what this change made for itself, the last first, so that what is left if this is cut off is
# what an earlier moment had. The journal goes after what it is needed for.
clean() {
    if clear_change && { nothing "$journal" || has "$journal" entry "$at"; } && rm -f "$journal"; then
        if [ -d "$store/lock" ]; then rmdir "$store/lock"; fi
    else
        echo "What this change left in $store could not all be cleared. The rest is kept. Choose Look again in Arcnix"
        return 1
    fi
}
clear_change() {
    if nothing "$change"; then return 0; fi
    for made in step copy gone.json out.json old.json seen.json; do drop "$made" || return 1; done
    for made in $old; do
        drop "out/$made" && drop "old/$made" && drop "seen/$made" || return 1
    done
    for made in $new; do drop "gone/$made" || return 1; done
    drop record.json || return 1
    # A part of a list says nothing of files that are gone, so it goes before them.
    is_listed || drop made || return 1
    for made in $new; do drop "new/$made" || return 1; done
    drop {archive_file} || return 1
    clear_own || return 1
    # Each only if it is empty.
    if [ -d "$change/gone" ]; then rmdir "${change:?}/gone" || return 1; fi
    if [ -d "$change/out" ]; then rmdir "${change:?}/out" || return 1; fi
    if [ -d "$change/old" ]; then rmdir "${change:?}/old" || return 1; fi
    if [ -d "$change/seen" ]; then rmdir "${change:?}/seen" || return 1; fi
    if [ -d "$change/new" ]; then rmdir "${change:?}/new" || return 1; fi
    rmdir "${change:?}"
}
# The second names, and then the list, which tells whose they are.
clear_own() {
    for made in $loaded; do drop "own/$made" || return 1; done
    if [ -d "$change/own" ]; then rmdir "${change:?}/own" || return 1; fi
    drop made
}
# Deletes the file $1 of this change, if it is there and still what it should be.
drop() {
    if nothing "$change/$1"; then return 0; fi
    expected "$1" && plain_file "$spot" && rm -f "${change:?}/${1:?}"
}
trap finish EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 141' PIPE
trap 'exit 143' TERM
take_lock
"#;

/// The rest of a change, after what is in [`COMMON`]. A removal leaves out [`DOWNLOAD`] and what
/// puts new files in place.
const CHANGE: &str = r#"nothing "$journal" || fail "an earlier change was not finished. Choose Look again in Arcnix"
nothing "$change" || fail "$change is there already, and is not of this change"
mkdir "$store/lock" || fail "an installation may be running. Keep $store/lock until you have checked for running operations and inspected the installation records."
locked=yes

# Whether everything is what you read about, and at rest. Asked first of all, and again right
# before the change.
check() {
    check_folders
    is_record "$record" || fail "$record is not the record of {from} that you read about. Choose Look again in Arcnix"
    for name in $old; do
        is_old "$app/$name" "$name" || fail "$app/$name is not the file that Arcnix installed. It is unchanged"
    done
    for name in {added}; do
        nothing "$app/$name" || fail "$app/$name is already there. It is unchanged"
    done
    check_idle "$app"
}
check
{download}size={space}
for name in $old; do size=$((size + $(wc -c <"$app/$name") / 1024 + 1)); done
free=$(df -Pk "$HOME" | awk 'NR == 2 { print $4 }')
[ "$free" -ge "$size" ] || fail "$size KiB of free space is needed"

# Writes what the rest of this prints into the new file $1 of this change, and never into one that is
# there.
create() {
    created="$change/$1"
    shift
    nothing "$created" || fail "$created is there already. It is unchanged"
    (set -C && "$@" >"$created") && settle "$created" && has "$created" "$@" ||
        fail "$created cannot be written"
}
# Notes in the journal that this has come to the step $1, if it still says what was noted before.
note() {
    create step entry "$1"
    has "$journal" entry "$at" || fail "$journal is not what this wrote. It is unchanged"
    mv -T -f "$change/step" "$journal" || fail "$journal cannot be written"
    at=$1
    settle "$store"
}
draft=$(mktemp "$store/.transaction.XXXXXX")
install_id=${draft##*.}
# It is new. Were it not, this would add to it, and stop.
entry prepared >>"$draft"
settle "$draft"
has "$draft" entry prepared || fail "$draft cannot be written"
ln -T "$draft" "$journal" || fail "$journal cannot be written"
at=prepared
rm -f "$draft"
draft=''
mkdir "$change" "$change/seen" "$change/old" "$change/out"
{make}{load}{unpacked}
# From here on it takes a moment, and is not interrupted.
trap '' HUP INT PIPE TERM
check
for name in $old; do
    ln -T "$app/$name" "$change/seen/$name" || fail "$app/$name cannot be backed up. ~/{folder} has to be on the file system of the home folder"
    copy "$change/seen/$name" "$change/old/$name" is_old "$name" || fail "$app/$name was changed meanwhile, or cannot be copied"
done
ln -T "$record" "$change/seen.json" || fail "$record cannot be backed up"
copy "$change/seen.json" "$change/old.json" is_record '' || fail "$record was changed meanwhile, or cannot be copied"
settle "$change/old" "$change"
# While all is still in its place: nothing else is in the way of what comes.
[ -z "$(faults_unchanged)" ] || fail "not everything is as this left it"
note backed-up

take_out() { take "$@" || fail "$1 was changed meanwhile, or cannot be moved"; }
# Whether what was moved away is still that, and so is what is new. Someone may have had it open, and
# written into it.
check_moved() {
    for name in $old; do
        is_old "$change/out/$name" "$name" || fail "$app/$name was changed meanwhile"
    done
    for name in $new; do
        [ "$app/$name" -ef "$change/new/$name" ] && is_new "$app/$name" "$name" || fail "$app/$name was changed meanwhile"
    done
}
# The copies took a while, and anyone could start a program meanwhile. So this is asked again before
# each file goes, and once more when all are gone: by their second names, since those stay.
for name in $old; do
    check_idle "$app" "$change/seen"
    take_out "$app/$name" "$change/out/$name" "$change/seen/$name" is_old "$name"
done
check_idle "$change/seen"
{place}settle "$app"
check_moved
note in-place
take_out "$record" "$change/out.json" "$change/seen.json" is_record ''
{place_record}settle "$store"
check_moved
is_record "$change/out.json" || fail "$record was changed meanwhile"
[ -z "$(faults_done)" ] || fail "not everything is as this left it"
note committed
"#;

/// What an update needs of the server, for its download.
const DOWNLOAD: &str = r#"command -v curl >/dev/null || command -v wget >/dev/null || fail "curl or wget is needed"
for tool in {tools}; do command -v "$tool" >/dev/null || fail "$tool is needed"; done
"#;

/// Before the download: makes the files for it and for what is in it.
const MAKE: &str = r#"mkdir "$change/new" "$change/gone" "$change/own"
for name in $loaded; do
    (set -C && : >"$change/own/$name") || fail "$change/own/$name cannot be written"
    # All but the download and the data are programs.
    case $name in *.*) ;; *) chmod 700 "$change/own/$name" ;; esac
done
settle "$change/own"
create made made_list
settle "$change"
place_of() { if [ "$1" = {archive_file} ]; then echo "$change/$1"; else echo "$change/new/$1"; fi; }
for name in $loaded; do
    to=$(place_of "$name")
    ln -T "$change/own/$name" "$to" || fail "$to cannot be written"
done
"#;

/// For [`LOAD`], and for telling what it began to write.
const UNPACKED_FILE: &str = r#"# Prints the file $1 of the package.
unpacked_file() { tar {unpacking} "$change/{archive_file}" --occurrence=1 "{inside}$1"; }
"#;

/// The download, and what is in it. A name may lead to someone else's file by the time something is
/// written. So nothing is written by name: each file is opened without changing it, and written
/// into only once it is certain that the open one is the one that was made for this.
const LOAD: &str = r#"
# Goes on only if the files that were made for $@ are where they were put, and still empty.
check_made() {
    check_folders
    for made in "$change" "$change/own" "$change/new"; do
        plain_folder "$made" || fail "$made is not the folder that this made. It is unchanged"
    done
    is_listed || fail "$change/made is not the list that this wrote. It is unchanged"
    for made in "$@"; do
        for spot in "$change/own/$made" "$(place_of "$made")"; do
            is_own "$made" "$spot" && [ ! -s "$spot" ] ||
                fail "$spot is not the empty file that this made. It is unchanged"
        done
    done
}
# Opens the file that was made for $1, as 8. What is written there goes into that very file, whatever
# has its name by then.
open_made() {
    check_made "$1"
    exec 8>>"$change/own/$1"
    has_number "$1" /dev/fd/8 || fail "$change/own/$1 is not the file that this made. It is unchanged"
}
close_made() {
    exec 8>&-
    for spot in "$change/own/$1" "$(place_of "$1")"; do
        is_own "$1" "$spot" || fail "$spot is not the file that this made. It is unchanged"
    done
}
address={address}
echo "Downloading $address"
check_made $loaded
open_made {archive_file}
if command -v curl >/dev/null; then
    curl -fL --proto =https --max-time 1800 "$address" >&8 || fail "the download did not finish"
else
    wget -O - "$address" >&8 || fail "the download did not finish"
fi
close_made {archive_file}
is_loaded || fail "the download is not the expected file"
echo "Unpacking {to}"
check_made $new
for name in $new; do
    open_made "$name"
    unpacked_file "$name" >&8 || fail "$name cannot be unpacked"
    close_made "$name"
done
# Compared before any of it is run.
for name in $new; do
    is_new "$change/new/$name" "$name" || fail "the unpacked files are not the expected ones"
done
"$change/new/{name}" --version | grep -F "{name} {to_version} " || fail "{to} does not run here"
"#;

/// After it: all is whole, so its contents tell what it is from here on.
const UNPACKED: &str = r#"
create record.json new_record
clear_own || fail "$change/own cannot be cleared"
"#;

/// Puts the new files where the old ones were.
const PLACE: &str = r#"for name in $new; do
    check_folders
    ln -T "$change/new/$name" "$app/$name" || fail "$app/$name cannot be put in place"
done
settle "$change"/new/*
"#;

/// And the new record.
const PLACE_RECORD: &str = r#"ln -T "$change/record.json" "$record" || fail "$record cannot be written"
[ "$record" -ef "$change/record.json" ] && is_new_record "$record" || fail "$record was changed meanwhile"
settle "$record"
"#;

/// The rest of the recovery: it goes by the journal alone, and [`COMMON`] does the work.
const RECOVERY: &str = r#"
[ "$(named_sum "$journal" "$install_id")" = {journal} ] || fail "$journal is not what you read about. Choose Look again in Arcnix"
step=$(sed -n 's/^  "step": "\([a-z-]*\)"$/\1/p' "$journal")
case $step in
    prepared | committed) ;;
    backed-up | in-place) check_idle "$app" ;;
    *) fail "$journal is not what you read about. Choose Look again in Arcnix" ;;
esac
trap '' HUP INT PIPE TERM
# The journal's first name, if it was cut off right there.
draft="$store/.transaction.$install_id"
[ "$draft" -ef "$journal" ] || draft=''
at=$step
# This knows less than the change itself did: anything that differs stops it.
careful=yes
"#;

/// What the person asks to review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Installing what is missing.
    Install,
    Update(Component),
    /// Removing Octoscode.
    Remove,
    /// Finishing a change that was cut off.
    Recover,
}

/// What a task does for an account, as it was found: the script to read, and what it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    Install(Installation),
    Change(Change),
    Recover(Interrupted),
}

impl Plan {
    pub fn script(&self) -> String {
        match self {
            Self::Install(installation) => installation.script.clone(),
            Self::Change(change) => change.script(),
            Self::Recover(interrupted) => interrupted.script(),
        }
    }

    /// Whether there is nothing left to wait for after its script was put in a terminal. That says
    /// nothing about what the script did.
    pub fn settled(&self, found: &Found) -> bool {
        match self {
            Self::Install(_) => found.octoscode.is_some() && found.octos.is_some(),
            // Another copy may come first now. What was Arcnix's is gone with its record, or that
            // is of another installation.
            Self::Change(Change::Removal(removed)) => {
                let program = found.octoscode.as_ref();
                let installed = program.and_then(|program| program.owner.installed());
                let gone = !found.recorded || installed.is_some_and(|now| now != *removed);
                found.leftover.is_none() && gone && !found.blocked
            }
            Self::Change(Change::Update(update)) => {
                let program = found.program(update.from.release.component);
                let installed = program.and_then(|program| program.owner.installed());
                found.leftover.is_none() && installed != Some(update.from)
            }
            Self::Recover(interrupted) => match found.leftover {
                None => true,
                Some(Leftover::Known(now)) => now.id != interrupted.id,
                Some(Leftover::Unknown) => false,
            },
        }
    }
}

impl Found {
    /// What the task does here; `None` if there is nothing to do, or something is in the way.
    pub fn plan(&self, task: Task) -> Option<Plan> {
        match task {
            Task::Install => self.installation().ok().map(Plan::Install),
            Task::Update(component) => {
                let update = self.update(component).ok()?;
                Some(Plan::Change(Change::Update(update)))
            }
            Task::Remove => {
                let installed = self.removal().ok()?;
                Some(Plan::Change(Change::Removal(installed)))
            }
            Task::Recover => match self.leftover {
                Some(Leftover::Known(interrupted)) => Some(Plan::Recover(interrupted)),
                _ => None,
            },
        }
    }

    /// This search with what an earlier check showed, if it was about the same programs, and those
    /// are the same installations still. The files may have changed since: a script compares them
    /// again.
    pub fn confirming(&self, check: &Self) -> Option<Self> {
        let installed = |found: &Self, component| found.program(component)?.owner.installed();
        Component::ALL
            .into_iter()
            .all(
                |component| match check.program(component).map(|p| p.owner) {
                    Some(Owner::Managed(known)) => installed(self, component) == Some(known),
                    _ => true,
                },
            )
            .then(|| self.with_check(check))
            .flatten()
    }
}

impl Release {
    fn names(&self) -> Vec<&'static str> {
        self.files.iter().map(|(name, _)| *name).collect()
    }
}

impl Change {
    /// The installation that is there before it.
    fn installed(&self) -> Installed {
        match self {
            Self::Update(update) => update.from,
            Self::Removal(installed) => *installed,
        }
    }

    /// The version that is there before it.
    pub fn before(&self) -> &'static Release {
        self.installed().release
    }

    /// The version that is there after it.
    fn after(&self) -> Option<&'static Release> {
        match self {
            Self::Update(update) => Some(update.to),
            Self::Removal(_) => None,
        }
    }

    /// What the journal says, for the shell to fill in. `$1` is the step.
    fn entry(&self) -> String {
        let from = self.before();
        let (operation, to) = match self.after() {
            Some(to) => ("update", format!("\"{}\"", to.version)),
            None => ("remove", "null".into()),
        };
        format!(
            "{{\n  \"schema\": {SCHEMA},\n  \"operation\": \"{operation}\",\n  \"component\": \"{}\",\n  \"from\": \"{}\",\n  \"to\": {to},\n  \"target\": \"{}\",\n  \"installed\": \"{}\",\n  \"install_id\": \"$install_id\",\n  \"uid\": $(id -u),\n  \"step\": \"$1\"\n}}\n",
            from.component.name(),
            from.version,
            records::target(from.machine),
            self.installed().id.as_str(),
        )
    }

    /// Fills in what the scripts have in braces. All of it is this version's own.
    fn fill(&self, script: &str) -> String {
        let (from, to) = (self.before(), self.after());
        let old = from.names();
        let new = to.map(Release::names).unwrap_or_default();
        let added: Vec<&str> = new
            .iter()
            .filter(|name| !old.contains(name))
            .copied()
            .collect();
        let needs = from.component.requirements();
        // For the copies, their own size is added on the server.
        let space = if to.is_some() { needs.space_kib } else { 1000 };
        let folders = [records::folders(), from.component.folders()].concat();
        let (archive_file, unpacking) = match (to, from.component) {
            (None, _) => ("none", ""),
            (Some(_), Component::Octoscode) => ("new.tar.xz", "-xJOf"),
            (Some(_), Component::Octos) => ("new.tar.gz", "-xzOf"),
        };
        // The folder in the archive.
        let inside = match from.component {
            Component::Octoscode => format!("octoscode-{}/", records::target(from.machine)),
            Component::Octos => String::new(),
        };
        let mut loaded = new.clone();
        if to.is_some() {
            loaded.insert(0, archive_file);
        }
        // What only an update has.
        let update = |text: &'static str| if to.is_some() { text } else { "" };
        // Longer texts first: they hold some of the names below.
        [
            ("{download}", update(DOWNLOAD)),
            ("{place}", update(PLACE)),
            ("{place_record}", update(PLACE_RECORD)),
            ("{record_sum}", RECORD_SUM),
            ("{make}", update(MAKE)),
            ("{load}", update(LOAD)),
            ("{unpacked}", update(UNPACKED)),
            ("{unpacked_file}", update(UNPACKED_FILE)),
            ("{unpacking}", unpacking),
            ("{inside}", &inside),
            ("{address}", &to.map(address).unwrap_or_default()),
            ("{to_version}", to.map_or("", |to| to.version)),
            ("{folders}", &folders.join(" ")),
            ("{store}", records::FOLDER),
            ("{folder}", from.component.folder()),
            ("{name}", from.component.name()),
            ("{old_files}", &from.digests()),
            ("{new_files}", &to.map(Release::digests).unwrap_or_default()),
            ("{installed}", self.installed().id.as_str()),
            ("{record}", &from.record_digest()),
            (
                "{new_record_sum}",
                &to.map_or("none".into(), Release::record_digest),
            ),
            ("{new_record}", &to.map(Release::record).unwrap_or_default()),
            ("{archive_file}", archive_file),
            ("{archive_sum}", to.map_or("none", |to| to.archive)),
            ("{entry}", &self.entry()),
            ("{journal}", &records::digest(&self.entry())),
            ("{loaded}", &loaded.join(" ")),
            ("{old}", &old.join(" ")),
            ("{new}", &new.join(" ")),
            ("{all}", &[old.clone(), added.clone()].concat().join(" ")),
            ("{added}", &added.join(" ")),
            ("{tools}", &needs.tools.join(" ")),
            ("{space}", &space.to_string()),
            ("{from}", &from.title()),
            ("{to}", &to.map(Release::title).unwrap_or_default()),
        ]
        .into_iter()
        .fold(script.to_owned(), |script, (name, text)| {
            script.replace(name, text)
        })
    }

    /// The script that makes the change.
    pub fn script(&self) -> String {
        let (head, failed, finished) = match self {
            Self::Update(_) => (
                "#!/bin/sh\n# Updates {from} of this account, which Arcnix installed, to {to}. No sudo, no service. Settings,\n# keys, conversations and projects are not touched, nor is any other program. Until it is done, what\n# was there is kept, and put back if anything goes wrong.\n",
                "Not updated",
                "Updated {from} to {to}. Go back to Arcnix and choose Look again.",
            ),
            Self::Removal(_) => (
                "#!/bin/sh\n# Removes {from} of this account, which Arcnix installed, and Arcnix's record of it. No sudo.\n# Settings, keys, conversations and projects are not touched, nor is Octos or any other program. Until\n# it is done, what was there is kept, and put back if anything goes wrong.\n",
                "Not removed",
                "Removed {from}. Go back to Arcnix and choose Look again.",
            ),
        };
        let common = COMMON
            .replace("{failed}", failed)
            // Made up when it runs.
            .replace("{id}", "")
            .replace("{undone}", "{from} is there as before.")
            .replace("{untouched}", "")
            .replace("{finished}", finished);
        self.fill(&[head, &common, CHANGE].concat())
    }
}

impl Interrupted {
    /// The script that finishes what a change that was cut off had begun: it undoes the change, or
    /// clears what is left of one that was done. The step is read again when it runs.
    pub fn script(&self) -> String {
        let (what, noun) = match self.change {
            Change::Update(_) => ("an update of {from} to {to}", "update"),
            Change::Removal(_) => ("a removal of {from}", "removal"),
        };
        let head = format!(
            "#!/bin/sh\n# Finishes {what} that was cut off. If the {noun} was done, this clears what it\n# left. If not, this puts {{from}} back. It only touches files of that {noun}.\n"
        );
        let again = "Go back to Arcnix and choose Look again.";
        let common = COMMON
            .replace("{failed}", "Nothing was changed")
            .replace("{id}", self.id.as_str())
            .replace(
                "{undone}",
                &format!("{{from}} is there as before the {noun}. {again}"),
            )
            .replace("{finished}", &format!("The {noun} was done. {again}"))
            .replace(
                "{untouched}",
                &format!("The {noun} had changed nothing. {again}"),
            );
        self.change.fill(&[&*head, &common, RECOVERY].concat())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::automation::script_bundles::hash;
    use crate::software::octoscode::Program;
    use crate::software::octoscode_records::RELEASES;

    /// A package of a version that Arcnix never installed.
    pub fn release(component: Component, version: &'static str) -> &'static Release {
        let known = package(component, "x86_64").unwrap();
        Box::leak(Box::new(Release {
            component,
            version,
            machine: known.machine,
            archive: known.archive,
            files: known.files,
        }))
    }

    pub fn id(name: &str) -> Id {
        Id::new(name).unwrap()
    }

    /// Installed by Arcnix, as in the benches.
    pub fn ours(release: &'static Release) -> Installed {
        Installed {
            release,
            id: id("aB3xyz"),
        }
    }

    pub fn found(octoscode: Owner, octos: Owner) -> Found {
        let program = |component: Component, owner: Owner| {
            let version = owner.release().map_or("1.5.0", |release| release.version);
            Some(Program {
                path: format!("/home/a/{}", component.program()),
                version: Version::parse(version).ok(),
                owner,
            })
        };
        Found {
            root: Some(false),
            account: "a".into(),
            home: "/home/a".into(),
            system: "Linux".into(),
            machine: "x86_64".into(),
            glibc: Some((2, 39)),
            checked: true,
            octoscode: program(Component::Octoscode, octoscode),
            octos: program(Component::Octos, octos),
            recorded: octoscode != Owner::External,
            unfinished: false,
            leftover: None,
            blocked: false,
        }
    }

    /// The design's table: each of the two goes by its own record, whatever the other one is.
    #[test]
    fn each_program_is_updated_by_its_own_record_only() {
        use Component::{Octos, Octoscode};
        let (old, server) = (release(Octoscode, "0.3.0"), release(Octos, "2.0.2"));
        let (old, server) = (ours(old), ours(server));
        let ours = Owner::Managed(old);
        let ours_too = Owner::Managed(server);
        let to = |component| package(component, "x86_64").unwrap();

        let both = found(ours, ours_too);
        for (component, from) in [(Octoscode, old), (Octos, server)] {
            let to = to(component);
            assert_eq!(both.update(component), Ok(Update { from, to }));
        }
        for (other, why) in [
            (Owner::External, Hold::External),
            (Owner::Mismatch, Hold::Mismatch),
            (Owner::Elsewhere, Hold::Elsewhere),
            (Owner::Unrecognized, Hold::Unrecognized),
        ] {
            let mixed = found(ours, other);
            assert!(mixed.update(Octoscode).is_ok(), "{other:?}");
            assert_eq!(mixed.update(Octos), Err(why));
            let mixed = found(other, ours_too);
            assert_eq!(mixed.update(Octoscode), Err(why));
            assert!(mixed.update(Octos).is_ok(), "{other:?}");
        }
        // A record is no proof until the files were compared with it.
        let recorded = found(Owner::Recorded(old), ours_too);
        assert_eq!(recorded.update(Octoscode), Err(Hold::Unverified));
    }

    #[test]
    fn a_version_is_never_replaced_with_the_same_or_an_older_one() {
        let component = Component::Octoscode;
        let with = |version| {
            found(
                Owner::Managed(ours(release(component, version))),
                Owner::External,
            )
        };
        for version in ["0.3.1", "0.3.2-rc.1", "0.4.0", "0.10.0", "1.0.0"] {
            assert_eq!(with(version).update(component), Err(Hold::Current));
        }
        for version in ["0.3.1-rc.1", "0.3.0", "0.2.10"] {
            assert!(with(version).update(component).is_ok(), "{version}");
        }
        for release in &RELEASES {
            assert!(release.version().is_some());
        }
    }

    #[test]
    fn compatibility_builds_neither_replace_a_full_install_nor_downgrade() {
        let runtime = &super::super::octoscode_bundle::BUNDLES[0];
        let mut f = found(Owner::External, Owner::Managed(ours(runtime)));
        f.glibc = Some((2, 35));
        assert_eq!(f.update(Component::Octos), Err(Hold::Current));
        assert_eq!(
            f.compared(Component::Octos),
            Some(("2.1.0", Ordering::Equal))
        );
        let mut full = found(Owner::External, Owner::Managed(ours(&RELEASES[2])));
        full.glibc = Some((2, 35));
        assert_eq!(full.update(Component::Octos), Err(Hold::Current));
    }

    #[test]
    fn what_stands_in_the_way_of_an_update_is_told_apart() {
        use Component::{Octos, Octoscode};
        let good = || {
            found(
                Owner::Managed(ours(release(Octoscode, "0.3.0"))),
                Owner::Managed(ours(release(Octos, "2.0.2"))),
            )
        };
        let with = |change: &dyn Fn(&mut Found)| {
            let mut found = good();
            change(&mut found);
            (found.update(Octoscode).err(), found.update(Octos).err())
        };
        let both = |why| (Some(why), Some(why));
        assert_eq!(with(&|_| {}), (None, None));
        assert_eq!(
            with(&|found| (found.octoscode, found.octos) = (None, None)),
            both(Hold::Missing)
        );
        assert_eq!(
            with(&|found| found.unfinished = true),
            both(Hold::Unfinished)
        );
        assert_eq!(
            with(&|found| found.leftover = Some(Leftover::Unknown)),
            both(Hold::Unfinished)
        );
        // The home folder is another computer's.
        assert_eq!(
            with(&|found| found.machine = "aarch64".into()),
            both(Hold::Mismatch)
        );
        assert_eq!(
            with(&|found| found.system = "Darwin".into()),
            both(Hold::Platform)
        );
        // Ubuntu 22.04 runs the newer Octoscode, and not the newer Octos.
        assert_eq!(
            with(&|found| found.glibc = Some((2, 35))),
            (None, Some(Hold::Glibc))
        );
        assert_eq!(with(&|found| found.glibc = None), both(Hold::Glibc));
        // The program does not say what its record says, or says nothing.
        let version = |version: Option<Version>| {
            with(&|found| found.octoscode.as_mut().unwrap().version = version.clone()).0
        };
        assert_eq!(version(None), Some(Hold::Unverified));
        assert_eq!(version(Some(Version::new(0, 2, 0))), Some(Hold::Mismatch));
        // The Octos that is there comes first, whoever has to update it.
        let mut old = good();
        let octos = old.octos.as_mut().unwrap();
        (octos.owner, octos.version) = (Owner::External, Some(Version::new(1, 0, 9)));
        assert_eq!(old.update(Octoscode), Err(Hold::OldOctos));
        assert_eq!(old.update(Octos), Err(Hold::External));
    }

    /// A review goes by the check before it. The search it starts with has to find the same.
    #[test]
    fn a_check_counts_while_the_same_is_found() {
        use Component::{Octos, Octoscode};
        let old = release(Octoscode, "0.3.0");
        let checked = found(Owner::Managed(ours(old)), Owner::External);
        let searched = |owner| {
            let mut again = found(owner, Owner::External);
            again.checked = false;
            for program in [&mut again.octoscode, &mut again.octos] {
                program.as_mut().unwrap().version = None;
            }
            again
        };
        let task = Task::Update(Octoscode);
        let again = searched(Owner::Recorded(ours(old)));
        assert_eq!(again.plan(task), None, "a search shows no versions");
        let confirmed = again.confirming(&checked).unwrap();
        assert_eq!(confirmed.plan(task), checked.plan(task));
        assert!(checked.plan(task).is_some() && checked.plan(Task::Update(Octos)).is_none());

        let newer = package(Octoscode, "x86_64").unwrap();
        let again_installed = Installed {
            id: id("nEw123"),
            ..ours(old)
        };
        for owner in [
            Owner::External,
            Owner::Unrecognized,
            Owner::Recorded(ours(newer)),
            Owner::Recorded(again_installed),
        ] {
            assert_eq!(searched(owner).confirming(&checked), None, "{owner:?}");
        }
        let mut moved = again.clone();
        moved.octos.as_mut().unwrap().path = "/usr/bin/octos".into();
        assert_eq!(moved.confirming(&checked), None);
        // What the search says of anything else is what counts.
        let mut busy = again;
        busy.unfinished = true;
        assert_eq!(busy.confirming(&checked).unwrap().plan(task), None);
    }

    /// Nothing waits any more once what a script was for is not there any more, whatever did it.
    #[test]
    fn waiting_ends_with_what_is_found() {
        let (from, to) = (
            release(Component::Octoscode, "0.3.0"),
            package(Component::Octoscode, "x86_64").unwrap(),
        );
        let update = Update {
            from: ours(from),
            to,
        };
        let interrupted = Interrupted {
            change: Change::Update(update),
            step: Step::BackedUp,
            id: id("tRans1"),
        };
        let before = found(Owner::Recorded(ours(from)), Owner::External);
        let after = found(Owner::Recorded(ours(to)), Owner::External);
        let mut half = after.clone();
        half.leftover = Some(Leftover::Known(interrupted));
        let plan = Plan::Change(Change::Update(update));
        assert!(!plan.settled(&before) && !plan.settled(&half) && plan.settled(&after));
        let recovery = half.plan(Task::Recover).unwrap();
        assert_eq!(recovery, Plan::Recover(interrupted));
        assert!(!recovery.settled(&half) && recovery.settled(&before));
        half.leftover = Some(Leftover::Unknown);
        assert_eq!(half.plan(Task::Recover), None);

        // The same version installed again, and the same change begun again, are others.
        let next = |release| {
            Owner::Recorded(Installed {
                id: id("nEw123"),
                ..ours(release)
            })
        };
        assert!(plan.settled(&found(next(from), Owner::External)));
        let removal = Plan::Change(Change::Removal(ours(from)));
        assert!(removal.settled(&found(next(from), Owner::External)));
        for step in [Step::Prepared, Step::Committed] {
            half.leftover = Some(Leftover::Known(Interrupted {
                step,
                ..interrupted
            }));
            assert!(!recovery.settled(&half), "the same one, further on");
        }
        half.leftover = Some(Leftover::Known(Interrupted {
            id: id("oTher1"),
            ..interrupted
        }));
        assert!(recovery.settled(&half));

        // A copy that comes first in the `PATH` does not say that Arcnix's is gone.
        let mut other = found(Owner::External, Owner::External);
        assert!(removal.settled(&other) && !removal.settled(&before));
        other.recorded = true;
        assert!(!removal.settled(&other));
        other.recorded = false;
        other.blocked = true;
        assert!(!removal.settled(&other), "its records can't be read");
    }

    /// Only an Octoscode that Arcnix installed and that is still that, whoever's Octos is. It needs
    /// no version: one that does not start can be removed.
    #[test]
    fn only_arcnixs_own_octoscode_can_be_removed() {
        let ours = ours(package(Component::Octoscode, "x86_64").unwrap());
        let server = package(Component::Octos, "x86_64").unwrap();
        let server = Installed {
            release: server,
            ..ours
        };
        for octos in [Owner::Managed(server), Owner::External, Owner::Mismatch] {
            let mut found = found(Owner::Managed(ours), octos);
            assert_eq!(found.removal(), Ok(ours));
            let plan = found.plan(Task::Remove).unwrap();
            assert_eq!(plan, Plan::Change(Change::Removal(ours)));
            found.octoscode.as_mut().unwrap().version = None;
            assert_eq!(found.removal(), Ok(ours));
            for leftover in [false, true] {
                let mut busy = found.clone();
                busy.unfinished = !leftover;
                busy.leftover = leftover.then_some(Leftover::Unknown);
                assert_eq!(busy.removal(), Err(Hold::Unfinished));
                assert_eq!(busy.plan(Task::Remove), None);
            }
        }
        for (owner, why) in [
            (Owner::External, Hold::External),
            (Owner::Recorded(ours), Hold::Unverified),
            (Owner::Mismatch, Hold::Mismatch),
            (Owner::Elsewhere, Hold::Elsewhere),
            (Owner::Unrecognized, Hold::Unrecognized),
        ] {
            let found = found(owner, Owner::Managed(server));
            assert_eq!(found.removal(), Err(why));
            assert_eq!(found.plan(Task::Remove), None);
        }
        let mut none = found(Owner::External, Owner::Managed(server));
        none.octoscode = None;
        assert_eq!(none.removal(), Err(Hold::Missing));
    }

    #[test]
    fn a_copy_of_someone_elses_is_compared_and_not_changed() {
        let mut other = found(Owner::External, Owner::External);
        let compared = |found: &Found| found.compared(Component::Octoscode);
        assert_eq!(compared(&other), Some(("0.3.1", Ordering::Less)));
        other.octoscode.as_mut().unwrap().version = Some(Version::new(0, 3, 0));
        assert_eq!(compared(&other), Some(("0.3.1", Ordering::Greater)));
        assert_eq!(other.update(Component::Octoscode), Err(Hold::External));
        other.octoscode.as_mut().unwrap().version = None;
        assert_eq!(compared(&other), None);
    }

    /// The packages of two made-up versions, and what the scripts call.
    #[cfg(unix)]
    struct Bench {
        root: tempfile::TempDir,
        home: std::path::PathBuf,
        update: Update,
    }

    /// Everything in a home folder: each path, with what is in the file.
    #[cfg(unix)]
    type Tree = std::collections::BTreeMap<String, String>;

    #[cfg(unix)]
    fn write_tool(path: &std::path::Path, text: &str) {
        use std::os::unix::fs::PermissionsExt;
        let text = format!("#!/bin/sh\nPATH=/usr/bin:/bin:/sbin\n{text}\n");
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Stand-ins for the tools, the same for all benches: a new program is slow to start on macOS.
    /// Those that change something then run the bench's own `also`. macOS lacks some of them, and
    /// some of their options.
    #[cfg(unix)]
    fn tools() -> &'static std::path::Path {
        static TOOLS: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
        let folder = TOOLS.get_or_init(|| {
            let folder = tempfile::tempdir().unwrap();
            let tool = |name: &str, text: &str| write_tool(&folder.path().join(name), text);
            let mac = cfg!(target_os = "macos");
            let link = if mac {
                "[ ! -d \"$3\" ] && /bin/ln \"$2\" \"$3\""
            } else {
                "ln \"$@\""
            };
            let rename = if mac {
                "if [ \"$1\" = -T ]; then for to; do :; done; [ ! -d \"$to\" ] || exit 1; shift; fi; /bin/mv \"$@\""
            } else {
                "mv \"$@\""
            };
            // It stops after the first file of that name, with another option there.
            let unpack = if mac {
                "[ \"$3\" = --occurrence=1 ] && tar \"$1\" \"$2\" -q \"$4\""
            } else {
                "tar \"$@\""
            };
            let download = "for from; do :; done\ncat \"$BENCH/archives/${from##*/}\"";
            for (name, real) in [
                ("ln", link),
                ("mv", rename),
                ("rm", "rm \"$@\""),
                ("rmdir", "rmdir \"$@\""),
                ("mkdir", "mkdir \"$@\""),
                ("cp", "cp \"$@\""),
                ("chmod", "chmod \"$@\""),
                ("mktemp", "mktemp \"$@\""),
                ("tar", unpack),
                ("sync", ":"),
                ("curl", download),
            ] {
                tool(
                    name,
                    &format!("{real}; status=$?\n. \"$BENCH/also\"\nexit $status"),
                );
            }
            if mac {
                tool("xz", "exit 0");
                tool(
                    "flock",
                    "perl -e 'exit(syscall(131, $ARGV[1] + 0, 6) ? 1 : 0)' -- \"$@\"",
                );
                // Newer ones have it, and that is much faster.
                let real = std::path::Path::new("/sbin/sha256sum");
                if real.exists() {
                    std::os::unix::fs::symlink(real, folder.path().join("sha256sum")).unwrap();
                } else {
                    tool("sha256sum", "exec shasum -a 256 \"$@\"");
                }
            }
            tool("df", "echo Filesystem; echo 'disk 9 9 900000 1% /'");
            folder
        });
        folder.path()
    }

    #[cfg(unix)]
    impl Bench {
        /// An account with the first version, as Arcnix installed it.
        fn new(component: Component) -> Self {
            let root = tempfile::tempdir().unwrap();
            let home = root.path().join("home of a");
            for folder in ["home of a", "tools", "proc/self", "archives"] {
                std::fs::create_dir_all(root.path().join(folder)).unwrap();
            }
            std::fs::write(root.path().join("proc/self/exe"), "").unwrap();
            let files = |version: &str| -> Vec<(&'static str, String)> {
                let name = component.name();
                let mut files = vec![(
                    name,
                    format!("#!/bin/sh\necho \"{name} {version} (x)\"\nexit 0\n"),
                )];
                if component == Component::Octos {
                    files.push(("clock", format!("clock {version}")));
                    files.push(("model_catalog.json", "the same in both".into()));
                    let own = if version == "9.0.0" { "gone" } else { "added" };
                    files.push((own, "of one version only".into()));
                }
                files
            };
            std::fs::write(root.path().join("also"), "").unwrap();
            let bench = |update| Self { root, home, update };
            let release = |version, archive: String, files: &[(&'static str, String)]| {
                let digests: Vec<(&'static str, &'static str)> = files
                    .iter()
                    .map(|(name, text)| (*name, &*hash(text.as_bytes()).leak()))
                    .collect();
                &*Box::leak(Box::new(Release {
                    component,
                    version,
                    machine: "x86_64",
                    archive: archive.leak(),
                    files: digests.leak(),
                }))
            };
            let (old, new) = (files("9.0.0"), files("9.1.0"));
            let from = release("9.0.0", String::new(), &old);
            let mut bench = bench(Update {
                from: ours(from),
                to: from,
            });
            let archive = bench.pack(component, &new);
            bench.update.to = release("9.1.0", archive, &new);
            for (name, text) in &old {
                bench.put(&format!("{}/{name}", component.folder()), text);
            }
            let (_, uid) = bench.shell("id -u");
            let record = from.record().replace("$install_id", "aB3xyz");
            bench.put(&bench.record(), &record.replace("$(id -u)", uid.trim()));
            // What must never change.
            bench.put(".octos/profiles/mine.json", "a key");
            bench.put(".octos/bin/mine", "a program of mine");
            bench.put("project/main.rs", "code");
            bench.shell("chmod -R go= \"$HOME\"; chmod 700 \"$HOME\"/.*/bin/*");
            bench
        }

        /// The archive a download gives, and its digest.
        fn pack(&self, component: Component, files: &[(&str, String)]) -> String {
            use std::os::unix::fs::PermissionsExt;
            let target = records::target("x86_64");
            let (folder, options, name) = match component {
                Component::Octoscode => (
                    format!("octoscode-{target}"),
                    "-cJf",
                    format!("octoscode-{target}.tar.xz"),
                ),
                Component::Octos => (
                    "bundle".into(),
                    "-czf",
                    format!("octos-bundle-{target}.tar.gz"),
                ),
            };
            let made = self.root.path().join("made");
            std::fs::create_dir_all(made.join(&folder)).unwrap();
            for (name, text) in files {
                let path = made.join(&folder).join(name);
                std::fs::write(&path, text).unwrap();
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            let archive = self.root.path().join("archives").join(name);
            let (base, inner) = match component {
                Component::Octoscode => (made, vec![&*folder]),
                Component::Octos => (
                    made.join(folder),
                    files.iter().map(|(name, _)| *name).collect(),
                ),
            };
            let status = std::process::Command::new("tar")
                .arg(options)
                .arg(&archive)
                .arg("-C")
                .arg(base)
                .args(inner)
                .env("COPYFILE_DISABLE", "1")
                .status();
            assert!(status.unwrap().success());
            hash(&std::fs::read(archive).unwrap())
        }

        /// What the stand-ins of [`tools`] do right after they changed something.
        fn tools(&self, also: &str) {
            std::fs::write(self.root.path().join("also"), also).unwrap();
            // Nothing in place of them any more.
            let own = self.root.path().join("tools");
            std::fs::remove_dir_all(&own).unwrap();
            std::fs::create_dir(own).unwrap();
        }
        /// One that is in place of the usual one.
        fn tool(&self, name: &str, text: &str) {
            write_tool(&self.root.path().join("tools").join(name), text);
        }
        /// `then` runs right after the tools' `count`-th change: 1 is the first.
        fn after(&self, count: usize, then: &str) {
            let root = self.root.path().display();
            std::fs::write(self.root.path().join("count"), "0\n").unwrap();
            self.tools(&format!(
                "read n < '{root}/count'; n=$((n + 1)); echo $n > '{root}/count'\nif [ $n -eq {count} ]; then {then}\nfi"
            ));
        }
        fn kill_after(&self, count: usize) {
            let root = self.root.path().display();
            self.after(count, &format!("kill -9 \"$(cat '{root}/pid')\""));
        }
        fn changes(&self) -> usize {
            let count = std::fs::read_to_string(self.root.path().join("count"));
            count.unwrap().trim().parse().unwrap()
        }

        fn shell(&self, command: &str) -> (Option<i32>, String) {
            let own = self.root.path().join("tools");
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
                .env("BENCH", self.root.path())
                .env(
                    "PATH",
                    format!("{}:{}:/usr/bin:/bin", own.display(), tools().display()),
                )
                .output()
                .unwrap();
            let said = [output.stdout, output.stderr].concat();
            (output.status.code(), String::from_utf8(said).unwrap())
        }
        /// Runs a script as on a server where only the programs in this bench's `proc` run.
        fn run(&self, script: &str) -> (Option<i32>, String) {
            let root = self.root.path().display();
            let proc = format!("{root}/proc");
            assert!(!proc.contains(' '));
            self.shell(&format!(
                "echo $$ > '{root}/pid'\n{}",
                script.replace("/proc/", &format!("{proc}/"))
            ))
        }
        fn update(&self) -> (Option<i32>, String) {
            self.run(&Change::Update(self.update).script())
        }
        fn removal(&self) -> Change {
            Change::Removal(self.update.from)
        }
        fn remove(&self) -> (Option<i32>, String) {
            self.run(&self.removal().script())
        }
        fn recover(&self, change: Change) -> (Option<i32>, String) {
            self.run(&self.recovery(change))
        }

        fn record(&self) -> String {
            self.store(&format!(
                "{}.json",
                self.update.from.release.component.name()
            ))
        }
        /// The recovery of the change that is there now, as a review of it shows it.
        fn recovery(&self, change: Change) -> String {
            if !self.there(&self.store("transaction.json")) {
                return recovery(change);
            }
            // Its made-up versions are none that a search knows.
            let journal = self.read(&self.store("transaction.json"));
            let journal: Journal = serde_json::from_str(&journal).unwrap();
            assert_eq!(id(&journal.installed), change.installed().id);
            let (step, id) = (journal.step, id(&journal.install_id));
            Interrupted { change, step, id }.script()
        }
        fn store(&self, name: &str) -> String {
            format!("{}/{name}", records::FOLDER)
        }
        fn program(&self, name: &str) -> String {
            format!("{}/{name}", self.update.from.release.component.folder())
        }
        fn there(&self, path: &str) -> bool {
            self.home.join(path).symlink_metadata().is_ok()
        }
        fn put(&self, path: &str, text: &str) {
            let path = self.home.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.home.join(path)).unwrap()
        }
        fn tree(&self) -> Tree {
            let (_, said) = self.shell("cd \"$HOME\" && find . -mindepth 1");
            said.lines()
                .map(|path| {
                    let text = std::fs::read_to_string(self.home.join(path));
                    (path.to_owned(), text.unwrap_or_else(|_| "folder".into()))
                })
                .collect()
        }
        /// The account after the update, going by `before`.
        fn updated(&self, before: &Tree) -> Tree {
            let mut tree = before.clone();
            let folder = self.update.from.release.component.folder();
            for (name, _) in self.update.from.release.files {
                tree.remove(&format!("./{folder}/{name}"));
            }
            for (name, _) in self.update.to.files {
                let path = format!("./{folder}/{name}");
                let text = self.tree().remove(&path).unwrap_or_default();
                tree.insert(path, text);
            }
            let record = format!("./{}", self.record());
            let text = self.tree().remove(&record).unwrap();
            tree.insert(record, text);
            tree
        }
        /// Whether the change is made, whole, and nothing else is different.
        fn is_changed(&self, change: Change, before: &Tree) -> bool {
            match change {
                Change::Update(_) => self.is_updated(before),
                Change::Removal(_) => self.tree() == self.removed(before),
            }
        }
        /// The account without the program and its record.
        fn removed(&self, before: &Tree) -> Tree {
            let mut tree = before.clone();
            for (name, _) in self.update.from.release.files {
                assert!(tree.remove(&format!("./{}", self.program(name))).is_some());
            }
            assert!(tree.remove(&format!("./{}", self.record())).is_some());
            tree
        }
        /// Whether the new version is there, whole and with its record, and nothing else changed.
        fn is_updated(&self, before: &Tree) -> bool {
            let whole = self.update.to.files.iter().all(|(name, sha256)| {
                let file = std::fs::read(self.home.join(self.program(name)));
                file.is_ok_and(|file| hash(&file) == *sha256)
            });
            let record = std::fs::read_to_string(self.home.join(self.record()));
            whole
                && record.is_ok_and(|text| text.contains("\"9.1.0\""))
                && self.tree() == self.updated(before)
        }
    }

    #[cfg(unix)]
    fn review_pause(bench: &Bench, change: Change, step: &str) {
        bench.tools(&format!(
            r#"if grep -q '"step": "{step}"' "$HOME/{}/transaction.json" 2>/dev/null; then
    kill -9 "$(cat "$BENCH/pid")"
fi"#,
            records::FOLDER
        ));
        let (status, said) = bench.run(&change.script());
        assert_eq!(status, None, "fixture did not pause: {said}");
        bench.tools("");
        assert!(bench.read(&bench.store("transaction.json")).contains(step));
    }

    fn recovery(change: Change) -> String {
        let step = Step::Prepared;
        let id = id("tRans1");
        Interrupted { change, step, id }.script()
    }

    #[test]
    fn the_scripts_are_whole_and_modest() {
        for from in &super::super::octoscode_earlier::RELEASES {
            let to = package(from.component, from.machine).unwrap();
            let update = Change::Update(Update {
                from: ours(from),
                to,
            });
            let removal = Change::Removal(ours(from));
            for script in [
                update.script(),
                recovery(update),
                removal.script(),
                recovery(removal),
            ] {
                for (start, _) in script.match_indices('{') {
                    let rest = &script[start + 1..];
                    let name = rest.split('}').next().unwrap();
                    // `find` has an empty pair for what it finds.
                    let filled = name.is_empty()
                        || script[..start].ends_with('$')
                        || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
                    assert!(filled, "{name}");
                }
                let code: String = script
                    .lines()
                    .filter(|line| !line.starts_with('#'))
                    .collect();
                for word in [
                    "sudo",
                    "systemctl",
                    "profile",
                    "KEY",
                    "nohup",
                    "eval",
                    "kill",
                ] {
                    assert!(!code.contains(word), "{word}");
                }
                assert!(script.contains(&from.record_digest()));
            }
            let script = update.script();
            let addresses: Vec<&str> = script
                .split_whitespace()
                .filter(|word| word.contains("://"))
                .collect();
            assert_eq!(addresses.len(), 1);
            assert!(addresses[0].starts_with("address=https://github.com/octos-org/octos"));
            assert!(addresses[0].contains(to.version) && addresses[0].contains(to.machine));
            assert!(script.contains(to.archive));
            // No tool of these opens a file by its name to write into it.
            assert!(!script.contains("--overwrite") && !script.contains(" -C \""));
            assert_eq!(script.matches(" >&8 ").count(), 3);
            assert!(!recovery(update).contains("://"), "nothing is downloaded");
            for script in [removal.script(), recovery(removal)] {
                for word in ["://", "curl", "tar ", "Downloading"] {
                    assert!(!script.contains(word), "{word}");
                }
            }
        }
    }

    /// The journal counts only if this version of Arcnix writes it, word for word.
    #[test]
    fn only_a_journal_of_arcnixs_own_is_known() {
        let from = &super::super::octoscode_earlier::RELEASES[1];
        let to = package(from.component, from.machine).unwrap();
        let update = Change::Update(Update {
            from: ours(from),
            to,
        });
        let journal = |change: Change, step: &str| {
            let text = change.entry().replace("$install_id", "tRans1");
            text.replace("$(id -u)", "1000").replace("$1", step)
        };
        for (text, step) in [
            ("prepared", Step::Prepared),
            ("backed-up", Step::BackedUp),
            ("in-place", Step::InPlace),
            ("committed", Step::Committed),
        ] {
            for change in [update, Change::Removal(ours(from))] {
                let journal = journal(change, text).replace('\n', "");
                let read = Leftover::read(&journal, Some(1000));
                let id = id("tRans1");
                assert_eq!(read, Leftover::Known(Interrupted { change, step, id }));
            }
        }
        let good = journal(update, "in-place");
        let removal = journal(Change::Removal(ours(from)), "in-place");
        let server = &super::super::octoscode_earlier::RELEASES[3];
        assert_eq!(server.component, Component::Octos);
        for (uid, text) in [
            (Some(1001), good.clone()),
            (None, good.clone()),
            (Some(1000), String::new()),
            (Some(1000), good[..good.len() / 2].to_owned()),
            (Some(1000), good.replace("in-place", "done")),
            (Some(1000), good.replace("\"schema\": 1", "\"schema\": 2")),
            (Some(1000), good.replace("\"update\"", "\"replace\"")),
            (Some(1000), good.replace("\"update\"", "\"remove\"")),
            (Some(1000), removal.replace("\"remove\"", "\"update\"")),
            (Some(1000), removal.replace(from.version, "0.9.9")),
            (
                Some(1000),
                journal(Change::Removal(ours(server)), "in-place"),
            ),
            (Some(1000), good.replace(to.version, "0.9.9")),
            (Some(1000), good.replace("aarch64", "riscv64")),
            (Some(1000), good.replace("aB3xyz", "")),
            (Some(1000), good.replace("aB3xyz", "$(id)")),
            (Some(1000), good.replace("tRans1", "")),
            (Some(1000), good.replace("tRans1", "a b")),
            (
                Some(1000),
                good.replace("\"schema\"", "\"run\": \"x\", \"schema\""),
            ),
        ] {
            assert_eq!(Leftover::read(&text, uid), Leftover::Unknown, "{text}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_update_replaces_only_its_own_files() {
        for component in Component::ALL {
            let bench = Bench::new(component);
            let before = bench.tree();
            let (code, said) = bench.update();
            assert_eq!(code, Some(0), "{said}");
            assert!(
                said.contains("9.0.0 to ") && said.contains("9.1.0."),
                "{said}"
            );
            assert!(bench.is_updated(&before), "{:?}", bench.tree());
            let (_, open) = bench.shell("find \"$HOME/.arcnix\" ! -perm 700 ! -perm 600");
            assert_eq!(open, "", "only this account can read the records");
            // The same script once more finds another version, and changes nothing.
            let after = bench.tree();
            let (code, said) = bench.update();
            assert_eq!(code, Some(1));
            assert!(said.contains("is not the record of"), "{said}");
            assert_eq!(bench.tree(), after);
        }
    }

    /// Whatever is not as the person read it stops the update before anything is downloaded, and
    /// before anything is changed if it comes up during the download.
    #[cfg(unix)]
    #[test]
    fn what_is_not_as_expected_stops_it() {
        let cases: &[(&str, &str)] = &[
            (
                "echo mine > \"$HOME/.octos/bin/clock\"",
                "clock is not the file",
            ),
            ("rm \"$HOME/.octos/bin/clock\"", "clock is not the file"),
            (
                "mv \"$HOME/.octos/bin/clock\" \"$HOME/c\"; ln -s \"$HOME/c\" \"$HOME/.octos/bin/clock\"",
                "clock is not the file",
            ),
            (
                "echo mine > \"$HOME/.octos/bin/added\"",
                "added is already there",
            ),
            (
                "ln -s nowhere \"$HOME/.octos/bin/added\"",
                "added is already there",
            ),
            ("echo >> \"$store/octos.json\"", "is not the record"),
            ("rm \"$store/octos.json\"", "is not the record"),
            (
                "sed 's/9.0.0/9.0.1/' \"$store/octos.json\" > \"$HOME/r\"; mv \"$HOME/r\" \"$store/octos.json\"",
                "is not the record",
            ),
            (
                "mv \"$HOME/.arcnix\" \"$HOME/a\"; ln -s a \"$HOME/.arcnix\"",
                "is a link",
            ),
            (
                "mkdir \"$proc/77\"; ln -s \"$HOME/.octos/bin/octos\" \"$proc/77/exe\"",
                "octos is running (process 77)",
            ),
        ];
        std::thread::scope(|scope| {
            for (case, why) in cases {
                scope.spawn(move || {
                    for meanwhile in [false, true] {
                        let bench = Bench::new(Component::Octos);
                        let vars = format!(
                            "PATH=/usr/bin:/bin; store=\"$HOME/{}\"; proc='{}/proc'; {case}",
                            records::FOLDER,
                            bench.root.path().display()
                        );
                        if meanwhile {
                            // While it unpacks. Its own file is only swapped, never written into.
                            let tar = format!("'{}/tar' \"$@\"", tools().display());
                            bench.tool("tar", &format!("{tar}; status=$?; [ \"$4\" != octos ] || ({vars}) >&2\nexit $status"));
                        } else {
                            bench.shell(&vars);
                        }
                        let before = bench.tree();
                        let (code, said) = bench.update();
                        assert_eq!(code, Some(1), "{case}: {said}");
                        assert!(said.contains(why), "{case}: {said}");
                        assert_eq!(said.contains("Downloading"), meanwhile, "{said}");
                        if meanwhile {
                            // What the case itself did stays, and nothing of the update does. Only
                            // through a link nothing is cleared: it may lead to someone else's.
                            let left = bench.tree();
                            let own = |path: &String| {
                                path.contains("/change")
                                    || path.contains("transaction")
                                    || path.contains("/lock")
                            };
                            let link = *why == "is a link";
                            assert_eq!(left.keys().any(own), link, "{case}: {left:?}");
                            assert!(bench.read(".octos/bin/octos").contains("9.0.0"));
                        } else {
                            assert_eq!(bench.tree(), before, "{case}");
                        }
                    }
                });
            }
        });
    }

    #[cfg(unix)]
    #[test]
    fn a_removal_takes_only_its_own_files() {
        let bench = Bench::new(Component::Octoscode);
        // Arcnix's Octos, and what the account has beside the program.
        bench.put(".octos/bin/octos", "a server");
        bench.put(&bench.store("octos.json"), "its record");
        bench.put(".local/bin/other", "mine");
        bench.put(".octoscode/config.json", "settings");
        let before = bench.tree();
        let (code, said) = bench.remove();
        assert_eq!(code, Some(0), "{said}");
        assert!(said.contains("Removed Octoscode 9.0.0."), "{said}");
        assert!(!said.contains("Downloading"), "{said}");
        let after = bench.tree();
        assert_eq!(after, bench.removed(&before));
        // Once more, it finds nothing of Arcnix's. A copy someone else puts there stays.
        for theirs in [false, true] {
            if theirs {
                let there = bench.read(".octos/bin/mine");
                bench.put(".local/bin/octoscode", &there);
            }
            let before = bench.tree();
            let (code, said) = bench.remove();
            assert_eq!(code, Some(1), "{said}");
            assert!(said.contains("is not the record of"), "{said}");
            assert_eq!(bench.tree(), before);
        }
    }

    /// Whatever is not as the person read it stops the removal too, first of all and right before
    /// anything is moved.
    #[cfg(unix)]
    #[test]
    fn a_removal_of_something_else_is_refused() {
        for (case, why) in [
            ("echo mine > \"$program\"", "octoscode is not the file"),
            ("rm \"$program\"", "octoscode is not the file"),
            (
                "mv \"$program\" \"$HOME/c\"; ln -s \"$HOME/c\" \"$program\"",
                "octoscode is not the file",
            ),
            ("echo >> \"$store/octoscode.json\"", "is not the record"),
            ("rm \"$store/octoscode.json\"", "is not the record"),
            (
                "mv \"$HOME/.arcnix\" \"$HOME/a\"; ln -s a \"$HOME/.arcnix\"",
                "is a link",
            ),
            (
                "mkdir \"$proc/77\"; ln -s \"$program\" \"$proc/77/exe\"",
                "octoscode is running (process 77)",
            ),
        ] {
            for meanwhile in [false, true] {
                let bench = Bench::new(Component::Octoscode);
                let vars = format!(
                    "PATH=/usr/bin:/bin; store=\"$HOME/{}\"; proc='{}/proc'; program=\"$HOME/.local/bin/octoscode\"; {case}",
                    records::FOLDER,
                    bench.root.path().display()
                );
                if meanwhile {
                    // Right after its own folder is made.
                    bench.tools(&format!(
                        "case \"$*\" in */change/seen*/change/out) ({vars});; esac"
                    ));
                } else {
                    bench.shell(&vars);
                }
                let before = bench.tree();
                let (code, said) = bench.remove();
                assert!(code == Some(1) && said.contains(why), "{case}: {said}");
                assert!(said.contains("Not removed"), "{said}");
                let left = bench.tree();
                if meanwhile {
                    let own = |path: &String| {
                        ["/change", "transaction", "/lock"]
                            .iter()
                            .any(|name| path.contains(name))
                    };
                    // Through a link nothing is cleared: it may lead to someone else's.
                    let link = why == "is a link";
                    assert_eq!(left.keys().any(own), link, "{case}: {left:?}");
                } else {
                    assert_eq!(left, before, "{case}");
                }
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_download_that_goes_wrong_changes_nothing() {
        let bench = Bench::new(Component::Octoscode);
        let before = bench.tree();
        for (tool, text, code, why) in [
            ("curl", "exit 22", 1, "the download did not finish"),
            ("curl", "echo x", 1, "not the expected file"),
            (
                "df",
                "echo Filesystem; echo 'disk 9 9 99999 1% /'",
                1,
                "100001 KiB of free space is needed",
            ),
            ("curl", "kill -TERM $PPID", 143, "Downloading"),
            ("curl", "kill -HUP $PPID; exit 1", 129, "Downloading"),
        ] {
            bench.tools("");
            bench.tool(tool, text);
            let (status, said) = bench.update();
            assert_eq!(status, Some(code), "{said}");
            assert!(said.contains(why), "{said}");
            assert_eq!(bench.tree(), before, "{why}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_update_of_octoscode_can_be_cut_off_anywhere() {
        it_can_be_cut_off_anywhere_and_is_recovered(Component::Octoscode, false);
    }

    #[cfg(unix)]
    #[test]
    fn an_update_of_octos_can_be_cut_off_anywhere() {
        it_can_be_cut_off_anywhere_and_is_recovered(Component::Octos, false);
    }

    #[cfg(unix)]
    #[test]
    fn a_removal_can_be_cut_off_anywhere() {
        it_can_be_cut_off_anywhere_and_is_recovered(Component::Octoscode, true);
    }

    /// Cut off after each of its changes, one after the other, as by `kill -9`. The recovery then
    /// always ends with the old version or the new one, whole, and nothing else is different.
    #[cfg(unix)]
    fn it_can_be_cut_off_anywhere_and_is_recovered(component: Component, removal: bool) {
        let whole = Bench::new(component);
        whole.after(0, ":");
        let (code, said) = if removal {
            whole.remove()
        } else {
            whole.update()
        };
        assert_eq!(code, Some(0), "{said}");
        let changes = whole.changes();
        assert!(changes > 20, "{changes}");
        let next = std::sync::atomic::AtomicUsize::new(1);
        let ends = std::sync::Mutex::new([0; 3]);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    loop {
                        let count = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if count > changes {
                            break;
                        }
                        let end = cut_off(component, removal, count);
                        ends.lock().unwrap()[end] += 1;
                    }
                });
            }
        });
        // Before the journal, undone, done.
        let ends = ends.into_inner().unwrap();
        assert!(ends[0] <= 4 && ends[1] > 10 && ends[2] > 3, "{ends:?}");
    }

    #[cfg(unix)]
    fn cut_off(component: Component, removal: bool, count: usize) -> usize {
        let bench = Bench::new(component);
        let change = if removal {
            bench.removal()
        } else {
            Change::Update(bench.update)
        };
        let before = bench.tree();
        bench.kill_after(count);
        let (code, said) = bench.run(&change.script());
        assert_eq!(code, None, "{count}: {said}");
        let journal = bench.store("transaction.json");
        if !bench.there(&journal) {
            // Its first or last moment: at most the lock is left, as by an installation.
            let mut left = bench.tree();
            left.retain(|path, _| !path.ends_with("/lock") && !path.contains("/.transaction."));
            let done = left != before;
            assert!(
                !done
                    || bench.is_changed(change, &{
                        let mut before = before.clone();
                        before.extend(
                            bench
                                .tree()
                                .into_iter()
                                .filter(|(path, _)| path.ends_with("/lock")),
                        );
                        before
                    }),
                "{count}: {left:?}"
            );
            return if done { 2 } else { 0 };
        }
        // Nothing else goes on from here: neither another change nor an installation.
        bench.tools("");
        let state = bench.tree();
        for (code, said) in [bench.update(), bench.remove()] {
            assert!(
                code == Some(1) && said.contains("was not finished"),
                "{count}: {said}"
            );
            assert_eq!(bench.tree(), state, "{count}");
        }

        // The recovery is cut off as well, a little later each time, until it comes through.
        let mut cut = 1;
        loop {
            bench.kill_after(cut);
            let (code, said) = bench.recover(change);
            match code {
                None => assert!(cut < 60, "{count}: {said}"),
                Some(0) => break,
                Some(_) if !bench.there(&journal) => break,
                _ => panic!("{count}, {cut}: {said}"),
            }
            cut += 1;
        }
        let mut left = bench.tree();
        left.retain(|path, _| !path.ends_with("/lock"));
        if left == before {
            return 1;
        }
        let lock = bench.home.join(bench.store("lock"));
        let _ = std::fs::remove_dir(lock);
        assert!(bench.is_changed(change, &before), "{count}: {left:?}");
        2
    }

    /// The program is replaced or removed while the update moves things: what someone else put
    /// there stays, and what was there before is kept until that is sorted out.
    #[cfg(unix)]
    #[test]
    fn what_someone_else_puts_there_meanwhile_is_kept() {
        let bench = Bench::new(Component::Octos);
        let before = bench.tree();
        // As the first new file is about to be linked, another one is there.
        let clock = "\"$HOME/.octos/bin/clock\"";
        bench.tools(&format!(
            "case \"$*\" in *' '*/change/out/octos) echo theirs > \"$HOME/t\"; mv -f \"$HOME/t\" {clock};; esac"
        ));
        let (code, said) = bench.update();
        assert_eq!(code, Some(1), "{said}");
        assert!(said.contains("clock was changed meanwhile"), "{said}");
        assert!(said.contains("Not everything could be put back"), "{said}");
        assert_eq!(bench.read(".octos/bin/clock"), "theirs\n");
        assert!(bench.read(".octos/bin/octos").contains("9.0.0"), "put back");
        assert_eq!(bench.read(&bench.store("change/old/clock")), "clock 9.0.0");
        let kept = bench.tree();
        bench.tools("");
        let change = Change::Update(bench.update);
        let (code, said) = bench.recover(change);
        assert!(
            code == Some(1) && said.contains(".octos/bin/clock\n"),
            "{said}"
        );
        assert_eq!(bench.tree(), kept, "the same again, and nothing lost");
        // Moved elsewhere, the rest comes back.
        std::fs::rename(
            bench.home.join(".octos/bin/clock"),
            bench.home.join("theirs"),
        )
        .unwrap();
        let (code, said) = bench.recover(change);
        assert_eq!(code, Some(0), "{said}");
        let mut after = bench.tree();
        assert_eq!(after.remove("./theirs").as_deref(), Some("theirs\n"));
        assert_eq!(after, before);
    }

    /// So while it removes. A copy that appears once Arcnix's is moved away is not Arcnix's, and
    /// one that takes its place just before is not removed.
    #[cfg(unix)]
    #[test]
    fn a_removal_keeps_what_someone_else_puts_there() {
        let program = "\"$HOME/.local/bin/octoscode\"";
        let put = format!("echo theirs > \"$HOME/t\"; mv -f \"$HOME/t\" {program}");
        let bench = Bench::new(Component::Octoscode);
        let before = bench.tree();
        bench.tools(&format!(
            "case \"$*\" in *' '*/change/out/octoscode) {put};; esac"
        ));
        let (code, said) = bench.remove();
        assert_eq!(code, Some(0), "{said}");
        let mut after = bench.tree();
        let theirs = after.remove("./.local/bin/octoscode");
        assert_eq!(theirs.as_deref(), Some("theirs\n"));
        assert_eq!(after, bench.removed(&before));

        let bench = Bench::new(Component::Octoscode);
        bench.tools(&format!(
            "case \"$*\" in *' '*/change/old/octoscode) {put};; esac"
        ));
        let (code, said) = bench.remove();
        assert_eq!(code, Some(1), "{said}");
        assert_eq!(bench.read(".local/bin/octoscode"), "theirs\n");
        let kept = bench.store("change/old/octoscode");
        assert!(bench.read(&kept).contains("9.0.0"), "{said}");
        assert!(bench.there(&bench.record()) && said.contains("is not as it was"));
    }

    // The cases named m3_review_* come from the independent review of this module.
    #[cfg(unix)]
    #[test]
    fn m3_review_removal_stops_if_bin_is_now_a_link() {
        let b = Bench::new(Component::Octoscode);
        let script = b.removal().script();
        // This account has moved its bin folder and now uses a link to a shared tools folder.
        let bin = b.home.join(".local/bin");
        let shared = b.home.join("shared-tools");
        std::fs::rename(&bin, b.home.join("saved-bin")).unwrap();
        std::fs::create_dir(&shared).unwrap();
        std::fs::copy(b.home.join("saved-bin/octoscode"), shared.join("octoscode")).unwrap();
        std::os::unix::fs::symlink(&shared, &bin).unwrap();
        let before = b.tree();
        let (code, said) = b.run(&script);
        assert!(
            shared.join("octoscode").exists(),
            "other copy removed: {said}"
        );
        assert_ne!(code, Some(0));
        assert_eq!(before, b.tree());
    }

    #[cfg(unix)]
    #[test]
    fn m3_review_removal_keeps_a_concurrent_in_place_edit() {
        let b = Bench::new(Component::Octoscode);
        b.tools(r#"case "$*" in *"/change/old.json") echo changed > "$HOME/.local/bin/octoscode";; esac"#);
        let (code, said) = b.remove();
        let program = b.program("octoscode");
        assert!(b.there(&program), "edited file was removed: {said}");
        assert_eq!(b.read(&program), "changed\n");
        assert_ne!(code, Some(0));
    }

    #[cfg(unix)]
    #[test]
    fn m3_review_recovery_keeps_edits_to_new_files() {
        let b = Bench::new(Component::Octoscode);
        let change = Change::Update(b.update);
        review_pause(&b, change, "in-place");
        let program = b.program("octoscode");
        assert!(b.read(&program).contains("9.1.0"));
        b.put(&program, "an edit after interruption");
        let (code, said) = b.recover(change);
        assert_eq!(b.read(&program), "an edit after interruption", "{said}");
        assert_ne!(code, Some(0));
        assert!(b.there(&b.store("transaction.json")));
    }

    /// Someone writes into one of the files while the change runs, wherever it is by then: the same
    /// file, with other contents. The change ends, and what was written is still there.
    #[cfg(unix)]
    #[test]
    fn what_is_written_into_a_file_meanwhile_is_kept() {
        // When, as the end of what a tool was called with, and where it is written to.
        let cases = [
            ("/change/old.json", "$app/clock"),
            ("/change/old.json", "$app/gone"),
            ("/change/old.json", "$app/octos"),
            ("/change/old.json", "$store/octos.json"),
            ("/change/out/octos", "$app/clock"),
            ("/change/out/clock", "$store/change/out/clock"),
            ("/change/out/octos", "$store/change/out/octos"),
            ("/change/out/octos", "$store/octos.json"),
            (".octos/bin/added", "$app/added"),
            (".octos/bin/added", "$app/clock"),
            (".octos/bin/octos", "$store/change/out/gone"),
            ("/change/out.json", "$store/change/out/clock"),
            ("/change/out.json", "$app/octos"),
            ("/octoscode/octos.json", "$store/octos.json"),
            ("/change/out.json", "$store/change/out.json"),
        ];
        std::thread::scope(|scope| {
            for (when, path) in cases {
                scope.spawn(move || {
                    let bench = Bench::new(Component::Octos);
                    bench.tools(&format!(
                        "app=\"$HOME/.octos/bin\"; store=\"$HOME/{}\"; case \"$*\" in *'{when}') if [ -f \"{path}\" ]; then echo edited > \"{path}\"; touch \"$BENCH/done\"; fi;; esac",
                        records::FOLDER
                    ));
                    let (code, said) = bench.update();
                    assert!(bench.root.path().join("done").exists(), "{when} {path}");
                    assert_eq!(code, Some(1), "{when} {path}: {said}");
                    let edits = |bench: &Bench| {
                        bench.tree().values().filter(|text| *text == "edited\n").count()
                    };
                    assert!(edits(&bench) > 0, "{when} {path}: {said}");
                    assert!(said.contains("Not everything could be put back"), "{said}");
                    assert!(bench.there(&bench.store("transaction.json")));
                    // A recovery does not lose it either.
                    bench.tools("");
                    let (code, said) = bench.recover(Change::Update(bench.update));
                    assert_eq!(code, Some(1), "{when} {path}: {said}");
                    assert!(edits(&bench) > 0, "{when} {path}: {said}");
                    // Nor is the version that was there: its copies are not the same files.
                    for (name, sha256) in bench.update.from.release.files {
                        let copy = bench.home.join(bench.store(&format!("change/old/{name}")));
                        assert_eq!(hash(&std::fs::read(copy).unwrap()), *sha256, "{name}");
                    }
                });
            }
        });
    }

    /// So with the new files, after an update was cut off.
    #[cfg(unix)]
    #[test]
    fn a_recovery_keeps_edits_to_each_new_file() {
        for path in ["octos", "clock", "added", "octos.json"] {
            let bench = Bench::new(Component::Octos);
            let change = Change::Update(bench.update);
            // The new record is there right before the last step is written.
            bench.tools(&format!(
                "case \"$*\" in *'{}') if [ -f \"$HOME/{}\" ]; then kill -9 \"$(cat \"$BENCH/pid\")\"; fi;; esac",
                bench.record(),
                bench.store("change/out.json"),
            ));
            let (code, said) = bench.update();
            assert_eq!(code, None, "{said}");
            bench.tools("");
            let path = if path == "octos.json" {
                assert!(bench.read(&bench.record()).contains("9.1.0"));
                bench.record()
            } else {
                bench.program(path)
            };
            bench.put(&path, "edited");
            let (code, said) = bench.recover(change);
            assert_eq!(code, Some(1), "{path}: {said}");
            assert_eq!(bench.read(&path), "edited", "{said}");
            assert!(said.contains(&path), "{said}");
            assert!(bench.there(&bench.store("transaction.json")));
        }
    }

    #[cfg(unix)]
    #[test]
    fn m3_review_recovery_does_not_publish_a_changed_backup() {
        let b = Bench::new(Component::Octoscode);
        let change = b.removal();
        review_pause(&b, change, "in-place");
        let program = b.program("octoscode");
        assert!(!b.there(&program));
        b.put(&b.store("change/old/octoscode"), "changed backup");
        let (code, said) = b.recover(change);
        assert!(
            !b.there(&program),
            "unverified backup restored to live path: {said}"
        );
        assert_ne!(code, Some(0));
        assert!(b.there(&b.store("transaction.json")));
    }

    #[cfg(unix)]
    #[test]
    fn m3_review_committed_recovery_checks_the_final_files() {
        let b = Bench::new(Component::Octoscode);
        let change = Change::Update(b.update);
        review_pause(&b, change, "committed");
        let old = b.store("change/old/octoscode");
        assert!(b.there(&old));
        std::fs::remove_file(b.home.join(b.program("octoscode"))).unwrap();
        let (code, said) = b.recover(change);
        assert!(b.there(&old), "lost the only remaining program: {said}");
        assert_ne!(code, Some(0));
        assert!(b.there(&b.store("transaction.json")));
    }

    /// Whichever file differs from what the change left, at any step: a recovery touches nothing,
    /// however often it runs, and does its work once that file is as it was.
    #[cfg(unix)]
    #[test]
    fn a_recovery_changes_nothing_while_anything_differs() {
        let cases = [
            (Component::Octos, false),
            (Component::Octoscode, false),
            (Component::Octoscode, true),
        ];
        std::thread::scope(|scope| {
            for (component, removal) in cases {
                for step in ["backed-up", "in-place", "committed"] {
                    scope.spawn(move || {
                        let bench = Bench::new(component);
                        let before = bench.tree();
                        let change = if removal {
                            bench.removal()
                        } else {
                            Change::Update(bench.update)
                        };
                        review_pause(&bench, change, step);
                        let paused = bench.tree();
                        let app = format!("./{}/", component.folder());
                        let record = format!("./{}", bench.record());
                        let work = format!("./{}/", bench.store("change"));
                        let files = paused.iter().filter(|(path, text)| {
                            let own = path.starts_with(&app) && !path.ends_with("/mine");
                            (own || path.starts_with(&work) || **path == record)
                                && *text != "folder"
                                && !path.contains("/new.tar")
                                && !path.ends_with("/change/step")
                        });
                        let mut count = 0;
                        for (path, text) in files {
                            count += 1;
                            bench.put(path, "changed");
                            let changed = bench.tree();
                            for _ in 0..2 {
                                let (code, said) = bench.recover(change);
                                assert_eq!(code, Some(1), "{step} {path}: {said}");
                                assert!(said.contains(&path[1..]), "{step} {path}: {said}");
                                assert_eq!(bench.tree(), changed, "{step} {path}");
                            }
                            bench.put(path, text);
                        }
                        assert!(count >= 4, "{step}: {paused:?}");
                        // Nor does it clear a folder with something in it that it does not know.
                        let other = bench.store("change/old/mine");
                        bench.put(&other, "mine");
                        let (code, said) = bench.recover(change);
                        assert!(code == Some(1) && said.contains(&other), "{said}");
                        assert_eq!(bench.read(&other), "mine");
                        std::fs::remove_file(bench.home.join(&other)).unwrap();
                        assert_eq!(bench.tree(), paused);

                        let (code, said) = bench.recover(change);
                        assert_eq!(code, Some(0), "{step}: {said}");
                        if step == "committed" {
                            assert!(bench.is_changed(change, &before), "{said}");
                        } else {
                            assert_eq!(bench.tree(), before, "{said}");
                        }
                    });
                }
            }
        });
    }

    /// Nor does it clear away what someone put into its folder before anything was moved.
    #[cfg(unix)]
    #[test]
    fn a_recovery_before_the_change_keeps_what_it_does_not_know() {
        for component in Component::ALL {
            let bench = Bench::new(component);
            let before = bench.tree();
            let change = Change::Update(bench.update);
            review_pause(&bench, change, "prepared");
            // The journal's first name goes with the first recovery, and says nothing of its own.
            let state = || {
                let mut tree = bench.tree();
                tree.retain(|path, _| !path.contains("/.transaction."));
                tree
            };
            for path in ["change/mine", "change/new/mine", "change/old/.mine"] {
                let path = bench.store(path);
                let paused = state();
                bench.put(&path, "mine");
                let (code, said) = bench.recover(change);
                assert!(code == Some(1) && said.contains(&path), "{said}");
                assert!(
                    said.contains("Keep the journal") && said.contains("If unsure, stop"),
                    "{said}"
                );
                assert!(bench.there(&bench.store("transaction.json")));
                assert_eq!(bench.read(&path), "mine");
                std::fs::remove_file(bench.home.join(&path)).unwrap();
                for folder in ["change/new", "change/old", "change"] {
                    let folder = bench.store(folder);
                    if !paused.contains_key(&format!("./{folder}")) {
                        std::fs::remove_dir(bench.home.join(folder)).ok();
                    }
                }
                assert_eq!(state(), paused);
            }
            // What has that name and is another file is not the journal.
            let (_, id) = bench.shell(&format!(
                "sed -n 's/^  \"install_id\": \"\\(.*\\)\",$/\\1/p' \"$HOME/{}\"",
                bench.store("transaction.json")
            ));
            let other = bench.store(&format!(".transaction.{}", id.trim()));
            bench.put(&other, "mine");
            let (code, said) = bench.recover(change);
            assert_eq!(code, Some(0), "{said}");
            assert_eq!(bench.read(&other), "mine");
            std::fs::remove_file(bench.home.join(&other)).unwrap();
            assert_eq!(bench.tree(), before);
        }
    }

    /// What is in the folder of the change, and is not what this operation has in that place at
    /// that step: another kind of thing, another step's, another operation's, or a name that only
    /// looks like one of its own. It stays, with all the rest, and the recovery goes through
    /// without it.
    #[cfg(unix)]
    #[test]
    fn each_thing_in_the_folder_of_a_change_has_its_place() {
        let steps = ["prepared", "backed-up", "in-place", "committed"];
        // Not one of them can be there, at any step, for either operation.
        let never = [
            "..notes",
            ".notes",
            "...",
            "new.json",
            "seen.json.bak",
            "new.zip",
            "old/..notes",
            "old/two\nlines",
            "old/octoscode\n",
            "old/octoscode\nold",
            "\nold",
            "old/deeper/octoscode",
            "copy/notes.txt",
            "step/notes.txt",
            "seen/clock model_catalog.json",
            "none",
        ];
        // And these are of another operation, another program, or other steps.
        let removal = [
            "new/octoscode",
            "new.tar.xz",
            "gone/octoscode",
            "record.json",
            "gone.json",
        ];
        let octos = [
            "new.tar.xz",
            "new/gone",
            "gone/gone",
            "old/added",
            "out/added",
        ];
        let finished = ["copy", "step", "gone/octos", "gone.json"];
        std::thread::scope(|scope| {
            for (component, own) in [
                (Component::Octoscode, &removal[..]),
                (Component::Octos, &octos[..]),
            ] {
                for step in steps {
                    scope.spawn(move || {
                        let bench = Bench::new(component);
                        let change = match component {
                            Component::Octoscode => bench.removal(),
                            Component::Octos => Change::Update(bench.update),
                        };
                        let before = bench.tree();
                        // At `prepared`, once its folders and the first copies are there.
                        if step == "prepared" {
                            bench.tools(&format!(
                                "case \"$*\" in *'/change/old/{}') kill -9 \"$(cat \"$BENCH/pid\")\";; esac",
                                component.name()
                            ));
                            assert_eq!(bench.run(&change.script()).0, None);
                            bench.tools("");
                        } else {
                            review_pause(&bench, change, step);
                        }
                        let late = match (step, component) {
                            ("committed", Component::Octos) => &finished[..],
                            ("committed", _) => &finished[..2],
                            ("prepared", _) => &["out.json", "gone.json"][..],
                            ("backed-up", _) => &["out.json", "gone.json"][..],
                            _ => &[][..],
                        };
                        let paused = bench.tree();
                        for place in never.iter().chain(own).chain(late) {
                            let path = bench.store(&format!("change/{place}"));
                            let whole = bench.home.join(&path);
                            assert!(!whole.exists(), "{step} {place:?}");
                            let folder = whole.parent().unwrap().to_owned();
                            let made = !folder.exists();
                            if folder.is_file() {
                                continue;
                            }
                            bench.put(&path, "saved separately");
                            for _ in 0..2 {
                                let (code, said) = bench.recover(change);
                                assert_eq!(code, Some(1), "{step} {place:?}: {said}");
                                let named = path.replace('\n', "?");
                                assert!(said.contains(&named), "{step} {place:?}: {said}");
                                let text = std::fs::read_to_string(&whole).unwrap();
                                assert_eq!(text, "saved separately", "{step} {place:?}");
                            }
                            std::fs::remove_file(&whole).unwrap();
                            if made {
                                std::fs::remove_dir(&folder).unwrap();
                            }
                            assert_eq!(bench.tree(), paused, "{step} {place:?}");
                        }
                        // A folder or a link where a file goes, and the other way round.
                        let folder = bench.home.join(bench.store("change"));
                        for (place, link) in [("copy", true), ("copy", false), ("step", false)] {
                            let path = folder.join(place);
                            if path.exists() {
                                continue;
                            } else if link {
                                std::os::unix::fs::symlink("old", &path).unwrap();
                            } else {
                                std::fs::create_dir(&path).unwrap();
                            }
                            let (code, said) = bench.recover(change);
                            assert_eq!(code, Some(1), "{step} {place}: {said}");
                            assert!(said.contains(&format!("/change/{place}")), "{said}");
                            if link {
                                std::fs::remove_file(&path).unwrap();
                            } else {
                                std::fs::remove_dir(&path).unwrap();
                            }
                        }
                        assert_eq!(bench.tree(), paused);
                        // In the way no more, the same recovery does its work.
                        let (code, said) = bench.recover(change);
                        assert_eq!(code, Some(0), "{step}: {said}");
                        if step == "committed" {
                            assert!(bench.is_changed(change, &before), "{said}");
                        } else {
                            assert_eq!(bench.tree(), before, "{step}: {said}");
                        }
                    });
                }
            }
        });
    }

    /// Even with the very contents of a file of the change, in a place where it only is at another
    /// step; and an empty folder that only an update has, in a removal.
    #[cfg(unix)]
    #[test]
    fn a_step_has_only_what_was_made_by_then() {
        let octos = Component::Octos;
        for (component, step, place, from) in [
            (octos, "prepared", "out/clock", "old/clock"),
            (octos, "prepared", "out.json", "old.json"),
            (octos, "prepared", "gone/clock", "new/clock"),
            (octos, "backed-up", "out.json", "old.json"),
            (octos, "backed-up", "gone.json", "record.json"),
            (octos, "committed", "gone/clock", "new/clock"),
            (octos, "committed", "gone.json", "record.json"),
            (octos, "committed", "copy", "old/clock"),
            (Component::Octoscode, "prepared", "new", ""),
            (Component::Octoscode, "in-place", "new", ""),
            (Component::Octoscode, "committed", "gone", ""),
        ] {
            let bench = Bench::new(component);
            let change = match component {
                Component::Octoscode => bench.removal(),
                Component::Octos => Change::Update(bench.update),
            };
            if step == "prepared" {
                bench.tools(
                    "case \"$*\" in *'/change/old.json') kill -9 \"$(cat \"$BENCH/pid\")\";; esac",
                );
                assert_eq!(bench.run(&change.script()).0, None);
                bench.tools("");
            } else {
                review_pause(&bench, change, step);
            }
            let path = |place: &str| bench.store(&format!("change/{place}"));
            assert!(!bench.there(&path(place)), "{step} {place}");
            if from.is_empty() {
                std::fs::create_dir(bench.home.join(path(place))).unwrap();
            } else {
                bench.put(&path(place), &bench.read(&path(from)));
            }
            let kept = bench.tree();
            let (code, said) = bench.recover(change);
            assert_eq!(code, Some(1), "{step} {place}: {said}");
            assert!(said.contains(&path(place)), "{step} {place}: {said}");
            assert_eq!(bench.tree(), kept, "{step} {place}");
        }
    }

    /// What was being written when a change was cut off is its own, by how it begins: a copy, the
    /// journal's next text, the new record. A download has no beginning to compare it with, and
    /// counts only until it is unpacked.
    #[cfg(unix)]
    #[test]
    fn what_was_half_written_is_told_from_someone_elses() {
        let journal = |bench: &Bench, step: &str| {
            let text = bench.read(&bench.store("transaction.json"));
            let now = text.split("\"step\": \"").nth(1).unwrap();
            let now = now.split('"').next().unwrap();
            text.replace(&format!("\"{now}\""), &format!("\"{step}\""))
        };
        let half = |text: &str| text[..text.len() / 2].to_owned();
        for (step, next) in [("backed-up", "in-place"), ("in-place", "committed")] {
            let bench = Bench::new(Component::Octos);
            let before = bench.tree();
            let change = Change::Update(bench.update);
            review_pause(&bench, change, step);
            let place = |name: &str| bench.store(&format!("change/{name}"));
            let clock = bench.read(&place("old/clock"));
            let coming = journal(&bench, next);
            for (name, theirs, own) in [
                ("copy", format!("{}!", half(&clock)), half(&clock)),
                ("copy", format!("{clock}!"), clock.clone()),
                ("step", format!("{}!", half(&coming)), half(&coming)),
                ("step", journal(&bench, "prepared"), coming.clone()),
            ] {
                bench.put(&place(name), &theirs);
                let (code, said) = bench.recover(change);
                assert_eq!(code, Some(1), "{step} {name}: {said}");
                assert_eq!(bench.read(&place(name)), theirs);
                bench.put(&place(name), &own);
            }
            // Loaded and unpacked long ago, it has to be whole.
            let archive = bench.home.join(place("new.tar.gz"));
            let whole = std::fs::read(&archive).unwrap();
            std::fs::write(&archive, &whole[..whole.len() / 2]).unwrap();
            let (code, said) = bench.recover(change);
            assert!(code == Some(1) && said.contains("new.tar.gz"), "{said}");
            std::fs::write(&archive, &whole).unwrap();
            let (code, said) = bench.recover(change);
            assert_eq!(code, Some(0), "{step}: {said}");
            assert_eq!(bench.tree(), before);
        }

        // Cut off while it loads, while it unpacks, and while it writes the new record.
        for (tool, text) in [
            ("curl", "printf part"),
            (
                "tar",
                &format!("'{}/tar' \"$@\" | head -c 9", tools().display()),
            ),
            (
                "sync",
                "case \"$*\" in */change/record.json) printf '{\\n  \"sch' > \"$1\";; *) exit;; esac",
            ),
        ] {
            let bench = Bench::new(Component::Octos);
            let before = bench.tree();
            let change = Change::Update(bench.update);
            bench.tool(tool, &format!("{text}; kill -9 \"$(cat \"$BENCH/pid\")\""));
            let (code, said) = bench.update();
            assert_eq!(code, None, "{said}");
            bench.tools("");
            let (code, said) = bench.recover(change);
            assert_eq!(code, Some(0), "{tool}: {said}");
            assert_eq!(bench.tree(), before, "{tool}");
        }
    }

    /// A download and what is unpacked from it are the update's own only as the very files it made
    /// for them, wherever it is cut off: another file in the place of one stays, and so does
    /// everything if the list of them does not fit. With the update's own file back, the recovery
    /// goes through.
    #[cfg(unix)]
    #[test]
    fn an_unfinished_file_is_known_by_what_was_made_for_it() {
        let kill = "kill -9 \"$(cat \"$BENCH/pid\")\"";
        // The tool that is cut off, what it still does, and the files that are there by then.
        let loading = "printf part";
        let unpacking = &*format!("'{}/tar' \"$@\" | head -c 9", tools().display());
        let cases = [
            (
                Component::Octos,
                "curl",
                loading,
                ["new.tar.gz", "new/clock"],
            ),
            (
                Component::Octoscode,
                "curl",
                loading,
                ["new.tar.xz", "new/octoscode"],
            ),
            (
                Component::Octos,
                "tar",
                unpacking,
                ["new/clock", "new/octos"],
            ),
            (
                Component::Octoscode,
                "tar",
                unpacking,
                ["new/octoscode", "own/octoscode"],
            ),
        ];
        std::thread::scope(|scope| {
            for (component, tool, text, places) in cases {
                scope.spawn(move || {
                    let bench = Bench::new(component);
                    let before = bench.tree();
                    let change = Change::Update(bench.update);
                    bench.tool(tool, &format!("{text}; {kill}"));
                    assert_eq!(bench.update().0, None);
                    bench.tools("");
                    let paused = bench.tree();
                    let path =
                        |place: &str| bench.home.join(bench.store(&format!("change/{place}")));
                    let refused = |place: &str| {
                        let kept = bench.tree();
                        for _ in 0..2 {
                            let (code, said) = bench.recover(change);
                            assert_eq!(code, Some(1), "{tool} {place}: {said}");
                            assert!(said.contains(&format!("/change/{place}")), "{said}");
                            assert_eq!(bench.tree(), kept, "{tool} {place}");
                        }
                    };
                    let aside = bench.root.path().join("aside");
                    for place in places {
                        // Another file, even one that begins like the update's own or is empty.
                        let own = std::fs::read(path(place)).unwrap();
                        std::fs::rename(path(place), &aside).unwrap();
                        for text in [&b"saved separately"[..], &own, b""] {
                            std::fs::write(path(place), text).unwrap();
                            refused(place);
                            std::fs::remove_file(path(place)).unwrap();
                        }
                        std::fs::rename(&aside, path(place)).unwrap();
                    }
                    // The list is another change's, has another number, is cut short, or is gone.
                    let list = std::fs::read_to_string(path("made")).unwrap();
                    let id = list.lines().next().unwrap();
                    for text in [
                        list.replace(id, "oTher1"),
                        list.replace(" ", " 1"),
                        list.replace("end\n", ""),
                        String::new(),
                    ] {
                        assert_ne!(text, list);
                        std::fs::write(path("made"), &text).unwrap();
                        refused(if tool == "curl" { "new.tar" } else { "new/" });
                    }
                    std::fs::remove_file(path("made")).unwrap();
                    refused(if tool == "curl" { "new.tar" } else { "new/" });
                    std::fs::write(path("made"), &list).unwrap();
                    assert_eq!(bench.tree(), paused);
                    let (code, said) = bench.recover(change);
                    assert_eq!(code, Some(0), "{tool}: {said}");
                    assert_eq!(bench.tree(), before);
                });
            }
        });
    }

    /// Someone else's file takes a name of the update's while that is loading or unpacking: before
    /// the first byte, or between two files. It is never written into, the program that is there
    /// stays, and once the update's own is back in its place the recovery goes through.
    #[cfg(unix)]
    #[test]
    fn a_file_that_takes_a_name_meanwhile_is_not_written_into() {
        let cases = [
            (Component::Octos, "curl", "", "new.tar.gz"),
            (Component::Octos, "curl", "", "own/new.tar.gz"),
            (Component::Octos, "curl", "", "own/clock"),
            (Component::Octos, "curl", "", "made"),
            (Component::Octos, "wget", "", "new/clock"),
            (Component::Octoscode, "curl", "", "new.tar.xz"),
            (Component::Octoscode, "tar", "octoscode", "new/octoscode"),
            (Component::Octoscode, "tar", "octoscode", "own/octoscode"),
            // The very one that is being unpacked, a later one, and one that is whole.
            (Component::Octos, "tar", "clock", "new/clock"),
            (Component::Octos, "tar", "clock", "own/clock"),
            (Component::Octos, "tar", "octos", "new/model_catalog.json"),
            (Component::Octos, "tar", "clock", "new/octos"),
            (Component::Octos, "tar", "clock", "new.tar.gz"),
        ];
        std::thread::scope(|scope| {
            for (component, tool, member, place) in cases {
                scope.spawn(move || {
                    let bench = Bench::new(component);
                    let before = bench.tree();
                    let change = Change::Update(bench.update);
                    let real = if tool == "tar" { "tar" } else { "curl" };
                    let path = bench.store(&format!("change/{place}"));
                    bench.tool(
                        tool,
                        &format!(
                            "for last; do :; done\ncase $last in *{member}) mv \"$HOME/{path}\" \"$BENCH/aside\"; printf 'saved separately' > \"$HOME/{path}\";; esac\nexec '{}/{real}' \"$@\"",
                            tools().display()
                        ),
                    );
                    let mut script = change.script();
                    if tool == "wget" {
                        script = script.replace("command -v curl", "false");
                    }
                    let (code, said) = bench.run(&script);
                    let case = format!("{tool} {member} {place}");
                    assert_eq!(code, Some(1), "{case}: {said}");
                    assert!(said.contains(&format!("/change/{place}")), "{case}: {said}");
                    let kept = bench.tree();
                    for (path, text) in &before {
                        assert_eq!(kept.get(path), Some(text), "{case}: {path}");
                    }
                    for _ in 0..2 {
                        assert_eq!(bench.read(&path), "saved separately", "{case}");
                        let (code, said) = bench.recover(change);
                        assert_eq!(code, Some(1), "{case}: {said}");
                        assert!(said.contains(&format!("/change/{place}")), "{said}");
                        assert_eq!(bench.tree(), kept, "{case}");
                    }
                    let aside = bench.root.path().join("aside");
                    std::fs::rename(aside, bench.home.join(&path)).unwrap();
                    let (code, said) = bench.recover(change);
                    assert_eq!(code, Some(0), "{case}: {said}");
                    assert_eq!(bench.tree(), before, "{case}");
                });
            }
        });
    }

    /// The same right after each time that the update looked whether a file is its own, so also
    /// between the last look and the opening, until the last file is unpacked.
    #[cfg(unix)]
    #[test]
    fn a_file_that_comes_after_any_look_is_not_written_into() {
        let next = std::sync::atomic::AtomicUsize::new(2);
        let stopped = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    loop {
                        let case = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        // Each count for both names of the file.
                        let (count, place) = (case / 2, ["own/clock", "new/clock"][case % 2]);
                        let bench = Bench::new(Component::Octos);
                        let change = bench.store("change");
                        let path = format!("{change}/{place}");
                        bench.tool(
                            "grep",
                            &format!(
                                "grep \"$@\"; status=$?\ncase \"$*\" in '-qxF clock '*) if [ ! -e \"$HOME/{change}/record.json\" ]; then echo >> \"$BENCH/looks\"; if [ $(wc -l < \"$BENCH/looks\") -eq {count} ]; then printf 'saved separately' > \"$BENCH/saved\"; mv -f \"$BENCH/saved\" \"$HOME/{path}\"; echo > \"$BENCH/placed\"; fi; fi;; esac\nexit $status"
                            ),
                        );
                        let (code, said) = bench.update();
                        if !bench.root.path().join("placed").exists() {
                            assert_eq!(code, Some(0), "{count}: {said}");
                            break;
                        }
                        assert_eq!(code, Some(1), "{count}: {said}");
                        assert!(said.contains(&format!("/change/{place}")), "{count}: {said}");
                        assert_eq!(bench.read(&path), "saved separately", "{count}");
                        assert_eq!(bench.read(".octos/bin/clock"), "clock 9.0.0");
                        stopped.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                });
            }
        });
        // Before the download, before it unpacks, and around the file itself.
        assert!(stopped.into_inner() >= 14);
    }

    /// Someone writes into a file that the update made for unpacking, before it is its turn or once
    /// it is whole. That is not the beginning of what belongs there, so it stays like any other.
    #[cfg(unix)]
    #[test]
    fn what_is_written_into_an_unpacked_file_is_kept() {
        for (tool, member, how) in [
            ("curl", "", ">"),
            ("tar", "clock", ">"),
            ("tar", "added", ">>"),
        ] {
            let bench = Bench::new(Component::Octos);
            let before = bench.tree();
            let change = Change::Update(bench.update);
            let path = bench.store("change/new/clock");
            bench.tool(
                tool,
                &format!(
                    "for last; do :; done\ncase $last in *{member}) printf 'saved separately' {how} \"$HOME/{path}\";; esac\nexec '{}/{tool}' \"$@\"",
                    tools().display()
                ),
            );
            let (code, said) = bench.update();
            assert_eq!(code, Some(1), "{tool} {member}: {said}");
            assert!(
                said.contains("/change/new/clock"),
                "{tool} {member}: {said}"
            );
            let kept = bench.tree();
            for _ in 0..2 {
                assert!(bench.read(&path).ends_with("saved separately"), "{said}");
                let (code, said) = bench.recover(change);
                assert_eq!(code, Some(1), "{tool} {member}: {said}");
                assert_eq!(bench.tree(), kept, "{tool} {member}");
            }
            std::fs::remove_file(bench.home.join(&path)).unwrap();
            let (code, said) = bench.recover(change);
            assert_eq!(code, Some(0), "{tool} {member}: {said}");
            assert_eq!(bench.tree(), before, "{tool} {member}");
        }
    }

    /// Someone else's file comes to where a change is about to write, make a name or move
    /// something: right before that, when it was looked at already. It is never replaced, the
    /// change stops and undoes itself, and once that file is gone the recovery clears the rest.
    #[cfg(unix)]
    #[test]
    fn nothing_is_put_in_place_of_a_file_that_came_meanwhile() {
        let update = [
            // The tool, what it is called with, and where the file is right before that.
            ("chmod", "*/own/octos", "made"),
            ("chmod", "*/own/octos", "own/clock"),
            ("chmod", "*/own/octos", "new/clock"),
            ("tar", "*clock", "record.json"),
            ("ln", "*/seen/octos", "seen/clock"),
            ("cp", "*/copy", "copy"),
            ("cp", "*/copy", "old/clock"),
            ("cp", "*/copy", "out/clock"),
            ("cp", "*/copy", "gone/clock"),
            ("cp", "*/copy", "gone.json"),
            ("mv", "*/out/octos", "step"),
            ("mv", "*/out/clock", "out/clock"),
            ("mv", "*/out.json", "out.json"),
            ("mv", "*/out.json", "step"),
        ];
        let removal = [
            ("ln", "*/seen/octoscode", "step"),
            ("cp", "*/copy", "copy"),
            ("cp", "*/copy", "old/octoscode"),
            ("mv", "*/out/octoscode", "out/octoscode"),
            ("mv", "*/out/octoscode", "step"),
            ("mv", "*/out.json", "out.json"),
        ];
        let cases = update.map(|case| (Component::Octos, case)).into_iter();
        let cases = cases.chain(removal.map(|case| (Component::Octoscode, case)));
        std::thread::scope(|scope| {
            for (component, (tool, with, place)) in cases {
                scope.spawn(move || {
                    let bench = Bench::new(component);
                    let before = bench.tree();
                    let change = match component {
                        Component::Octos => Change::Update(bench.update),
                        Component::Octoscode => bench.removal(),
                    };
                    let path = bench.store(&format!("change/{place}"));
                    bench.tool(
                        tool,
                        &format!(
                            "case \"$*\" in {with}) [ -e \"$BENCH/placed\" ] || printf 'saved separately' > \"$HOME/{path}\"; echo > \"$BENCH/placed\";; esac\nexec '{}/{tool}' \"$@\"",
                            tools().display()
                        ),
                    );
                    let case = format!("{component:?} {tool} {with} {place}");
                    let (code, said) = bench.run(&change.script());
                    assert_eq!(code, Some(1), "{case}: {said}");
                    assert!(said.contains(&format!("/change/{place}")), "{case}: {said}");
                    let kept = bench.tree();
                    for (path, text) in &before {
                        assert_eq!(kept.get(path), Some(text), "{case}: {path}: {said}");
                    }
                    for _ in 0..2 {
                        assert_eq!(bench.read(&path), "saved separately", "{case}");
                        let (code, said) = bench.recover(change);
                        assert_eq!(code, Some(1), "{case}: {said}");
                        assert!(said.contains(&format!("/change/{place}")), "{said}");
                        assert_eq!(bench.tree(), kept, "{case}");
                    }
                    std::fs::remove_file(bench.home.join(&path)).unwrap();
                    let (code, said) = bench.recover(change);
                    assert_eq!(code, Some(0), "{case}: {said}");
                    assert_eq!(bench.tree(), before, "{case}");
                });
            }
        });
    }

    /// The journal is someone else's file by the time a step is noted. It stays, what is installed
    /// is as before, and all that a recovery needs is kept; with the journal back it goes through.
    #[cfg(unix)]
    #[test]
    fn a_journal_that_was_replaced_is_not_written_over() {
        // While it is at `prepared`, `backed-up` and `in-place`.
        let cases = ["*/old.json", "*/out/NAME", "*/out.json"];
        std::thread::scope(|scope| {
            for (with, removal) in cases
                .into_iter()
                .flat_map(|with| [(with, false), (with, true)])
            {
                scope.spawn(move || {
                    let bench = Bench::new(if removal {
                        Component::Octoscode
                    } else {
                        Component::Octos
                    });
                    let before = bench.tree();
                    let change = if removal {
                        bench.removal()
                    } else {
                        Change::Update(bench.update)
                    };
                    let journal = bench.store("transaction.json");
                    bench.tools(&format!(
                        "case \"$*\" in {}) [ -e \"$BENCH/aside\" ] || {{ /bin/mv \"$HOME/{journal}\" \"$BENCH/aside\"; printf 'saved separately' > \"$HOME/{journal}\"; }};; esac",
                        with.replace("NAME", change.before().component.name())
                    ));
                    let (code, said) = bench.run(&change.script());
                    assert_eq!(code, Some(1), "{with}: {said}");
                    assert!(said.contains("/transaction.json"), "{with}: {said}");
                    let kept = bench.tree();
                    for (path, text) in &before {
                        assert_eq!(kept.get(path), Some(text), "{with}: {path}");
                    }
                    assert_eq!(bench.read(&journal), "saved separately");
                    assert!(bench.there(&bench.store("change/old.json")), "{with}");
                    bench.tools("");
                    let aside = bench.root.path().join("aside");
                    std::fs::rename(aside, bench.home.join(&journal)).unwrap();
                    let (code, said) = bench.recover(change);
                    assert_eq!(code, Some(0), "{with}: {said}");
                    assert_eq!(bench.tree(), before, "{with}");
                });
            }
        });
    }

    /// Before it made anything, not even a file with the new version's very contents is its own.
    #[cfg(unix)]
    #[test]
    fn a_whole_new_file_is_not_the_updates_before_its_download() {
        let bench = Bench::new(Component::Octos);
        let change = Change::Update(bench.update);
        review_pause(&bench, change, "prepared");
        let path = bench.store("change/new/clock");
        bench.put(&path, "clock 9.1.0");
        let kept = bench.read(&path);
        assert!(bench.update.to.digests().contains(&hash(kept.as_bytes())));
        let (code, said) = bench.recover(change);
        assert!(code == Some(1) && said.contains(&path), "{said}");
        assert_eq!(bench.read(&path), kept);
    }

    /// Cut off while the list of them is written: nothing was written into the files yet, and what
    /// is in one is somebody's.
    #[cfg(unix)]
    #[test]
    fn a_list_that_was_cut_off_is_cleared_with_its_empty_files() {
        let bench = Bench::new(Component::Octos);
        let before = bench.tree();
        let change = Change::Update(bench.update);
        // As it is about to give the files their places.
        bench.tools(
            "case \"$*\" in *'/change/new.tar.gz') rm \"$HOME/.arcnix/user-apps/octoscode/change/new.tar.gz\"; kill -9 \"$(cat \"$BENCH/pid\")\";; esac",
        );
        assert_eq!(bench.update().0, None);
        bench.tools("");
        let path = |place: &str| bench.store(&format!("change/{place}"));
        let list = bench.read(&path("made"));
        for text in [list[..list.len() / 2].to_owned(), String::new()] {
            bench.put(&path("made"), &text);
            bench.put(&path("own/clock"), "saved separately");
            let kept = bench.tree();
            let (code, said) = bench.recover(change);
            assert_eq!(code, Some(1), "{said}");
            assert!(said.contains("/change/own/clock"), "{said}");
            assert_eq!(bench.tree(), kept);
            bench.put(&path("own/clock"), "");
        }
        bench.put(&path("made"), &list[..list.len() / 2]);
        let (code, said) = bench.recover(change);
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(bench.tree(), before);
    }

    /// A file that is gone comes back from any copy that is left of it, and only from a whole one.
    #[cfg(unix)]
    #[test]
    fn a_recovery_uses_the_copies_that_are_left() {
        let copies = ["seen", "old", "out"];
        std::thread::scope(|scope| {
            for left in copies.map(Some).into_iter().chain([None]) {
                scope.spawn(move || {
                    let bench = Bench::new(Component::Octos);
                    let before = bench.tree();
                    let change = Change::Update(bench.update);
                    review_pause(&bench, change, "in-place");
                    for copy in copies.iter().filter(|copy| Some(**copy) != left) {
                        let path = bench.store(&format!("change/{copy}/clock"));
                        std::fs::remove_file(bench.home.join(path)).unwrap();
                    }
                    let paused = bench.tree();
                    let (code, said) = bench.recover(change);
                    if left.is_some() {
                        assert_eq!(code, Some(0), "{left:?}: {said}");
                        assert_eq!(bench.tree(), before, "{left:?}");
                    } else {
                        assert_eq!(code, Some(1), "{said}");
                        assert!(said.contains("/.octos/bin/clock"), "{said}");
                        assert_eq!(bench.tree(), paused);
                    }
                });
            }
        });
    }

    #[cfg(unix)]
    #[test]
    fn m3_review_stale_removal_does_not_remove_a_reinstallation() {
        let b = Bench::new(Component::Octoscode);
        let stale = b.removal().script();
        let record = b.read(&b.record());
        let program = b.program("octoscode");
        let original = b.read(&program);
        assert_eq!(b.remove().0, Some(0));
        // Same release, new installation with its own valid installation ID.
        let next = record.replace("aB3xyz", "nEw123");
        assert_ne!(next, record);
        b.put(&program, &original);
        b.put(&b.record(), &next);
        b.shell("chmod 700 \"$HOME/.local/bin/octoscode\"; chmod 600 \"$HOME/.arcnix/user-apps/octoscode/octoscode.json\"");
        let before = b.tree();
        let (code, said) = b.run(&stale);
        assert_ne!(
            code,
            Some(0),
            "a different installation was removed: {said}"
        );
        assert_eq!(before, b.tree());
    }

    #[cfg(unix)]
    #[test]
    fn m3_review_an_old_recovery_does_not_undo_another_transaction() {
        let b = Bench::new(Component::Octoscode);
        let change = b.removal();
        review_pause(&b, change, "in-place");
        let journal = b.store("transaction.json");
        let first = b.read(&journal);
        // As it was reviewed, with the name of the transaction.
        let stale = b.recovery(change);
        assert_eq!(b.recover(change).0, Some(0));
        review_pause(&b, change, "in-place");
        assert_ne!(first, b.read(&journal), "different transaction IDs");
        let before = b.tree();
        let (code, said) = b.run(&stale);
        assert_ne!(
            code,
            Some(0),
            "old review applied to a different transaction: {said}"
        );
        assert_eq!(before, b.tree());
    }

    /// So with an update, of either program: a script that was read in one tab does nothing once
    /// another tab installed, updated or removed something, however alike it looks.
    #[cfg(unix)]
    #[test]
    fn a_script_is_for_one_installation() {
        for component in Component::ALL {
            let bench = Bench::new(component);
            let update = Change::Update(bench.update).script();
            let original = bench.tree();
            let record = bench.read(&bench.record());
            let mut stale = vec![update.clone()];
            if component == Component::Octoscode {
                stale.push(bench.removal().script());
            }
            let refused = |why: &str| {
                let before = bench.tree();
                for script in &stale {
                    let (code, said) = bench.run(script);
                    assert_eq!(code, Some(1), "{why}: {said}");
                    assert!(said.contains("is not the record of"), "{why}: {said}");
                    assert!(!said.contains("Downloading"), "{why}: {said}");
                    assert_eq!(bench.tree(), before, "{why}");
                }
            };
            // The same files, and the record of another installation, or one that names none.
            for id in ["nEw123", "aB3xyz1", "aB3xy", "ab3xyz", ""] {
                bench.put(&bench.record(), &record.replace("aB3xyz", id));
                refused(id);
            }
            bench.put(&bench.record(), &format!("{record}\n"));
            refused("a line more");
            bench.put(&bench.record(), &record);
            assert_eq!(bench.tree(), original);
            // Another tab ran it.
            let (code, said) = bench.run(&update);
            assert_eq!(code, Some(0), "{said}");
            let now = bench.read(&bench.record());
            assert!(!now.contains("aB3xyz"), "the update is an installation too");
            refused("updated");
        }
    }

    /// A recovery that was read before another change began leaves that alone at each step of it,
    /// and what was read at one step of a change still finishes it at a later one.
    #[cfg(unix)]
    #[test]
    fn a_recovery_is_for_one_change() {
        let steps = ["prepared", "backed-up", "in-place", "committed"];
        std::thread::scope(|scope| {
            for component in Component::ALL {
                for step in steps {
                    scope.spawn(move || {
                        let bench = Bench::new(component);
                        let before = bench.tree();
                        let change = Change::Update(bench.update);
                        review_pause(&bench, change, "in-place");
                        let stale = bench.recovery(change);
                        assert_eq!(bench.run(&stale).0, Some(0));
                        assert_eq!(bench.tree(), before);

                        review_pause(&bench, change, step);
                        let paused = bench.tree();
                        let (code, said) = bench.run(&stale);
                        assert_eq!(code, Some(1), "{step}: {said}");
                        assert!(said.contains("is not what you read about"), "{said}");
                        assert_eq!(bench.tree(), paused, "{step}");

                        // The step is not part of what it is for.
                        let journal = bench.store("transaction.json");
                        let text = bench.read(&journal);
                        let at = |step: &str| format!("\"step\": \"{step}\"");
                        bench.put(&journal, &text.replace(&at(step), &at("prepared")));
                        let earlier = bench.recovery(change);
                        bench.put(&journal, &text);
                        let (code, said) = bench.run(&earlier);
                        assert_eq!(code, Some(0), "{step}: {said}");
                        if step == "committed" {
                            assert!(bench.is_updated(&before));
                        } else {
                            assert_eq!(bench.tree(), before, "{step}");
                        }
                    });
                }
            }
        });
    }

    /// So whichever folder on the way is a link, whichever change it is and whenever that comes up:
    /// first of all, right before the change, or before a recovery.
    #[cfg(unix)]
    #[test]
    fn a_folder_that_leads_elsewhere_stops_every_change() {
        let cases = [
            (Component::Octoscode, ".local"),
            (Component::Octoscode, ".local/bin"),
            (Component::Octos, ".octos"),
            (Component::Octos, ".octos/bin"),
            (Component::Octos, ".arcnix/user-apps"),
        ];
        // The files are copied, the same byte for byte, to where the link leads.
        let moved = |folder: &str| {
            format!(
                "PATH=/usr/bin:/bin; mv \"$HOME/{folder}\" \"$HOME/saved\"; cp -R \"$HOME/saved\" \"$HOME/shared\"; ln -s \"$HOME/shared\" \"$HOME/{folder}\""
            )
        };
        let shared = |bench: &Bench| -> Tree {
            let mut tree = bench.tree();
            tree.retain(|path, _| path.starts_with("./shared") || path.starts_with("./saved"));
            tree
        };
        std::thread::scope(|scope| {
            for (component, folder) in cases {
                scope.spawn(move || {
                    for removal in [false, true] {
                        if removal && component == Component::Octos {
                            continue;
                        }
                        let change = |bench: &Bench| {
                            if removal {
                                bench.removal()
                            } else {
                                Change::Update(bench.update)
                            }
                        };
                        let bench = Bench::new(component);
                        bench.shell(&moved(folder));
                        let before = bench.tree();
                        let (code, said) = bench.run(&change(&bench).script());
                        assert!(code == Some(1) && said.contains(" is a link"), "{said}");
                        assert_eq!(bench.tree(), before, "{folder}");

                        // Right before the first file is moved away.
                        let bench = Bench::new(component);
                        bench.tools(&format!(
                            "case \"$*\" in *' '*/change/old.json) ({});; esac",
                            moved(folder)
                        ));
                        let (code, said) = bench.run(&change(&bench).script());
                        assert!(code == Some(1) && said.contains(" is a link"), "{said}");
                        let both = shared(&bench);
                        for (name, _) in bench.update.from.release.files {
                            let kept = both.keys().filter(|path| {
                                path.ends_with(&format!("/{name}")) && !path.contains("/change/")
                            });
                            let inside = component.folder().starts_with(folder);
                            assert!(!inside || kept.count() == 2, "{folder} {name}: {both:?}");
                        }

                        // After a change was cut off.
                        for step in ["backed-up", "in-place", "committed"] {
                            let bench = Bench::new(component);
                            let change = change(&bench);
                            review_pause(&bench, change, step);
                            bench.shell(&moved(folder));
                            let before = bench.tree();
                            let (code, said) = bench.recover(change);
                            assert!(code == Some(1) && said.contains(" is a link"), "{said}");
                            assert_eq!(bench.tree(), before, "{folder} {step}");
                        }
                    }
                });
            }
        });
    }

    /// Two windows: the second one finds the first one running, whichever it is, and leaves it be.
    #[cfg(unix)]
    #[test]
    fn one_change_at_a_time() {
        let bench = Bench::new(Component::Octoscode);
        let before = bench.tree();
        let root = bench.root.path().display().to_string();
        let tools = tools().display();
        // Another update and a recovery start while the first one downloads.
        for (name, script) in [
            ("second", Change::Update(bench.update).script()),
            ("third", recovery(Change::Update(bench.update))),
            ("fourth", bench.removal().script()),
        ] {
            let script = script.replace("/proc/", &format!("{root}/proc/"));
            std::fs::write(bench.root.path().join(name), script).unwrap();
        }
        bench.tool(
            "curl",
            &format!(
                "(PATH='{tools}':$PATH; exec 9<&-; sh '{root}/second'; echo \"second $?\"; sh '{root}/third'; echo \"third $?\"; sh '{root}/fourth'; echo \"fourth $?\") >&2\nexec '{tools}/curl' \"$@\""
            ),
        );
        let (code, said) = bench.update();
        assert_eq!(code, Some(0), "{said}");
        for wanted in [
            "Not updated: another change is still running\nsecond 1\n",
            "Nothing was changed: another change is still running\nthird 1\n",
            "Not removed: another change is still running\nfourth 1\n",
        ] {
            assert!(said.contains(wanted), "{said}");
        }
        assert!(bench.is_updated(&before));

        // An installation holds only its own lock.
        let bench = Bench::new(Component::Octoscode);
        std::fs::create_dir(bench.home.join(bench.store("lock"))).unwrap();
        let before = bench.tree();
        for (code, said) in [bench.update(), bench.remove()] {
            assert!(
                code == Some(1) && said.contains("an installation may be running"),
                "{said}"
            );
            assert_eq!(bench.tree(), before);
        }
    }

    /// So whichever of the files it runs from, and whenever it starts, up to the last one that is
    /// moved. All is as it was then, the program goes on, and the same script works once it ended.
    #[cfg(unix)]
    #[test]
    fn a_program_that_starts_meanwhile_stops_the_change() {
        // Once this was the last thing a tool was called with, this one starts.
        let cases: &[(Component, bool, &str, &str)] = &[
            (Component::Octos, false, "/change/old/clock", "octos"),
            (Component::Octos, false, "/change/old/gone", "gone"),
            (Component::Octos, false, "/change/old.json", "clock"),
            (Component::Octos, false, "/transaction.json", "octos"),
            (Component::Octos, false, "/change/out/octos", "octos"),
            (Component::Octos, false, "/change/out/octos", "clock"),
            (Component::Octos, false, "/change/out/clock", "octos"),
            (Component::Octos, false, "/change/out/gone", "gone"),
            (Component::Octoscode, false, "/change/old.json", "octoscode"),
            (
                Component::Octoscode,
                false,
                "/change/out/octoscode",
                "octoscode",
            ),
            (Component::Octoscode, true, "/change/old.json", "octoscode"),
            (Component::Octoscode, true, "/transaction.json", "octoscode"),
            (
                Component::Octoscode,
                true,
                "/change/out/octoscode",
                "octoscode",
            ),
        ];
        std::thread::scope(|scope| {
            for (component, removal, when, program) in cases {
                scope.spawn(move || {
                    let bench = Bench::new(*component);
                    let before = bench.tree();
                    let change = if *removal {
                        bench.removal()
                    } else {
                        Change::Update(bench.update)
                    };
                    let seen = bench.store(&format!("change/seen/{program}"));
                    let inode = |path: &std::path::Path| {
                        use std::os::unix::fs::MetadataExt;
                        std::fs::metadata(path).unwrap().ino()
                    };
                    let file = bench.home.join(bench.program(program));
                    let was = inode(&file);
                    bench.tools(&format!(
                        "case \"$*\" in *\"$HOME/{}/\"*/change/out/*) echo moved >> \"$BENCH/moved\";; esac; case \"$*\" in *'{when}') if [ -f \"$HOME/{seen}\" ] && [ ! -d \"$BENCH/proc/77\" ]; then /bin/mkdir \"$BENCH/proc/77\"; /bin/ln \"$HOME/{seen}\" \"$BENCH/proc/77/exe\"; fi;; esac",
                        component.folder()
                    ));
                    let (code, said) = bench.run(&change.script());
                    let why = format!("{when} {program}: {said}");
                    let process = bench.root.path().join("proc/77/exe");
                    assert_eq!(inode(&process), was, "{why}");
                    assert_eq!(code, Some(1), "{why}");
                    let running = format!("{program} is running (process 77)");
                    assert!(said.contains(&running), "{why}");
                    assert!(said.contains("is there as before"), "{why}");
                    assert_eq!(bench.tree(), before, "{why}");
                    assert_eq!(inode(&file), was, "the very file: {why}");
                    // It stops at once: before anything is moved, or before the next file is.
                    let moved = std::fs::read_to_string(bench.root.path().join("moved"));
                    let files = bench.update.from.release.files;
                    let last = when.rsplit('/').next().unwrap();
                    let at = files.iter().position(|(name, _)| *name == last);
                    let at = at.filter(|_| when.contains("/out/")).map_or(0, |at| at + 1);
                    assert_eq!(moved.unwrap_or_default().lines().count(), at, "{why}");

                    bench.tools("");
                    std::fs::remove_dir_all(process.parent().unwrap()).unwrap();
                    let (code, said) = bench.run(&change.script());
                    assert_eq!(code, Some(0), "{said}");
                    assert!(bench.is_changed(change, &before), "{said}");
                });
            }
        });
    }

    // Additional sign-off checks. Each test uses a disposable home directory.
    #[cfg(unix)]
    fn signoff_unexpected_file(step: &str, relative: &str) {
        let b = Bench::new(Component::Octoscode);
        let change = b.removal();
        review_pause(&b, change, step);
        let path = b.store(relative);
        assert!(!b.there(&path), "the operation already owns this file");
        b.put(&path, "saved separately");
        let journal = b.store("transaction.json");
        let before = b.read(&journal);
        for _ in 0..2 {
            let (code, said) = b.recover(change);
            assert!(
                b.there(&path),
                "recovery discarded {relative} at {step}: {said}"
            );
            assert_eq!(b.read(&path), "saved separately");
            assert_ne!(code, Some(0), "{said}");
            assert_eq!(b.read(&journal), before);
        }
    }

    #[cfg(unix)]
    #[test]
    fn m3_signoff_prepared_removal_keeps_unrelated_new_file() {
        // A removal never stages a new version.
        signoff_unexpected_file("prepared", "change/new/octoscode");
    }

    #[cfg(unix)]
    #[test]
    fn m3_signoff_recovery_keeps_unexpected_directory() {
        // The script can create a regular file called copy, never a folder with personal files.
        signoff_unexpected_file("in-place", "change/copy/notes.txt");
    }

    #[cfg(unix)]
    #[test]
    fn m3_signoff_committed_cleanup_keeps_hidden_file() {
        signoff_unexpected_file("committed", "change/old/..notes");
    }

    #[cfg(unix)]
    #[test]
    fn m3_signoff_normal_unknown_file_control() {
        signoff_unexpected_file("committed", "change/old/notes.txt");
    }

    // A second tab starts the program during backup. The bench's proc/77/exe
    // stands for a running process just as in the existing running-program tests.
    #[cfg(unix)]
    fn signoff_busy_during_backup(component: Component) {
        let b = Bench::new(component);
        let change = match component {
            Component::Octos => Change::Update(b.update),
            Component::Octoscode => b.removal(),
        };
        let before = b.tree();
        b.tools(&format!(
            r#"case "$*" in *"/change/old/{}")
    mkdir "$BENCH/proc/77" && ln "$HOME/{}" "$BENCH/proc/77/exe"
    ;;
esac"#,
            component.name(),
            component.program()
        ));
        let (code, said) = b.run(&change.script());
        let active = b.root.path().join("proc/77/exe");
        assert!(active.is_file(), "fixture did not start");
        assert_ne!(
            code,
            Some(0),
            "operation completed with a running program: {said}"
        );
        for (name, _) in b.update.from.release.files {
            let path = b.program(name);
            assert_eq!(b.read(&path), before[&format!("./{path}")]);
        }
        assert_eq!(b.read(&b.record()), before[&format!("./{}", b.record())]);
    }

    #[cfg(unix)]
    #[test]
    fn m3_signoff_octos_starts_during_backup() {
        signoff_busy_during_backup(Component::Octos);
    }

    #[cfg(unix)]
    #[test]
    fn m3_signoff_octoscode_starts_during_backup() {
        signoff_busy_during_backup(Component::Octoscode);
    }

    #[cfg(unix)]
    #[test]
    fn m3_signoff_running_before_backup_control() {
        for component in Component::ALL {
            let b = Bench::new(component);
            let before = b.tree();
            let process = b.root.path().join("proc/77");
            std::fs::create_dir(&process).unwrap();
            std::fs::hard_link(b.home.join(component.program()), process.join("exe")).unwrap();
            let (code, said) = match component {
                Component::Octos => b.update(),
                Component::Octoscode => b.remove(),
            };
            assert_ne!(code, Some(0), "{said}");
            assert!(said.contains("running"), "{said}");
            assert_eq!(before, b.tree());
        }
    }

    /// The downloader has staged the archive but has not returned to the updater.
    /// A separate, ordinary file takes the place of an extraction target, or
    /// appears where it will write a record or journal step.
    #[cfg(unix)]
    fn check_during_download(component: Component, dest: &str, interrupt: bool) {
        let b = Bench::new(component);
        let before = b.tree();
        let path = b.store(&format!("change/{dest}"));
        let stop = if interrupt { "kill -9 \"$PPID\"" } else { ":" };
        b.tool(
            "curl",
            &format!(
                r#"set -e
'{}/curl' "$@"
printf 'saved separately' > "$BENCH/saved"
mv -f "$BENCH/saved" "$HOME/{path}"
echo placed > "$BENCH/placed"
{stop}"#,
                tools().display()
            ),
        );
        let (code, said) = b.update();
        assert!(b.root.path().join("placed").exists(), "{said}");
        let current = || std::fs::read(b.home.join(&path)).ok();
        let saved = Some(b"saved separately".to_vec());
        assert_eq!(current(), saved, "lost {dest}, status {code:?}: {said}");
        assert_ne!(code, Some(0), "{said}");
        let change = Change::Update(b.update);
        for _ in 0..2 {
            let (code, said) = b.recover(change);
            assert_ne!(code, Some(0), "{said}");
            assert_eq!(current(), saved, "{said}");
        }
        std::fs::remove_file(b.home.join(&path)).unwrap();
        let (code, said) = b.recover(change);
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(b.tree(), before);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octos_target() {
        check_during_download(Component::Octos, "new/clock", false);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octoscode_target() {
        check_during_download(Component::Octoscode, "new/octoscode", false);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octos_interrupted_control() {
        check_during_download(Component::Octos, "new/clock", true);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octoscode_interrupted_control() {
        check_during_download(Component::Octoscode, "new/octoscode", true);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octos_record() {
        check_during_download(Component::Octos, "record.json", false);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octoscode_record() {
        check_during_download(Component::Octoscode, "record.json", false);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octos_step() {
        check_during_download(Component::Octos, "step", false);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octoscode_step() {
        check_during_download(Component::Octoscode, "step", false);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octos_record_interrupted_control() {
        check_during_download(Component::Octos, "record.json", true);
    }

    #[cfg(unix)]
    #[test]
    fn m3_active_octoscode_step_interrupted_control() {
        check_during_download(Component::Octoscode, "step", true);
    }

    // After an update is cut off before the workspace exists, an
    // unrelated file can have the same name as a future download or unpacked file.
    #[cfg(unix)]
    fn recheck_prepared_update(component: Component, relative: &str) {
        let b = Bench::new(component);
        let change = Change::Update(b.update);
        let before = b.tree();
        review_pause(&b, change, "prepared");
        let journal = b.store("transaction.json");
        let text = b.read(&journal);
        let work = b.store("change");
        assert!(!b.there(&work), "fixture must stop before any download");
        let path = b.store(relative);
        b.put(&path, "unrelated file saved after interruption");
        for _ in 0..2 {
            let (code, said) = b.recover(change);
            assert!(b.there(&path), "lost {relative}: {said}");
            assert_eq!(b.read(&path), "unrelated file saved after interruption");
            assert_ne!(code, Some(0), "{said}");
            assert_eq!(b.read(&journal), text);
        }
        // Once the unrelated file is out of the way, a retry is safe.
        std::fs::remove_file(b.home.join(path)).unwrap();
        let (code, said) = b.recover(change);
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(b.tree(), before);
    }

    #[cfg(unix)]
    #[test]
    fn m3_recheck_before_download_archive() {
        recheck_prepared_update(Component::Octos, "change/new.tar.gz");
    }

    #[cfg(unix)]
    #[test]
    fn m3_recheck_before_download_extracted_file() {
        recheck_prepared_update(Component::Octos, "change/new/clock");
    }

    #[cfg(unix)]
    #[test]
    fn m3_recheck_before_download_control() {
        recheck_prepared_update(Component::Octos, "change/new/notes.txt");
    }

    #[cfg(unix)]
    #[test]
    fn m3_recheck_before_download_octoscode_archive() {
        recheck_prepared_update(Component::Octoscode, "change/new.tar.xz");
    }

    #[cfg(unix)]
    #[test]
    fn m3_recheck_before_download_octoscode_extracted_file() {
        recheck_prepared_update(Component::Octoscode, "change/new/octoscode");
    }

    #[cfg(unix)]
    #[test]
    fn m3_recheck_before_download_octoscode_control() {
        recheck_prepared_update(Component::Octoscode, "change/new/notes.txt");
    }

    /// A journal, or a folder for the change, that is not this change's stays as it is.
    #[cfg(unix)]
    #[test]
    fn what_it_does_not_know_is_left_alone() {
        let bench = Bench::new(Component::Octoscode);
        bench.put(&bench.store("change/mine"), "mine");
        let before = bench.tree();
        let (code, said) = bench.update();
        assert!(
            code == Some(1) && said.contains("change is there already"),
            "{said}"
        );
        assert_eq!(bench.tree(), before);

        let (_, uid) = bench.shell("id -u");
        let change = Change::Update(bench.update);
        let good = change.entry().replace("$install_id", "tRans1");
        let good = good
            .replace("$(id -u)", uid.trim())
            .replace("$1", "in-place");
        for journal in [
            String::new(),
            good.replace("9.1.0", "9.2.0"),
            bench.removal().entry().replace("$1", "in-place"),
            good.replace("in-place", "no-step"),
            good.replace("in-place", ""),
            good.replace(uid.trim(), "4294967"),
            good.replace("tRans1", "oTher1"),
            good.replace("aB3xyz", "oTher1"),
            good.replace("{\n  \"s", "{\n  \"x\": 1,\n  \"s"),
        ] {
            bench.put(&bench.store("transaction.json"), &journal);
            let before = bench.tree();
            let (code, said) = bench.run(&recovery(change));
            assert_eq!(code, Some(1), "{said}");
            assert!(said.contains("is not what you read about"), "{said}");
            assert_eq!(bench.tree(), before);
        }
        // Its own journal, while a program runs from the files it would move.
        bench.put(&bench.store("transaction.json"), &good);
        let proc = bench.root.path().join("proc/77");
        std::fs::create_dir(&proc).unwrap();
        let program = bench.home.join(bench.program("octoscode"));
        std::os::unix::fs::symlink(program, proc.join("exe")).unwrap();
        let before = bench.tree();
        let (code, said) = bench.run(&recovery(change));
        assert!(
            code == Some(1) && said.contains("is running (process 77)"),
            "{said}"
        );
        assert_eq!(bench.tree(), before);
    }
}
