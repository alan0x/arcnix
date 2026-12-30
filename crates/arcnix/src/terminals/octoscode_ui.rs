//! Octoscode on the connected server: what the account has of it, the dialog that reviews its
//! installation or a change of it, or opens it, and its command in a new terminal tab for the
//! person to start.
//!
//! What was found is a [`Discovery`]. It belongs to one connection, lives as long as it does, and
//! is what App Center and the terminal go by. A [`View`] is one opening of the dialog: a folder, or
//! a script under review. Neither outlives a disconnect, and an answer reaches only the connection
//! that asked.
//!
//! Octoscode works on the server by itself. Nothing here gives it the copilot's rights or limits:
//! the dialog says so before it opens, and says that its provider key is its own. Arcnix hands it a
//! command line and nothing else.
use arcnix_core::connection::host::HostOs;
use arcnix_core::software::octoscode::{Backend, Found, Program};
use arcnix_core::software::octoscode_install::Refusal;
use arcnix_core::software::octoscode_management::{Change, Leftover, Plan, Step, Task};
use arcnix_core::software::octoscode_records::{Component, Release};
use arcnix_core::software::user_apps::{self, Decision, Facts};

use crate::i18n::desktop as i18n;
use crate::i18n::desktop::btn;
use crate::server_apps_worker::{Action as AppAction, Reply};
use crate::software::user_apps_ui::Folder;
use crate::*;

/// Whether this build offers Octoscode (the `octoscode` feature, Octos M3a). Off in every release
/// until it is accepted. No copilot gate turns it on, and it turns none of them on.
pub(crate) const AVAILABLE: bool = cfg!(feature = "octoscode");

const RUNS: &str = "Octoscode is a separate agent that runs on this server, with all the rights of the account you are signed in with.";
const RUNS_AS_ROOT: &str = "Octoscode is a separate agent that runs on this server. This account is root, so it can change anything here.";
const RUNS_UNKNOWN: &str = "Octoscode is a separate agent that runs on this server, with all the rights of the account you are signed in with. Arcnix could not check whether that is root.";
const APPROVALS: &str = "Arcnix does not supervise it. Copilot's approvals, redaction and activity log do not apply. Octoscode follows its own permission mode, which you change there with /permissions. In Full Access it does not ask before it acts.";
const CREDENTIALS: &str = "It uses its own AI provider key, which you enter in Octoscode and which is kept on this server. Arcnix never sends the key saved on this computer.";
const STAYS: &str = "Octoscode starts Octos in the background. It may keep running after you close the terminal. Other sessions may also use it.";

const LOOKING: &str = "Looking for Octoscode on this server…";
const CHECKING: &str = "Checking the versions…";
pub(crate) const NOT_CHECKED: &str = "Arcnix has not run these programs. Check versions runs each of them once, with --version only, and compares the files Arcnix has a record for.";
const NOT_FOUND: &str = "Octoscode was not found for this account. Arcnix looked where the account's login shell finds programs, and in the usual install folders.";
const NO_BACKEND: &str = "The Octos server that Octoscode needs was not found. Octoscode would normally download it when it starts; Arcnix turns that off, so it will stop with an error unless its settings name another server.";
const OLD_BACKEND: &str =
    "The Octos server found is too old for Octoscode. Update it on the server first.";
const START: &str =
    "Arcnix types this command into a new terminal tab. Press Enter there to start Octoscode.";

const INSTALLS: &str = "Arcnix can install the missing programs for this account, in its home folder. They are fixed versions from the publisher's releases on GitHub, checked against the SHA-256 digests in the script. This server downloads up to 110 MB.";
const BUNDLED: &str = "Arcnix will send its Octos 2.1.0 compatibility build over SSH with the script when you choose Put in terminal. The script verifies its SHA-256 digest before unpacking. If Octoscode is missing, the server downloads it from GitHub.";
const INSTALL_LIMITS: &str = "The script needs no administrator access, starts no service, changes no shell profile and replaces no program and no file it does not know. It does not set up an AI provider key. It leaves a record of the files it installed in ~/.arcnix/user-apps/octoscode, so that Arcnix can tell them from others later.";
const INSTALL_START: &str = "Read the script first. Arcnix saves it as a private file in the home folder and types a line into a new terminal tab. The line checks that the file is still this script, then runs it. Press Enter there to install, then choose Look again in App Center.";
const NO_PLATFORM: &str = "Arcnix has no Octoscode installation for this system. Install it on the server as its publisher describes.";
const NO_GLIBC: &str = "Arcnix could not confirm a compatible glibc version. Check the server version and requirements in App Center.";
pub(crate) const UNFINISHED: &str = "An operation may still be running or may have stopped early. Check the server terminals and installation records before retrying. Leave ~/.arcnix/user-apps/octoscode/lock in place until you confirm it is stale.";
const RECORDS: &str = "Arcnix cannot verify the folder ~/.arcnix/user-apps/octoscode or its contents for this account. Installation is paused. Keep the files in place and check their origin.";
const PLAN_CHANGED: &str =
    "What this account has changed since the script was shown. Review the installation again.";
const CHANGE_CHANGED: &str = "What this account has is not what it was when you chose this. Nothing was changed. Look at Octoscode's page in App Center again.";
const UPDATE_KEEPS: &str = "Settings, keys, conversations and projects stay as they are, and no other program is changed. What is replaced is kept until the update is done, and put back if anything goes wrong.";
const CLOSE_OCTOSCODE: &str =
    "Close Octoscode in every terminal first: the script stops while it runs.";
const UPDATE_OCTOS: &str = "This update affects every program using this copy of Octos. The script stops if it is running. Before stopping this instance, check which sessions and programs use it.";
const REMOVAL_KEEPS: &str = "Settings, keys, conversations and projects stay on the server, and so does every other program, also another copy of Octoscode.";
const REMOVAL_OCTOS: &str =
    "Octos and its files stay. Other programs may still be using this instance.";
const REMOVAL_AGREE: &str = "Remove Octoscode from this account";
const REMOVED: &str = "The Octoscode that Arcnix installed is gone. Settings, keys, conversations and projects were left as they are.";
const CHANGE_START: &str = "Read the script first. Arcnix saves it as a private file in the home folder and types a line into a new terminal tab. The line checks that the file is still this script, then runs it. Press Enter there to start it, then choose Look again in App Center.";
const RECOVERY_DONE: &str =
    "It was done. The script clears what it left, and changes nothing else.";
const RECOVERY_UNDO: &str = "The script undoes it. It touches only what belongs to it, keeps everything if someone else changed something meanwhile, and stops if it is still running.";
const UNKNOWN_CHANGE: &str = "Arcnix cannot identify this operation. Keep the journal and backups. Check whether it is still running. If it stopped, use the version of Arcnix that started it to review recovery.";
const LOCATING: &str = "Asking the server which folder the terminal is in…";
const CHECKING_FOLDER: &str = "Checking the folder on this server…";
const NO_FOLDER: &str = "This account cannot open that folder: it is not there, or access is denied. Nothing was started. Choose another folder.";
const BAD_FOLDER: &str =
    "The folder's path is too long, or has a character in it that does not show, such as a tab.";
const FOLDER_UNKNOWN: &str = "The terminal did not say which folder it is in, so Octoscode will start in the home folder. Enter another one to start there.";
const SAVED: &str = "The script is saved on the server, and nothing has run yet. Put in terminal types the line that runs it.";

/// What this connection knows of Octoscode for its account.
#[derive(Clone, Default)]
pub(crate) struct Discovery {
    /// The last answer, kept while a newer one is awaited.
    found: Option<Found>,
    pending: Option<u64>,
    /// The pending request is a version check. It says nothing about where the programs are: only
    /// a search does, and one that is asked for meanwhile takes the check's place.
    checking: bool,
    /// Why the last search failed. Only a search that succeeds clears it.
    failed: String,
    /// Why the last version check failed. What was found is still there.
    check_error: String,
    /// What the script is for whose line was typed into a terminal. Whether it ran is not known.
    waiting: Option<Plan>,
    /// A search found that what a removal was for is gone.
    removed: bool,
    /// Look once more when something other than the terminal is in front again.
    look_again: bool,
    /// The server said that its system is none Octoscode runs on.
    unsupported: bool,
}

impl Discovery {
    pub(crate) fn found(&self) -> Option<&Found> {
        self.found.as_ref()
    }
    pub(crate) fn busy(&self) -> bool {
        self.pending.is_some()
    }
    /// Whether a search is under way, not a version check.
    fn searching(&self) -> bool {
        self.pending.is_some() && !self.checking
    }
    /// Whether a script was put in a terminal and nothing showed yet that it is done with.
    pub(crate) fn waiting(&self) -> bool {
        self.waiting.is_some()
    }
    /// Why the last search or check failed.
    pub(crate) fn error(&self) -> &str {
        if self.failed.is_empty() {
            &self.check_error
        } else {
            &self.failed
        }
    }
    fn untouched(&self) -> bool {
        self.found.is_none() && self.pending.is_none() && self.failed.is_empty()
    }
    /// Whether something was found and not run yet.
    pub(crate) fn unchecked(&self) -> bool {
        self.found.as_ref().is_some_and(|found| {
            !found.checked && (found.octoscode.is_some() || found.octos.is_some())
        })
    }

    /// Whether the versions can be checked now: only of what the last search found.
    pub(crate) fn can_check(&self) -> bool {
        self.pending.is_none() && self.failed.is_empty() && self.unchecked()
    }

    /// As after the line of a script was typed.
    #[cfg(test)]
    pub(crate) fn wait_for_test(&mut self, plan: Plan) {
        self.waiting = Some(plan);
        self.look_again = true;
    }
    #[cfg(test)]
    pub(crate) fn answer_for_test(&mut self, found: Found) {
        *self = Self {
            found: Some(found),
            ..Self::default()
        };
    }
}

/// A command and the folder it was shown with. Both go to one new tab of this session, or nowhere.
#[derive(Clone, PartialEq)]
struct Start {
    command: String,
    directory: String,
    /// The request that asks for the folder; `None` once it is there.
    pending: Option<u64>,
}

/// One opening of the dialog.
#[derive(Clone, Default)]
pub(crate) struct View {
    /// The folder to start in, exactly as it is shown: it is checked, compared and opened as it
    /// is. Only an empty one means the home folder.
    directory: String,
    /// The request that asks the terminal it was opened from for its folder. The answer is taken
    /// once, and only while nothing was typed.
    locating: Option<u64>,
    /// It was asked for where a folder is expected, and that one is not known.
    unknown: bool,
    /// What is to be opened, until its folder is known to be there.
    start: Option<Start>,
    /// What the person asked to review.
    review: Option<Task>,
    /// The check a change is based on: the search the review starts with has to find the same.
    checked: Option<Found>,
    /// What is under review, as it was shown. Its script is the one that is saved.
    plan: Option<Plan>,
    /// The script is being saved.
    saving: Option<u64>,
    /// The line that runs the saved script, until its tab is open.
    installer: Option<String>,
    /// The person ticked that Octoscode is to be removed. Nothing of a removal is saved before.
    agreed: bool,
    error: String,
}

#[cfg(test)]
impl View {
    pub(crate) fn folder_for_test(&self) -> &str {
        &self.directory
    }
}

/// Whether the server's system is one Octoscode runs on; `None` until that is known. It is the
/// connection's own answer: what App Center knows of the server's packages plays no part.
fn supported(s: &State) -> Option<bool> {
    let known = &s.octoscode_discovery;
    if known.unsupported {
        return Some(false);
    }
    if known.found.is_some() {
        return Some(true);
    }
    let host = s.server_apps.applications.host;
    host.or(s.metrics.remote_platform)
        .map(|host| matches!(host, HostOs::Linux | HostOs::MacOs))
}

/// Whether this session has an account on a server at all: this computer needs no help from Arcnix.
fn has_account(s: &State) -> bool {
    AVAILABLE && s.connected && s.local_desktop.is_none()
}

/// Whether to look for it. On a system that is not known yet, looking finds that out.
pub(crate) fn may_look(s: &State) -> bool {
    has_account(s) && supported(s) != Some(false)
}

/// Whether to show it: on a system it runs on. While the system is not known it is not shown,
/// unless looking failed, which is for the person to see and try again.
pub(crate) fn offered(s: &State) -> bool {
    has_account(s) && supported(s).unwrap_or(!s.octoscode_discovery.failed.is_empty())
}

/// What to say and offer about Octoscode, wherever it is.
pub(crate) fn decision(s: &State) -> Decision {
    let known = &s.octoscode_discovery;
    user_apps::decide(Facts {
        found: known.found.as_ref(),
        looking: known.pending.is_some(),
        failed: !known.failed.is_empty(),
        waiting: known.waiting(),
        terminal: s.terminal_available(),
    })
}

/// Whether it is offered outside App Center: only once it was found.
pub(crate) fn shortcut(s: &State) -> bool {
    offered(s) && decision(s).shortcut
}

fn on_server(s: &State) -> bool {
    s.connected && s.local_desktop.is_none() && s.terminal_available()
}

fn showing(s: &State) -> bool {
    s.dialog == Some(Dialog::Octoscode)
}

fn idle(s: &State) -> bool {
    on_server(s)
        && s.octoscode_discovery.pending.is_none()
        && s.octoscode.saving.is_none()
        && !checking_folder(s)
}

fn checking_folder(s: &State) -> bool {
    let start = s.octoscode.start.as_ref();
    start.is_some_and(|start| start.pending.is_some())
}

/// Whether to say that it starts in the home folder because the terminal's is not known.
fn folder_unknown(s: &State) -> bool {
    s.octoscode.unknown && s.octoscode.directory.is_empty()
}

/// Whether the script under review may be saved or its line typed: not while, or after, a search
/// that did not confirm what it is for, and a removal only if the person ticked it.
fn confirmed(s: &State) -> bool {
    idle(s) && s.octoscode_discovery.failed.is_empty() && (s.octoscode.agreed || !removing(s))
}

/// Whether the script that would remove Octoscode is shown.
fn removing(s: &State) -> bool {
    matches!(s.octoscode.plan, Some(Plan::Change(Change::Removal(_))))
}

/// The command to open it, or `None` while there is nothing to open.
fn command(s: &State) -> Option<String> {
    let decision = decision(s);
    if decision.action != user_apps::Action::Open && !decision.open_anyway {
        return None;
    }
    s.octoscode_discovery.found.as_ref()?.command().ok()
}

/// The folder to start in, as it is shown; `Err` when that is none. Nothing is cleaned up: a space
/// at the end is part of a folder's name, and without it the path is another folder's.
fn directory(s: &State) -> Result<Option<&str>, &'static str> {
    let folder = &*s.octoscode.directory;
    if folder.is_empty() {
        Ok(None)
    } else if terminal::directory_supported(folder) {
        Ok(Some(folder))
    } else if folder.starts_with('/') {
        Err(BAD_FOLDER)
    } else {
        Err("Enter the folder's full path, starting with /")
    }
}

