//! Optional Linux builds for servers older than the publisher's glibc baseline.
//! Only a compiled-in release can be selected. A path or URL from the server is never used.
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, ensure};

use super::octoscode_records::{Component, Release};
use crate::automation::remote_tasks::quote;
use crate::automation::script_bundles::hash;
use crate::connection::remote::RemoteSession;

include!("octoscode_bundle_pins.rs");

fn path(release: &Release) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?;
    let resources = if cfg!(target_os = "macos") && bin.ends_with("Contents/MacOS") {
        bin.parent()?.join("Resources")
    } else {
        bin.to_owned()
    };
    Some(
        resources
            .join("octos-compat")
            .join(format!("octos-{}.tar.gz", release.machine)),
    )
}

pub(super) fn available(machine: &str) -> Option<&'static Release> {
    BUNDLES
        .iter()
        .find(|r| r.machine == machine && path(r).is_some_and(|p| p.is_file()))
}

impl Release {
    pub fn bundled(&self) -> bool {
        BUNDLES.contains(self)
    }
}

// This line in a reviewed, locally generated install/update script identifies its only payload.
pub(super) fn marker(release: &Release) -> String {
    format!("# Arcnix bundled Octos SHA-256 {}", release.archive)
}

pub(super) fn payload(script: &str) -> Option<&'static Release> {
    BUNDLES.iter().find(|release| {
        let marker = marker(release);
        script.lines().any(|line| line == marker)
    })
}

// Keep the reviewed text and compressed data in a single private file. No second pathname
// to race or leave behind. Never pass binary input through a shell variable or command line.
const STAGE: &str = r#"set -eu
umask 077
file=$(mktemp "$HOME/.arcnix-octoscode.XXXXXX")
trap 'rm -f "$file"' EXIT
cat > "$file"
[ "$(sha256sum < "$file")" = "$1  -" ] || exit 1
printf %s "$file"
trap - EXIT"#;

// Hash the exact bytes of text we will execute. The script checks the archive again
// before extracting anything. Keep the data file open across removal.
const RUN: &str = r#"set -eu; exec 3<"$1"; script=$(head -c "$3" "$1"); if [ "$(printf "%s\n" "$script" | sha256sum)" != "$2  -" ] || [ "$(sha256sum < "$1")" != "$4  -" ]; then echo "Nothing was changed: $1 is not the script you read, and was not run." >&2; exit 1; fi; rm -f "$1"; tail -c "+$(($3 + 1))" <&3 | sh -c "$script" 3<&-"#;

pub(super) fn stage(remote: &RemoteSession, script: &str, release: &Release) -> Result<String> {
    let file = std::fs::File::open(path(release).context("Octos package path")?)
        .context("Cannot open the bundled Octos package")?;
    let mut bytes = script.as_bytes().to_owned();
    file.take(96 * 1024 * 1024).read_to_end(&mut bytes)?;
    ensure!(
        hash(&bytes[script.len()..]) == release.archive,
        "The bundled Octos package does not match its SHA-256 digest"
    );
    let digest = hash(&bytes);
    let command = format!(
        "# arcnix:octoscode:stage\nsh -c {} octoscode-stage {digest}",
        quote(STAGE)
    );
    let output = remote.exec_stream_controlled(
        &command,
        &bytes,
        Duration::from_secs(1800),
        true,
        None,
        true,
        |_, _| Ok(()),
    )?;
    ensure!(
        output.exit_code == 0,
        "Cannot transfer the bundled Octos package: {}",
        output.stderr.trim()
    );
    let path = &output.stdout;
    ensure!(
        super::octoscode_install::valid_stage_path(path),
        "Invalid script path"
    );
    Ok(line(path, script, &digest))
}

fn line(path: &str, script: &str, digest: &str) -> String {
    format!(
        "sh -c {} octoscode-install {} {} {} {digest}",
        quote(RUN),
        quote(path),
        hash(script.as_bytes()),
        script.len()
    )
}

#[cfg(all(test, unix))]
mod tests {
    use std::io::Write;
    use std::process::{Command, Stdio};

    use super::*;

    #[test]
    fn a_binary_attachment_is_data_and_only_the_reviewed_script_runs() {
        let folder = tempfile::tempdir().unwrap();
        let script = "#!/bin/sh\necho 'checked'\ncat\nexit 17\n";
        let data = b"hello\0\xff\nexit 1\n";
        let input = [script.as_bytes(), data].concat();
        let digest = hash(&input);
        let stage = |bytes: &[u8]| {
            let mut child = Command::new("sh")
                .args(["-c", STAGE, "stage", &digest])
                .env("HOME", folder.path())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(bytes).unwrap();
            child.wait_with_output().unwrap()
        };
        assert!(!stage(&input[..script.len()]).status.success());
        assert_eq!(folder.path().read_dir().unwrap().count(), 0);
        let put = stage(&input);
        assert!(put.status.success());
        let file = String::from_utf8(put.stdout).unwrap();
        let command = line(&file, script, &digest);
        assert_eq!(command.lines().count(), 1);
        let run = || Command::new("sh").args(["-c", &command]).output().unwrap();
        for pos in [0, script.len()] {
            let mut changed = input.clone();
            changed[pos] ^= 1;
            std::fs::write(&file, changed).unwrap();
            let refused = run();
            assert!(!refused.status.success() && refused.stdout.is_empty());
        }
        std::fs::write(&file, input).unwrap();
        let output = run();
        assert_eq!(output.status.code(), Some(17));
        assert_eq!(output.stdout, [b"checked\n".as_slice(), data].concat());
        assert!(!std::path::Path::new(&file).exists());
        assert!(!run().status.success());
    }
}
