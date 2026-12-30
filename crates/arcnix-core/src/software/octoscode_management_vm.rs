//! Changes of real packages on a real OpenSSH server: the disposable VM of
//! tools/copilot_command_vm.py, and no other. The updates start with packages from before those
//! Arcnix installs, which it knows only in this crate's own tests. Each test has an account of its
//! own, so they can run side by side.
//!
//! Run with ARCNIX_TEST_COMMAND_VM=<its ready file> ARCNIX_TEST_OCTOSCODE_DOWNLOAD=1
//! cargo test -p arcnix-core --lib octoscode_management_vm -- --ignored
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail, ensure};
use serde_json::Value;

use super::octoscode::{self, Found};
use super::octoscode_install::{address, package, script, stage};
use super::octoscode_management::{Change, Hold, Interrupted, Leftover, Step};
use super::octoscode_records::{self as records, Component, Owner, Release};
use crate::automation::remote_tasks::quote;
use crate::config::model::{AuthMethod, ServerProfile};
use crate::connection::remote::{PendingConnection, RemoteSession};

/// What a person has in the home folder that no change may touch.
const MINE: &str = "cd \"$HOME\" && find .octos/profiles project .octos/bin/mine -printf '%p %s %T@ %i\\n' && cat project/main.rs";

fn connect(account: &str) -> Result<RemoteSession> {
    let ready = std::env::var("ARCNIX_TEST_COMMAND_VM")
        .context("Run tools/copilot_command_vm.py up and set ARCNIX_TEST_COMMAND_VM")?;
    let ready: Value = serde_json::from_slice(&std::fs::read(ready)?)?;
    let text = |value: &Value| value.as_str().map(str::to_owned).context("ready file");
    let addr: std::net::SocketAddrV4 = text(&ready["address"])?.parse()?;
    ensure!(addr.ip().is_private(), "Only a local VM");
    let profile = ServerProfile {
        id: "octoscode-management-vm".into(),
        host: addr.ip().to_string(),
        port: addr.port(),
        username: account.into(),
        auth: AuthMethod::Password,
        ..Default::default()
    };
    let pending = PendingConnection::open(&profile)?;
    let fingerprint = pending.fingerprint().to_owned();
    pending.authenticate(&text(&ready["accounts"][account])?, &fingerprint)
}

/// The account, and the way a reviewed script gets there and is run.
struct Server(RemoteSession);