/// Another folder was typed. An answer about the one before opens nothing any more, also when that
/// one is typed again.
fn edit_directory(s: &mut State, directory: String) {
    if s.octoscode.directory != directory {
        s.octoscode.directory = directory;
        s.octoscode.start = None;
        s.octoscode.locating = None;
    }
}

/// Whether the dialog offers to open it: not while an installation is reviewed.
fn opens(s: &State) -> bool {
    s.octoscode.review.is_none() && command(s).is_some()
}

fn ready(s: &State) -> bool {
    idle(s) && opens(s) && s.octoscode.locating.is_none()
}

/// Whether the dialog, opened for something else, offers the installation too.
fn installable(s: &State) -> bool {
    let found = s.octoscode_discovery.found.as_ref();
    s.octoscode.review.is_none()
        && s.octoscode.plan.is_none()
        && s.octoscode_discovery.failed.is_empty()
        && found.is_some_and(|found| found.installation().is_ok())
}

/// Whether what is under review changes what is there. Then nothing about opening it is said.
fn changing(s: &State) -> bool {
    !matches!(s.octoscode.review, None | Some(Task::Install))
}

/// The program, as people call it.
fn title(component: Component) -> &'static str {
    match component {
        Component::Octoscode => "Octoscode",
        Component::Octos => "Octos",
    }
}

fn update_line(from: &Release, to: &Release) -> String {
    let name = title(from.component);
    format!(
        "This updates {name} {}, which Arcnix installed, to version {}. The package comes from the publisher's releases on GitHub and is checked against the SHA-256 digests in the script.",
        from.version, to.version
    )
}

/// What is said of the change under review, above its script.
fn change_lines(s: &State) -> Vec<String> {
    let found = s.octoscode_discovery.found.as_ref();
    match &s.octoscode.plan {
        Some(Plan::Change(Change::Update(update))) => {
            let mut lines = vec![
                update_line(update.from.release, update.to),
                UPDATE_KEEPS.into(),
            ];
            match update.from.release.component {
                Component::Octoscode => lines.push(CLOSE_OCTOSCODE.into()),
                Component::Octos => {
                    lines.push(UPDATE_OCTOS.into());
                    let octoscode = found.and_then(|found| found.octoscode.as_ref());
                    if let Some(program) = octoscode
                        && program.owner.release().is_none()
                    {
                        lines.push(format!(
                            "The Octoscode at {} was not installed by Arcnix. It uses this Octos too.",
                            program.path
                        ));
                    }
                }
            }
            lines
        }
        Some(Plan::Recover(interrupted)) => vec![
            unfinished(s).unwrap_or_default(),
            match interrupted.step {
                Step::Committed => RECOVERY_DONE,
                Step::Prepared | Step::BackedUp | Step::InPlace => RECOVERY_UNDO,
            }
            .into(),
        ],
        Some(Plan::Change(Change::Removal(removed))) => {
            let path = found.and_then(|found| Some(&*found.octoscode.as_ref()?.path));
            let mut lines = vec![
                format!(
                    "This removes Octoscode {}, which Arcnix installed: the program {} and Arcnix's record of it.",
                    removed.release.version,
                    path.unwrap_or_default()
                ),
                REMOVAL_KEEPS.into(),
            ];
            if found.is_some_and(|found| found.octos.is_some()) {
                lines.push(REMOVAL_OCTOS.into());
            }
            lines.push(CLOSE_OCTOSCODE.into());
            lines
        }
        Some(Plan::Install(_)) | None => Vec::new(),
    }
}

/// What to say once Arcnix's Octoscode was removed: that it is, and which one opens now, if there
/// is another.
pub(crate) fn removed(s: &State) -> Option<String> {
    let known = &s.octoscode_discovery;
    let found = known.found.as_ref().filter(|_| known.removed)?;
    Some(match &found.octoscode {
        None => REMOVED.into(),
        Some(program) => format!(
            "The Octoscode that Arcnix installed is gone. Octoscode now opens from {}, which was installed outside Arcnix.",
            program.path
        ),
    })
}

/// What to know of a change that did not end, or of an installation.
pub(crate) fn unfinished(s: &State) -> Option<String> {
    let found = s.octoscode_discovery.found.as_ref()?;
    match found.leftover {
        Some(Leftover::Known(interrupted)) => {
            let from = interrupted.change.before();
            let name = title(from.component);
            Some(match interrupted.change {
                Change::Update(update) => format!(
                    "The update of {name} {} to version {} is still running for this account, or was cut off.",
                    from.version, update.to.version
                ),
                Change::Removal(_) => format!(
                    "The removal of {name} {} is still running for this account, or was cut off.",
                    from.version
                ),
            })
        }
        Some(Leftover::Unknown) => Some(UNKNOWN_CHANGE.into()),
        None => found.unfinished.then(|| UNFINISHED.into()),
    }
}

/// Why nothing can be installed here, when something is missing.
pub(crate) fn refusal(s: &State) -> Option<String> {
    let refusal = match s.octoscode_discovery.found.as_ref()?.installation() {
        Err(Refusal::Platform) => Some(NO_PLATFORM),
        Err(Refusal::Glibc) => Some(NO_GLIBC),
        // Said by `problem`, or here when Octoscode itself is missing too.
        Err(Refusal::OldOctos) => Some(OLD_BACKEND),
        Err(Refusal::Unfinished | Refusal::Interrupted) => return unfinished(s),
        Err(Refusal::Records) => Some(RECORDS),
        Err(Refusal::Nothing) | Ok(_) => None,
    };
    refusal.map(str::to_owned)
}

/// The account, as the server names it, and the server, as the person does.
pub(crate) fn account(s: &State) -> String {
    let Some(profile) = selected_profile(s) else {
        return String::new();
    };
    let name = s
        .octoscode_discovery
        .found
        .as_ref()
        .map(|found| &*found.account)
        .filter(|name| !name.is_empty())
        .unwrap_or(&profile.username);
    format!("{name} @ {}", profile.name)
}

fn describe(name: &str, program: &Program) -> String {
    match &program.version {
        Some(version) => format!("{name} {version} · {}", program.path),
        None => format!("{name} · {}", program.path),
    }
}

/// What the account can do, as the server said it.
pub(crate) fn rights(s: &State) -> &'static str {
    match s.octoscode_discovery.found.as_ref().map(|found| found.root) {
        Some(Some(true)) => RUNS_AS_ROOT,
        Some(None) => RUNS_UNKNOWN,
        Some(Some(false)) | None => RUNS,
    }
}

/// What stands in the way, or may.
pub(crate) fn problem(s: &State) -> Option<&'static str> {
    let found = s.octoscode_discovery.found.as_ref()?;
    if found.octoscode.is_none() {
        return Some(NOT_FOUND);
    }
    match found.backend() {
        Backend::Missing => Some(NO_BACKEND),
        Backend::Old => Some(OLD_BACKEND),
        Backend::Ready | Backend::Unknown => None,
    }
}

impl Ui {
    /// Looks for Octoscode once for each connection, when the server's desktop is in front: its
    /// entries are in many places there. After an installation was typed in a terminal, it looks
    /// once more when the person leaves that.
    pub(crate) fn octoscode_enter(&self) {
        let look = self.state.revise(|s| {
            // The desktop itself is no workspace page.
            let shown = server_desktop::visible(s) || navigation::workspace_visible(s);
            if !may_look(s) || !shown {
                return false;
            }
            let page = s.workspace_page.base();
            let known = &mut s.octoscode_discovery;
            if page == WorkspacePage::Terminal {
                known.look_again |= known.waiting();
                known.untouched()
            } else {
                known.untouched() || !known.searching() && std::mem::take(&mut known.look_again)
            }
        });
        if look {
            self.find_octoscode();
        }
    }

    /// Opens the dialog that starts it. The folder is the one it was asked for in: what happens
    /// elsewhere meanwhile does not change it.
    pub(crate) fn open_octoscode(&self, folder: impl Into<Folder>) {
        let mut view = View::default();
        let mut terminal = None;
        match folder.into() {
            Folder::Home => {}
            Folder::Unknown => view.unknown = true,
            Folder::Terminal(session) => terminal = Some(session),
            Folder::At(directory) => view.directory = directory,
        }
        if self.show_octoscode(view)
            && let Some(terminal) = terminal
        {
            let action = AppAction::TerminalLocation(terminal);
            let result = self.submit_worker(Action::ServerApps(action));
            self.state.revise(|s| {
                s.octoscode.unknown = result.is_err();
                s.octoscode.locating = result.ok();
            });
        }
    }

    /// Opens the same dialog to read the script that installs what is missing, or changes what is
    /// there. A change goes by the last check, which the search that starts now has to confirm.
    pub(crate) fn review_octoscode(&self, task: Task) {
        let found = self.state.with(|s| s.octoscode_discovery.found.clone());
        self.show_octoscode(View {
            review: Some(task),
            checked: found.filter(|found| found.checked),
            ..View::default()
        });
    }

    fn show_octoscode(&self, view: View) -> bool {
        let opened = self.state.revise(|s| {
            if !on_server(s) || s.dialog.is_some() {
                return false;
            }
            s.octoscode = view;
            true
        });
        if opened {
            self.open_dialog(Dialog::Octoscode);
            // What is shown was true a while ago. Nothing starts before this answer.
            self.find_octoscode();
        }
        opened
    }

    /// One search at a time: whoever asks meanwhile gets the same answer. A version check is no
    /// answer to that, so the search takes its place, and what the check says later is dropped.
    pub(crate) fn find_octoscode(&self) {
        if !self.state.with(|s| {
            s.connected
                && s.local_desktop.is_none()
                && supported(s) != Some(false)
                && !s.octoscode_discovery.searching()
        }) {
            return;
        }
        let result = self.submit_worker(Action::ServerApps(AppAction::Octoscode));
        self.state.revise(|s| {
            let known = &mut s.octoscode_discovery;
            known.checking = false;
            known.check_error.clear();
            known.pending = result.as_ref().ok().copied();
            if let Err((_, message)) = result {
                known.failed = message.into();
            }
        });
    }

    /// Runs `--version` of the programs the last search found. Only the person asks for it.
    pub(crate) fn check_octoscode(&self) {
        let found = self.state.with(|s| {
            let known = &s.octoscode_discovery;
            (s.connected && known.can_check())
                .then(|| known.found.clone())
                .flatten()
        });
        let Some(found) = found else {
            return;
        };
        let action = AppAction::OctoscodeVersions(Box::new(found));
        let result = self.submit_worker(Action::ServerApps(action));
        self.state.revise(|s| {
            let known = &mut s.octoscode_discovery;
            known.checking = true;
            known.pending = result.ok();
            known.check_error = result.err().map_or("", |(_, message)| message).into();
        });
    }

    /// Stops waiting for a script. What may be running in a terminal goes on.
    pub(crate) fn forget_octoscode_script(&self) {
        self.state.revise(|s| {
            s.octoscode_discovery.waiting = None;
            s.octoscode_discovery.look_again = false;
        });
    }

    /// Types the command into a new tab in the chosen folder. Only the person starts it. The server
    /// is asked for the folder first, while another one can still be chosen here.
    fn start_octoscode(&self) {
        let start = self.state.revise(|s| {
            if !showing(s) || !ready(s) {
                return None;
            }
            s.octoscode.error.clear();
            s.octoscode.start = None;
            if terminal::at_tab_limit(s) {
                s.dialog_error = terminal::tab_limit_message();
                return None;
            }
            match directory(s).map(|directory| directory.map(str::to_owned)) {
                Ok(directory) => {
                    s.dialog_error.clear();
                    Some((command(s)?, directory))
                }
                Err(error) => {
                    s.dialog_error = i18n::translate(error);
                    None
                }
            }
        });
        let Some((command, directory)) = start else {
            return;
        };
        let Some(directory) = directory else {
            self.terminal_with_command_in(command, None);
            return;
        };
        let action = AppAction::TerminalDirectory(directory.clone());
        let result = self.submit_worker(Action::ServerApps(action));
        self.state.revise(|s| match result {
            Ok(serial) => {
                s.octoscode.start = Some(Start {
                    command,
                    directory,
                    pending: Some(serial),
                });
            }
            Err((_, message)) => s.dialog_error = message.into(),
        });
    }

    /// Goes on with what the dialog was waiting for: the folder, or the saved script.
    pub(crate) fn octoscode_ready(&self) {
        let start = self.state.revise(|s| {
            let start = s.octoscode.start.take_if(|start| start.pending.is_none())?;
            // Only what is shown is opened. If it was edited meanwhile, the person asks again.
            let same = showing(s)
                && ready(s)
                && directory(s) == Ok(Some(&start.directory))
                && command(s).as_ref() == Some(&start.command);
            Some(same.then_some(start))
        });
        match start {
            None => self.show_octoscode_installer(),
            Some(Some(start)) => {
                self.terminal_with_command_in(start.command, Some(start.directory));
            }
            Some(None) => {}
        }
    }

    /// Saves the script that is shown, and nothing else, or types its line if it is saved already.
    fn save_octoscode_installer(&self) {
        if self
            .state
            .with(|s| confirmed(s) && s.octoscode.installer.is_some())
        {
            self.show_octoscode_installer();
            return;
        }
        let script = self.state.revise(|s| {
            if !showing(s) || !confirmed(s) || s.octoscode.installer.is_some() {
                return None;
            }
            // Without room for its tab, nothing is written on the server.
            if terminal::at_tab_limit(s) {
                s.dialog_error = terminal::tab_limit_message();
                return None;
            }
            s.dialog_error.clear();
            s.octoscode.start = None;
            s.octoscode.plan.as_ref().map(Plan::script)
        });
        let Some(script) = script else {
            return;
        };
        let action = AppAction::OctoscodeInstaller(script);
        let result = self.submit_worker(Action::ServerApps(action));
        self.state.revise(|s| {
            let view = &mut s.octoscode;
            view.saving = result.ok();
            view.error = result.err().map_or("", |(_, message)| message).into();
        });
    }

    /// Types the line that runs the saved script into a new tab. Only the person starts it. If the
    /// tab can't be opened, the line waits for another try in the dialog.
    pub(crate) fn show_octoscode_installer(&self) {
        let line = self.state.with(|s| {
            let line = s.octoscode.installer.clone();
            line.filter(|_| showing(s) && on_server(s))
        });
        let Some(line) = line else {
            return;
        };
        self.terminal_with_command(line);
        self.state.revise(|s| {
            if !showing(s) {
                let view = std::mem::take(&mut s.octoscode);
                s.octoscode_discovery.waiting = view.plan;
                s.octoscode_discovery.removed = false;
                s.octoscode_discovery.look_again = true;
            }
        });
    }
}

