//! App Center's part of the applications an account on the server has for itself. They have no
//! package, need no administrator rights and open in a terminal, so none of the checks for the
//! server's own software apply to them, and nothing here loosens those.
//!
//! App Center knows them only as a [`UserApp`]. The functions it calls ask the application that is
//! meant; Octoscode, below them, is the only one so far.
use std::cmp::Ordering;

use arcnix_core::software::octoscode::{Found, Program};
#[cfg(test)]
use arcnix_core::software::octoscode_install::OCTOSCODE_VERSION;
use arcnix_core::software::octoscode_install::Refusal;
use arcnix_core::software::octoscode_management::{Hold, Task};
use arcnix_core::software::octoscode_records::{Component, Owner};
use arcnix_core::software::user_apps::{Action, Decision, Status, UserApp};

use super::app_center_ui::Status as CardStatus;
use crate::i18n::desktop as i18n;
use crate::i18n::desktop::btn;
use crate::*;

const SCOPE: &str = "Current SSH account. No sudo required.";
const FOR_ACCOUNT: &str = "Current SSH account.";
const AVAILABLE_OUTSIDE: &str = "Available to the current SSH account. Installed outside Arcnix.";
const AVAILABLE_TO: &str = "Available to the current SSH account.";
const RUNS_IN: &str = "A new terminal tab. It starts when you press Enter there.";
const AI_PROVIDER: &str = "Set up in Octoscode, with a key of its own that stays on this server. Copilot's provider, key, approvals and conversations are not shared with it.";
const BUNDLED_BOTH: &str =
    "Arcnix sends Octos 2.1.0 over SSH. The server downloads Octoscode from GitHub.";
const BUNDLED_ONLY: &str = "Arcnix sends Octos 2.1.0 over SSH.";
const SOURCE: &str = "The publisher's releases on GitHub, downloaded by this server.";
const EXTERNAL: &str =
    "Installed outside Arcnix. Arcnix can open it, and does not update or remove it.";
const RECORDED: &str =
    "An Arcnix installation record was found. The installed files have not been verified yet.";
const MANAGED: &str = "The installed files match the Arcnix installation record.";
const MISMATCH: &str = "The installed files differ from the installation record. Arcnix will not manage this installation.";
const ELSEWHERE: &str = "A folder on the way to the installed files is a link, or other accounts can change it. Arcnix will not manage this installation.";
const UNRECOGNIZED: &str = "There is an installation record that this version of Arcnix does not recognize. Arcnix will not manage this installation.";
const CHECK_FIRST: &str = "Check versions to see whether Arcnix has an update.";
const CHECK_OCTOSCODE: &str = "Check versions to see whether Arcnix can update or remove it.";
const OCTOS_STAYS: &str =
    "Arcnix does not remove Octos, since other programs of this account may use it.";
const SAME_VERSION: &str = "This is the version that Arcnix installs.";
const UPDATE_OUTSIDE: &str = "Update this copy the way it was installed.";
const UPDATE_GLIBC: &str = "The update requires a compatible glibc version on the server.";
const UPDATE_OCTOS_FIRST: &str = "The newer Octoscode needs a newer Octos. Update Octos first.";
const WAITING: &str = "The script is in a terminal tab and runs once you press Enter there. When it is done, choose Look again. If you did not run it, you can delete the file ~/.arcnix-octoscode.* it left in the home folder.";

/// Where an application is to start. Whoever opens it says so: it is never guessed later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Folder {
    /// The account's home folder.
    Home,
    /// The one in front is meant, and which one that is is not known. The person is told, and may
    /// name one; otherwise it is the home folder.
    Unknown,
    /// The one the shell of this persistent terminal is in now. The server is asked once, when the
    /// application is opened; without an answer it is not known.
    Terminal(String),
    At(String),
}

impl From<Option<String>> for Folder {
    /// No folder is the home folder.
    fn from(directory: Option<String>) -> Self {
        directory.map_or(Self::Home, Self::At)
    }
}

impl Ui {
    /// Opens an application for the account in front, wherever it is asked for: always for review
    /// first, then in a new terminal tab, where the person starts it. Nothing else opens one.
    pub(crate) fn launch_user_app(&self, app: UserApp, folder: Folder) {
        if !self.state.with(|s| offered(s, app)) {
            return;
        }
        match app {
            UserApp::Octoscode => self.open_octoscode(folder),
        }
    }
}

/// Whether to offer it outside App Center: only what was found, and can be opened as it is.
pub(crate) fn shortcut(s: &State, app: UserApp) -> bool {
    match app {
        UserApp::Octoscode => octoscode_ui::shortcut(s),
    }
}

