//! Applications that belong to one account on a server, such as Octoscode: installed in its home
//! folder without administrator rights, and opened in a terminal.
//!
//! What was found and what can be done about it are two things. [`decide`] turns the one into the
//! other, and it alone does: App Center, the terminal and every later entry point ask it.
use super::octoscode::{Backend, Found};
use super::octoscode_management::Leftover;

/// A user application the catalog knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserApp {
    Octoscode,
}

/// For whom an application is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallScope {
    /// On this computer, inside Arcnix.
    Local,
    /// On the server, for everyone there. This takes administrator rights.
    System,
    /// On the server, in the home folder of the account that is signed in. A copy that is already
    /// there may be somewhere else, and be other accounts' too.
    Account,
}

/// What is known about the application for the account that is signed in.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts<'a> {
    /// The last answer. It stays while a newer one is awaited.
    pub found: Option<&'a Found>,
    pub looking: bool,
    /// The last search failed. That says nothing about what is there.
    pub failed: bool,
    /// A script that changes what is installed was put in a terminal. Whether it ran is not known.
    pub waiting: bool,
    /// A terminal can be opened.
    pub terminal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    NotChecked,
    Checking,
    Failed,
    NotInstalled,
    /// Not there, and an installation of it is running or was cut off.
    Unfinished,
    /// A change of it is running or was cut off. Whatever is there may be half of each version.
    Interrupted,
    /// The application is there, and what it depends on is not.
    MissingDependency,
    OldDependency,
    /// Both are there. Whether they work together is not known.
    Unconfirmed,
    Ready,
}

impl Status {
    /// Whether the application itself is there, or was before a change that did not end.
    pub fn installed(self) -> bool {
        matches!(
            self,
            Self::Interrupted
                | Self::MissingDependency
                | Self::OldDependency
                | Self::Unconfirmed
                | Self::Ready
        )
    }
}

/// The one thing to offer first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Nothing until the search ends.
    Wait,
    Look,
    ReviewInstallation,
    /// Finish a change that was cut off.
    ReviewRecovery,
    /// Say what stands in the way: Arcnix can't change it.
    Explain,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub status: Status,
    pub action: Action,
    /// Offered outside App Center too, where nothing explains what may be wrong.
    pub shortcut: bool,
    /// It can be opened, though it may stop with an error: its settings may name another server.
    pub open_anyway: bool,
}

pub fn decide(facts: Facts<'_>) -> Decision {
    let only = |status, action| Decision {
        status,
        action,
        shortcut: false,
        open_anyway: false,
    };
    if facts.failed {
        return if facts.looking {
            only(Status::Checking, Action::Wait)
        } else {
            only(Status::Failed, Action::Look)
        };
    }
    let Some(found) = facts.found else {
        return if facts.looking {
            only(Status::Checking, Action::Wait)
        } else {
            only(Status::NotChecked, Action::Look)
        };
    };
    if let Some(leftover) = &found.leftover {
        let action = match leftover {
            _ if facts.waiting => Action::Look,
            Leftover::Known(_) => Action::ReviewRecovery,
            Leftover::Unknown => Action::Explain,
        };
        return Decision {
            open_anyway: found.octoscode.is_some(),
            ..only(Status::Interrupted, action)
        };
    }
    let install = if facts.waiting || found.unfinished {
        // It may end any moment. A second one meanwhile would be refused.
        Action::Look
    } else if found.installation().is_ok() {
        Action::ReviewInstallation
    } else {
        Action::Explain
    };
    let status = match (&found.octoscode, found.backend()) {
        (None, _) if found.unfinished => return only(Status::Unfinished, install),
        (None, _) => return only(Status::NotInstalled, install),
        (Some(_), Backend::Missing) => {
            return Decision {
                open_anyway: true,
                ..only(Status::MissingDependency, install)
            };
        }
        (Some(_), Backend::Old) => return only(Status::OldDependency, Action::Explain),
        (Some(_), Backend::Unknown) => Status::Unconfirmed,
        (Some(_), Backend::Ready) => Status::Ready,
    };
    Decision {
        shortcut: facts.terminal,
        ..only(status, Action::Open)
    }
}

#[cfg(test)]
mod tests {
    use semver::Version;

    use super::*;
    use crate::software::octoscode::Program;

    fn found(octoscode: bool, octos: Option<Option<Version>>, glibc: Option<(u32, u32)>) -> Found {
        let program = |version| Program {
            path: "/home/a/bin/x".into(),
            version,
            owner: Default::default(),
        };
        Found {
            root: Some(false),
            account: "a".into(),
            home: "/home/a".into(),
            system: "Linux".into(),
            machine: "x86_64".into(),
            glibc,
            checked: false,
            octoscode: octoscode.then(|| program(None)),
            octos: octos.map(program),
            unfinished: false,
            leftover: None,
            recorded: false,
            blocked: false,
        }
    }