/// Takes the replies this session asked for, and says whether what the dialog waited for is ready
/// (see [`Ui::octoscode_ready`]); other replies are handed back. The session may not be the one in
/// front.
pub(crate) fn apply(
    session: &mut SessionMut<'_>,
    serial: u64,
    result: std::result::Result<Reply, String>,
) -> std::result::Result<bool, Box<std::result::Result<Reply, String>>> {
    let shown = *session.dialog == Some(Dialog::Octoscode);
    let known = &mut *session.octoscode_discovery;
    let view = &mut *session.octoscode;
    if view.saving == Some(serial) {
        view.saving = None;
        if !shown {
            // Closed meanwhile: nothing is typed, now or later.
            *view = View::default();
            return Ok(false);
        }
        match result {
            Ok(Reply::OctoscodeInstaller(line)) => {
                view.installer = Some(line);
                return Ok(true);
            }
            Ok(_) => view.error = "Invalid Octoscode response".into(),
            Err(error) => view.error = error,
        }
        return Ok(false);
    }
    if view.locating == Some(serial) {
        view.locating = None;
        match result {
            Ok(Reply::TerminalLocation(Some(folder))) if terminal::directory_supported(&folder) => {
                view.directory = folder;
            }
            // Why does not matter here: the person is told that it is not known.
            _ => view.unknown = true,
        }
        return Ok(false);
    }
    if let Some(start) = &mut view.start
        && start.pending == Some(serial)
    {
        if !shown {
            *view = View::default();
            return Ok(false);
        }
        let error = match result {
            Ok(Reply::TerminalDirectory(true)) => {
                start.pending = None;
                return Ok(true);
            }
            Ok(Reply::TerminalDirectory(false)) => NO_FOLDER.into(),
            Ok(_) => "Invalid Octoscode response".into(),
            Err(error) => error,
        };
        view.start = None;
        // Above the buttons, where it shows however far the dialog is scrolled.
        *session.dialog_error = error;
        return Ok(false);
    }
    if known.pending != Some(serial) {
        return match result {
            Ok(
                Reply::Octoscode(_)
                | Reply::OctoscodeInstaller(_)
                | Reply::OctoscodeUnsupported
                | Reply::TerminalDirectory(_)
                | Reply::TerminalLocation(_),
            ) => Ok(false),
            other => Err(Box::new(other)),
        };
    }
    known.pending = None;
    if std::mem::take(&mut known.checking) {
        // It leaves the search as it was, and what that found can be opened if the check failed.
        let checked = match (result, &known.found) {
            (Ok(Reply::Octoscode(check)), Some(found)) => found
                .with_check(&check)
                .ok_or_else(|| "Invalid Octoscode response".into()),
            (Ok(_), _) => Err("Invalid Octoscode response".into()),
            (Err(error), _) => Err(error),
        };
        match checked {
            Ok(found) => {
                known.found = Some(found);
                review(known, view);
            }
            Err(error) => known.check_error = error,
        }
        return Ok(false);
    }
    known.failed = match result {
        Ok(Reply::Octoscode(found)) => {
            let found = found.after(known.found.as_ref());
            if let Some(plan) = &known.waiting
                && plan.settled(&found)
            {
                known.removed = matches!(plan, Plan::Change(Change::Removal(_)));
                known.waiting = None;
                known.look_again = false;
            }
            // Arcnix installed it again, here or from another computer.
            known.removed &= !found.recorded;
            known.failed.clear();
            known.found = Some(found);
            review(known, view);
            return Ok(false);
        }
        Ok(Reply::OctoscodeUnsupported) => {
            *known = Discovery {
                unsupported: true,
                ..Discovery::default()
            };
            return Ok(false);
        }
        Ok(_) => "Invalid Octoscode response".into(),
        Err(error) => error,
    };
    Ok(false)
}

/// Keeps the review to what was found last: the script that is shown is never one for something
/// else.
fn review(known: &Discovery, view: &mut View) {
    let Some(task) = view.review else {
        return;
    };
    let now = known.found.as_ref().and_then(|found| {
        let checked = view.checked.as_ref().filter(|_| !found.checked);
        match (task, checked) {
            (Task::Update(_) | Task::Remove, Some(checked)) => {
                found.confirming(checked)?.plan(task)
            }
            _ => found.plan(task),
        }
    });
    let changed = match (&view.plan, &now) {
        // Without a script to install anything, the dialog says why.
        (None, None) => task != Task::Install,
        (None, Some(_)) => false,
        (Some(plan), now) => Some(plan) != now.as_ref(),
    };
    if !changed {
        view.plan = now;
        return;
    }
    let error = match task {
        Task::Install => PLAN_CHANGED,
        Task::Update(_) | Task::Remove | Task::Recover => CHANGE_CHANGED,
    };
    // The folder it was opened for is still the one that is meant.
    *view = View {
        error: error.into(),
        directory: std::mem::take(&mut view.directory),
        locating: view.locating,
        unknown: view.unknown,
        ..View::default()
    };
}

pub(crate) fn dialog(ui: Ui) -> impl Widget {
    let state = ui.state;
    when(state.map(showing), move || {
        modal(ui.clone(), "Octoscode", body(&ui), buttons(&ui))
    })
}

/// What the pending request does.
pub(crate) fn progress(s: &State) -> &'static str {
    if s.octoscode_discovery.checking {
        CHECKING
    } else {
        LOOKING
    }
}

/// Why something can't be installed, or that a change did not end.
fn in_the_way(s: &State) -> Option<String> {
    if changing(s) {
        return None;
    }
    let leftover = s.octoscode_discovery.found.as_ref()?.leftover;
    refusal(s).or_else(|| leftover.and_then(|_| unfinished(s)))
}

fn body(ui: &Ui) -> impl Widget + use<> {
    let state = ui.state;
    let ui = ui.clone();
    let line = move |read: fn(&State) -> Option<String>| {
        when(state.map(move |s| read(s).is_some()), move || {
            text()
                .class("octoscode-program")
                .selectable(true)
                .content(state.map(move |s| read(s).unwrap_or_default()))
        })
    };
    col().class("form-stack octoscode").fill((
        text().class("section-title").content(state.map(account)),
        when(state.map(|s| s.octoscode_discovery.busy()), move || {
            text()
                .class("subtle")
                .content(i18n::bind(state.map(|s| progress(s).to_owned())))
        }),
        when(
            state.map(|s| !s.octoscode_discovery.error().is_empty()),
            move || {
                text().class("error").content(i18n::bind(
                    state.map(|s| s.octoscode_discovery.error().to_owned()),
                ))
            },
        ),
        when(state.map(|s| !s.octoscode.error.is_empty()), move || {
            text()
                .class("error")
                .content(i18n::bind(state.map(|s| s.octoscode.error.clone())))
        }),
        line(|s| {
            let program = s.octoscode_discovery.found.as_ref()?.octoscode.as_ref()?;
            Some(describe("Octoscode", program))
        }),
        line(|s| {
            let program = s.octoscode_discovery.found.as_ref()?.octos.as_ref()?;
            Some(describe("Octos", program))
        }),
        when(
            state.map(|s| !changing(s) && s.octoscode_discovery.unchecked()),
            || text().class("hint").content(i18n::bind(NOT_CHECKED)),
        ),
        when(
            state.map(|s| !changing(s) && problem(s).is_some()),
            move || {
                text().class("octoscode-problem").content(i18n::bind(
                    state.map(|s| problem(s).unwrap_or_default().to_owned()),
                ))
            },
        ),
        when(state.map(|s| !changing(s)), move || {
            col().class("octoscode-facts").fill((
                text().content(i18n::bind(state.map(|s| rights(s).to_owned()))),
                text().content(i18n::bind(APPROVALS)),
                text().content(i18n::bind(CREDENTIALS)),
                text().content(i18n::bind(STAYS)),
            ))
        }),
        when(state.map(|s| in_the_way(s).is_some()), move || {
            text()
                .class("octoscode-problem")
                .content(i18n::bind(state.map(|s| in_the_way(s).unwrap_or_default())))
        }),
        when(state.map(|s| s.octoscode.plan.is_some()), move || {
            col().class("form-stack").fill((
                when(state.map(|s| !changing(s)), move || {
                    col().class("form-stack").fill((
                        text().content(i18n::bind(state.map(|s| {
                            let bundled = matches!(&s.octoscode.plan, Some(Plan::Install(installation)) if installation.bundled());
                            if bundled { BUNDLED } else { INSTALLS }.to_owned()
                        }))),
                        text().content(i18n::bind(INSTALL_LIMITS)),
                    ))
                }),
                each(state.map(change_lines))
                    .key(|line| line.clone())
                    .children(|line| text().content(i18n::bind(line.value.get()))),
                text()
                    .class("fingerprint octoscode-script")
                    .selectable(true)
                    .content(state.map(|s| {
                        let plan = s.octoscode.plan.as_ref();
                        plan.map(Plan::script).unwrap_or_default()
                    })),
                when(state.map(removing), move || {
                    sapid::checkbox()
                        .class("preference-check")
                        .label(i18n::bind(REMOVAL_AGREE))
                        .checked(state.map(|s| s.octoscode.agreed))
                        .enabled(state.map(|s| idle(s) && s.octoscode.installer.is_none()))
                        .on_checked_change(move |agreed| {
                            state.revise(|s| s.octoscode.agreed = agreed);
                        })
                }),
                text().class("hint").content(i18n::bind(state.map(|s| {
                    match (&s.octoscode.installer, changing(s)) {
                        (Some(_), _) => SAVED,
                        (None, false) => INSTALL_START,
                        (None, true) => CHANGE_START,
                    }
                    .to_owned()
                }))),
            ))
        }),
        when(state.map(opens), move || {
            col().class("form-stack").fill((
                field(
                    "Folder to start in (empty for the home folder)",
                    &ui,
                    |s| s.octoscode.directory.clone(),
                    edit_directory,
                ),
                when(state.map(folder_unknown), || {
                    text().class("hint").content(i18n::bind(FOLDER_UNKNOWN))
                }),
                when(state.map(|s| s.octoscode.locating.is_some()), || {
                    text().class("subtle").content(i18n::bind(LOCATING))
                }),
                when(state.map(checking_folder), || {
                    text().class("subtle").content(i18n::bind(CHECKING_FOLDER))
                }),
                text()
                    .class("fingerprint octoscode-command")
                    .selectable(true)
                    .content(state.map(|s| command(s).unwrap_or_default())),
                text().class("hint").content(i18n::bind(START)),
            ))
        }),
    ))
}

fn buttons(ui: &Ui) -> impl IntoChildren + use<> {
    let state = ui.state;
    let (cancel, again, start) = (ui.clone(), ui.clone(), ui.clone());
    let (install, check) = (ui.clone(), ui.clone());
    (
        when(state.map(installable), move || {
            btn("Review installation", move || {
                state.revise(|s| {
                    s.octoscode.review = Some(Task::Install);
                    s.octoscode.error.clear();
                    review(&s.octoscode_discovery, &mut s.octoscode);
                });
            })
            .enabled(state.map(idle))
        }),
        when(
            state.map(|s| !changing(s) && s.octoscode_discovery.unchecked()),
            move || {
                let check = check.clone();
                btn("Check versions", move || check.check_octoscode())
                    .enabled(state.map(|s| idle(s) && s.octoscode_discovery.can_check()))
            },
        ),
        btn("Look again", move || again.find_octoscode()).enabled(state.map(idle)),
        btn("Cancel", move || cancel.close_dialog()),
        when(state.map(|s| s.octoscode.plan.is_some()), move || {
            let install = install.clone();
            btn("Put in terminal", move || {
                install.save_octoscode_installer()
            })
            .class("button primary")
            .enabled(state.map(confirmed))
        }),
        when(state.map(|s| s.octoscode.review.is_none()), move || {
            let start = start.clone();
            btn("Open in terminal", move || start.start_octoscode())
                .class("button primary")
                .enabled(state.map(ready))
        }),
    )
}

#[cfg(test)]
mod tests {
    use arcnix_core::software::octoscode::Program;

    use super::*;
    use crate::automation::copilot_panel::tests::Bench;
    use crate::session_routing::Target;

    fn program(path: &str, version: &str) -> Option<Program> {
        Some(Program {
            path: path.into(),
            version: version.parse().ok(),
            owner: Default::default(),
        })
    }

    fn installed() -> Found {
        Found {
            root: Some(false),
            account: "arcnix".into(),
            home: "/home/arcnix".into(),
            unfinished: false,
            leftover: None,
            recorded: false,
            blocked: false,
            system: "Linux".into(),
            machine: "x86_64".into(),
            glibc: Some((2, 39)),
            checked: true,
            octoscode: program("/home/arcnix/.cargo/bin/octoscode", "0.3.1"),
            octos: program("/home/arcnix/.octos/bin/octos", "2.0.3"),
        }
    }

    /// The dialog, open, with what the server answered.
    fn bench(found: Found) -> Bench {
        let bench = Bench::new();
        // Without the modal around it: the test renderer has no focus to trap.
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        bench.ui.open_octoscode(None);
        answer(&bench, Ok(found));
        bench
    }

    fn answer(bench: &Bench, found: Result<Found, String>) {
        bench.ui.state.revise(|s| {
            s.octoscode_discovery.pending = Some(7);
            let reply = found.map(|found| Reply::Octoscode(Box::new(found)));
            assert!(matches!(apply(&mut s.session_mut(), 7, reply), Ok(false)));
        });
    }

    /// A worker that takes requests and never answers, as long as this is kept.
    fn worker(bench: &Bench) -> impl Fn() -> usize + use<> {
        let (requests, kept) = crate::worker::request_channel();
        bench.ui.state.revise(|s| s.worker = Some((1, requests)));
        // How many of them were about Octoscode, since the last time.
        move || {
            let about = |action: &Action| {
                matches!(
                    action,
                    Action::ServerApps(
                        AppAction::Octoscode
                            | AppAction::OctoscodeVersions(_)
                            | AppAction::OctoscodeInstaller(_)
                            | AppAction::TerminalDirectory(_)
                            | AppAction::TerminalLocation(_)
                    )
                )
            };
            let requests = kept.try_iter();
            requests
                .filter(|(request, _)| about(&request.action))
                .count()
        }
    }

    fn has(bench: &Bench, text: &str) -> bool {
        bench.texts().iter().any(|shown| shown == text)
    }

    /// What it is, who asks before it acts and whose key it uses are said whatever was found, and
    /// the command waits in a new tab for the person's Enter.
    #[test]
    fn it_opens_in_a_new_tab_and_waits_for_enter() {
        let bench = bench(installed());
        let _worker = worker(&bench);
        for text in [
            "Octoscode 0.3.1 · /home/arcnix/.cargo/bin/octoscode",
            "Octos 2.0.3 · /home/arcnix/.octos/bin/octos",
            RUNS,
            APPROVALS,
            CREDENTIALS,
            STAYS,
            START,
        ] {
            assert!(has(&bench, text), "{text}");
        }
        let command = "env OCTOSCODE_NO_AUTO_INSTALL=1 '/home/arcnix/.cargo/bin/octoscode'";
        assert!(has(&bench, command));

        let state = bench.ui.state;
        state.revise(|s| s.octoscode.directory = "project".into());
        bench.press("Open in terminal");
        state.with(|s| {
            assert!(showing(s) && !s.dialog_error.is_empty(), "not a full path");
            assert_eq!(s.terminal.session_count(), 0);
        });
        state.revise(|s| s.octoscode.directory = "/srv/my project ".into());
        bench.press("Open in terminal");
        state.with(|s| assert!(showing(s) && s.terminal.session_count() == 0));
        assert!(has(&bench, CHECKING_FOLDER) && !bench.offers("Open in terminal"));
        folder_answer(&bench, Ok(Reply::TerminalDirectory(true)));
        state.with(|s| {
            assert!(!showing(s));
            assert_eq!(s.terminal.session_count(), 1);
            assert_eq!(
                s.terminal.staged(),
                (command, Some("/srv/my project "), false),
                "typed, not submitted"
            );
        });
    }