impl Server {
    fn exec(&self, command: &str) -> Result<String> {
        Ok(self.0.exec(command)?.stdout)
    }
    /// The processor, as the packages name it: the tests run on either.
    fn machine(&self) -> Result<String> {
        Ok(self.exec("uname -m")?.trim_end().to_owned())
    }
    fn find(&self) -> Result<Found> {
        octoscode::find(&self.0)
    }
    fn check(&self) -> Result<Found> {
        octoscode::check(&self.0, &self.find()?)
    }
    /// Starts the line the terminal would get, after `first`.
    fn start(&self, script: &str, first: &str) -> Result<()> {
        let line = stage(&self.0, script)?;
        let line = format!("{first}\n{line}; echo \"status $?\"; echo ENDED");
        self.exec(&format!(
            "cd \"$HOME\" && rm -f log; nohup sh -c {} > log 2>&1 < /dev/null &",
            quote(&line)
        ))?;
        Ok(())
    }
    /// What it said until `end`. An emulated server takes minutes for what others do in seconds.
    fn until(&self, end: &str) -> Result<String> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(600) {
            let said = self.exec("cat \"$HOME/log\"")?;
            if said.contains(end) {
                return Ok(said);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        bail!("it did not say {end}")
    }
    fn run(&self, script: &str) -> Result<String> {
        self.start(script, ":")?;
        self.until("ENDED\n")
    }
}

fn known(found: &Found) -> Option<Interrupted> {
    match found.leftover {
        Some(Leftover::Known(interrupted)) => Some(interrupted),
        _ => None,
    }
}

/// Waits until the program runs, which takes an emulated server a while.
fn started(name: &str) -> String {
    format!(
        "for i in $(seq 300); do pgrep -u \"$(id -u)\" -x {name} > /dev/null && break; sleep 0.1; done"
    )
}

/// Starts the program for real once the script has copied it, as from another terminal. Nothing is
/// changed then, and the program goes on; it is ended here.
fn started_during_the_backup(
    server: &Server,
    component: Component,
    script: &str,
    start: &str,
) -> Result<()> {
    let name = component.name();
    let start = quote(start);
    let text = format!(
        "#!/bin/sh\n/usr/bin/ln \"$@\" || exit\ncase \"$*\" in */change/old/{name}) nohup sh -c {start} > /dev/null 2>&1 < /dev/null 9<&- &\n    {};; esac\n",
        started(name)
    );
    server.exec(&format!(
        "mkdir -p \"$HOME/stub\" && printf %s {} > \"$HOME/stub/ln\" && chmod 700 \"$HOME/stub/ln\"",
        quote(&text)
    ))?;
    let files = format!(
        "cd \"$HOME\" && find {} .arcnix ! -type d -printf '%p %s %T@ %i\\n' | sort",
        component.folder()
    );
    let before = server.exec(&files)?;
    server.start(script, "PATH=\"$HOME/stub:$PATH\"")?;
    let said = server.until("ENDED\n")?;
    let running = server.exec(&format!(
        "pgrep -u \"$(id -u)\" -x {name} > /dev/null && echo yes || echo no"
    ))?;
    server.exec(&format!(
        "rm -f \"$HOME/stub/ln\"; pkill -u \"$(id -u)\" -x {name}; sleep 1"
    ))?;
    assert!(
        said.contains(&format!("{} is running (process ", component.program())),
        "{said}"
    );
    assert!(
        said.contains("is there as before") && said.contains("status 1\n"),
        "{said}"
    );
    assert_eq!(running, "yes\n", "{said}");
    assert_eq!(server.exec(&files)?, before, "the very files");
    Ok(())
}

/// Puts a file of someone's in a place of the change right before `tool` runs for real, for what
/// ends with `member`. It stays, by its number too, as does the program; without it the recovery is
/// done.
fn taken_meanwhile(
    server: &Server,
    component: Component,
    script: &str,
    (tool, member): (&str, &str),
    place: &str,
) -> Result<()> {
    let name = component.name();
    let place = place.replace("NAME", name);
    let real = match tool {
        "curl" => "cat \"$HOME/stub/archive\" #",
        _ => &*format!("/usr/bin/{tool}"),
    };
    let text = format!(
        "#!/bin/sh\nfor last; do :; done\ncase $last in *{member})\n    set -- \"$HOME/{}/change\"/{place} \"$@\"\n    echo mine > \"$HOME/stub/mine\"; ls -i \"$HOME/stub/mine\" | cut -d' ' -f1 > \"$HOME/stub/number\"\n    echo \"$1\" > \"$HOME/stub/place\"; /usr/bin/mv -f \"$HOME/stub/mine\" \"$1\"; shift;;\nesac\nexec {real} \"$@\"\n",
        records::FOLDER
    );
    server.exec(&format!(
        "mkdir -p \"$HOME/stub\" && cp -p \"$HOME/stub/{tool}\" \"$HOME/stub/before\" 2>/dev/null; printf %s {} > \"$HOME/stub/{tool}\" && chmod 700 \"$HOME/stub/{tool}\"",
        quote(&text)
    ))?;
    server.start(script, "PATH=\"$HOME/stub:$PATH\"")?;
    let said = server.until("ENDED\n")?;
    server.exec(&format!(
        "cd \"$HOME/stub\" && rm {tool} && if [ -e before ]; then mv before {tool}; fi"
    ))?;
    let path = server.exec("cat \"$HOME/stub/place\"")?;
    let path = path.trim_end();
    let kept = |said: &str| -> Result<()> {
        ensure!(said.contains(path) && said.contains("status 1\n"), "{said}");
        let file = server.exec(&format!(
            "cat {0} && [ \"$(ls -i {0} | cut -d' ' -f1)\" = \"$(cat \"$HOME/stub/number\")\" ] && echo same",
            quote(path)
        ))?;
        ensure!(file == "mine\nsame\n", "{tool} {place}: {file}");
        Ok(())
    };
    kept(&said)?;
    let interrupted = known(&server.find()?).context("no journal")?;
    for _ in 0..2 {
        kept(&server.run(&interrupted.script())?)?;
    }
    server.exec(&format!("rm {}", quote(path)))?;
    let said = server.run(&interrupted.script())?;
    ensure!(said.contains("status 0\n"), "{said}");
    Ok(())
}

/// Runs `test` as an account that has nothing of this yet, and leaves it like that.
fn with_account(account: &str, test: impl Fn(&Server) -> Result<()>) -> Result<()> {
    if std::env::var("ARCNIX_TEST_OCTOSCODE_DOWNLOAD").as_deref() != Ok("1") {
        eprintln!("skipped: ARCNIX_TEST_OCTOSCODE_DOWNLOAD is not 1");
        return Ok(());
    }
    let server = Server(connect(account)?);
    let left = "cd \"$HOME\" && find . -mindepth 1 -maxdepth 1 | sort";
    let before = server.exec(left)?;
    ensure!(
        !["./.octos\n", "./.local\n", "./.arcnix\n"]
            .iter()
            .any(|name| before.contains(name)),
        "left from an earlier run"
    );
    let test = std::panic::AssertUnwindSafe(|| test(&server));
    let done = std::panic::catch_unwind(test);
    // Nothing of this was there before.
    server.exec(
        "cd \"${HOME:?}\" && pkill -u \"$(id -u)\" -x 'octos|octoscode|sleep'; rm -rf .octos .octoscode .local .cargo .arcnix .cache/octos project stub log asked",
    )?;
    done.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
    let after = server.exec(left)?;
    assert_eq!(after, before, "nothing else is left");
    Ok(())
}

/// Installs the earlier package, then updates it: while it runs, cut off at two places, and whole.
fn update(component: Component, account: &str, server: &Server) -> Result<()> {
    let machine = server.machine()?;
    let from: &'static Release = records::releases()
        .filter(|release| release.component == component && release.machine == machine)
        .last()
        .context("no earlier package")?;
    let to = package(component, &machine).context("no package")?;
    ensure!(from.version != to.version);
    // The other one is somebody else's. This Octos never answers, so Octoscode waits for it.
    let program = component.program();
    let (first, start) = match component {
        Component::Octoscode => (
            script(Some(from), None),
            format!("OCTOSCODE_NO_AUTO_INSTALL=1 script -qfc \"$HOME/{program}\" /dev/null"),
        ),
        Component::Octos => (
            script(None, Some(from)),
            format!("\"$HOME/{program}\" serve"),
        ),
    };
    let other = match component {
        Component::Octoscode => ".octos/bin/octos",
        Component::Octos => ".local/bin/octoscode",
    };
    let version = match component {
        Component::Octoscode => "octos 2.0.3",
        Component::Octos => "octoscode 0.3.1",
    };

    let said = server.run(&first)?;
    ensure!(said.contains("status 0\n"), "{said}");
    server.exec(&format!(
        "cd \"$HOME\" && umask 077 && mkdir -p .octos/profiles .octos/bin .local/bin project && echo key > .octos/profiles/mine.json && echo mine > .octos/bin/mine && echo code > project/main.rs && printf '#!/bin/sh\\n[ \"$1\" = --version ] && {{ echo \"{version}\"; exit; }}\\nexec sleep 60\\n' > {other} && chmod 700 {other}"
    ))?;
    let mine = server.exec(MINE)?;
    let whole = |server: &Server, release: &'static Release| -> Result<Found> {
        let found = server.check()?;
        let program = found.program(component).context("not found")?;
        assert!(matches!(program.owner, Owner::Managed(ours) if ours.release == release));
        assert_eq!(
            program.version.as_ref().map(ToString::to_string).as_deref(),
            Some(release.version)
        );
        assert_eq!((found.leftover, found.unfinished), (None, false));
        assert_eq!(server.exec(MINE)?, mine, "a person's own files");
        Ok(found)
    };