/// Whether the application is shown for the account that is signed in.
pub(super) fn offered(s: &State, app: UserApp) -> bool {
    match app {
        UserApp::Octoscode => octoscode_ui::offered(s),
    }
}

pub(super) fn decision(s: &State, app: UserApp) -> Decision {
    match app {
        UserApp::Octoscode => octoscode_ui::decision(s),
    }
}

/// Whether the server can be asked about it now.
pub(super) fn can_look(s: &State, app: UserApp) -> bool {
    match app {
        UserApp::Octoscode => octoscode_ui::may_look(s) && !s.octoscode_discovery.busy(),
    }
}

pub(super) fn look(ui: &Ui, app: UserApp) {
    match app {
        UserApp::Octoscode => ui.find_octoscode(),
    }
}

/// For a card. Whatever keeps an installed application from opening stands out there.
pub(super) fn status(s: &State, app: UserApp) -> CardStatus {
    match decision(s, app).status {
        Status::NotChecked | Status::Failed => CardStatus::Unknown,
        Status::Checking => CardStatus::Checking,
        Status::NotInstalled => CardStatus::Missing,
        Status::Unfinished
        | Status::Interrupted
        | Status::MissingDependency
        | Status::OldDependency => CardStatus::Unavailable,
        Status::Unconfirmed | Status::Ready => CardStatus::Installed,
    }
}

pub(super) fn status_label(s: &State, app: UserApp) -> &'static str {
    match (decision(s, app).status, app) {
        (Status::NotChecked, _) => "Not checked yet",
        (Status::Checking, _) => "Checking…",
        (Status::Failed, _) => "Status unavailable",
        (Status::NotInstalled, _) => "Not installed",
        (Status::Unfinished, _) => "Installation unfinished",
        (Status::Interrupted, _) => "Change unfinished",
        (Status::MissingDependency, UserApp::Octoscode) => "Octos is missing",
        (Status::OldDependency, UserApp::Octoscode) => "Octos is too old",
        (Status::Unconfirmed | Status::Ready, _) => "Installed",
    }
}

pub(super) fn action_label(action: Action) -> &'static str {
    match action {
        Action::Wait => "Checking…",
        Action::Look => "Look again",
        Action::ReviewInstallation => "Review installation",
        Action::ReviewRecovery => "Review recovery",
        Action::Explain => "Details",
        Action::Open => "Open in terminal",
    }
}

/// Whether the action can be taken now. Reading about it never needs a terminal.
pub(super) fn can(s: &State, app: UserApp, action: Action) -> bool {
    match action {
        Action::Wait => false,
        Action::Look => can_look(s, app),
        Action::Explain => true,
        Action::ReviewInstallation | Action::ReviewRecovery | Action::Open => {
            s.terminal_available()
        }
    }
}

pub(super) fn run(ui: &Ui, app: UserApp, action: Action) {
    match (action, app) {
        (Action::Look, _) => look(ui, app),
        (Action::ReviewInstallation, UserApp::Octoscode) => ui.review_octoscode(Task::Install),
        (Action::ReviewRecovery, UserApp::Octoscode) => ui.review_octoscode(Task::Recover),
        (Action::Open, _) => ui.launch_user_app(app, Folder::Home),
        (Action::Wait | Action::Explain, _) => {}
    }
}

/// The page's part about it: what the account has, and what installing would do.
pub(super) fn details(ui: Ui, app: UserApp) -> impl Widget {
    match app {
        UserApp::Octoscode => octoscode_details(ui),
    }
}

/// The program itself, as the last search found it.
fn program(s: &State, app: UserApp) -> Option<&Program> {
    match app {
        UserApp::Octoscode => s.octoscode_discovery.found()?.octoscode.as_ref(),
    }
}

/// Where the row in Installed says it comes from. Being found says nothing about whose it is.
pub(super) fn source(s: &State, app: UserApp) -> &'static str {
    match program(s, app).map(|program| program.owner) {
        Some(Owner::Recorded(_) | Owner::Managed(_)) => "This account",
        _ => "Outside Arcnix",
    }
}

/// What the row in Installed says of it: what is wrong, or its version.
pub(super) fn installed_note(s: &State, app: UserApp) -> String {
    let status = decision(s, app).status;
    if matches!(
        status,
        Status::Interrupted | Status::MissingDependency | Status::OldDependency
    ) {
        return status_label(s, app).to_owned();
    }
    match program(s, app).and_then(|program| program.version.as_ref()) {
        Some(version) => version.to_string(),
        None => "Version not checked".into(),
    }
}