    #[test]
    fn what_stands_in_the_way_is_said() {
        let bench = bench(Found {
            octoscode: None,
            ..installed()
        });
        assert!(has(&bench, NOT_FOUND) && has(&bench, APPROVALS));
        assert!(!bench.offers("Open in terminal") && bench.offers("Look again"));
        answer(
            &bench,
            Ok(Found {
                octos: None,
                ..installed()
            }),
        );
        assert!(has(&bench, NO_BACKEND) && bench.offers("Open in terminal"));
        answer(
            &bench,
            Ok(Found {
                octos: program("/o/octos", "1.0.0"),
                ..installed()
            }),
        );
        assert!(has(&bench, OLD_BACKEND) && !bench.offers("Open in terminal"));
        for (root, said) in [
            (Some(true), RUNS_AS_ROOT),
            (None, RUNS_UNKNOWN),
            (Some(false), RUNS),
        ] {
            answer(
                &bench,
                Ok(Found {
                    root,
                    ..installed()
                }),
            );
            assert!(has(&bench, said));
        }
        // A failed search says nothing about what is there, and nothing is opened on old news.
        answer(&bench, Err("Connection lost".into()));
        assert!(has(&bench, "Connection lost") && !bench.offers("Open in terminal"));
        answer(&bench, Ok(installed()));
        assert!(!has(&bench, "Connection lost") && bench.offers("Open in terminal"));
    }

    /// What was found is shown without being run. Its versions are read once the person asks, and
    /// opening it does not need them.
    #[test]
    fn versions_are_checked_only_when_asked() {
        let mut found = installed();
        found.checked = false;
        for program in [&mut found.octoscode, &mut found.octos] {
            program.as_mut().unwrap().version = None;
        }
        let bench = bench(found);
        let state = bench.ui.state;
        assert!(has(&bench, "Octoscode · /home/arcnix/.cargo/bin/octoscode"));
        assert!(has(&bench, NOT_CHECKED) && bench.offers("Open in terminal"));
        state.with(|s| assert!(!s.octoscode_discovery.busy(), "nothing asks by itself"));

        bench.press("Check versions");
        state.with(|s| {
            let known = &s.octoscode_discovery;
            assert!(known.checking && known.found.is_some());
        });
        // A check that fails takes nothing away from what was found.
        answer(&bench, Err("Timed out".into()));
        assert!(has(&bench, "Timed out") && bench.offers("Open in terminal"));
        bench.press("Check versions");
        answer(&bench, Ok(installed()));
        assert!(!has(&bench, NOT_CHECKED) && !bench.offers("Check versions"));
        assert!(has(
            &bench,
            "Octoscode 0.3.1 · /home/arcnix/.cargo/bin/octoscode"
        ));
        bench.press("Look again");
        state.with(|s| assert!(!s.octoscode_discovery.checking));
    }

    /// Only for a connected server, for the search the dialog last asked for, and without anything
    /// of this computer's in the command.
    #[test]
    fn it_belongs_to_the_connected_server() {
        let bench = bench(installed());
        let state = bench.ui.state;
        state.revise(|s| {
            let late = Ok(Reply::Octoscode(Box::new(Found {
                octoscode: program("/other/octoscode", "9.9.9"),
                ..installed()
            })));
            assert!(matches!(apply(&mut s.session_mut(), 6, late), Ok(false)));
            assert!(!command(s).unwrap().contains("/other/"));
            let other = Err("not this dialog's".to_owned());
            assert!(apply(&mut s.session_mut(), 6, other).is_err());
        });
        state.with(|s| assert_eq!(offered(s), AVAILABLE));
        state.revise(|s| s.connected = false);
        assert!(!bench.offers("Open in terminal"));
        state.with(|s| assert!(!offered(s)));
        bench.ui.start_octoscode();
        state.with(|s| assert_eq!(s.terminal.session_count(), 0));
    }

    /// The whole script is read before anything is put on the server, and what is put in the tab
    /// waits for the person's Enter.
    #[test]
    fn an_installation_is_read_first_and_waits_for_enter() {
        let missing = Found {
            octoscode: None,
            octos: None,
            ..installed()
        };
        let bench = bench(missing.clone());
        let _worker = worker(&bench);
        let state = bench.ui.state;
        assert!(!bench.offers("Put in terminal"));
        bench.ui.save_octoscode_installer();
        state.with(|s| assert!(s.octoscode.saving.is_none(), "nothing unread is saved"));

        bench.press("Review installation");
        let script = missing.installation().unwrap().script;
        for text in [INSTALLS, INSTALL_LIMITS, INSTALL_START, &script, APPROVALS] {
            assert!(has(&bench, text), "{text}");
        }
        assert!(bench.offers("Put in terminal") && !bench.offers("Open in terminal"));

        let line = "sh '/home/arcnix/.arcnix-octoscode.x'";
        let ready = |line: &str| {
            state.revise(|s| {
                s.octoscode.saving = Some(8);
                let reply = Ok(Reply::OctoscodeInstaller(line.into()));
                let ready = apply(&mut s.session_mut(), 8, reply).ok().unwrap();
                assert_eq!(ready, showing(s));
            });
            bench.ui.show_octoscode_installer();
        };
        ready(line);
        state.with(|s| {
            assert!(!showing(s));
            assert_eq!(s.terminal.staged(), (line, None, false));
            // Typed is not installed: only another search can say so.
            assert!(s.octoscode_discovery.waiting());
            assert!(!decision(s).status.installed());
        });
        // One that arrives after the dialog was closed opens nothing.
        ready("sh '/home/arcnix/.arcnix-octoscode.y'");
        state.with(|s| {
            assert_eq!(s.terminal.session_count(), 1);
            assert!(s.octoscode.installer.is_none());
        });
    }

    #[test]
    fn an_installation_is_offered_only_where_it_can_run() {
        let bench = bench(installed());
        assert!(!bench.offers("Review installation"));
        for (system, glibc, said) in [
            ("Linux", Some((2, 35)), NO_GLIBC),
            ("Linux", None, NO_GLIBC),
            ("Darwin", None, NO_PLATFORM),
        ] {
            let found = Found {
                system: system.into(),
                glibc,
                octos: None,
                ..installed()
            };
            answer(&bench, Ok(found));
            assert!(has(&bench, said) && !bench.offers("Review installation"));
        }
        // A review ends with a new search: the script shown is always for the last answer.
        answer(
            &bench,
            Ok(Found {
                octos: None,
                ..installed()
            }),
        );
        bench.press("Review installation");
        assert!(bench.offers("Put in terminal"));
        let _worker = worker(&bench);
        bench.press("Look again");
        assert!(!bench.offers("Put in terminal"), "not while it is awaited");
        answer(&bench, Err("Connection lost".into()));
        assert!(!bench.offers("Put in terminal") && bench.offers("Look again"));
        answer(
            &bench,
            Ok(Found {
                octos: None,
                ..installed()
            }),
        );
        assert!(bench.offers("Put in terminal"), "still the same script");
        answer(&bench, Ok(installed()));
        assert!(!bench.offers("Put in terminal") && has(&bench, PLAN_CHANGED));
        bench.ui.close_dialog();

        // What it was opened for is not forgotten over that.
        bench.ui.open_octoscode(Some("/srv/shop".into()));
        let without_octos = Found {
            octos: None,
            ..installed()
        };
        answer(&bench, Ok(without_octos));
        bench.press("Review installation");
        answer(&bench, Ok(installed()));
        assert!(has(&bench, PLAN_CHANGED) && bench.offers("Open in terminal"));
        let state = bench.ui.state;
        state.with(|s| assert_eq!(directory(s), Ok(Some("/srv/shop"))));
    }

    /// Octoscode and Octos of an earlier version, both installed by Arcnix and checked.
    fn earlier() -> Found {
        use arcnix_core::software::octoscode_records::Owner;

        use crate::software::user_apps_ui::tests::by_arcnix;
        let mut found = installed();
        for (component, version, program) in [
            (Component::Octoscode, "0.3.0", &mut found.octoscode),
            (Component::Octos, "2.0.2", &mut found.octos),
        ] {
            let release = crate::software::user_apps_ui::tests::old_release(component, version);
            *program = Some(Program {
                path: format!("/home/arcnix/{}", component.program()),
                version: version.parse().ok(),
                owner: Owner::Managed(by_arcnix(release)),
            });
        }
        found
    }

    /// What a search finds of the same: the records, and no versions.
    fn searched(found: &Found) -> Found {
        use arcnix_core::software::octoscode_records::Owner;
        let mut found = found.clone();
        found.checked = false;
        for program in [&mut found.octoscode, &mut found.octos] {
            let program = program.as_mut().unwrap();
            program.version = None;
            if let Some(installed) = program.owner.installed() {
                program.owner = Owner::Recorded(installed);
            }
        }
        found
    }

    /// The Octoscode of `found`, as after it was removed and installed again elsewhere.
    fn again(found: &Found) -> arcnix_core::software::octoscode_records::Owner {
        use arcnix_core::software::octoscode_records::{Id, Installed, Owner};
        let installed = found.octoscode.as_ref().unwrap().owner.installed();
        Owner::Recorded(Installed {
            id: Id::new("nEw123").unwrap(),
            ..installed.unwrap()
        })
    }

    /// The dialog for a task, after the search it starts with.
    fn reviewing(before: &Found, task: Task, now: Found) -> Bench {
        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let state = bench.ui.state;
        state.revise(|s| s.octoscode_discovery.answer_for_test(before.clone()));
        bench.ui.review_octoscode(task);
        assert!(!bench.offers("Put in terminal"), "not on old news");
        answer(&bench, Ok(now));
        bench
    }

    /// An update is read first, as it is; it goes by the check before it and by a new search; and
    /// only what a later search finds says that it is over.
    #[test]
    fn an_update_is_read_first_and_waits_for_enter() {
        let before = earlier();
        for (component, said, about) in [
            (
                Component::Octoscode,
                "This updates Octoscode 0.3.0,",
                CLOSE_OCTOSCODE,
            ),
            (Component::Octos, "This updates Octos 2.0.2,", UPDATE_OCTOS),
        ] {
            let task = Task::Update(component);
            let bench = reviewing(&before, task, searched(&before));
            let state = bench.ui.state;
            let script = before.plan(task).unwrap().script();
            for text in [UPDATE_KEEPS, about, CHANGE_START, &script] {
                assert!(has(&bench, text), "{text}");
            }
            assert!(bench.texts().iter().any(|text| text.starts_with(said)));
            for text in [INSTALLS, APPROVALS, NOT_CHECKED] {
                assert!(!has(&bench, text), "{text}");
            }
            for label in ["Open in terminal", "Check versions", "Review installation"] {
                assert!(!bench.offers(label), "{label}");
            }
            let (requests, kept) = crate::worker::request_channel();
            state.revise(|s| s.worker = Some((1, requests)));
            bench.press("Put in terminal");
            let saved = kept
                .try_iter()
                .find_map(|(request, _)| match request.action {
                    Action::ServerApps(AppAction::OctoscodeInstaller(script)) => Some(script),
                    _ => None,
                });
            assert_eq!(saved, Some(script), "the one that was read");
            state.revise(|s| {
                let serial = s.octoscode.saving.unwrap();
                let reply = Ok(Reply::OctoscodeInstaller("sh '/home/arcnix/x'".into()));
                assert!(matches!(
                    apply(&mut s.session_mut(), serial, reply),
                    Ok(true)
                ));
            });
            bench.ui.octoscode_ready();
            state.with(|s| {
                assert_eq!(s.terminal.staged(), ("sh '/home/arcnix/x'", None, false));
                assert!(s.octoscode_discovery.waiting());
            });
            answer(&bench, Ok(searched(&before)));
            state.with(|s| assert!(s.octoscode_discovery.waiting(), "nothing changed yet"));
            let mut after = searched(&before);
            let program = match component {
                Component::Octoscode => &mut after.octoscode,
                Component::Octos => &mut after.octos,
            };
            program.as_mut().unwrap().owner = Default::default();
            answer(&bench, Ok(after));
            state.with(|s| assert!(!s.octoscode_discovery.waiting()));
        }
    }

    /// A removal says what goes and what stays. It is saved only once the person ticked it, and
    /// only a search says that Octoscode is gone, or which other copy opens now.
    #[test]
    fn a_removal_is_ticked_first_and_told_by_a_search() {
        let mut before = earlier();
        before.recorded = true;
        let bench = reviewing(&before, Task::Remove, searched(&before));
        let state = bench.ui.state;
        let script = before.plan(Task::Remove).unwrap().script();
        let removes = "This removes Octoscode 0.3.0, which Arcnix installed: the program /home/arcnix/.local/bin/octoscode and Arcnix's record of it.";
        for text in [
            removes,
            REMOVAL_KEEPS,
            REMOVAL_OCTOS,
            CLOSE_OCTOSCODE,
            &script,
        ] {
            assert!(has(&bench, text), "{text}");
        }
        let (requests, kept) = crate::worker::request_channel();
        state.revise(|s| s.worker = Some((1, requests)));
        let saved = || {
            kept.try_iter()
                .find_map(|(request, _)| match request.action {
                    Action::ServerApps(AppAction::OctoscodeInstaller(script)) => Some(script),
                    _ => None,
                })
        };
        assert!(!bench.offers("Put in terminal") && !bench.offers("Open in terminal"));
        bench.press("Put in terminal");
        bench.ui.save_octoscode_installer();
        assert_eq!(saved(), None, "not ticked");
        bench.tick(REMOVAL_AGREE, true);
        assert!(bench.offers("Put in terminal"));
        bench.tick(REMOVAL_AGREE, false);
        assert!(!bench.offers("Put in terminal"));
        bench.tick(REMOVAL_AGREE, true);
        bench.press("Put in terminal");
        assert_eq!(saved(), Some(script), "the one that was read");
        state.revise(|s| {
            let serial = s.octoscode.saving.unwrap();
            let reply = Ok(Reply::OctoscodeInstaller("sh '/home/arcnix/x'".into()));
            assert!(matches!(
                apply(&mut s.session_mut(), serial, reply),
                Ok(true)
            ));
        });
        bench.ui.octoscode_ready();
        state.with(|s| {
            assert_eq!(s.terminal.staged(), ("sh '/home/arcnix/x'", None, false));
            assert!(s.octoscode_discovery.waiting() && removed(s).is_none());
            assert!(!s.octoscode.agreed, "for this one removal");
        });

        // Not run yet; and another copy that comes first says nothing about Arcnix's own.
        answer(&bench, Ok(searched(&before)));
        let mut other = searched(&before);
        other.octoscode = program("/usr/local/bin/octoscode", "0.3.1");
        answer(&bench, Ok(other.clone()));
        state.with(|s| assert!(s.octoscode_discovery.waiting() && removed(s).is_none()));
        // Its record is gone, and the program with it.
        other.recorded = false;
        let gone = Found {
            octoscode: None,
            ..other.clone()
        };
        answer(&bench, Ok(gone));
        state.with(|s| {
            assert!(!s.octoscode_discovery.waiting() && !decision(s).shortcut);
            assert_eq!(removed(s).as_deref(), Some(REMOVED));
        });
        answer(&bench, Ok(other));
        state.with(|s| {
            assert!(decision(s).shortcut, "the other one still opens");
            let said = removed(s).unwrap();
            assert!(
                said.contains("now opens from /usr/local/bin/octoscode,"),
                "{said}"
            );
            let chinese = crate::i18n::translate_for(&said, Language::SimplifiedChinese);
            assert!(
                chinese.contains("会从 /usr/local/bin/octoscode 打开"),
                "{chinese}"
            );
        });
        // Installed by Arcnix again, there is nothing more to say about it.
        answer(&bench, Ok(searched(&before)));
        state.with(|s| assert!(removed(s).is_none()));
    }