    /// The design's table of decisions, row by row.
    #[test]
    fn every_state_has_its_action() {
        use Action::{Explain, Open, ReviewInstallation};
        use Status::{MissingDependency, NotInstalled, OldDependency, Ready, Unconfirmed};
        let new = Some((2, 39));
        let old = Some((2, 35));
        let version = |text: &str| Some(Some(Version::parse(text).unwrap()));
        // Then: whether it is a shortcut, and whether it can be opened all the same.
        let rows = [
            (
                found(false, None, new),
                NotInstalled,
                ReviewInstallation,
                false,
                false,
            ),
            (found(false, None, old), NotInstalled, Explain, false, false),
            (
                found(false, Some(None), old),
                NotInstalled,
                ReviewInstallation,
                false,
                false,
            ),
            (
                found(false, version("1.0.9"), new),
                NotInstalled,
                Explain,
                false,
                false,
            ),
            (
                found(true, None, new),
                MissingDependency,
                ReviewInstallation,
                false,
                true,
            ),
            (
                found(true, None, old),
                MissingDependency,
                Explain,
                false,
                true,
            ),
            (
                found(true, Some(None), None),
                Unconfirmed,
                Open,
                true,
                false,
            ),
            (
                found(true, version("1.0.9"), new),
                OldDependency,
                Explain,
                false,
                false,
            ),
            (found(true, version("1.1.0"), new), Ready, Open, true, false),
        ];
        for (row, (found, status, action, shortcut, open_anyway)) in rows.into_iter().enumerate() {
            let decision = decide(Facts {
                found: Some(&found),
                terminal: true,
                ..Default::default()
            });
            let expected = Decision {
                status,
                action,
                shortcut,
                open_anyway,
            };
            assert_eq!(decision, expected, "row {row}");
            assert_eq!(status.installed(), found.octoscode.is_some(), "row {row}");
        }
    }

    /// While an installation holds its lock, or something unknown is where the records go, none is
    /// offered. What is there can be opened all the same.
    #[test]
    fn no_installation_is_offered_that_would_be_refused() {
        let new = Some((2, 39));
        let state = |found: &Found| {
            let decision = decide(Facts {
                found: Some(found),
                terminal: true,
                ..Default::default()
            });
            (decision.status, decision.action, decision.open_anyway)
        };
        let locked = |octoscode, octos| Found {
            unfinished: true,
            ..found(octoscode, octos, new)
        };
        let blocked = |octoscode, octos| Found {
            blocked: true,
            ..found(octoscode, octos, new)
        };
        for (found, expected) in [
            (
                locked(false, None),
                (Status::Unfinished, Action::Look, false),
            ),
            (
                locked(true, None),
                (Status::MissingDependency, Action::Look, true),
            ),
            (
                locked(true, Some(None)),
                (Status::Unconfirmed, Action::Open, false),
            ),
            (
                blocked(false, None),
                (Status::NotInstalled, Action::Explain, false),
            ),
            (
                blocked(true, None),
                (Status::MissingDependency, Action::Explain, true),
            ),
            (
                blocked(true, Some(None)),
                (Status::Unconfirmed, Action::Open, false),
            ),
        ] {
            assert_eq!(state(&found), expected);
        }
        assert!(!Status::Unfinished.installed());
    }

    /// A change that did not end comes first, whatever is there. It is finished in App Center, and
    /// nothing outside it offers the application meanwhile.
    #[test]
    fn a_change_that_did_not_end_comes_first() {
        use crate::software::octoscode_management::tests::{id, ours};
        use crate::software::octoscode_management::{Change, Interrupted, Step};
        use crate::software::octoscode_records::RELEASES;
        let known = Leftover::Known(Interrupted {
            change: Change::Removal(ours(&RELEASES[0])),
            step: Step::BackedUp,
            id: id("tRans1"),
        });
        for octoscode in [false, true] {
            for (leftover, waiting, action) in [
                (known, false, Action::ReviewRecovery),
                (known, true, Action::Look),
                (Leftover::Unknown, false, Action::Explain),
            ] {
                let found = Found {
                    leftover: Some(leftover),
                    unfinished: true,
                    ..found(octoscode, Some(None), Some((2, 39)))
                };
                let decision = decide(Facts {
                    found: Some(&found),
                    terminal: true,
                    waiting,
                    ..Default::default()
                });
                let expected = Decision {
                    status: Status::Interrupted,
                    action,
                    shortcut: false,
                    open_anyway: octoscode,
                };
                assert_eq!(decision, expected);
            }
        }
        assert!(Status::Interrupted.installed(), "listed, to finish it");
    }

    #[test]
    fn a_search_that_failed_or_is_under_way_says_nothing_about_what_is_there() {
        let ready = found(true, Some(None), None);
        let missing = found(false, None, Some((2, 39)));
        let state = |facts| {
            let decision = decide(facts);
            (decision.status, decision.action, decision.shortcut)
        };
        let nothing = Facts {
            terminal: true,
            ..Default::default()
        };
        assert_eq!(state(nothing), (Status::NotChecked, Action::Look, false));
        let looking = Facts {
            looking: true,
            ..nothing
        };
        assert_eq!(state(looking), (Status::Checking, Action::Wait, false));
        for found in [None, Some(&ready), Some(&missing)] {
            let failed = Facts {
                found,
                failed: true,
                ..nothing
            };
            assert_eq!(state(failed), (Status::Failed, Action::Look, false));
        }
        // Looking again does not make the shortcuts flicker.
        let again = Facts {
            found: Some(&ready),
            ..looking
        };
        assert_eq!(state(again), (Status::Unconfirmed, Action::Open, true));
        let no_terminal = Facts {
            found: Some(&ready),
            ..Default::default()
        };
        assert!(!decide(no_terminal).shortcut);
        // Typed into a terminal is not installed, and is not offered a second time meanwhile.
        let typed = Facts {
            found: Some(&missing),
            waiting: true,
            ..nothing
        };
        assert_eq!(state(typed), (Status::NotInstalled, Action::Look, false));
    }
}
