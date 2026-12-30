# Octoscode

Octoscode is a coding agent with a terminal interface, by a publisher of its own. It runs on your server, in your account there. Arcnix finds it, can install it for you, and opens it in a terminal tab.

**Not in any released Arcnix yet.** No package on arcnix.org or GitHub contains it, on any platform. It can be tried from source:

```sh
cargo run --locked -p arcnix --features octoscode
```

## Not Copilot

| | Copilot | Octoscode |
| --- | --- | --- |
| Belongs to | Arcnix | Your account on the server |
| Runs | On your Mac | On the server |
| May change things | No | Yes, everything that account can change |
| Asks before it acts | Arcnix asks | Octoscode's own permission mode, `/permissions` there |
| AI provider key | In Arcnix, on your Mac | In Octoscode, on the server. You enter it there |

They share no key, conversation, process or approval. Arcnix does not supervise Octoscode, and never sends it a key saved on your computer. **As root, Octoscode can change anything on the server.** Arcnix tells you when the account is root, whatever its name.

## Where it works

| Server | Find and open | Install, update, remove |
| --- | --- | --- |
| Linux, x86-64 or ARM64, glibc 2.38 or later (Ubuntu 24.04, Debian 13) | Yes | Yes |
| The same with glibc 2.35 to 2.37 (Ubuntu 22.04) | Yes | Only Octoscode, where a suitable Octos is already there |
| Older Linux, or musl such as Alpine | Yes, if you installed it yourself | No |
| macOS | Yes, but never tried on a real one | No |

An installation needs 700 MB of free space for both programs, `curl` or `wget`, `tar`, `gzip` and `xz`, and downloads up to 110 MB from GitHub. The server must allow a terminal.

## Install it

1. Connect to the server with the account that will use it, and open **App Center → Octoscode**.
2. Choose **Review installation** and read the script. It names the fixed versions and their digests.
3. Choose **Put in terminal**. This saves the script as a private file and types one line into a new tab. Nothing has run yet.
4. Press **Enter** in that tab.
5. Choose **Look again** in App Center. Only what is found there counts as installed.

It is installed **for this account only**, in `~/.local/bin/octoscode` and `~/.octos/bin`. Other accounts of the same server do not get it. It needs no `sudo`, starts no service, changes no shell profile and replaces nothing.

## Open it

Choose Octoscode on the server's desktop, in App Center, in a folder's menu in Files, or in the terminal's toolbar. Check the account and folder, choose **Open in terminal**, and press **Enter** in the new tab. In the dialog's folder field, empty means the home folder.

Octoscode starts a server of its own, Octos, in the background. **It can go on running after you close the tab.** To stop it, end the `octos` process.

## Update or remove it

First choose **Check versions**. It runs each program once with `--version` and compares the files with the record Arcnix keeps. Update and removal are offered only for files that Arcnix installed and nobody changed. A copy you installed some other way can be opened, and is never changed.

Both are scripts, like the installation: review, **Put in terminal**, **Enter**, **Look again**. Close Octoscode first. A script stops if the program runs, and it never ends a program for you.

**Removing takes away** the `octoscode` program and Arcnix's record of it. **It keeps** your settings, provider key, conversations and projects, and Octos, which other programs may use. To remove Octos too, end the `octos` process and delete `~/.octos/bin`. The rest of `~/.octos` is your own data: profiles, sessions and the key.

## If something was cut off

- **During an installation:** what it had put in place is taken back. After a power loss or `kill -9` a folder `~/.arcnix/user-apps/octoscode/lock` can stay. Make sure that no installation runs, delete that folder, and look again.
- **During an update or removal:** App Center offers **Review recovery**. That script puts back what was there, or finishes a change that was already complete. If something differs from what it expects, it changes nothing, says what, and keeps all copies. Move what it names aside, and run it again.
- **A script you never ran** stays as `~/.arcnix-octoscode.*` and can be deleted.

## Limits to know about

- Anything else that runs as the same account can change these files at any moment. The scripts compare them right before each step, but there is an instant between looking and acting.
- If another program writes into a download while the update loads it, that cannot be told from the download itself. The digests are compared before anything is used.
- Home folders on NFS are not supported for updates and removal, and were not tested. Neither was a real power loss.
- Another account's processes can only be recognized by their command line.
- Octoscode was tested without an AI provider key, up to its setup screen.