    /// Ticked for what is shown: nothing of it holds for the next review, for another account, or
    /// once a search finds something else.
    #[test]
    fn a_tick_is_for_one_removal() {
        let before = earlier();
        let ticked = || {
            let bench = reviewing(&before, Task::Remove, searched(&before));
            bench.tick(REMOVAL_AGREE, true);
            assert!(bench.offers("Put in terminal"));
            bench
        };
        let agreed = |bench: &Bench| bench.ui.state.with(|s| s.octoscode.agreed);
        let bench = ticked();
        bench.ui.close_dialog();
        bench.ui.review_octoscode(Task::Remove);
        answer(&bench, Ok(searched(&before)));
        assert!(!agreed(&bench) && !bench.offers("Put in terminal"));

        let bench = ticked();
        switch_away(&bench);
        assert!(!agreed(&bench));
        switch_back(&bench);

        for owner in [Default::default(), again(&before)] {
            let bench = ticked();
            let mut now = searched(&before);
            now.octoscode.as_mut().unwrap().owner = owner;
            answer(&bench, Ok(now));
            assert!(!agreed(&bench) && has(&bench, CHANGE_CHANGED));
            assert!(!bench.offers("Put in terminal"));
        }
    }

    /// Whatever the search finds different from the check ends the review before anything is
    /// saved, and so does whatever comes up while the script is read.
    #[test]
    fn an_update_of_something_else_is_not_shown() {
        let before = earlier();
        let task = Task::Update(Component::Octoscode);
        let change = |change: &dyn Fn(&mut Found)| {
            let mut found = searched(&before);
            change(&mut found);
            found
        };
        for now in [
            change(&|found| found.octoscode = None),
            change(&|found| found.octoscode.as_mut().unwrap().owner = Default::default()),
            change(&|found| found.octoscode.as_mut().unwrap().path = "/usr/bin/octoscode".into()),
            // The same version at the same place, installed another time meanwhile.
            change(&|found| found.octoscode.as_mut().unwrap().owner = again(&before)),
            change(&|found| found.unfinished = true),
            change(&|found| found.leftover = Some(Leftover::Unknown)),
        ] {
            let bench = reviewing(&before, task, now.clone());
            assert!(has(&bench, CHANGE_CHANGED) && !bench.offers("Put in terminal"));
            let bench = reviewing(&before, task, searched(&before));
            assert!(bench.offers("Put in terminal"));
            answer(&bench, Err("Timed out".into()));
            assert!(!bench.offers("Put in terminal"), "a search that failed");
            answer(&bench, Ok(now));
            assert!(has(&bench, CHANGE_CHANGED) && !bench.offers("Put in terminal"));
            bench.ui.save_octoscode_installer();
            bench
                .ui
                .state
                .with(|s| assert!(s.octoscode.saving.is_none()));
        }
        // Without a check there is nothing to go by.
        let bench = reviewing(&searched(&before), task, searched(&before));
        assert!(has(&bench, CHANGE_CHANGED));
    }

    #[test]
    fn a_change_that_was_cut_off_is_finished_by_review() {
        use arcnix_core::software::octoscode_management::Interrupted;
        use arcnix_core::software::octoscode_records::Id;
        let before = earlier();
        let Some(Plan::Change(change)) = before.plan(Task::Update(Component::Octos)) else {
            panic!("no update");
        };
        for (step, said) in [
            (Step::Prepared, RECOVERY_UNDO),
            (Step::BackedUp, RECOVERY_UNDO),
            (Step::InPlace, RECOVERY_UNDO),
            (Step::Committed, RECOVERY_DONE),
        ] {
            let id = Id::new("tRans1").unwrap();
            let interrupted = Interrupted { change, step, id };
            let found = Found {
                leftover: Some(Leftover::Known(interrupted)),
                unfinished: true,
                ..searched(&before)
            };
            let bench = reviewing(&found, Task::Recover, found.clone());
            assert!(has(&bench, said) && has(&bench, &interrupted.script()));
            assert!(bench.offers("Put in terminal") && !bench.offers("Open in terminal"));
            // Opened for use instead, it says so, and can be opened all the same.
            bench.ui.close_dialog();
            bench.ui.open_octoscode(None);
            answer(&bench, Ok(found));
            assert!(!has(&bench, &interrupted.script()));
            let state = bench.ui.state;
            assert!(has(&bench, &state.with(|s| unfinished(s).unwrap())));
            assert!(bench.offers("Open in terminal"));
        }
        // Another tab finished it, and began the same change again: that is not the one shown.
        let with = |id| Found {
            leftover: Some(Leftover::Known(Interrupted {
                change,
                step: Step::BackedUp,
                id: Id::new(id).unwrap(),
            })),
            unfinished: true,
            ..searched(&before)
        };
        let bench = reviewing(&with("tRans1"), Task::Recover, with("tRans1"));
        assert!(bench.offers("Put in terminal"));
        answer(&bench, Ok(with("oTher1")));
        assert!(has(&bench, CHANGE_CHANGED) && !bench.offers("Put in terminal"));
        // It ended by itself meanwhile.
        let bench = reviewing(&before, Task::Recover, searched(&before));
        assert!(has(&bench, CHANGE_CHANGED) && !bench.offers("Put in terminal"));
    }

    fn missing() -> Found {
        Found {
            octoscode: None,
            octos: None,
            ..installed()
        }
    }

    /// The other account of the same server, in front. `server-1` stays connected behind it.
    fn switch_away(bench: &Bench) {
        bench.ui.state.revise(|s| {
            let mut other = ServerSession::new(String::new());
            other.selected = Some("server-2".into());
            other.connected = true;
            s.swap_session(&mut other);
            s.parked.insert(other.selected.clone(), other);
        });
    }

    fn switch_back(bench: &Bench) {
        bench.ui.state.revise(|s| {
            let mut first = s.parked.remove(&Some("server-1".into())).unwrap();
            s.swap_session(&mut first);
            s.parked.insert(first.selected.clone(), first);
        });
    }

    /// Two accounts of one server: neither sees what the other has, and what was prepared for one
    /// is typed there or nowhere, and only when the person asks for it again.
    #[test]
    fn nothing_prepared_for_one_account_reaches_another() {
        let bench = Bench::new();
        let _worker = worker(&bench);
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let state = bench.ui.state;
        bench.ui.review_octoscode(Task::Install);
        answer(&bench, Ok(missing()));
        state.revise(|s| s.octoscode.saving = Some(8));
        let first = Some("server-1".to_owned());
        let reply = |target: Target, serial, reply| {
            bench
                .ui
                .session_server_app_reply(&target, &first, serial, Ok(reply));
        };

        switch_away(&bench);
        state.with(|s| {
            assert!(s.octoscode_discovery.found.is_none(), "not the other's");
            assert!(!shortcut(s) && !showing(s));
        });
        // The one in front is reviewing its own.
        bench.ui.review_octoscode(Task::Install);
        state.revise(|s| s.octoscode.installer = Some("sh '/home/other/own'".into()));
        let line = "sh '/home/arcnix/.arcnix-octoscode.x'";
        reply(Target::Parked, 8, Reply::OctoscodeInstaller(line.into()));
        // The same answer again, and one nobody asked for.
        reply(Target::Parked, 8, Reply::OctoscodeInstaller("twice".into()));
        reply(Target::Parked, 9, Reply::Octoscode(Box::new(installed())));
        state.with(|s| {
            assert_eq!(s.terminal.session_count(), 0, "nothing is typed here");
            assert!(showing(s) && s.octoscode_discovery.found.is_none());
            let parked = &s.parked[&first];
            assert_eq!(parked.terminal.session_count(), 0, "nor there by itself");
            assert_eq!(parked.octoscode.installer.as_deref(), Some(line));
            assert_eq!(parked.octoscode_discovery.found, Some(missing()));
        });

        switch_back(&bench);
        state.with(|s| assert_eq!(s.terminal.session_count(), 0));
        assert!(has(&bench, SAVED));
        bench.press("Put in terminal");
        state.with(|s| assert_eq!(s.terminal.staged(), (line, None, false)));
    }

    /// Closing the dialog keeps what was found, and forgets what it prepared. A disconnect ends
    /// both, and answers from before it are for nobody.
    #[test]
    fn what_was_found_lasts_as_long_as_the_connection() {
        let bench = bench(installed());
        let state = bench.ui.state;
        bench.ui.close_dialog();
        state.with(|s| assert!(s.octoscode_discovery.found.is_some()));

        answer(&bench, Ok(missing()));
        bench.ui.review_octoscode(Task::Install);
        answer(&bench, Ok(missing()));
        state.revise(|s| s.octoscode.saving = Some(8));
        bench.ui.close_dialog();
        let line = || Ok(Reply::OctoscodeInstaller("sh '/home/arcnix/x'".into()));
        state.revise(|s| {
            assert!(matches!(apply(&mut s.session_mut(), 8, line()), Ok(false)));
            assert!(s.octoscode.installer.is_none(), "closed meanwhile");
            s.octoscode.saving = Some(9);
            s.octoscode_discovery.pending = Some(10);
            s.octoscode_discovery.waiting = missing().plan(Task::Install);
            s.session_mut().reset_connection_apps();
            assert!(matches!(apply(&mut s.session_mut(), 9, line()), Ok(false)));
            let found = Ok(Reply::Octoscode(Box::new(installed())));
            assert!(matches!(apply(&mut s.session_mut(), 10, found), Ok(false)));
            assert!(s.octoscode_discovery.untouched() && !s.octoscode_discovery.waiting());
            assert!(s.octoscode.installer.is_none());
        });
    }

    /// Its icons are those of the account in front, while it is connected and has Octoscode. What
    /// the person pinned comes back with each connection, after one search, and no search changes
    /// it.
    #[test]
    fn its_icons_follow_the_account_and_the_connection() {
        use arcnix_core::desktop::server_apps::{DesktopApp, DesktopPreferences};

        let bench = Bench::showing(|ui| {
            let launchers = desktop_customization_ui::launchers;
            row().fill((launchers(ui.clone(), false), launchers(ui, true)))
        });
        let state = bench.ui.state;
        let icons = || {
            let texts = bench.texts();
            texts.iter().filter(|text| *text == "Octoscode").count()
        };
        // One on the desktop and one in the Dock.
        let both = if AVAILABLE { 2 } else { 0 };
        let mut pinned = DesktopPreferences::default();
        pinned.appearance.dock.extra_pins = vec![DesktopApp::Octoscode];
        let first = Some("server-1".to_owned());
        let connect = || {
            let asked = worker(&bench);
            state.revise(|s| {
                s.connected = true;
                s.workbench.active = server_desktop::Tab::Desktop;
                s.server_apps.preferences_pending = Some(90);
                s.server_apps.discover_pending = Some(91);
            });
            for (serial, reply) in [
                (90, Ok(Reply::Preferences(pinned.clone()))),
                (91, Err("Not read".to_owned())),
            ] {
                let ui = &bench.ui;
                ui.desktop_reply(&Target::Active, &first, serial, reply);
            }
            assert_eq!(asked(), usize::from(AVAILABLE), "one search");
            assert_eq!(icons(), 0, "not known yet");
            asked
        };
        let kept = || {
            state.with(|s| {
                assert_eq!(server_apps_ui::current(s).appearance, pinned.appearance);
                assert_eq!(s.terminal.session_count(), 1);
            });
        };
        let _server = connect();
        state.revise(|s| s.terminal.add_tab_for_test(1, true));
        answer(&bench, Ok(installed()));
        assert_eq!(icons(), both);

        // Removed on the server: the dialog finds out, and the open terminal goes on.
        bench.ui.open_octoscode(None);
        assert_eq!(icons(), both, "they stay while it looks");
        answer(&bench, Ok(missing()));
        bench.ui.close_dialog();
        assert_eq!(icons(), 0);
        kept();
        // Installed again, by whomever; and a search that failed says nothing about it.
        for (reply, shown) in [
            (Ok(installed()), both),
            (Err("Timed out".to_owned()), 0),
            (Ok(installed()), both),
        ] {
            bench.ui.find_octoscode();
            answer(&bench, reply);
            assert_eq!(icons(), shown);
            kept();
        }

        // The other account has its own Octoscode, and pinned nothing.
        switch_away(&bench);
        assert_eq!(icons(), 0);
        state.revise(|s| s.octoscode_discovery.answer_for_test(installed()));
        assert_eq!(icons(), usize::from(AVAILABLE));
        switch_back(&bench);
        assert_eq!(icons(), both);

        bench.ui.disconnect();
        state.with(|s| assert!(!s.connected && s.octoscode_discovery.untouched()));
        assert_eq!(icons(), 0);
        let _server = connect();
        answer(&bench, Ok(installed()));
        assert_eq!(icons(), both);
    }

    /// With every tab taken, nothing is written on the server and no tab gets the line. One that
    /// was saved already waits.
    #[test]
    fn without_room_for_a_tab_nothing_is_saved_or_typed() {
        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let state = bench.ui.state;
        bench.ui.review_octoscode(Task::Install);
        answer(&bench, Ok(missing()));
        let tabs = crate::terminal_worker::SESSION_LIMIT as u64;
        state.revise(|s| (1..=tabs).for_each(|id| s.terminal.add_tab_for_test(id, false)));
        bench.press("Put in terminal");
        state.with(|s| {
            assert!(s.octoscode.saving.is_none() && !s.dialog_error.is_empty());
        });
        state.revise(|s| s.octoscode.installer = Some("sh '/home/arcnix/x'".into()));
        bench.press("Put in terminal");
        state.with(|s| {
            assert!(showing(s) && s.octoscode.installer.is_some());
            assert_eq!(s.terminal.session_count() as u64, tabs);
            assert_eq!(s.terminal.staged().0, "");
            assert!(!s.octoscode_discovery.waiting());
        });
    }