    // Before it is checked there is nothing to offer.
    let recorded = server.find()?;
    assert_eq!(recorded.update(component), Err(Hold::Unverified));
    let found = whole(server, from)?;
    let wanted = found.update(component).ok().context("no update")?;
    assert_eq!((wanted.from.release, wanted.to), (from, to));
    let theirs = match component {
        Component::Octoscode => Component::Octos,
        Component::Octos => Component::Octoscode,
    };
    assert_eq!(found.update(theirs), Err(Hold::External));
    let script = Change::Update(wanted).script();

    // Running, as this account and as another one.
    let running = format!(
        "nohup sh -c {} > /dev/null 2>&1 < /dev/null & {}",
        quote(&start),
        started(component.name())
    );
    server.exec(&running)?;
    let said = server.run(&script)?;
    assert!(
        said.contains(&format!("{program} is running (process ")),
        "{said}"
    );
    assert!(
        said.contains("status 1\n") && !said.contains("Downloading"),
        "{said}"
    );
    server.exec(&format!(
        "pkill -u \"$(id -u)\" -x {}; sleep 1",
        component.name()
    ))?;
    if component == Component::Octos {
        let root = Server(connect("root")?);
        let path = format!("/home/{account}/{program}");
        root.exec(&format!(
            "mkdir -p /tmp/arcnix-root; cd /tmp/arcnix-root; HOME=$PWD nohup {path} serve > /dev/null 2>&1 < /dev/null & {}",
            started(component.name())
        ))?;
        let said = server.run(&script);
        root.exec(&format!(
            "pkill -u 0 -xf '{path} serve'; sleep 1; rm -rf /tmp/arcnix-root"
        ))?;
        let said = said?;
        assert!(said.contains("another account runs "), "{said}");
    }
    whole(server, from)?;
    started_during_the_backup(server, component, &script, &start)?;
    whole(server, from)?;