fn owner(program: &Program) -> &'static str {
    match program.owner {
        Owner::External => EXTERNAL,
        Owner::Recorded(_) => RECORDED,
        Owner::Managed(_) => MANAGED,
        Owner::Mismatch => MISMATCH,
        Owner::Elsewhere => ELSEWHERE,
        Owner::Unrecognized => UNRECOGNIZED,
    }
}

/// For whom the Octoscode that is there is, as far as Arcnix knows. Its own installation is this
/// account's; of any other, only that this account can run it is known.
fn installed_for(s: &State) -> Option<&'static str> {
    match program(s, UserApp::Octoscode)?.owner {
        Owner::Recorded(_) | Owner::Managed(_) => Some(FOR_ACCOUNT),
        _ => None,
    }
}
fn available_to(s: &State) -> Option<&'static str> {
    match program(s, UserApp::Octoscode)?.owner {
        Owner::Recorded(_) | Owner::Managed(_) => None,
        Owner::External => Some(AVAILABLE_OUTSIDE),
        Owner::Mismatch | Owner::Elsewhere | Owner::Unrecognized => Some(AVAILABLE_TO),
    }
}
/// For whom Arcnix would install what is missing, where it has something to install.
fn scope(s: &State) -> Option<&'static str> {
    let refusal = match s.octoscode_discovery.found() {
        None => return Some(SCOPE),
        Some(found) => found.installation().err(),
    };
    let never = matches!(
        refusal,
        Some(Refusal::Nothing | Refusal::Platform | Refusal::Glibc)
    );
    (!never).then_some(SCOPE)
}

/// How the version that was checked compares with the one Arcnix installs. That one was reviewed
/// with this Arcnix: whether its publisher has a newer one is not asked, and not said.
fn newer(found: &Found, component: Component) -> Vec<String> {
    let version = match found.compared(component) {
        None if !found.checked
            && found.leftover.is_none()
            && found.update(component) == Err(Hold::Unverified) =>
        {
            return vec![
                match component {
                    Component::Octoscode => CHECK_OCTOSCODE,
                    Component::Octos => CHECK_FIRST,
                }
                .into(),
            ];
        }
        None => return Vec::new(),
        Some((_, Ordering::Equal)) => return vec![SAME_VERSION.into()],
        Some((version, Ordering::Less)) => {
            return vec![format!(
                "It is newer than version {version}, which Arcnix installs."
            )];
        }
        Some((version, Ordering::Greater)) => version,
    };
    let mut lines = vec![format!("Version {version} is available from Arcnix.")];
    lines.extend(match found.update(component) {
        Err(Hold::External) => Some(UPDATE_OUTSIDE.to_owned()),
        Err(Hold::Glibc) => Some(UPDATE_GLIBC.into()),
        Err(Hold::OldOctos) => Some(UPDATE_OCTOS_FIRST.into()),
        // Why Arcnix does not manage it is said already.
        _ => None,
    });
    lines
}

/// What there is of a program, or what would be installed: the same plan the review shows.
fn component(s: &State, component: Component) -> Vec<String> {
    let Some(found) = s.octoscode_discovery.found() else {
        return vec!["Not checked yet".into()];
    };
    if let Some(program) = found.program(component) {
        let version = match &program.version {
            Some(version) => format!("Version {version} · {}", program.path),
            None => program.path.clone(),
        };
        let mut lines = vec![version, owner(program).into()];
        lines.extend(newer(found, component));
        if component == Component::Octos && program.owner.release().is_some() {
            lines.push(OCTOS_STAYS.into());
        }
        return lines;
    }
    let Some(package) = found.install_package(component) else {
        return vec!["Not installed".into()];
    };
    let version = package.version;
    let home = if found.home.is_empty() {
        "~"
    } else {
        &found.home
    };
    match found.installation() {
        Ok(_) => vec![format!(
            "Not installed. Arcnix installs version {version} in {home}/{}.",
            component.folder()
        )],
        Err(_) => vec!["Not installed".into()],
    }
}

/// What the installation needs, for what is missing here.
fn requirements(s: &State) -> Vec<String> {
    let Some(found) = s.octoscode_discovery.found() else {
        return Vec::new();
    };
    let Some(needs) = found.requirements() else {
        return Vec::new();
    };
    let ((major, minor), space) = (needs.glibc, needs.space_kib);
    let tools = match needs.tools {
        ["tar", "xz"] => "These programs: curl or wget, tar and xz.",
        ["tar", "gzip"]
            if found
                .install_package(Component::Octos)
                .is_some_and(|r| r.bundled()) =>
        {
            "These programs: tar, gzip and sha256sum."
        }
        ["tar", "gzip"] => "These programs: curl or wget, tar and gzip.",
        _ => "These programs: curl or wget, tar, gzip and xz.",
    };
    vec![
        match found.glibc {
            Some((major, minor)) => format!("Detected on this server: glibc {major}.{minor}."),
            None => "Could not determine this server's glibc version.".into(),
        },
        format!(
            "Linux on x86-64 or ARM64 with glibc {major}.{minor} or later, and {space} KiB of free space."
        ),
        tools.into(),
    ]
}

