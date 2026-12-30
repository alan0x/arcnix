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

| Server | Find and open | Install |
| --- | --- | --- |
| Linux, x86-64 or ARM64, glibc 2.38 or later (Ubuntu 24.04, Debian 13) | Yes | Yes |
| The same with glibc 2.35 to 2.37 (Ubuntu 22.04) | Yes | Both programs with the compatibility build. Otherwise, Octoscode only if a suitable Octos is present |
| Older Linux, or musl such as Alpine | Yes, if you installed it yourself | No |
| macOS | Implemented, awaiting verification on a macOS server | No |

Installing both programs requires 700,000 KiB of free space, `curl` or `wget`, `tar`, `gzip`, `xz` and `sha256sum`. The server downloads up to 110 MB from GitHub. It must allow a terminal, and the installation folders must be on the same file system as your home folder.

On Ubuntu 22.04, a test build with the compatibility package sends the 52–57 MiB Octos 2.1.0 archive over SSH with the script in one private file when you choose **Put in terminal**. Wait for the new tab. Installation still requires Enter. The script checks SHA-256 digests and downloads Octoscode from GitHub if missing. The compatibility package contains the runtime, sandbox helper and model catalog for Octoscode. It omits standalone extras and never replaces an existing Octos installation.

## Install it

1. Connect to the server with the account that will use it, and open **App Center → Octoscode**.
2. Choose **Review installation** and read the script. It names the fixed versions and their digests.
3. Choose **Put in terminal**. This saves the script as a private file and types one line into a new tab. Nothing has run yet.
4. Press **Enter** in that tab.
5. Choose **Look again** in App Center. Only what is found there counts as installed.

It is installed **for this account only**, in `~/.local/bin/octoscode` and `~/.octos/bin`. Other accounts of the same server do not get it. It needs no `sudo`, starts no service, changes no shell profile and replaces nothing.

## Open it

Choose Octoscode on the server's desktop, in App Center, in a folder's menu in Files, or in the terminal's toolbar. Check the account and folder, choose **Open in terminal**, and press **Enter** in the new tab. In the dialog's folder field, empty means the home folder.

Arcnix disables automatic downloads of a missing Octos server when it launches Octoscode. **Octos can keep running after you close the tab.** Before stopping an instance, check its account and executable path and make sure no other session or application needs it. If unsure, leave it running.

## Update or remove it

Choose **Check versions** to run each program once with `--version` and compare its files with the installation records. Arcnix offers an update only when it has a newer compatible package for a verified installation. You can open an external copy, but Arcnix will leave its files alone.

Close Octoscode in all terminals for this account. Read the proposed changes and the script. For removal, check **Remove Octoscode from this account** after confirming the executable path. Choose **Put in terminal**, press **Enter** in that tab, then choose **Look again**. If the program is running, the script stops and leaves the program running.

**Removal affects only the verified Octoscode executable and its Arcnix record.** Your settings, provider key, conversations, projects and Octos stay on the server. Other programs may share Octos. Keep `~/.octos/bin` intact, including any unrelated tools. If a different copy of Octoscode remains available, check its path before opening it.

## If something was cut off

Check the original terminal and other sessions on the server first. A script can keep running after disconnection. Wait for any active operation to finish, then choose **Look again** in App Center.

- **Installation.** The installer tries to undo an ordinary failure. A forced stop or power loss can leave partial files, records or a lock. Inspect the installed files and `~/.arcnix/user-apps/octoscode/`. A lock alone does not tell you whether rollback succeeded. Only remove the empty `lock` directory if you have verified that no operation is active, no transaction or unresolved files remain and the lock is stale. Otherwise leave it in place.
- **Recognized update or removal.** Choose **Review recovery**. Read the script before starting it. It restores the previous version or finishes cleanup for a committed change. If it reports a conflict, preserve `transaction.json`, the `change/` folder and the lock. Move a conflicting file aside only if you know it is your own separate file. Choose **Look again** and review recovery again. If unsure, stop.
- **Unrecognized transaction.** Arcnix explains why it cannot offer recovery. Keep the records, backups and lock intact. Check with the version of Arcnix that started the operation. If it cannot verify the transaction, ask the server administrator for help.
- **Unstarted script.** You can discard the specific `~/.arcnix-octoscode.*` file shown in that tab after confirming you never ran it and no other session needs it.

## Limits to know about

- Anything else that runs as the same account can change these files at any moment. The scripts compare them right before each step, but there is an instant between looking and acting.
- If another program writes into a download while the update loads it, that cannot be told from the download itself. The digests are compared before anything is used.
- Home folders on NFS are not supported for updates and removal, and were not tested. Neither was a real power loss.
- Another account's processes can only be recognized by their command line.
- Octoscode was tested without an AI provider key, up to its setup screen.