    // Ended for good while it downloads. What it started goes on, and still holds the lock.
    server.start(&script, "echo \"pid $$\"")?;
    server.until("Downloading")?;
    server.exec("pkill -9 -u \"$(id -u)\" -f '^sh -c #!/bin/sh'")?;
    let found = server.find()?;
    let interrupted = known(&found).context("no journal")?;
    assert_eq!(
        (interrupted.change, interrupted.step),
        (Change::Update(wanted), Step::Prepared)
    );
    let checked = octoscode::check(&server.0, &found)?;
    assert_eq!(checked.update(component), Err(Hold::Unfinished));
    server.exec("pkill -9 -u \"$(id -u)\" -x 'curl|wget' ; sleep 0.5")?;
    let first = interrupted.script();
    let said = server.run(&first)?;
    assert!(
        said.contains("had changed nothing") && said.contains("status 0\n"),
        "{said}"
    );
    whole(server, from)?;

    // Loaded once more, and from here on only read again, by all but the last update.
    let said = server.run(&format!(
        "mkdir -p \"$HOME/stub\" && cd \"$HOME/stub\" && curl -fsSL -o archive {} && printf '#!/bin/sh\\nexec cat \"$HOME/stub/archive\"\\n' > curl && chmod 700 curl\n",
        address(to)
    ))?;
    ensure!(said.contains("status 0\n"), "{said}");
    // While it runs, someone else's file takes the name of one it is about to write: before the
    // first byte of the download, and before the last program of the package.
    let last = to.digests();
    let last = last.trim_end().rsplit(' ').next().unwrap();
    for (tool, member, place) in [
        ("curl", "", "new/NAME"),
        ("curl", "", "new.tar.*"),
        ("curl", "", "record.json"),
        ("curl", "", "step"),
        ("cp", "/change/copy", "copy"),
        (
            "mv",
            &*format!("/change/out/{}", component.name()),
            "out/NAME",
        ),
        ("tar", last, &*format!("new/{last}")),
    ] {
        taken_meanwhile(server, component, &script, (tool, member), place)?;
        whole(server, from)?;
    }