    #[test]
    fn m2_review_edited_folder_preserves_its_last_space() {
        let bench = bench(installed());
        let _worker = worker(&bench);
        let state = bench.ui.state;
        state.revise(|s| s.octoscode.directory = "/srv/shop ".into());
        bench.press("Open in terminal");
        folder_answer(&bench, Ok(Reply::TerminalDirectory(true)));
        state.with(|s| assert_eq!(s.terminal.staged().1, Some("/srv/shop ")));
    }

    #[test]
    fn m2_review_changed_folder_drops_pending_reply() {
        let bench = bench(installed());
        let _worker = worker(&bench);
        let state = bench.ui.state;
        state.revise(|s| s.octoscode.directory = "/srv/shop".into());
        bench.press("Open in terminal");
        state.revise(|s| s.octoscode.directory.push(' '));
        folder_answer(&bench, Ok(Reply::TerminalDirectory(true)));
        state.with(|s| {
            assert_eq!(s.terminal.session_count(), 0, "the old path was approved");
            assert!(showing(s));
        });
    }

    #[test]
    fn m2_review_rejects_trailing_control_character() {
        let bench = bench(installed());
        let asked = worker(&bench);
        let state = bench.ui.state;
        state.revise(|s| s.octoscode.directory = "/srv/shop\t".into());
        bench.press("Open in terminal");
        assert_eq!(asked(), 0, "invalid folder submitted to the worker");
        state.with(|s| assert!(showing(s) && !s.dialog_error.is_empty()));
    }

    /// The folder is asked for and opened exactly as it is shown, whether an entry gave it or it
    /// was typed, and one that is none is refused before the server is asked.
    #[test]
    fn the_folder_is_never_rewritten() {
        let shown = |folder: &str, typed: bool| {
            let bench = Bench::new();
            bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
            let (requests, kept) = crate::worker::request_channel();
            let state = bench.ui.state;
            state.revise(|s| s.worker = Some((1, requests)));
            if typed {
                bench.ui.open_octoscode(Some("/srv/shop".into()));
            } else {
                bench.ui.open_octoscode(Some(folder.into()));
            }
            answer(&bench, Ok(installed()));
            if typed {
                assert!(bench.enters(folder));
            }
            state.with(|s| assert_eq!(s.octoscode.directory, folder));
            bench.press("Open in terminal");
            let asked = kept
                .try_iter()
                .find_map(|(request, _)| match request.action {
                    Action::ServerApps(AppAction::TerminalDirectory(folder)) => Some(folder),
                    _ => None,
                });
            (bench, asked)
        };
        for typed in [false, true] {
            for folder in [
                "/srv/商城 it's ",
                "/srv/shop ",
                "/srv/ shop",
                "/srv/shop\u{a0}",
                "/srv/shop/",
                "/ ",
            ] {
                let (bench, asked) = shown(folder, typed);
                assert_eq!(asked.as_deref(), Some(folder));
                folder_answer(&bench, Ok(Reply::TerminalDirectory(true)));
                let state = bench.ui.state;
                state.with(|s| assert_eq!(s.terminal.staged().1, Some(folder)));
            }
            let long = format!("/{}", "x".repeat(16 * 1024));
            let relative = "Enter the folder's full path, starting with /";
            for (folder, why) in [
                (" ", relative),
                (" /srv/shop", relative),
                ("srv/shop", relative),
                ("/srv/shop\t", BAD_FOLDER),
                ("/srv/shop\u{7f}", BAD_FOLDER),
                (&*long, BAD_FOLDER),
            ] {
                let (bench, asked) = shown(folder, typed);
                assert_eq!(asked, None, "{folder:?}");
                let state = bench.ui.state;
                state.with(|s| {
                    assert!(showing(s) && s.dialog_error == why, "{folder:?}");
                    assert_eq!(s.terminal.session_count(), 0);
                });
                assert!(bench.offers("Open in terminal"), "it can be corrected");
            }
        }
        // Only an empty field is the home folder, for which there is nothing to ask.
        let (bench, asked) = shown("", true);
        let state = bench.ui.state;
        state.with(|s| assert_eq!((asked, s.terminal.staged().1), (None, None)));
        state.with(|s| assert_eq!(s.terminal.session_count(), 1));
    }

    /// Any edit ends the check that is under way, also one that brings the same folder back. What
    /// the server says of it later opens nothing, and the person can ask again at once.
    #[test]
    fn an_edit_ends_the_check_of_the_folder() {
        for edits in [&["/srv/shop "][..], &["/srv/shop ", "/srv/shop"], &[""]] {
            for late in [Ok(true), Ok(false), Err("Timed out")] {
                let bench = bench(installed());
                let asked = worker(&bench);
                let state = bench.ui.state;
                assert!(bench.enters("/srv/shop"));
                bench.press("Open in terminal");
                assert!(has(&bench, CHECKING_FOLDER) && !bench.offers("Open in terminal"));
                let serial = state.with(|s| s.octoscode.start.as_ref().unwrap().pending.unwrap());
                for edit in edits {
                    assert!(bench.enters(edit));
                }
                assert!(!has(&bench, CHECKING_FOLDER) && bench.offers("Open in terminal"));
                let late = late.map(Reply::TerminalDirectory).map_err(str::to_owned);
                let server = Some("server-1".to_owned());
                let ui = &bench.ui;
                ui.session_server_app_reply(&Target::Active, &server, serial, late);
                state.with(|s| {
                    assert!(showing(s) && s.dialog_error.is_empty());
                    assert_eq!(s.terminal.session_count(), 0);
                    assert_eq!(s.octoscode.directory, *edits.last().unwrap());
                });
                asked();
                bench.press("Open in terminal");
                assert_eq!(asked(), usize::from(edits != [""]));
            }
        }
    }

    /// The server's answer about the folder, on the way every answer takes.
    fn folder_answer(bench: &Bench, result: Result<Reply, String>) {
        let state = bench.ui.state;
        let serial = state.with(|s| s.octoscode.start.as_ref().unwrap().pending.unwrap());
        let server = Some("server-1".to_owned());
        let ui = &bench.ui;
        ui.session_server_app_reply(&Target::Active, &server, serial, result);
    }

    /// The account can't work in the folder: that is said where another one can be chosen, and no
    /// tab is opened, there or anywhere else. The tabs that are there stay as they are.
    #[test]
    fn a_folder_that_does_not_open_starts_nothing() {
        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let asked = worker(&bench);
        let state = bench.ui.state;
        state.revise(|s| (1..=2).for_each(|id| s.terminal.add_tab_for_test(id, false)));
        bench.ui.open_octoscode(Some("/srv/gone".into()));
        answer(&bench, Ok(installed()));
        asked();
        for (reply, said) in [
            (Ok(Reply::TerminalDirectory(false)), NO_FOLDER),
            (Err("Timed out".to_owned()), "Timed out"),
            (Ok(Reply::Operated), "Invalid Octoscode response"),
        ] {
            bench.press("Open in terminal");
            assert_eq!(asked(), 1);
            folder_answer(&bench, reply);
            assert!(bench.offers("Open in terminal"));
            state.with(|s| {
                assert_eq!(s.dialog_error, said);
                assert!(showing(s) && s.terminal.session_count() == 2);
                assert_eq!(s.terminal.staged().0, "");
                assert_eq!(
                    s.octoscode.directory, "/srv/gone",
                    "for the person to change"
                );
            });
        }

        // Without a connection to ask, it says so as well.
        let worker = state.revise(|s| s.worker.take());
        bench.press("Open in terminal");
        state.revise(|s| {
            assert!(!s.dialog_error.is_empty() && s.octoscode.start.is_none());
            assert_eq!(s.terminal.session_count(), 2);
            s.worker = worker;
        });

        // What is shown is what is opened: an edit while the server is asked ends that request.
        bench.press("Open in terminal");
        state.revise(|s| s.octoscode.directory = "/srv/shop".into());
        folder_answer(&bench, Ok(Reply::TerminalDirectory(true)));
        state.with(|s| assert!(showing(s) && s.terminal.session_count() == 2));
        bench.press("Open in terminal");
        folder_answer(&bench, Ok(Reply::TerminalDirectory(true)));
        state.with(|s| {
            assert!(!showing(s) && s.terminal.session_count() == 3);
            let (line, folder, submitted) = s.terminal.staged();
            assert!(line.ends_with("/octoscode'") && !line.contains(char::is_control));
            assert_eq!((folder, submitted), (Some("/srv/shop"), false));
        });
        // Closed meanwhile: the answer is for nobody.
        bench.ui.open_octoscode(Some("/srv/shop".into()));
        answer(&bench, Ok(installed()));
        bench.press("Open in terminal");
        let start = state.with(|s| s.octoscode.start.clone().unwrap());
        bench.ui.close_dialog();
        state.revise(|s| {
            let late = Ok(Reply::TerminalDirectory(true));
            let ready = apply(&mut s.session_mut(), start.pending.unwrap(), late);
            assert!(matches!(ready, Ok(false)));
            assert!(s.octoscode.start.is_none() && s.terminal.session_count() == 3);
        });
    }

    /// The folder's answer comes when another account is in front: no tab opens for either, and
    /// the first one asks the server again when the person comes back.
    #[test]
    fn a_folder_is_for_the_account_it_was_asked_for() {
        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let asked = worker(&bench);
        let state = bench.ui.state;
        bench.ui.open_octoscode(Some("/srv/shop".into()));
        answer(&bench, Ok(installed()));
        bench.press("Open in terminal");
        let serial = state.with(|s| s.octoscode.start.as_ref().unwrap().pending.unwrap());
        switch_away(&bench);
        let first = Some("server-1".to_owned());
        let reply = Ok(Reply::TerminalDirectory(true));
        let ui = &bench.ui;
        ui.session_server_app_reply(&Target::Parked, &first, serial, reply);
        state.with(|s| {
            assert!(!showing(s) && s.octoscode.directory.is_empty());
            assert_eq!(s.terminal.session_count(), 0);
            assert_eq!(s.parked[&first].terminal.session_count(), 0);
        });
        switch_back(&bench);
        state.with(|s| assert!(showing(s) && s.terminal.session_count() == 0));
        asked();
        bench.press("Open in terminal");
        assert_eq!(asked(), 1);
        folder_answer(&bench, Ok(Reply::TerminalDirectory(true)));
        state.with(|s| assert_eq!(s.terminal.staged().1, Some("/srv/shop")));
    }

    /// Opens the dialog from the terminal `aa-1`, and gives the serial of what the server was
    /// asked.
    fn from_terminal(bench: &Bench) -> u64 {
        bench.ui.open_octoscode(Folder::Terminal("aa-1".into()));
        answer(bench, Ok(installed()));
        bench.ui.state.with(|s| s.octoscode.locating.unwrap())
    }

    fn located(bench: &Bench, serial: u64, result: Result<Option<&str>, &str>) {
        let result = result.map(|folder| folder.map(str::to_owned));
        let result = result.map(Reply::TerminalLocation).map_err(str::to_owned);
        let server = Some("server-1".to_owned());
        let ui = &bench.ui;
        ui.session_server_app_reply(&Target::Active, &server, serial, result);
    }

    /// From a terminal it starts where the shell is at that moment. Nothing opens before that is
    /// known, and what comes later changes nothing that is shown.
    #[test]
    fn it_starts_where_the_shell_is_when_it_is_asked_for() {
        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let (requests, kept) = crate::worker::request_channel();
        let state = bench.ui.state;
        state.revise(|s| s.worker = Some((1, requests)));
        let serial = from_terminal(&bench);
        let asked: Vec<_> = kept
            .try_iter()
            .filter_map(|(request, _)| match request.action {
                Action::ServerApps(AppAction::TerminalLocation(terminal)) => Some(terminal),
                _ => None,
            })
            .collect();
        assert_eq!(asked, ["aa-1"]);
        assert!(has(&bench, LOCATING) && !bench.offers("Open in terminal"));
        assert!(!has(&bench, FOLDER_UNKNOWN));
        bench.ui.start_octoscode();
        state.with(|s| assert!(showing(s) && s.terminal.session_count() == 0));

        located(&bench, serial, Ok(Some("/srv/new ")));
        assert!(!has(&bench, LOCATING) && !has(&bench, FOLDER_UNKNOWN));
        // The shell goes on, and the same answer comes again.
        for late in [Ok(Some("/srv/later")), Ok(None), Err("Timed out")] {
            located(&bench, serial, late);
            located(&bench, serial + 1000, late);
            state.with(|s| assert_eq!(s.octoscode.directory, "/srv/new "));
        }
        bench.press("Open in terminal");
        folder_answer(&bench, Ok(Reply::TerminalDirectory(true)));
        state.with(|s| assert_eq!(s.terminal.staged().1, Some("/srv/new ")));
    }

    /// When the terminal's folder can't be told, that is said, and the person can name one.
    #[test]
    fn a_terminal_that_does_not_say_its_folder_is_unknown() {
        let answers = [
            Ok(None),
            Err("Timed out"),
            Ok(Some("srv/new")),
            Ok(Some("/srv/new\n")),
        ];
        for result in answers {
            let bench = Bench::new();
            bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
            let _worker = worker(&bench);
            let state = bench.ui.state;
            let serial = from_terminal(&bench);
            located(&bench, serial, result);
            assert!(has(&bench, FOLDER_UNKNOWN) && bench.offers("Open in terminal"));
            state.with(|s| assert!(s.octoscode.directory.is_empty() && s.dialog_error.is_empty()));
            assert!(bench.enters("/srv/shop"));
            assert!(!has(&bench, FOLDER_UNKNOWN));
        }
        // It could not even be asked.
        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        bench.ui.open_octoscode(Folder::Terminal("aa-1".into()));
        answer(&bench, Ok(installed()));
        assert!(has(&bench, FOLDER_UNKNOWN) && bench.offers("Open in terminal"));
    }

    /// What was typed meanwhile stays, and so does the dialog of another account, or a later one.
    #[test]
    fn a_terminals_folder_is_for_the_dialog_that_asked() {
        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let _worker = worker(&bench);
        let state = bench.ui.state;
        let shown = || state.with(|s| s.octoscode.directory.clone());
        for typed in [&["/srv/shop"][..], &["/srv/shop", ""]] {
            let serial = from_terminal(&bench);
            for text in typed {
                assert!(bench.enters(text));
            }
            assert!(!has(&bench, LOCATING) && bench.offers("Open in terminal"));
            located(&bench, serial, Ok(Some("/srv/new")));
            assert_eq!(shown(), *typed.last().unwrap());
            bench.ui.close_dialog();
        }

        // Closed, and opened again from somewhere else.
        let serial = from_terminal(&bench);
        bench.ui.close_dialog();
        located(&bench, serial, Ok(Some("/srv/new")));
        state.with(|s| assert!(!showing(s) && s.terminal.session_count() == 0));
        let serial = from_terminal(&bench);
        bench.ui.close_dialog();
        bench.ui.open_octoscode(Some("/srv/files".into()));
        located(&bench, serial, Ok(Some("/srv/new")));
        assert_eq!(shown(), "/srv/files");
        bench.ui.close_dialog();

        // The other account is in front, with a dialog of its own.
        let serial = from_terminal(&bench);
        switch_away(&bench);
        bench.ui.open_octoscode(Some("/srv/theirs".into()));
        let first = Some("server-1".to_owned());
        let reply = Ok(Reply::TerminalLocation(Some("/srv/new".into())));
        let ui = &bench.ui;
        ui.session_server_app_reply(&Target::Parked, &first, serial, reply);
        assert_eq!(shown(), "/srv/theirs");
        switch_back(&bench);
        assert_eq!(shown(), "/srv/new");
        bench.ui.close_dialog();

        // The connection it was asked on ended.
        let serial = from_terminal(&bench);
        state.revise(|s| s.session_mut().reset_connection_apps());
        located(&bench, serial, Ok(Some("/srv/new")));
        assert_eq!(shown(), "");
    }

