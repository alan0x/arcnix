use std::net::SocketAddr;
use std::time::{Duration, Instant};

use arcnix_core::config::model::ServerProfile;

use crate::terminal_worker::{Action as Term, Event};
use crate::worker::{self, Action, Request, Response, Update};
fn receive(rx: &async_channel::Receiver<Response>, seconds: u64) -> anyhow::Result<Response> {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        match rx.try_recv() {
            Ok(value) => return Ok(value),
            Err(async_channel::TryRecvError::Closed) => anyhow::bail!("worker stopped"),
            Err(_) => {}
        }
        anyhow::ensure!(Instant::now() < deadline, "worker response timed out");
        std::thread::sleep(Duration::from_millis(3));
    }
}
#[test]
#[ignore = "requires loopback SSH fixture"]
fn terminal_remains_responsive_during_sftp_and_rejects_old_epochs() -> anyhow::Result<()> {
    let address: SocketAddr = std::env::var("ARCNIX_TEST_SSH_ADDR")?.parse()?;
    anyhow::ensure!(address.ip().is_loopback(), "fixture must be loopback");
    let (tx, rx) = worker::start();
    let mut serial = 0;
    let mut send = |epoch, action| {
        serial += 1;
        tx.send(Request {
            epoch,
            serial,
            action,
        })
        .map_err(anyhow::Error::from)
    };
    send(
        77,
        Action::Probe(
            ServerProfile {
                host: address.ip().to_string(),
                port: address.port(),
                username: "arcnix".into(),
                ..Default::default()
            }
            .into(),
            None,
        ),
    )?;
    let fingerprint = match receive(&rx, 5)?.update {
        Update::Fingerprint(f) => f,
        _ => anyhow::bail!("fingerprint expected"),
    };
    send(
        77,
        Action::Authenticate {
            login: crate::worker::Login::Manual {
                secret: zeroize::Zeroizing::new("arcnix-test".into()),
                remember: false,
            },
            fingerprint,
        },
    )?;
    assert!(matches!(receive(&rx, 5)?.update, Update::Connected(..)));
    send(
        77,
        Action::Terminal(Term::Open {
            id: 9,
            columns: 80,
            rows: 24,
            shell: None,
        }),
    )?;
    let mut output = String::new();
    loop {
        match receive(&rx, 5)?.update {
            Update::Terminal(Event::Started { id, .. }) => assert_eq!(id, 9),
            Update::Terminal(Event::Output { id, bytes }) => {
                output.push_str(&String::from_utf8_lossy(&bytes));
                send(
                    77,
                    Action::Terminal(Term::Consumed {
                        id,
                        bytes: bytes.len(),
                    }),
                )?;
                if output.contains("Arcnix terminal fixture") {
                    break;
                }
            }
            Update::Terminal(Event::Failed { message, .. }) => anyhow::bail!("{message}"),
            _ => {}
        }
    }
    send(77, Action::Remote("/__fixture_delay__".into()))?;
    std::thread::sleep(Duration::from_millis(30));
    send(
        77,
        Action::Terminal(Term::Input {
            id: 9,
            bytes: b"pwd\r".to_vec(),
        }),
    )?;
    let start = Instant::now();
    loop {
        match receive(&rx, 3)?.update {
            Update::Terminal(Event::Output { id, bytes }) => {
                output.push_str(&String::from_utf8_lossy(&bytes));
                send(
                    77,
                    Action::Terminal(Term::Consumed {
                        id,
                        bytes: bytes.len(),
                    }),
                )?;
                if output.contains("/fixture") {
                    break;
                }
            }
            Update::Remote(..) => anyhow::bail!("terminal input waited for SFTP"),
            Update::Terminal(Event::Failed { message, .. }) => anyhow::bail!("{message}"),
            _ => {}
        }
    }
    anyhow::ensure!(
        start.elapsed() < Duration::from_secs(1),
        "terminal was blocked by SFTP"
    );
    send(78, Action::Disconnect)?;
    send(
        77,
        Action::Terminal(Term::Input {
            id: 9,
            bytes: b"echo STALE-INPUT\r".to_vec(),
        }),
    )?;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if let Ok(response) = rx.try_recv()
            && let Update::Terminal(Event::Output { bytes, .. }) = response.update
        {
            assert!(!String::from_utf8_lossy(&bytes).contains("STALE-INPUT"));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

#[test]
#[ignore = "requires loopback SSH fixture"]
fn terminal_here_preserves_other_sessions_and_literal_working_directories() -> anyhow::Result<()> {
    use std::collections::HashMap;

    use arcnix_core::connection::remote::PendingConnection;

    let address: SocketAddr = std::env::var("ARCNIX_TEST_SSH_ADDR")?.parse()?;
    anyhow::ensure!(address.ip().is_loopback(), "fixture must be loopback");
    let profile = ServerProfile {
        host: address.ip().to_string(),
        port: address.port(),
        username: "arcnix".into(),
        ..Default::default()
    };
    let (tx, rx) = worker::start();
    let mut serial = 0;
    let mut send = |epoch, action| -> anyhow::Result<()> {
        serial += 1;
        tx.send(Request {
            epoch,
            serial,
            action,
        })?;
        Ok(())
    };
    send(91, Action::Probe(profile.clone().into(), None))?;
    let fingerprint = match receive(&rx, 5)?.update {
        Update::Fingerprint(fingerprint) => fingerprint,
        _ => anyhow::bail!("fingerprint expected"),
    };
    let remote = PendingConnection::open_for_known_host(&profile, &fingerprint)?
        .authenticate("arcnix-test", &fingerprint)?;
    let directory = format!(
        "/terminal here-中文 a'$(touch marker);{}",
        arcnix_core::config::model::new_id()
    );
    remote.mkdir(&directory)?;
    send(
        91,
        Action::Authenticate {
            login: crate::worker::Login::Manual {
                secret: zeroize::Zeroizing::new("arcnix-test".into()),
                remember: false,
            },
            fingerprint,
        },
    )?;
    assert!(matches!(receive(&rx, 5)?.update, Update::Connected(..)));
    let mut output = HashMap::<u64, Vec<u8>>::new();
    let mut wait_for = |id,
                        needle: &str,
                        send: &mut dyn FnMut(u64, Action) -> anyhow::Result<()>|
     -> anyhow::Result<()> {
        if output
            .get(&id)
            .is_some_and(|bytes| String::from_utf8_lossy(bytes).contains(needle))
        {
            return Ok(());
        }
        loop {
            match receive(&rx, 5)?.update {
                Update::Terminal(Event::Output { id: source, bytes }) => {
                    output.entry(source).or_default().extend_from_slice(&bytes);
                    send(
                        91,
                        Action::Terminal(Term::Consumed {
                            id: source,
                            bytes: bytes.len(),
                        }),
                    )?;
                    if source == id
                        && output
                            .get(&id)
                            .is_some_and(|bytes| String::from_utf8_lossy(bytes).contains(needle))
                    {
                        return Ok(());
                    }
                }
                Update::Terminal(Event::Failed {
                    id: source,
                    message,
                }) if source == id => anyhow::bail!("{message}"),
                Update::ConnectionLost(message) => anyhow::bail!("{message}"),
                _ => {}
            }
        }
    };
    send(
        91,
        Action::Terminal(Term::Open {
            id: 11,
            columns: 80,
            rows: 24,
            shell: None,
        }),
    )?;
    wait_for(11, "Arcnix terminal fixture", &mut send)?;
    send(
        91,
        Action::Terminal(Term::Input {
            id: 11,
            bytes: b"echo ORIGINAL-BEFORE\r".to_vec(),
        }),
    )?;
    wait_for(11, "ORIGINAL-BEFORE", &mut send)?;
    send(
        91,
        Action::Terminal(Term::OpenHere {
            id: 12,
            columns: 80,
            rows: 24,
            directory: directory.clone(),
            shell: None,
        }),
    )?;
    send(
        91,
        Action::Terminal(Term::Input {
            id: 11,
            bytes: b"echo ORIGINAL-DURING\r".to_vec(),
        }),
    )?;
    wait_for(11, "ORIGINAL-DURING", &mut send)?;
    wait_for(12, "Arcnix terminal fixture", &mut send)?;
    send(
        91,
        Action::Terminal(Term::Input {
            id: 12,
            bytes: b"pwd\r".to_vec(),
        }),
    )?;
    wait_for(12, &directory, &mut send)?;
    send(
        91,
        Action::Terminal(Term::Input {
            id: 11,
            bytes: b"pwd\r".to_vec(),
        }),
    )?;
    wait_for(11, "/fixture", &mut send)?;
    send(91, Action::Terminal(Term::Close { id: 12 }))?;
    send(
        91,
        Action::Terminal(Term::Input {
            id: 11,
            bytes: b"echo ORIGINAL-AFTER-CLOSE\r".to_vec(),
        }),
    )?;
    wait_for(11, "ORIGINAL-AFTER-CLOSE", &mut send)?;
    send(92, Action::Disconnect)?;
    send(
        91,
        Action::Terminal(Term::Input {
            id: 11,
            bytes: b"echo STALE-HERE-INPUT\r".to_vec(),
        }),
    )?;
    let deadline = Instant::now() + Duration::from_millis(300);
    while Instant::now() < deadline {
        if let Ok(response) = rx.try_recv()
            && let Update::Terminal(Event::Output { bytes, .. }) = response.update
        {
            assert!(!String::from_utf8_lossy(&bytes).contains("STALE-HERE-INPUT"));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

/// The published Octoscode over real SSH, in the disposable VM of tools/copilot_command_vm.py: it
/// is installed by the reviewed script, and started where the page answers 400 ms late. Without the
/// session's colours the answer lands in its composer, as the owner saw. With them it does not, and
/// what is typed does.
#[test]
#[ignore = "requires tools/copilot_command_vm.py, and downloads the published packages"]
fn octoscode_starts_with_an_empty_composer() -> anyhow::Result<()> {
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    use anyhow::{Context as _, ensure};
    use arcnix_core::connection::remote::PendingConnection;
    use arcnix_core::software::{octoscode, octoscode_install};

    use super::terminal_colors::{Colors, Question};
    use super::terminal_worker::{Command, InputPort, Target, start};

    if std::env::var("ARCNIX_TEST_OCTOSCODE_DOWNLOAD").as_deref() != Ok("1") {
        eprintln!("skipped: ARCNIX_TEST_OCTOSCODE_DOWNLOAD is not 1");
        return Ok(());
    }
    let ready = std::fs::read(std::env::var("ARCNIX_TEST_COMMAND_VM")?)?;
    let ready: serde_json::Value = serde_json::from_slice(&ready)?;
    let text = |value: &serde_json::Value| value.as_str().map(str::to_owned).context("ready file");
    let addr: std::net::SocketAddrV4 = text(&ready["address"])?.parse()?;
    ensure!(addr.ip().is_private(), "Only a local VM");
    let profile = ServerProfile {
        id: "octoscode-colors".into(),
        host: addr.ip().to_string(),
        port: addr.port(),
        username: "denied".into(),
        auth: arcnix_core::config::model::AuthMethod::Password,
        ..Default::default()
    };
    let secret = text(&ready["accounts"]["denied"])?;
    let pending = PendingConnection::open(&profile)?;
    let fingerprint = pending.fingerprint().to_owned();
    let remote = pending.authenticate(&secret, &fingerprint)?;
    // The home folder, and everything Arcnix keeps there.
    let left =
        r#"cd "$HOME" && { find . -mindepth 1 -maxdepth 1; find .arcnix 2>/dev/null; } | sort"#;
    let before = remote.exec(left)?.stdout;
    // Also not .octoscode, which the first of these names covers. Other Arcnix data may be there.
    let store = ".arcnix/user-apps/octoscode";
    ensure!(
        ["./.octos", "./.local", store]
            .iter()
            .all(|name| !before.contains(name))
    );
    let installation = octoscode::find(&remote)?.installation();
    let line =
        octoscode_install::stage(&remote, &installation.ok().context("not offered")?.script)?;

    let (events, rx) = async_channel::unbounded();
    let worker = start(events, Arc::new(AtomicU64::new(1)));
    worker.send(Command::Attach {
        epoch: 1,
        target: Target::Ssh {
            profile: Box::new(profile),
            fingerprint,
            secret: secret.into(),
        },
    })?;
    // A tab of its own for each start, with xterm's part played here.
    let tab = |id: u64, colors: Option<Colors>| -> anyhow::Result<InputPort> {
        let action = Term::Open {
            id,
            columns: 120,
            rows: 40,
            shell: None,
        };
        worker.send(Command::Request {
            epoch: 1,
            serial: id,
            action,
        })?;
        // Another tab may still have something to say.
        let input = loop {
            match receive(&rx, 15)?.update {
                Update::Terminal(Event::Started { id: tab, input }) if tab == id => break input,
                Update::Terminal(Event::Failed { message, .. }) => anyhow::bail!("{message}"),
                _ => {}
            }
        };
        ensure!(input.write(b"unset HISTFILE\r"));
        if let Some(colors) = colors {
            input.show_in(colors);
        }
        Ok(input)
    };
    let light = Colors::of(Default::default(), false);
    // Reads until `until` is in the text, or for `seconds`; answers colours late.
    let watch =
        |tab: u64, port: &InputPort, until: &str, seconds: u64| -> anyhow::Result<(String, bool)> {
            let deadline = Instant::now() + Duration::from_secs(seconds);
            let (mut raw, mut late, mut places, mut asked) = (String::new(), None, 0, false);
            while Instant::now() < deadline {
                if let Ok(response) = rx.try_recv() {
                    match response.update {
                        Update::Terminal(Event::Output { id, bytes }) if id == tab => {
                            raw.push_str(&String::from_utf8_lossy(&bytes));
                            let bytes = bytes.len();
                            let action = Term::Consumed { id, bytes };
                            worker.send(Command::Request {
                                epoch: 1,
                                serial: 0,
                                action,
                            })?;
                        }
                        Update::Terminal(Event::Failed { message, .. }) => {
                            anyhow::bail!("{message}")
                        }
                        _ => {}
                    }
                    while raw.matches("\x1b[6n").count() > places {
                        places += 1;
                        ensure!(port.write(b"\x1b[1;1R"));
                    }
                    if !asked && raw.contains("\x1b]11;?") {
                        asked = true;
                        late = Some(Instant::now() + Duration::from_millis(400));
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(3));
                }
                if late.is_some_and(|at| Instant::now() >= at) {
                    late = None;
                    for question in [Question::Foreground, Question::Background] {
                        ensure!(port.write(light.answer(question).as_bytes()));
                    }
                }
                if plain(&raw).contains(until) {
                    break;
                }
            }
            Ok((plain(&raw), asked))
        };
    let result = (|| {
        let port = tab(1, None)?;
        ensure!(port.write(format!("{line}\r").as_bytes()));
        let (said, _) = watch(1, &port, "Installed Octoscode", 300)?;
        ensure!(said.contains("Installed Octoscode"), "{said}");
        let command = octoscode::find(&remote)?.command();
        let command = command.ok().context("no command")?;
        let mut starts = Vec::new();
        for (id, colors) in [(2, None), (3, Some(light))] {
            let port = tab(id, colors)?;
            // Its own stand-in for a model: no server and no key. The logo plays before the
            // question.
            ensure!(port.write(format!("{command} --mode mock --no-splash\r").as_bytes()));
            let (opened, asked) = watch(id, &port, "never shown", 5)?;
            ensure!(port.write(b"typed 10;rgb:"));
            let (typed, _) = watch(id, &port, "typed 10;rgb:", 5)?;
            starts.push((opened, asked, typed));
            worker.send(Command::Request {
                epoch: 1,
                serial: 0,
                action: Term::Close { id },
            })?;
        }
        Ok(starts)
    })();
    // Only what this test put there: the programs' folders were not there before. The records go by
    // name, and of the folders for them those that were not there, if nothing else is in them.
    std::thread::sleep(Duration::from_millis(500));
    let made: Vec<&str> = [store, ".arcnix/user-apps", ".arcnix"]
        .into_iter()
        .filter(|folder| !before.lines().any(|line| line == *folder))
        .collect();
    remote.exec(&format!(
        "cd \"${{HOME:?}}\" && rm -f {store}/octoscode.json {store}/octos.json; rmdir {}",
        made.join(" ")
    ))?;
    remote.exec("pkill -u \"$(id -u)\" -x octoscode; rm -rf \"$HOME/.octos\" \"$HOME/.octoscode\" \"$HOME/.local/bin/octoscode\"; rmdir \"$HOME/.local/bin\" \"$HOME/.local\"")?;
    let after = remote.exec(left)?.stdout;
    let starts = result?;
    let answer = "10;rgb:2525/3333/414111;rgb:eded/f1f1/f5f5";
    let (opened, asked, _) = &starts[0];
    assert!(*asked && opened.contains(answer), "{opened}");
    let (opened, asked, typed) = &starts[1];
    assert!(!asked, "the page was asked too");
    assert!(!opened.contains("rgb:"), "{opened}");
    assert!(typed.contains("typed 10;rgb:"), "{typed}");
    assert_eq!(after, before, "nothing else is left");
    Ok(())
}

/// A tab for a command starts in its folder or not at all, with tmux and without: tmux by itself
/// goes to the home folder. The folder arrives as it is, whatever its name.
#[test]
#[ignore = "requires tools/copilot_command_vm.py"]
fn a_command_tab_starts_only_in_its_folder() -> anyhow::Result<()> {
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    use anyhow::{Context as _, ensure};
    use arcnix_core::connection::remote::PendingConnection;

    use super::terminal_worker::{Command, Target, start};

    let ready = std::fs::read(std::env::var("ARCNIX_TEST_COMMAND_VM")?)?;
    let ready: serde_json::Value = serde_json::from_slice(&ready)?;
    let text = |value: &serde_json::Value| value.as_str().map(str::to_owned).context("ready file");
    let addr: std::net::SocketAddrV4 = text(&ready["address"])?.parse()?;
    ensure!(addr.ip().is_private(), "Only a local VM");
    let profile = ServerProfile {
        id: "command-tab".into(),
        host: addr.ip().to_string(),
        port: addr.port(),
        username: "free".into(),
        auth: arcnix_core::config::model::AuthMethod::Password,
        ..Default::default()
    };
    let secret = text(&ready["accounts"]["free"])?;
    let pending = PendingConnection::open(&profile)?;
    let fingerprint = pending.fingerprint().to_owned();
    let remote = pending.authenticate(&secret, &fingerprint)?;
    ensure!(remote.exec("command -v tmux")?.exit_code == 0, "no tmux");
    let (events, rx) = async_channel::unbounded();
    let worker = start(events, Arc::new(AtomicU64::new(1)));
    worker.send(Command::Attach {
        epoch: 1,
        target: Target::Ssh {
            profile: Box::new(profile),
            fingerprint,
            secret: secret.into(),
        },
    })?;
    // Where the tab is, or nothing when its shell ended by itself.
    let place = |id: u64, action: Term| -> anyhow::Result<Option<String>> {
        worker.send(Command::Request {
            epoch: 1,
            serial: id,
            action,
        })?;
        let (mut raw, mut asked) = (String::new(), false);
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            ensure!(Instant::now() < deadline, "{raw}");
            match receive(&rx, 15)?.update {
                Update::Terminal(Event::Started { id: tab, input }) if tab == id => {
                    ensure!(input.write(b"printf 'at<%s>\\n' \"$PWD\"\r"));
                    asked = true;
                }
                Update::Terminal(Event::Output { id: tab, bytes }) if tab == id => {
                    raw.push_str(&String::from_utf8_lossy(&bytes));
                    let shown = plain(&raw);
                    let mut places = shown.split("at<").skip(1).filter_map(|rest| {
                        let place = rest.split_once('>')?.0;
                        place.starts_with('/').then(|| place.to_owned())
                    });
                    if let Some(place) = places.next() {
                        return Ok(Some(place));
                    }
                }
                Update::Terminal(Event::Exited { id: tab, code }) if tab == id => {
                    ensure!(asked && code != Some(0), "{code:?} {raw}");
                    return Ok(None);
                }
                Update::Terminal(Event::Failed { message, .. }) => anyhow::bail!("{message}"),
                _ => {}
            }
        }
    };
    // Without the space at the end it is another folder, which is there too.
    let folder = "/var/tmp/arcnix 商城 it's ";
    // tmux would read `#S` in a folder it is given as the name of the session.
    let sharp = "/var/tmp/arcnix C#Samples ##";
    let quoted = [folder, folder.trim_end(), sharp];
    let quoted = quoted.map(arcnix_core::automation::remote_tasks::quote);
    let quoted = quoted.join(" ");
    let gone = format!("{folder}/gone");
    let resume = |id: u64, directory: &str, only_there| Term::Resume {
        id,
        columns: 200,
        rows: 40,
        session: format!("c0de-{id}"),
        directory: Some(directory.to_owned()),
        only_there,
    };
    let here = |id: u64, directory: &str| Term::OpenHere {
        id,
        columns: 200,
        rows: 40,
        directory: directory.to_owned(),
        shell: None,
    };
    remote.exec(&format!("mkdir -p {quoted}"))?;
    let result = (|| -> anyhow::Result<_> {
        Ok([
            place(1, resume(1, folder, true))?,
            place(2, resume(2, &gone, true))?,
            place(3, resume(3, &gone, false))?,
            place(4, here(4, folder))?,
            place(5, here(5, &gone))?,
            place(6, resume(6, sharp, true))?,
            place(7, here(7, sharp))?,
        ])
    })();
    for id in 1..=7 {
        remote.exec(&format!(
            "tmux -L arcnix kill-session -t terminal-c0de-{id} 2>/dev/null; :"
        ))?;
    }
    remote.exec(&format!("rmdir {quoted}"))?;
    let home = Some("/home/free".to_owned());
    let [folder, sharp] = [folder, sharp].map(|folder| Some(folder.to_owned()));
    let expected = [
        folder.clone(),
        None,
        home,
        folder,
        None,
        sharp.clone(),
        sharp,
    ];
    assert_eq!(result?, expected);
    Ok(())
}

/// Where a tab's shell is now, whatever folder the tab was opened in, asked beside the tab as the
/// toolbar does. With something else in front that shows another place, there is no answer.
#[test]
#[ignore = "requires tools/copilot_command_vm.py"]
fn a_tab_is_where_its_shell_is_now() -> anyhow::Result<()> {
    use anyhow::{Context as _, ensure};
    use arcnix_core::connection::remote::{PendingConnection, RemoteSession};
    use arcnix_core::connection::terminal::{
        Pty, TerminalMode, TerminalSessionOpener as _, current_directory,
    };

    let ready = std::fs::read(std::env::var("ARCNIX_TEST_COMMAND_VM")?)?;
    let ready: serde_json::Value = serde_json::from_slice(&ready)?;
    let connect = |account: &str| -> anyhow::Result<RemoteSession> {
        let address = ready["address"].as_str().context("ready file")?;
        let address: std::net::SocketAddrV4 = address.parse()?;
        ensure!(address.ip().is_private(), "Only a local VM");
        let pending = PendingConnection::open(&ServerProfile {
            host: address.ip().to_string(),
            port: address.port(),
            username: account.into(),
            auth: arcnix_core::config::model::AuthMethod::Password,
            ..Default::default()
        })?;
        let fingerprint = pending.fingerprint().to_owned();
        let secret = ready["accounts"][account].as_str().context("ready file")?;
        pending.authenticate(secret, &fingerprint)
    };
    let (remote, other) = (connect("free")?, connect("denied")?);
    ensure!(remote.exec("command -v tmux")?.exit_code == 0, "no tmux");
    let root = remote.exec("mktemp -d /var/tmp/arcnix-now.XXXXXX")?.stdout;
    let root = root.trim_end();
    ensure!(root.starts_with("/var/tmp/arcnix-now."));
    let quote = arcnix_core::automation::remote_tasks::quote;
    let old = format!("{root}/old");
    // The same but for the space at the end.
    let new = format!("{root}/商城 it's C#S ");
    let twin = new.trim_end();
    let odd = format!("{root}/line\nline");
    let [old_, new_, twin_, odd_, gone_] =
        [&old, &new, twin, &odd, &format!("{root}/gone")].map(quote);
    remote.exec(&format!("mkdir {old_} {new_} {twin_} {odd_} {gone_}"))?;

    let open = |session: &str| -> anyhow::Result<Pty> {
        let directory = Some(&*old);
        connect("free")?.open_terminal(
            100,
            30,
            TerminalMode::Persistent {
                session,
                directory,
                only_there: false,
            },
        )
    };
    let place = |session: &str| current_directory(&remote, session);
    // Types a line, if any, and waits until the answer is the one expected.
    let after = |tab: &mut Pty, session: &str, line: &str, expected: Option<&str>| {
        if !line.is_empty() {
            tab.input(format!("{line}\r").into_bytes())?;
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            tab.poll(65_536)?;
            let now = place(session)?;
            if now.as_deref() == expected {
                return Ok(());
            }
            ensure!(Instant::now() < deadline, "{line}: {now:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let result = (|| -> anyhow::Result<()> {
        let (first, second) = ("c0de-f1", "c0de-f2");
        assert_eq!(place(first)?, None, "no such terminal");
        let mut tab = open(first)?;
        after(&mut tab, first, "", Some(&old))?;
        after(&mut tab, first, &format!("cd {new_}"), Some(&new))?;
        // Another tab has a place of its own.
        let mut behind = open(second)?;
        after(&mut behind, second, "", Some(&old))?;
        after(&mut behind, second, "cd /usr", Some("/usr"))?;
        assert_eq!(place(first)?.as_deref(), Some(&*new));
        // Another account's terminal of that name is not this one.
        assert_eq!(current_directory(&other, first)?, None);
        // The connection ends, and the tab is opened again with the folder that was saved for it.
        drop(tab);
        let mut tab = open(first)?;
        after(&mut tab, first, "", Some(&new))?;
        // A shell in the shell; what it prints about its folder does not count.
        let says = "printf '\\033]7;file:///etc\\007'";
        after(&mut tab, first, "sh", Some(&new))?;
        after(&mut tab, first, &format!("{says}; cd {twin_}"), Some(twin))?;
        after(&mut tab, first, "exit", Some(&new))?;
        // Not a shell: what it shows may be anywhere.
        after(&mut tab, first, "env -u TMUX tmux -L arcnix-inner", None)?;
        after(&mut tab, first, "exit", Some(&new))?;
        after(&mut tab, first, "sleep 2", None)?;
        after(&mut tab, first, "", Some(&new))?;
        // Folders that can't be named, or are not there any more.
        after(&mut tab, first, &format!("cd {root}/line*"), None)?;
        after(&mut tab, first, "cd /usr/bin", Some("/usr/bin"))?;
        after(&mut tab, first, &format!("cd {gone_}; rmdir {gone_}"), None)?;
        after(&mut tab, first, "cd /", Some("/"))?;
        after(&mut tab, first, "exit", None)?;
        assert_eq!(place(second)?.as_deref(), Some("/usr"));
        Ok(())
    })();
    remote.exec(&format!(
        "for tab in f1 f2; do tmux -L arcnix kill-session -t terminal-c0de-$tab; done 2>/dev/null; \
         tmux -L arcnix-inner kill-server 2>/dev/null; \
         rmdir {gone_} 2>/dev/null; rmdir {old_} {new_} {twin_} {odd_} {}",
        quote(root)
    ))?;
    result
}

/// The text of terminal output, without its escape sequences.
fn plain(raw: &str) -> String {
    let (mut text, mut rest) = (String::new(), raw);
    while let Some((before, after)) = rest.split_once('\x1b') {
        text.push_str(before);
        rest = match after.as_bytes().first() {
            Some(b'[') => {
                let end = after[1..].find(|c: char| ('@'..='~').contains(&c));
                end.map_or("", |end| &after[end + 2..])
            }
            Some(b']') => {
                let end = after.find(['\x07', '\x1b']);
                end.map_or("", |end| after[end..].trim_start_matches('\x07'))
            }
            _ => after.get(1..).unwrap_or(""),
        };
    }
    text + rest
}