    // While it unpacks: what is half there is its own, and another file of that name is not.
    server.exec(&"mkdir -p \"$HOME/stub\"; printf '#!/bin/sh\\nfor last; do :; done\\ncase $last in *NAME) /usr/bin/tar \"$@\" & sleep 0.2; kill -9 $! $PPID;; *) exec /usr/bin/tar \"$@\";; esac\\n' > \"$HOME/stub/tar\"; chmod 700 \"$HOME/stub/tar\"".replace("NAME", component.name()))?;
    server.start(&script, "PATH=\"$HOME/stub:$PATH\"")?;
    let said = server.until("ENDED\n")?;
    assert!(said.contains("status 137\n"), "{said}");
    server.exec("rm \"$HOME/stub/tar\"")?;
    let interrupted = known(&server.find()?).context("no journal")?;
    assert_eq!(interrupted.step, Step::Prepared);
    let half = format!("$HOME/{}/change/new/{}", records::FOLDER, component.name());
    server.exec(&format!(
        "mv \"{half}\" \"$HOME/stub/half\" && echo mine > \"{half}\""
    ))?;
    let said = server.run(&interrupted.script())?;
    assert!(
        said.contains("/change/new/") && said.contains("status 1\n"),
        "{said}"
    );
    assert_eq!(server.exec(&format!("cat \"{half}\""))?, "mine\n");
    server.exec(&format!("mv -f \"$HOME/stub/half\" \"{half}\""))?;
    let said = server.run(&interrupted.script())?;
    assert!(
        said.contains("had changed nothing") && said.contains("status 0\n"),
        "{said}"
    );
    whole(server, from)?;

    // And right after it moved the first file away.
    let stub = "mkdir -p \"$HOME/stub\"; printf '#!/bin/sh\\n/usr/bin/mv \"$@\"\\ncase \"$*\" in */change/out/*) kill -9 $PPID;; esac\\n' > \"$HOME/stub/mv\"; chmod 700 \"$HOME/stub/mv\"; PATH=\"$HOME/stub:$PATH\"";
    server.start(&script, stub)?;
    let said = server.until("ENDED\n")?;
    assert!(said.contains("status 137\n"), "{said}");
    let found = server.find()?;
    let interrupted = known(&found).context("no journal")?;
    assert_eq!(interrupted.step, Step::BackedUp);
    // Another change does not go on from here.
    let said = server.run(&script)?;
    assert!(
        said.contains("an earlier change was not finished"),
        "{said}"
    );
    // Nor the recovery of the change before, which was the same one.
    let kept = |server: &Server| -> Result<()> {
        assert_eq!(server.find()?.leftover, found.leftover);
        Ok(())
    };
    let said = server.run(&first)?;
    assert!(
        said.contains("is not what you read about") && said.contains("status 1\n"),
        "{said}"
    );
    kept(server)?;
    // Nor its own, while its copy is not what was there.
    let copy = format!("$HOME/{}/change/old/{}", records::FOLDER, component.name());
    server.exec(&format!(
        "cp -p \"{copy}\" \"$HOME/stub/copy\" && echo changed >> \"{copy}\""
    ))?;
    let recovery = interrupted.script();
    let said = server.run(&recovery)?;
    assert!(
        said.contains("/change/old/") && said.contains("status 1\n"),
        "{said}"
    );
    kept(server)?;
    server.exec(&format!("cp -p \"$HOME/stub/copy\" \"{copy}\""))?;
    let said = server.run(&recovery)?;
    assert!(
        said.contains("is there as before") && said.contains("status 0\n"),
        "{said}"
    );
    whole(server, from)?;
    let said = server.run(&recovery)?;
    assert!(
        said.contains("is not what you read about") && said.contains("status 1\n"),
        "{said}"
    );