    /// Every entry opens the same dialog, with the folder that was meant there, and only where
    /// Octoscode is offered at all.
    #[test]
    fn every_entry_opens_the_same_review() {
        use arcnix_core::software::user_apps::UserApp;

        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let _worker = worker(&bench);
        let state = bench.ui.state;
        state.revise(|s| s.octoscode_discovery.answer_for_test(installed()));
        for (folder, shown, unknown) in [
            (Folder::Home, "", false),
            (Folder::Unknown, "", true),
            (Folder::At("/srv/shop".into()), "/srv/shop", false),
        ] {
            bench.ui.launch_user_app(UserApp::Octoscode, folder);
            state.with(|s| assert_eq!(showing(s), AVAILABLE));
            if !AVAILABLE {
                continue;
            }
            answer(&bench, Ok(installed()));
            state.with(|s| assert_eq!(s.octoscode.directory, shown));
            assert_eq!(has(&bench, FOLDER_UNKNOWN), unknown);
            if unknown {
                state.revise(|s| s.octoscode.directory = "/srv".into());
                assert!(!has(&bench, FOLDER_UNKNOWN));
            }
            state.with(|s| assert_eq!(s.terminal.session_count(), 0));
            bench.ui.close_dialog();
        }
        state.revise(|s| s.connected = false);
        bench.ui.launch_user_app(UserApp::Octoscode, Folder::Home);
        state.with(|s| assert!(!showing(s)));
    }

    /// It is looked for once on each connection's desktop, and once more after an installation was
    /// typed. Looking at other pages asks for nothing.
    #[test]
    fn it_is_looked_for_once_and_after_an_installation() {
        let bench = Bench::new();
        let asked = worker(&bench);
        let state = bench.ui.state;
        state.revise(|s| s.workbench.active = server_desktop::Tab::Desktop);
        let asks = |page: WorkspacePage| {
            state.revise(|s| s.workspace_page = page);
            bench.ui.octoscode_enter();
            state.revise(|s| s.octoscode_discovery.pending.take().is_some())
        };
        let pages = [
            WorkspacePage::Desktop,
            WorkspacePage::Files(1),
            WorkspacePage::AppCenter,
            WorkspacePage::Terminal,
        ];
        for page in pages {
            assert_eq!(asks(page), AVAILABLE, "no answer yet");
        }
        assert_eq!(asked(), if AVAILABLE { pages.len() } else { 0 });
        // One that is under way is enough, whatever is in front.
        for page in pages {
            state.revise(|s| s.workspace_page = page);
            bench.ui.octoscode_enter();
        }
        assert_eq!(asked(), usize::from(AVAILABLE));
        state.revise(|s| s.octoscode_discovery.pending = None);
        // Nor does refreshing App Center ask for it in a build without the feature.
        bench.ui.app_center_refresh_all();
        assert_eq!(asked(), usize::from(AVAILABLE));
        state.revise(|s| s.octoscode_discovery.pending = None);
        if !AVAILABLE {
            state.with(|s| assert!(!offered(s) && !shortcut(s)));
            return;
        }
        state.revise(|s| s.octoscode_discovery.answer_for_test(missing()));
        assert!(!pages.into_iter().any(asks));
        state.with(|s| assert!(!shortcut(s), "no button without the program"));
        // Nor after a search that failed: the person looks again, not each new page.
        answer(&bench, Err("Timed out".into()));
        assert!(!pages.into_iter().any(asks));
        state.revise(|s| {
            s.octoscode_discovery.waiting = missing().plan(Task::Install);
            s.octoscode_discovery.look_again = true;
        });
        assert!(asks(WorkspacePage::AppCenter) && !asks(WorkspacePage::AppCenter));
        // Back from the terminal: it may have ended by now.
        assert!(!asks(WorkspacePage::Terminal) && asks(WorkspacePage::Files(1)));
        assert!(!asks(WorkspacePage::Files(1)) && !asks(WorkspacePage::AppCenter));
        state.revise(|s| s.octoscode_discovery.answer_for_test(installed()));
        state.with(|s| assert!(shortcut(s)));
        state.revise(|s| s.local_desktop = Some(crate::local_desktop::Target::Native));
        state.with(|s| assert!(!offered(s) && !shortcut(s)));
    }

    /// Whether it is shown depends on the server's system, by the connection's own word or
    /// Octoscode's search, and never on what App Center could read of the server's packages.
    #[test]
    fn it_is_shown_only_on_systems_it_runs_on() {
        let bench = Bench::new();
        let asked = worker(&bench);
        let state = bench.ui.state;
        // App Center's inventory: awaited, failed, and not asked for.
        let inventories: [fn(&mut State); 3] = [
            |s| s.software.app_center.pending = Some(5),
            |s| {
                s.software.app_center.pending = None;
                s.software.app_center.error = "Permission denied".into();
            },
            |s| s.software.app_center = Default::default(),
        ];
        for inventory in inventories {
            state.revise(inventory);
            for (host, shown) in [
                (Some(HostOs::Linux), true),
                (Some(HostOs::MacOs), true),
                (Some(HostOs::Windows), false),
                (Some(HostOs::Unknown), false),
                (None, false),
            ] {
                // The connection says it first, or the monitor.
                for by_monitor in [false, true] {
                    state.revise(|s| {
                        s.octoscode_discovery = Discovery::default();
                        s.server_apps.applications.host = host.filter(|_| !by_monitor);
                        s.metrics.remote_platform = host.filter(|_| by_monitor);
                    });
                    state.with(|s| {
                        assert_eq!(offered(s), AVAILABLE && shown, "{host:?}");
                        // On a system that is not known, looking finds out.
                        assert_eq!(may_look(s), AVAILABLE && (shown || host.is_none()));
                    });
                    asked();
                    bench.ui.find_octoscode();
                    assert_eq!(asked(), usize::from(shown || host.is_none()), "{host:?}");
                }
            }

            // Not known, and found by looking: a server that has it, one that fails to answer,
            // and one it does not run on.
            state.revise(|s| {
                s.octoscode_discovery = Discovery::default();
                s.server_apps.applications.host = None;
                s.metrics.remote_platform = None;
            });
            answer(&bench, Err("Timed out".into()));
            state.with(|s| assert_eq!(offered(s), AVAILABLE, "to try again"));
            answer(&bench, Ok(installed()));
            state.with(|s| assert_eq!((offered(s), shortcut(s)), (AVAILABLE, AVAILABLE)));
            state.revise(|s| {
                s.octoscode_discovery.pending = Some(7);
                let reply = Ok(Reply::OctoscodeUnsupported);
                assert!(matches!(apply(&mut s.session_mut(), 7, reply), Ok(false)));
                // Late, or not asked for.
                let reply = Ok(Reply::OctoscodeUnsupported);
                assert!(matches!(apply(&mut s.session_mut(), 6, reply), Ok(false)));
            });
            state.with(|s| assert!(!offered(s) && !may_look(s) && !shortcut(s)));
            asked();
            bench.ui.find_octoscode();
            assert_eq!(asked(), 0, "and it is not asked again");
        }
        // Another connection may be to another server.
        state.revise(|s| s.session_mut().reset_connection_apps());
        state.with(|s| assert_eq!(may_look(s), AVAILABLE));
    }

    /// While an installation holds its lock, or something unknown is where the records go, the
    /// dialog says so and offers none.
    #[test]
    fn an_installation_that_would_be_refused_is_not_offered() {
        for (found, why) in [
            (
                Found {
                    unfinished: true,
                    ..missing()
                },
                UNFINISHED,
            ),
            (
                Found {
                    blocked: true,
                    ..missing()
                },
                RECORDS,
            ),
        ] {
            let bench = bench(found.clone());
            assert!(has(&bench, why) && !bench.offers("Review installation"));
            assert!(!bench.offers("Put in terminal") && bench.offers("Look again"));
            // One that was under review is no longer.
            bench.ui.close_dialog();
            bench.ui.review_octoscode(Task::Install);
            answer(&bench, Ok(missing()));
            assert!(bench.offers("Put in terminal"));
            answer(&bench, Ok(found));
            assert!(!bench.offers("Put in terminal") && has(&bench, why));
        }
    }

    #[test]
    fn every_line_is_translated() {
        for text in [
            RUNS,
            RUNS_AS_ROOT,
            RUNS_UNKNOWN,
            APPROVALS,
            CREDENTIALS,
            STAYS,
            LOOKING,
            CHECKING,
            NOT_CHECKED,
            "Check versions",
            NOT_FOUND,
            NO_BACKEND,
            OLD_BACKEND,
            START,
            INSTALLS,
            BUNDLED,
            INSTALL_LIMITS,
            INSTALL_START,
            NO_PLATFORM,
            NO_GLIBC,
            PLAN_CHANGED,
            CHANGE_CHANGED,
            UPDATE_KEEPS,
            CLOSE_OCTOSCODE,
            UPDATE_OCTOS,
            REMOVAL_KEEPS,
            REMOVAL_OCTOS,
            REMOVAL_AGREE,
            REMOVED,
            CHANGE_START,
            RECOVERY_DONE,
            RECOVERY_UNDO,
            UNKNOWN_CHANGE,
            SAVED,
            LOCATING,
            CHECKING_FOLDER,
            NO_FOLDER,
            FOLDER_UNKNOWN,
            BAD_FOLDER,
            UNFINISHED,
            RECORDS,
            "Review installation",
            "Put in terminal",
            "Look again",
            "Folder to start in (empty for the home folder)",
            "Enter the folder's full path, starting with /",
            "Invalid Octoscode response",
        ] {
            let chinese = crate::i18n::translate_for(text, Language::SimplifiedChinese);
            assert_ne!(chinese, text, "not translated");
        }
        // Those with a name or a version in them, whole.
        let before = earlier();
        for component in Component::ALL {
            let mut found = before.clone();
            found.octoscode.as_mut().unwrap().owner = Default::default();
            let found = if component == Component::Octos {
                found
            } else {
                before.clone()
            };
            let update = found.update(component).unwrap();
            let change = Change::Update(update);
            let mut s = State::new(AppConfig::default(), String::new(), String::new());
            s.octoscode_discovery.answer_for_test(before.clone());
            s.octoscode.plan = Some(Plan::Change(Change::Removal(before.removal().unwrap())));
            let removal = change_lines(&s).remove(0);
            s.octoscode.plan = Some(Plan::Change(change));
            s.octoscode_discovery.answer_for_test(found.clone());
            let mut lines = change_lines(&s);
            assert_eq!(
                lines.len(),
                if component == Component::Octos { 4 } else { 3 }
            );
            let interrupted = arcnix_core::software::octoscode_management::Interrupted {
                change,
                step: Step::BackedUp,
                id: arcnix_core::software::octoscode_records::Id::new("tRans1").unwrap(),
            };
            s.octoscode_discovery.answer_for_test(Found {
                leftover: Some(Leftover::Known(interrupted)),
                ..found
            });
            lines.extend(unfinished(&s));
            lines.push(removal);
            let interrupted = arcnix_core::software::octoscode_management::Interrupted {
                change: Change::Removal(before.removal().unwrap()),
                step: Step::BackedUp,
                id: arcnix_core::software::octoscode_records::Id::new("tRans1").unwrap(),
            };
            s.octoscode_discovery.answer_for_test(Found {
                leftover: Some(Leftover::Known(interrupted)),
                ..before.clone()
            });
            lines.extend(unfinished(&s));
            for line in lines {
                let chinese = crate::i18n::translate_for(&line, Language::SimplifiedChinese);
                assert!(chinese != line && !chinese.contains('{'), "{line}");
                for version in [update.from.release.version, update.to.version] {
                    assert_eq!(chinese.contains(version), line.contains(version), "{line}");
                }
            }
        }
    }

    /// What a check of versions answers is only that. The search says where the programs are, if
    /// an installation is done, and whether anything may be opened.
    #[test]
    fn a_check_only_adds_to_the_search() {
        let mut found = installed();
        found.checked = false;
        for program in [&mut found.octoscode, &mut found.octos] {
            program.as_mut().unwrap().version = None;
        }
        let bench = bench(found.clone());
        let state = bench.ui.state;
        let asked = worker(&bench);
        let reply = |serial: u64, result: Result<Found, String>| {
            state.revise(|s| {
                let result = result.map(|found| Reply::Octoscode(Box::new(found)));
                apply(&mut s.session_mut(), serial, result).is_ok()
            })
        };
        let pending = || state.with(|s| s.octoscode_discovery.pending.unwrap());

        // One of other programs than those shown is not used, and takes nothing away.
        bench.press("Check versions");
        let mut other = installed();
        other.octoscode = program("/other/octoscode", "9.9.9");
        assert!(reply(pending(), Ok(other)));
        state.with(|s| {
            assert!(ready(s) && s.octoscode_discovery.unchecked());
            assert_eq!(s.octoscode_discovery.error(), "Invalid Octoscode response");
            assert!(!command(s).unwrap().contains("/other/"));
        });

        // It does not end the wait for an installation, nor what App Center has to look for.
        let plan = missing().plan(Task::Install).unwrap();
        state.revise(|s| s.octoscode_discovery.wait_for_test(plan));
        bench.press("Check versions");
        assert!(reply(pending(), Ok(installed())));
        state.with(|s| {
            let known = &s.octoscode_discovery;
            assert!(known.waiting() && known.look_again && !known.unchecked());
            assert!(ready(s));
        });
        bench.press("Look again");
        assert!(reply(pending(), Ok(found)));
        state.with(|s| assert!(!s.octoscode_discovery.waiting() && ready(s)));

        // A search takes the place of a check. The late answer, or error, changes nothing.
        asked();
        for late in [Ok(installed()), Err("Timed out".to_owned())] {
            bench.press("Check versions");
            let check = pending();
            bench.ui.find_octoscode();
            bench.ui.find_octoscode();
            assert_eq!(asked(), 2, "the check, and one search");
            assert_ne!(pending(), check);
            reply(check, late);
            state.with(|s| {
                let known = &s.octoscode_discovery;
                assert!(known.searching() && !ready(s) && known.error().is_empty());
                assert!(known.unchecked());
            });
            let mut fresh = known_paths(&bench);
            fresh.octoscode.as_mut().unwrap().path = "/new/octoscode".into();
            assert!(reply(pending(), Ok(fresh)));
            state.with(|s| assert!(ready(s) && command(s).unwrap().contains("/new/octoscode")));
        }
    }