/// Whether an update of the program can be reviewed now.
fn updates(s: &State, component: Component) -> bool {
    let found = s.octoscode_discovery.found();
    !s.octoscode_discovery.waiting() && found.is_some_and(|found| found.update(component).is_ok())
}

/// Whether a removal of Octoscode can be reviewed now.
fn removable(s: &State) -> bool {
    let found = s.octoscode_discovery.found();
    !s.octoscode_discovery.waiting() && found.is_some_and(|found| found.removal().is_ok())
}

/// A line of the page: what it is about, and what there is to say, if anything.
fn fact(
    state: Cage<State>,
    label: &'static str,
    read: impl Fn(&State) -> Vec<String> + Clone + 'static,
) -> impl Widget {
    let shown = read.clone();
    when(state.map(move |s| !shown(s).is_empty()), move || {
        let read = read.clone();
        row().class("user-app-fact").fill((
            text()
                .class("user-app-fact-name subtle")
                .content(i18n::bind(label)),
            col().class("user-app-fact-text").fill(
                each(state.map(read))
                    .key(|line| line.clone())
                    .children(|line| {
                        text()
                            .selectable(true)
                            .content(i18n::bind(line.value.get()))
                    }),
            ),
        ))
    })
}

/// What the account has, what installing would do, and what Octoscode is allowed to do then.
fn octoscode_details(ui: Ui) -> impl Widget {
    const APP: UserApp = UserApp::Octoscode;
    let state = ui.state;
    let one = |text: &'static str| move |_: &State| vec![text.to_owned()];
    let some = |read: fn(&State) -> Option<&'static str>| {
        move |s: &State| read(s).map(str::to_owned).into_iter().collect()
    };
    let note = move |class: &'static str, read: fn(&State) -> Option<String>| {
        when(state.map(move |s| read(s).is_some()), move || {
            text()
                .class(class)
                .content(i18n::bind(state.map(move |s| read(s).unwrap_or_default())))
        })
    };
    let (check, again, stop, open) = (ui.clone(), ui.clone(), ui.clone(), ui.clone());
    let remove = ui.clone();
    let update = move |component: Component, label: &'static str| {
        let ui = ui.clone();
        when(state.map(move |s| updates(s, component)), move || {
            let ui = ui.clone();
            btn(label, move || ui.review_octoscode(Task::Update(component)))
                .enabled(state.map(|s| s.terminal_available()))
        })
    };
    col().class("user-app").fill((
        note("subtle", |s| {
            (s.octoscode_discovery.busy()).then(|| octoscode_ui::progress(s).to_owned())
        }),
        note("error", |s| {
            let error = s.octoscode_discovery.error();
            (!error.is_empty()).then(|| error.to_owned())
        }),
        note("user-app-problem", |s| {
            // Not being installed is no problem here.
            let found = s.octoscode_discovery.found()?;
            found.octoscode.as_ref()?;
            octoscode_ui::problem(s).map(str::to_owned)
        }),
        note("user-app-problem", octoscode_ui::refusal),
        note("user-app-problem", |s| {
            // When it keeps an installation from being offered, that says it already.
            let unfinished = octoscode_ui::unfinished(s);
            (octoscode_ui::refusal(s) != unfinished).then_some(unfinished)?
        }),
        note("hint", |s| {
            s.octoscode_discovery.waiting().then(|| WAITING.to_owned())
        }),
        note("hint", octoscode_ui::removed),
        col().class("user-app-facts").fill((
            fact(state, "Account", |s| vec![octoscode_ui::account(s)]),
            fact(state, "Its rights", |s| {
                vec![octoscode_ui::rights(s).to_owned()]
            }),
            fact(state, "Installation scope", some(scope)),
            fact(state, "Installed for", some(installed_for)),
            fact(state, "Availability", some(available_to)),
            fact(state, "Opens in", one(RUNS_IN)),
            fact(state, "Octoscode", |s| component(s, Component::Octoscode)),
            fact(state, "Octos, which it needs", |s| {
                component(s, Component::Octos)
            }),
            fact(state, "Download", |s| {
                let Some(install) = s
                    .octoscode_discovery
                    .found()
                    .and_then(|f| f.installation().ok())
                else {
                    return Vec::new();
                };
                let source = match (install.bundled(), install.octoscode) {
                    (true, true) => BUNDLED_BOTH,
                    (true, false) => BUNDLED_ONLY,
                    (false, _) => SOURCE,
                };
                vec![source.to_owned()]
            }),
            fact(state, "Requirements", requirements),
            fact(state, "AI provider", one(AI_PROVIDER)),
        )),
        row().class("user-app-actions").fill((
            btn("Look again", move || again.find_octoscode())
                .enabled(state.map(|s| can(s, APP, Action::Look))),
            when(
                state.map(|s| s.octoscode_discovery.unchecked()),
                move || {
                    let check = check.clone();
                    btn("Check versions", move || check.check_octoscode())
                        .enabled(state.map(|s| s.octoscode_discovery.can_check()))
                },
            ),
            update(Component::Octoscode, "Review Octoscode update"),
            update(Component::Octos, "Review Octos update"),
            when(state.map(removable), move || {
                let remove = remove.clone();
                btn("Review Octoscode removal", move || {
                    remove.review_octoscode(Task::Remove)
                })
                .enabled(state.map(|s| s.terminal_available()))
            }),
            when(state.map(|s| decision(s, APP).open_anyway), move || {
                let open = open.clone();
                btn("Open in terminal", move || {
                    open.launch_user_app(APP, Folder::Home)
                })
                .enabled(state.map(|s| can(s, APP, Action::Open)))
            }),
            when(state.map(|s| s.octoscode_discovery.waiting()), move || {
                let stop = stop.clone();
                btn("Stop waiting", move || stop.forget_octoscode_script())
            }),
        )),
        when(state.map(|s| s.octoscode_discovery.unchecked()), || {
            text()
                .class("hint")
                .content(i18n::bind(octoscode_ui::NOT_CHECKED))
        }),
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use arcnix_core::software::octoscode_records::{Id, Installed, RELEASES, Release};

    use super::*;

    const APP: UserApp = UserApp::Octoscode;

    pub(crate) fn found(octoscode: bool, octos: bool) -> Found {
        let program = |path: &str| Program {
            path: path.into(),
            version: None,
            owner: Owner::External,
        };
        Found {
            root: Some(false),
            account: "deploy".into(),
            home: "/home/deploy".into(),
            system: "Linux".into(),
            machine: "x86_64".into(),
            glibc: Some((2, 39)),
            checked: false,
            octoscode: octoscode.then(|| program("/home/deploy/.local/bin/octoscode")),
            octos: octos.then(|| program("/home/deploy/.octos/bin/octos")),
            unfinished: false,
            leftover: None,
            recorded: false,
            blocked: false,
        }
    }

    /// A package of an earlier version than those Arcnix installed.
    pub(crate) fn old_release(component: Component, version: &'static str) -> &'static Release {
        let mut releases = RELEASES.iter();
        let known = releases.find(|release| release.component == component);
        let known = known.unwrap();
        Box::leak(Box::new(Release {
            component,
            version,
            machine: known.machine,
            archive: known.archive,
            files: known.files,
        }))
    }

    /// One installation of it by Arcnix.
    pub(crate) fn by_arcnix(release: &'static Release) -> Installed {
        let id = Id::new("aB3xyz").unwrap();
        Installed { release, id }
    }

    fn state(found: Found) -> State {
        let mut s = State::new(AppConfig::default(), String::new(), String::new());
        s.connected = true;
        s.octoscode_discovery.answer_for_test(found);
        s
    }

    #[test]
    fn each_part_says_whose_it_is_or_what_would_be_installed() {
        let s = state(found(false, true));
        assert_eq!(
            component(&s, Component::Octoscode),
            [format!(
                "Not installed. Arcnix installs version {OCTOSCODE_VERSION} in /home/deploy/.local/bin."
            )]
        );
        // The Octos that is there is not on the list of what is installed.
        let octos = component(&s, Component::Octos);
        assert_eq!(octos, ["/home/deploy/.octos/bin/octos", EXTERNAL]);
        // What it needs is for what is missing, and no more.
        for (octoscode, octos, wanted) in [
            (
                false,
                true,
                ["glibc 2.35 ", " 100000 KiB ", ": curl or wget, tar and xz."],
            ),
            (
                false,
                false,
                ["glibc 2.38 ", " 700000 KiB ", "tar, gzip and xz."],
            ),
            (
                true,
                false,
                ["glibc 2.38 ", " 600000 KiB ", "tar and gzip."],
            ),
        ] {
            let said = requirements(&state(found(octoscode, octos))).join(" ");
            for part in wanted {
                assert!(said.contains(part), "{part}: {said}");
            }
        }
        assert!(requirements(&state(found(true, true))).is_empty());

        let mut mixed = found(true, true);
        mixed.octoscode.as_mut().unwrap().owner = Owner::Managed(by_arcnix(&RELEASES[0]));
        mixed.octos.as_mut().unwrap().owner = Owner::Mismatch;
        let s = state(mixed);
        assert_eq!(component(&s, Component::Octoscode)[1], MANAGED);
        assert_eq!(component(&s, Component::Octos)[1], MISMATCH);
        assert_eq!(installed_note(&s, APP), "Version not checked");
        assert_eq!(
            installed_note(&state(found(true, false)), APP),
            "Octos is missing"
        );
    }

    /// Where Arcnix would install, and for whom what is there is, are two things. That something
    /// was found does not make it this account's alone.
    #[test]
    fn being_found_is_not_being_this_accounts() {
        let says = |s: &State| (scope(s), installed_for(s), available_to(s), source(s, APP));
        let outside = "Outside Arcnix";
        assert_eq!(
            says(&state(found(false, false))),
            (Some(SCOPE), None, None, outside)
        );
        let owned = |owner| {
            let mut found = found(true, true);
            let program = found.octoscode.as_mut().unwrap();
            program.owner = owner;
            if owner == Owner::External {
                program.path = "/usr/local/bin/octoscode".into();
            }
            state(found)
        };
        let release = &RELEASES[0];
        for (owner, expected) in [
            (
                Owner::External,
                (None, None, Some(AVAILABLE_OUTSIDE), outside),
            ),
            (
                Owner::Recorded(by_arcnix(release)),
                (None, Some(FOR_ACCOUNT), None, "This account"),
            ),
            (
                Owner::Managed(by_arcnix(release)),
                (None, Some(FOR_ACCOUNT), None, "This account"),
            ),
            (Owner::Mismatch, (None, None, Some(AVAILABLE_TO), outside)),
            (Owner::Elsewhere, (None, None, Some(AVAILABLE_TO), outside)),
            (
                Owner::Unrecognized,
                (None, None, Some(AVAILABLE_TO), outside),
            ),
        ] {
            let s = owned(owner);
            assert_eq!(says(&s), expected, "{owner:?}");
            // Whoever installed it, it opens.
            assert_eq!(decision(&s, APP).action, Action::Open, "{owner:?}");
        }
        // Only a comparison says that the files match.
        let texts = [
            Owner::Recorded(by_arcnix(release)),
            Owner::Managed(by_arcnix(release)),
        ]
        .map(|owner| component(&owned(owner), Component::Octoscode).remove(1));
        assert_eq!(texts, [RECORDED, MANAGED]);
        // An external Octoscode without Octos: Arcnix would install Octos for the account.
        let s = state(found(true, false));
        assert_eq!(
            says(&s),
            (Some(SCOPE), None, Some(AVAILABLE_OUTSIDE), outside)
        );
        // Where it has nothing to install, it does not say where it would.
        let s = state(Found {
            glibc: None,
            ..found(false, false)
        });
        assert_eq!(scope(&s), None);
    }

    /// The page as a whole, for what an installation can be: put in a terminal, unfinished, and
    /// blocked. Each reason is said once.
    #[test]
    fn an_installation_is_done_only_when_it_is_found() {
        use crate::automation::copilot_panel::tests::Bench;
        let bench = Bench::new();
        bench.mount(details(bench.ui.clone(), APP));
        let state = bench.ui.state;
        let count = |text: &str| bench.texts().iter().filter(|shown| *shown == text).count();
        let show = |found: Found| state.revise(|s| s.octoscode_discovery.answer_for_test(found));

        show(found(false, false));
        let plan = found(false, false).plan(Task::Install).unwrap();
        state.revise(|s| s.octoscode_discovery.wait_for_test(plan));
        assert_eq!(count(WAITING), 1);
        assert!(bench.offers("Stop waiting"));
        state.with(|s| {
            assert_eq!(status_label(s, APP), "Not installed");
            assert_eq!(decision(s, APP).action, Action::Look);
        });

        show(Found {
            unfinished: true,
            ..found(false, false)
        });
        assert_eq!(count(octoscode_ui::UNFINISHED), 1, "{:?}", bench.texts());
        state.with(|s| {
            assert_eq!(status_label(s, APP), "Installation unfinished");
            assert_eq!(decision(s, APP).action, Action::Look);
            assert!(status(s, APP) == CardStatus::Unavailable);
        });
        // Both are there: it opens, and the lock is still mentioned.
        show(Found {
            unfinished: true,
            ..found(true, true)
        });
        assert_eq!(count(octoscode_ui::UNFINISHED), 1);
        state.with(|s| assert_eq!(decision(s, APP).action, Action::Open));

        show(Found {
            blocked: true,
            ..found(false, false)
        });
        assert_eq!(count(SCOPE), 1);
        assert_eq!(count(SOURCE), 0, "nothing is downloaded");
        state.with(|s| assert_eq!(decision(s, APP).action, Action::Explain));
    }

    /// What there is to say about versions once they were checked, for a copy of Arcnix's own and
    /// for any other.
    #[test]
    fn it_says_how_the_version_that_is_there_compares() {
        let says = |owner: Owner, version: Option<&str>, octos: &str| {
            let mut found = found(true, true);
            let program = found.octoscode.as_mut().unwrap();
            (program.owner, program.version) = (owner, version.map(|v| v.parse().unwrap()));
            found.octos.as_mut().unwrap().version = octos.parse().ok();
            found.checked = version.is_some();
            component(&state(found), Component::Octoscode).split_off(2)
        };
        let available = format!("Version {OCTOSCODE_VERSION} is available from Arcnix.");
        let ours = old_release(Component::Octoscode, "0.3.0");
        let owner = Owner::Managed(by_arcnix(ours));
        assert_eq!(says(owner, Some("0.3.0"), "2.0.3"), [&*available]);
        assert_eq!(
            says(owner, Some("0.3.0"), "1.0.0"),
            [&*available, UPDATE_OCTOS_FIRST]
        );
        assert_eq!(
            says(Owner::External, Some("0.3.0"), "2.0.3"),
            [&*available, UPDATE_OUTSIDE]
        );
        assert_eq!(
            says(Owner::Mismatch, Some("0.3.0"), "2.0.3"),
            [&*available],
            "why it is not managed is said above"
        );
        assert_eq!(says(owner, Some("0.3.1"), "2.0.3"), [SAME_VERSION]);
        let newer = "It is newer than version 0.3.1, which Arcnix installs.";
        assert_eq!(says(Owner::External, Some("0.4.0"), "2.0.3"), [newer]);
        assert_eq!(says(owner, None, "2.0.3"), [CHECK_OCTOSCODE]);
        assert_eq!(
            says(Owner::Recorded(by_arcnix(ours)), Some("0.3.0"), "2.0.3"),
            [&*available]
        );
        assert!(says(Owner::External, None, "2.0.3").is_empty());
    }

    /// Each of the two has its own update, and only Octoscode a removal, offered only for what
    /// Arcnix installed, and not while another script waits in a terminal. A change that did not
    /// end is finished first.
    #[test]
    fn an_update_is_offered_for_each_program_by_itself() {
        use arcnix_core::software::octoscode_management::{
            Change, Interrupted, Leftover, Step, Update,
        };

        use crate::automation::copilot_panel::tests::Bench;
        let bench = Bench::new();
        bench.mount(details(bench.ui.clone(), APP));
        let state = bench.ui.state;
        let show = |found: Found| state.revise(|s| s.octoscode_discovery.answer_for_test(found));
        let (octoscode, octos) = (
            old_release(Component::Octoscode, "0.3.0"),
            old_release(Component::Octos, "2.0.2"),
        );
        let checked = |first: Owner, second: Owner| {
            let mut found = found(true, true);
            found.checked = true;
            for (program, owner) in [(&mut found.octoscode, first), (&mut found.octos, second)] {
                let program = program.as_mut().unwrap();
                program.version = owner.release().map(|r| r.version.parse().unwrap());
                program.owner = owner;
            }
            found
        };
        let offers = || {
            [
                "Review Octoscode update",
                "Review Octos update",
                "Review Octoscode removal",
            ]
            .map(|label| bench.offers(label))
        };
        let (ours, server) = (
            Owner::Managed(by_arcnix(octoscode)),
            Owner::Managed(by_arcnix(octos)),
        );
        for (first, second, expected) in [
            (ours, server, [true, true, true]),
            (ours, Owner::External, [true, false, true]),
            (Owner::External, server, [false, true, false]),
            (
                Owner::Recorded(by_arcnix(octoscode)),
                Owner::Mismatch,
                [false, false, false],
            ),
            (Owner::External, Owner::Unrecognized, [false, false, false]),
        ] {
            show(checked(first, second));
            assert_eq!(offers(), expected, "{first:?} {second:?}");
            state.with(|s| assert_eq!(decision(s, APP).action, Action::Open));
        }
        show(checked(ours, server));
        let update = state.with(|s| {
            let found = s.octoscode_discovery.found().unwrap();
            found.plan(Task::Update(Component::Octos)).unwrap()
        });
        state.revise(|s| s.octoscode_discovery.wait_for_test(update));
        assert_eq!(offers(), [false, false, false]);
        assert!(bench.texts().iter().any(|text| text == WAITING));
        bench.press("Stop waiting");
        assert_eq!(offers(), [true, true, true]);

        let interrupted = Interrupted {
            change: Change::Update(Update {
                from: by_arcnix(octos),
                to: &RELEASES[2],
            }),
            step: Step::InPlace,
            id: by_arcnix(octos).id,
        };
        for (leftover, action) in [
            (Leftover::Known(interrupted), Action::ReviewRecovery),
            (Leftover::Unknown, Action::Explain),
        ] {
            show(Found {
                leftover: Some(leftover),
                unfinished: true,
                ..checked(ours, server)
            });
            assert_eq!(offers(), [false, false, false]);
            let said = state.with(|s| octoscode_ui::unfinished(s).unwrap());
            let times = bench.texts().iter().filter(|text| **text == said).count();
            assert_eq!(times, 1, "{:?}", bench.texts());
            assert!(!said.contains("lock"), "nothing to remove by hand: {said}");
            state.with(|s| {
                assert_eq!(decision(s, APP).action, action);
                assert_eq!(status_label(s, APP), "Change unfinished");
                assert_eq!(installed_note(s, APP), "Change unfinished");
                assert!(!shortcut(s, APP) && can(s, APP, action));
            });
        }
    }

    #[test]
    fn every_line_is_translated() {
        let lines = [
            CHECK_FIRST,
            CHECK_OCTOSCODE,
            OCTOS_STAYS,
            SAME_VERSION,
            UPDATE_OUTSIDE,
            UPDATE_GLIBC,
            UPDATE_OCTOS_FIRST,
            "Version 0.3.1 is available from Arcnix.",
            "It is newer than version 0.3.1, which Arcnix installs.",
            SCOPE,
            RUNS_IN,
            AI_PROVIDER,
            SOURCE,
            BUNDLED_BOTH,
            BUNDLED_ONLY,
            "These programs: tar, gzip and sha256sum.",
            "Could not determine this server's glibc version.",
            EXTERNAL,
            RECORDED,
            MANAGED,
            MISMATCH,
            ELSEWHERE,
            UNRECOGNIZED,
            FOR_ACCOUNT,
            AVAILABLE_OUTSIDE,
            AVAILABLE_TO,
            WAITING,
            "Installation unfinished",
            "Change unfinished",
            "Review recovery",
            "Review Octoscode update",
            "Review Octos update",
            "Review Octoscode removal",
            "Outside Arcnix",
            "Installation scope",
            "Availability",
            "Not checked yet",
            "Octos is missing",
            "Octos is too old",
            "Version not checked",
            "Look again",
            "Review installation",
            "Open in terminal",
            "Stop waiting",
            "For this account",
            "This account",
            "Account",
            "Its rights",
            "Installed for",
            "Opens in",
            "Octos, which it needs",
            "Download",
            "Requirements",
            "AI provider",
            "Only applications found for this account are listed. System packages, projects and containers were not loaded.",
        ];
        let missing = state(found(false, false));
        let mut checked = found(true, true);
        checked.octoscode.as_mut().unwrap().version = Some(OCTOSCODE_VERSION);
        let mut shown = vec![component(&missing, Component::Octos).remove(0)];
        shown.extend(requirements(&missing));
        shown.push(component(&state(checked), Component::Octoscode).remove(0));
        for (octoscode, octos) in [(false, true), (true, false)] {
            shown.extend(requirements(&state(found(octoscode, octos))));
        }
        let app = arcnix_core::software::software_catalog::get("octoscode").unwrap();
        for text in lines
            .into_iter()
            .chain([app.summary, app.uses, app.description])
            .chain(shown.iter().map(String::as_str))
        {
            let chinese = crate::i18n::translate_for(text, Language::SimplifiedChinese);
            assert_ne!(chinese, text, "not translated");
        }
        let detected = crate::i18n::translate_for(&shown[1], Language::SimplifiedChinese);
        assert!(detected.contains("glibc 2.39"));
        let requirements = crate::i18n::translate_for(&shown[2], Language::SimplifiedChinese);
        assert!(requirements.contains("glibc 2.38 ") && requirements.contains("700000 KiB"));
    }
}