    // Whole.
    let said = server.run(&script)?;
    assert!(
        said.contains("Updated ") && said.contains("status 0\n"),
        "{said}"
    );
    let found = whole(server, to)?;
    assert_eq!(found.update(component), Err(Hold::Current));
    let said = server.run(&script)?;
    assert!(
        said.contains("is not the record of") && said.contains("status 1\n"),
        "{said}"
    );
    whole(server, to)?;
    let extra = server.exec(&format!("ls -A \"$HOME/{}\"", records::FOLDER))?;
    assert_eq!(extra, format!("{}.json\n", component.name()));
    Ok(())
}

#[test]
#[ignore = "requires tools/copilot_command_vm.py, and downloads published packages"]
fn octoscode_is_updated_and_recovered() -> Result<()> {
    with_account("deploy", |server| {
        update(Component::Octoscode, "deploy", server)
    })
}

#[test]
#[ignore = "requires tools/copilot_command_vm.py, and downloads published packages"]
fn octos_is_updated_and_recovered() -> Result<()> {
    with_account("noterm", |server| {
        update(Component::Octos, "noterm", server)
    })
}

/// Both as Arcnix installs them today. Octoscode is removed: while it runs, cut off, and whole.
/// Octos and all that is the person's stays. A copy from elsewhere is found after that, and then
/// Arcnix installs its own again.
fn remove(server: &Server) -> Result<()> {
    let machine = server.machine()?;
    let release = package(Component::Octoscode, &machine).context("no package")?;
    let octos = package(Component::Octos, &machine).context("no package")?;
    let both = script(Some(release), Some(octos));
    let said = server.run(&both)?;
    ensure!(said.contains("status 0\n"), "{said}");
    server.exec("cd \"$HOME\" && umask 077 && mkdir -p .octos/profiles project && echo key > .octos/profiles/mine.json && echo mine > .octos/bin/mine && echo code > project/main.rs && echo mine > .local/bin/mine")?;
    let change = Change::Removal(server.check()?.removal().ok().context("not offered")?);
    let script = change.script();

    // Through a link, the same path is another copy.
    server.exec("cd \"$HOME\" && mv .local/bin stub && ln -s ../stub .local/bin")?;
    let said = server.run(&script)?;
    assert!(
        said.contains(".local/bin is a link") && said.contains("status 1\n"),
        "{said}"
    );
    let found = server.check()?;
    assert_eq!(found.removal(), Err(Hold::Elsewhere));
    server.exec("cd \"$HOME\" && test -x stub/octoscode && rm .local/bin && mv stub .local/bin")?;

    // While it is open in a terminal, with the Octos it started. What that writes is kept too.
    server.exec("nohup sh -c 'OCTOSCODE_NO_AUTO_INSTALL=1 script -qfc \"$HOME/.local/bin/octoscode\" /dev/null' > /dev/null 2>&1 < /dev/null & sleep 3")?;
    let said = server.run(&script)?;
    assert!(
        said.contains("octoscode is running (process ") && said.contains("status 1\n"),
        "{said}"
    );
    server.exec("pkill -u \"$(id -u)\" -x 'octoscode|octos'; sleep 2")?;

    let start = "OCTOSCODE_NO_AUTO_INSTALL=1 script -qfc \"$HOME/.local/bin/octoscode\" /dev/null";
    started_during_the_backup(server, Component::Octoscode, &script, start)?;
    server.exec("pkill -u \"$(id -u)\" -x octos; sleep 2; rmdir \"$HOME/stub\"")?;

    // Octos too, with its record: by content, time and inode.
    let rest = "cd \"$HOME\" && find .octos project .local .arcnix ! -name 'octoscode*' ! -type d -printf '%p %s %T@ %i\\n' | sort; sha256sum .octos/bin/octos";
    let kept = server.exec(rest)?;
    ensure!(
        kept.contains("octos.json") && kept.contains(".octos/instances/"),
        "{kept}"
    );
    let whole = || -> Result<()> {
        let found = server.check()?;
        let ours = found.removal().ok().context("not Arcnix's")?;
        assert_eq!(ours.release, release);
        assert_eq!(server.exec(rest)?, kept);
        Ok(())
    };
    assert_eq!(server.find()?.removal(), Err(Hold::Unverified));
    whole()?;
    // Cut off right after it moved the program away, and undone.
    let stub = "mkdir -p \"$HOME/stub\"; printf '#!/bin/sh\\n/usr/bin/mv \"$@\"\\ncase \"$*\" in */change/out/*) kill -9 $PPID;; esac\\n' > \"$HOME/stub/mv\"; chmod 700 \"$HOME/stub/mv\"; PATH=\"$HOME/stub:$PATH\"";
    server.start(&script, stub)?;
    let said = server.until("ENDED\n")?;
    assert!(said.contains("status 137\n"), "{said}");
    let found = server.find()?;
    let interrupted = known(&found).context("no journal")?;
    assert_eq!(
        (interrupted.change, interrupted.step),
        (change, Step::BackedUp)
    );
    assert!(found.octoscode.is_none() && found.recorded);
    let said = server.run(&interrupted.script())?;
    assert!(
        said.contains("is there as before the removal") && said.contains("status 0\n"),
        "{said}"
    );
    whole()?;

    // Whole, and once more.
    let said = server.run(&script)?;
    assert!(
        said.contains("Removed Octoscode ") && said.contains("status 0\n"),
        "{said}"
    );
    let gone = || -> Result<Found> {
        let found = server.find()?;
        assert_eq!((found.leftover, found.unfinished), (None, false));
        assert!(!found.recorded && !found.blocked);
        assert_eq!(server.exec(rest)?, kept);
        Ok(found)
    };
    let found = gone()?;
    assert_eq!(found.octoscode, None);
    assert!(found.octos.is_some() && found.installation().is_ok());
    let said = server.run(&script)?;
    assert!(
        said.contains("is not the record of") && said.contains("status 1\n"),
        "{said}"
    );
    gone()?;

    // Somebody's own copy elsewhere, and in the same place: found, and not Arcnix's to remove.
    for path in [".cargo/bin/octoscode", ".local/bin/octoscode"] {
        server.exec(&format!(
            "cd \"$HOME\" && mkdir -p .cargo/bin && printf '#!/bin/sh\\necho octoscode 0.3.1\\n' > {path} && chmod 700 {path}"
        ))?;
        let found = server.check()?;
        let program = found.octoscode.as_ref().context("not found")?;
        assert!(program.path.ends_with(path), "{}", program.path);
        assert_eq!(found.removal(), Err(Hold::External));
        let said = server.run(&script)?;
        assert!(said.contains("status 1\n"), "{said}");
        let still = server.exec(&format!("\"$HOME/{path}\" --version"))?;
        assert_eq!(still, "octoscode 0.3.1\n");
        server.exec("cd \"$HOME\" && rm -r .cargo; rm -f .local/bin/octoscode")?;
    }

    // Installed again beside the Octos that stayed.
    let again = server.find()?.installation();
    let again = again.ok().context("not offered")?;
    let said = server.run(&again.script)?;
    ensure!(said.contains("status 0\n"), "{said}");
    whole()?;
    // The same version, and not the installation that the script was reviewed for.
    let said = server.run(&script)?;
    assert!(
        said.contains("is not the record of") && said.contains("status 1\n"),
        "{said}"
    );
    whole()
}

#[test]
#[ignore = "requires tools/copilot_command_vm.py, and downloads published packages"]
fn octoscode_is_removed_and_recovered() -> Result<()> {
    with_account("free", remove)
}