    /// While the last search failed there is nothing to check, however it is asked for; the next
    /// one that succeeds brings everything back.
    #[test]
    fn a_failed_search_leaves_nothing_to_check() {
        let mut found = installed();
        found.checked = false;
        let bench = bench(found.clone());
        let state = bench.ui.state;
        let asked = worker(&bench);
        answer(&bench, Err("refresh failed".into()));
        assert!(!bench.offers("Check versions") && !bench.offers("Open in terminal"));
        assert!(bench.offers("Look again"));
        bench.ui.check_octoscode();
        assert_eq!(asked(), 0);
        state.with(|s| assert!(!s.octoscode_discovery.busy() && !shortcut(s)));
        answer(&bench, Ok(found));
        assert!(bench.offers("Check versions") && bench.offers("Open in terminal"));
        state.with(|s| assert_eq!(shortcut(s), AVAILABLE));

        // A search that can't be sent is one that failed, also when it was to replace a check.
        bench.press("Check versions");
        let check = state.with(|s| s.octoscode_discovery.pending.unwrap());
        let (closed, gone) = crate::worker::request_channel();
        drop(gone);
        state.revise(|s| s.worker = Some((1, closed)));
        bench.ui.find_octoscode();
        state.revise(|s| {
            assert!(!ready(s) && !s.octoscode_discovery.failed.is_empty());
            let late = Ok(Reply::Octoscode(Box::new(installed())));
            assert!(matches!(
                apply(&mut s.session_mut(), check, late),
                Ok(false)
            ));
            assert!(!ready(s) && !shortcut(s));
        });
    }

    /// The dialog with a real server behind it: every button's request is run there by the worker's
    /// own code, and its answer comes back the usual way. An account without sudo installs, checks
    /// and opens; another account of the same server sees none of it. Pressing Enter in the tab is
    /// this test running the line that was typed there. The page is not drawn.
    #[test]
    #[ignore = "requires tools/copilot_command_vm.py, and downloads the published packages"]
    fn the_dialog_works_with_a_real_server() -> anyhow::Result<()> {
        use anyhow::{Context as _, ensure};
        use arcnix_core::config::model::{AuthMethod, ServerProfile};
        use arcnix_core::connection::remote::{PendingConnection, RemoteSession};
        use arcnix_core::software::octoscode_records::Owner;

        if std::env::var("ARCNIX_TEST_OCTOSCODE_DOWNLOAD").as_deref() != Ok("1") {
            eprintln!("skipped: ARCNIX_TEST_OCTOSCODE_DOWNLOAD is not 1");
            return Ok(());
        }
        let vm = std::fs::read(std::env::var("ARCNIX_TEST_COMMAND_VM")?)?;
        let vm: serde_json::Value = serde_json::from_slice(&vm)?;
        let connect = |account: &str| -> anyhow::Result<RemoteSession> {
            let address = vm["address"].as_str().context("ready file")?;
            let address: std::net::SocketAddrV4 = address.parse()?;
            ensure!(address.ip().is_private(), "Only a local VM");
            let pending = PendingConnection::open(&ServerProfile {
                host: address.ip().to_string(),
                port: address.port(),
                username: account.into(),
                auth: AuthMethod::Password,
                ..Default::default()
            })?;
            let fingerprint = pending.fingerprint().to_owned();
            let secret = vm["accounts"][account].as_str().context("ready file")?;
            pending.authenticate(secret, &fingerprint)
        };
        /// Removes what the installation made, however the test ends.
        struct Installed<'a>(&'a RemoteSession);
        impl Drop for Installed<'_> {
            fn drop(&mut self) {
                let _ = self.0.exec(
                    r#"cd "${HOME:?}" && rm -rf .octos .local/bin/octoscode .arcnix/user-apps/octoscode .arcnix-octoscode.*; rmdir .local/bin .local .arcnix/user-apps .arcnix"#,
                );
            }
        }
        let list = r#"find "$HOME" -mindepth 1 | sort"#;
        let (first, second) = (connect("denied")?, connect("deploy")?);
        let before = (first.exec(list)?.stdout, second.exec(list)?.stdout);
        ensure!(
            ![".octos", ".local", ".arcnix"]
                .iter()
                .any(|name| before.0.contains(name))
        );
        let installed = Installed(&first);

        let bench = Bench::new();
        bench.mount(col().fill((body(&bench.ui), row().fill(buttons(&bench.ui)))));
        let state = bench.ui.state;
        let (requests, kept) = crate::worker::request_channel();
        state.revise(|s| s.worker = Some((1, requests.clone())));
        // Answers what was asked since the last time, in order, as the worker does.
        let serve = |remote: &RemoteSession, target: Target, server: &str| -> usize {
            let mut asked = 0;
            for (request, _) in kept.try_iter() {
                let Action::ServerApps(action) = request.action else {
                    continue;
                };
                asked += 1;
                let result = crate::server_apps_worker::handle(remote, action, &|| true);
                let result = result.map_err(|error| format!("{error:#}"));
                let server = Some(server.to_owned());
                bench
                    .ui
                    .session_server_app_reply(&target, &server, request.serial, result);
            }
            asked
        };
        let front = |remote: &RemoteSession| serve(remote, Target::Active, "server-1");
        let typed = || state.with(|s| s.terminal.staged().0.to_owned());

        // Read first, then typed and not run: the server still has nothing.
        bench.ui.review_octoscode(Task::Install);
        assert!(!bench.offers("Put in terminal"));
        assert_eq!(front(&first), 1);
        assert!(has(&bench, "denied @ Test") && has(&bench, INSTALLS));
        bench.press("Put in terminal");
        assert_eq!(front(&first), 1);
        state.with(|s| {
            assert!(!showing(s) && !s.terminal.staged().2, "not submitted");
            assert!(s.octoscode_discovery.waiting());
        });
        let line = typed();
        bench.ui.find_octoscode();
        front(&first);
        state.with(|s| assert!(!decision(s).status.installed() && !shortcut(s)));

        // Enter. Only another search says that it is there.
        let enter = |line: &str| -> anyhow::Result<String> {
            let log = "/var/tmp/arcnix-octoscode-dialog.log";
            let line = arcnix_core::automation::remote_tasks::quote(&format!("{line}; echo ENDED"));
            first.exec(&format!(
                "rm -f {log}; nohup sh -c {line} > {log} 2>&1 < /dev/null &"
            ))?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
            let said = loop {
                let said = first.exec(&format!("cat {log}"))?.stdout;
                if said.ends_with("ENDED\n") || std::time::Instant::now() > deadline {
                    break said;
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            };
            first.exec(&format!("rm -f {log}"))?;
            Ok(said)
        };
        let said = enter(&line)?;
        assert!(said.contains("Installed Octoscode"), "{said}");
        state.with(|s| assert!(!decision(s).status.installed()));
        bench.ui.find_octoscode();
        front(&first);
        let owners = || {
            let found = known_paths(&bench);
            [found.octoscode, found.octos].map(|program| program.map(|program| program.owner))
        };
        assert!(matches!(
            owners(),
            [Some(Owner::Recorded(_)), Some(Owner::Recorded(_))]
        ));
        state.with(|s| assert!(!s.octoscode_discovery.waiting()));

        // Asked to open during a check: the check's answer opens nothing, the search after it does.
        let program = "\"$HOME/.local/bin/octoscode\"";
        bench.ui.check_octoscode();
        bench.ui.open_octoscode(None);
        first.exec(&format!("mv {program} {program}.away"))?;
        assert_eq!(front(&first), 2, "the check, then the search");
        state.with(|s| assert!(!ready(s) && !shortcut(s), "it is gone by now"));
        first.exec(&format!("mv {program}.away {program}"))?;
        bench.press("Look again");
        front(&first);
        bench.press("Check versions");
        assert!(!bench.offers("Open in terminal"));
        front(&first);
        assert!(matches!(
            owners(),
            [Some(Owner::Managed(_)), Some(Owner::Managed(_))]
        ));
        assert!(bench.offers("Open in terminal"));

        // The other account, in front now, with an answer for the first one still to come.
        bench.press("Look again");
        switch_away(&bench);
        assert_eq!(serve(&first, Target::Parked, "server-1"), 1);
        state.with(|s| assert!(s.octoscode_discovery.found.is_none()));
        state.revise(|s| s.worker = Some((1, requests.clone())));
        bench.ui.open_octoscode(None);
        assert_eq!(serve(&second, Target::Active, "server-2"), 1);
        let theirs = known_paths(&bench);
        assert_eq!(
            (&*theirs.account, &*theirs.home),
            ("deploy", "/home/deploy")
        );
        assert!(theirs.octoscode.is_none() && theirs.octos.is_none());
        assert!(!bench.offers("Open in terminal") && bench.offers("Review installation"));
        state.with(|s| assert_eq!(s.terminal.session_count(), 0));

        // Back: its own dialog. A folder that is not there, or not for this account, opens nothing.
        switch_back(&bench);
        for folder in ["/home/denied/gone", "/root", "/home/denied/.profile"] {
            state.revise(|s| s.octoscode.directory = folder.into());
            bench.press("Open in terminal");
            assert_eq!(front(&first), 1);
            state.with(|s| {
                assert_eq!(s.dialog_error, NO_FOLDER, "{folder}");
                assert!(showing(s) && s.terminal.session_count() == 1);
            });
        }
        // Two folders that differ in a space at the end: the one that is shown gets the tab.
        let project = "/home/denied/arcnix 商城 it's ";
        let quoted =
            [project, project.trim_end()].map(arcnix_core::automation::remote_tasks::quote);
        let quoted = quoted.join(" ");
        first.exec(&format!("mkdir {quoted}"))?;
        assert!(bench.enters(project));
        bench.press("Open in terminal");
        front(&first);
        first.exec(&format!("rmdir {quoted}"))?;
        state.with(|s| {
            assert!(!showing(s) && s.terminal.session_count() == 2);
            assert_eq!(s.terminal.staged().1, Some(project));
        });
        // The command is for its own program, typed and not submitted.
        state.with(|s| assert!(!showing(s) && !s.terminal.staged().2));
        let command = typed();
        assert!(command.contains("/home/denied/.local/bin/octoscode"));
        let version = first.exec(&format!("{command} --version"))?.stdout;
        assert!(version.starts_with("octoscode 0.3.1"), "{version}");

        // Removed again: checked, read, ticked, typed, and gone once a search says so. Octos and
        // the account's own files stay, and a copy from elsewhere opens after that.
        let kept_files = r#"cd "$HOME" && echo key > .octos/mine && find .octos .arcnix/user-apps/octoscode/octos.json -type f -printf '%p %s %T@ %i\n' | sort"#;
        bench.ui.check_octoscode();
        front(&first);
        let stays = first.exec(kept_files)?.stdout;
        ensure!(stays.contains("octos.json") && stays.contains(".octos/bin/octos "));
        bench.ui.review_octoscode(Task::Remove);
        front(&first);
        assert!(has(&bench, REMOVAL_KEEPS) && !bench.offers("Put in terminal"));
        bench.tick(REMOVAL_AGREE, true);
        bench.press("Put in terminal");
        assert_eq!(front(&first), 1);
        let line = typed();
        bench.ui.find_octoscode();
        front(&first);
        state.with(|s| assert!(shortcut(s) && s.octoscode_discovery.waiting()));
        let said = enter(&line)?;
        assert!(said.contains("Removed Octoscode"), "{said}");
        bench.ui.find_octoscode();
        front(&first);
        state.with(|s| {
            assert!(!shortcut(s) && !s.octoscode_discovery.waiting());
            assert_eq!(removed(s).as_deref(), Some(REMOVED));
        });
        let find = kept_files.replace("echo key > .octos/mine && ", "");
        assert_eq!(first.exec(&find)?.stdout, stays);
        first.exec(&format!(
            "printf '#!/bin/sh\\n' > {program} && chmod 700 {program}"
        ))?;
        bench.ui.find_octoscode();
        front(&first);
        state.with(|s| {
            assert!(shortcut(s));
            let said = removed(s).unwrap();
            assert!(
                said.contains("now opens from /home/denied/.local/bin/octoscode,"),
                "{said}"
            );
        });

        drop(installed);
        assert_eq!(first.exec(list)?.stdout, before.0, "nothing else is left");
        assert_eq!(second.exec(list)?.stdout, before.1);
        Ok(())
    }

    fn known_paths(bench: &Bench) -> Found {
        let state = bench.ui.state;
        state.with(|s| s.octoscode_discovery.found.clone().unwrap())
    }

    #[cfg(feature = "octoscode")]
    mod independent_review {
        use super::*;

        fn paths() -> Found {
            let mut found = installed();
            found.checked = false;
            found.octoscode.as_mut().unwrap().version = None;
            found.octos.as_mut().unwrap().version = None;
            found
        }

        fn respond(bench: &Bench, result: Result<Found, String>) {
            bench.ui.state.revise(|s| {
                let serial = s.octoscode_discovery.pending.expect("request in progress");
                let reply = result.map(|found| Reply::Octoscode(Box::new(found)));
                assert!(matches!(
                    apply(&mut s.session_mut(), serial, reply),
                    Ok(false)
                ));
            });
        }

        #[test]
        fn version_reply_cannot_clear_a_discovery_failure() {
            let bench = bench(paths());
            let asked = worker(&bench);
            bench.press("Look again");
            assert_eq!(asked(), 1);
            respond(&bench, Err("refresh failed".into()));
            let state = bench.ui.state;
            state.with(|s| assert!(!ready(s) && !shortcut(s)));
            // A fix may disable checking versions until another successful discovery.
            bench.ui.check_octoscode();
            if asked() == 1 {
                // parse_versions keeps the paths even if neither program returned a version.
                respond(
                    &bench,
                    Ok(Found {
                        checked: true,
                        ..paths()
                    }),
                );
            }
            state.with(|s| {
                assert!(
                    !ready(s) && !shortcut(s),
                    "ready={}, shortcut={}, error={:?}",
                    ready(s),
                    shortcut(s),
                    s.octoscode_discovery.error()
                );
            });
            bench.press("Look again");
            respond(&bench, Ok(paths()));
            state.with(|s| assert!(ready(s) && shortcut(s)));
        }

        #[test]
        fn a_pending_version_check_cannot_replace_a_fresh_path_lookup() {
            let bench = bench(paths());
            bench.ui.close_dialog();
            let asked = worker(&bench);
            bench.ui.check_octoscode();
            assert_eq!(asked(), 1);
            let version_serial = bench
                .ui
                .state
                .with(|s| s.octoscode_discovery.pending.unwrap());
            bench.ui.open_octoscode(None);
            bench.ui.state.revise(|s| {
                let reply = Ok(Reply::Octoscode(Box::new(installed())));
                assert!(matches!(
                    apply(&mut s.session_mut(), version_serial, reply),
                    Ok(false)
                ));
                assert!(!ready(s), "launch was enabled without rechecking the paths");
            });
        }
    }
}
