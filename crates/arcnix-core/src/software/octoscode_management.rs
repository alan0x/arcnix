//! Changing what Arcnix installed for an account: which of it has an update.
//!
//! Octoscode and Octos are looked at one by one: one can be Arcnix's while the other is not. Only
//! what Arcnix's record is for, and whose files matched it when they were compared, is ever offered
//! a change. Whatever else is there can be opened, and is updated the way it was installed.
//!
//! The version to update to is the one this Arcnix installs, which was reviewed with it. Nothing is
//! asked of the publisher, so nothing here says that a version is the newest there is. A version is
//! never replaced with the same one or an older one.
use std::cmp::Ordering;

use semver::Version;

use super::octoscode::{Backend, Found};
use super::octoscode_install::{Requirements, package};
use super::octoscode_records::{Component, Owner, Release};

/// A newer version for a program that Arcnix installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Update {
    pub from: &'static Release,
    pub to: &'static Release,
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
    /// The program, as far as Arcnix installed it and it is still that: what a change of any kind
    /// takes for granted. The change itself looks at all of it again.
    fn managed(&self, component: Component) -> Result<&'static Release, Hold> {
        let program = self.program(component).ok_or(Hold::Missing)?;
        let release = match program.owner {
            Owner::External => return Err(Hold::External),
            Owner::Recorded(_) => return Err(Hold::Unverified),
            Owner::Mismatch => return Err(Hold::Mismatch),
            Owner::Unrecognized => return Err(Hold::Unrecognized),
            Owner::Managed(release) => release,
        };
        if release.component != component || release.machine != self.machine {
            return Err(Hold::Mismatch);
        }
        match &program.version {
            None => Err(Hold::Unverified),
            Some(version) if Some(version) != release.version().as_ref() => Err(Hold::Mismatch),
            Some(_) if self.unfinished => Err(Hold::Unfinished),
            Some(_) => Ok(release),
        }
    }

    /// The update Arcnix has for this program, or why there is none.
    pub fn update(&self, component: Component) -> Result<Update, Hold> {
        let from = self.managed(component)?;
        let to = package(component, &self.machine)
            .filter(|_| self.system == "Linux")
            .ok_or(Hold::Platform)?;
        if to.version().cmp(&from.version()) != Ordering::Greater {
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
        let ours = package(component, &self.machine).filter(|_| self.system == "Linux")?;
        Some((ours.version, ours.version()?.cmp(there)))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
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
            unfinished: false,
            blocked: false,
        }
    }

    /// The design's table: each of the two goes by its own record, whatever the other one is.
    #[test]
    fn each_program_is_updated_by_its_own_record_only() {
        use Component::{Octos, Octoscode};
        let (old, server) = (release(Octoscode, "0.3.0"), release(Octos, "2.0.2"));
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
        let with = |version| found(Owner::Managed(release(component, version)), Owner::External);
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
    fn what_stands_in_the_way_of_an_update_is_told_apart() {
        use Component::{Octos, Octoscode};
        let good = || {
            found(
                Owner::Managed(release(Octoscode, "0.3.0")),
                Owner::Managed(release(Octos, "2.0.2")),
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
}
