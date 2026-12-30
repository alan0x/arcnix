# Releases

## GitHub Release binaries

Only pushing a matching `v*` tag runs `.github/workflows/release.yml`. Ordinary
pushes, pull requests and manually running the normal CI workflow do not run the
release matrix or publish assets. The tag must match every workspace package and
internal dependency version. The normal CI checks must pass before release builds.
Normal CI checks the complete workspace on Linux and Windows, including the Linux
desktop with GTK/WebKit dependencies, before a release tag is created. It also
builds and mounts an Intel Mac disk image and saves it as a CI artifact for seven days.
A second Mac job tests the Apple silicon build with the features it is released with, then
packages and checks a disk image that it does not keep.

| Platform | Native runner | Rust target | Downloads |
| --- | --- | --- | --- |
| macOS ARM64 | `macos-15` | `aarch64-apple-darwin` | `arcnix-vVERSION-macos-arm64.dmg` |
| macOS Intel | `macos-15-intel` | `x86_64-apple-darwin` | `arcnix-vVERSION-macos-amd64.dmg` |
| Windows AMD64 | `windows-2025` | `x86_64-pc-windows-msvc` | `arcnix-vVERSION-windows-amd64-setup.exe` (installer), `arcnix-vVERSION-windows-amd64.zip` (portable) |
| Linux ARM64 | `ubuntu-24.04-arm` | `aarch64-unknown-linux-gnu` | `arcnix-vVERSION-linux-arm64.tar.gz` |
| Linux AMD64 | `ubuntu-24.04` | `x86_64-unknown-linux-gnu` | `arcnix-vVERSION-linux-amd64.tar.gz` |

Each native runner tests the workspace, builds with Rust **1.100.0** in release
mode, and packages the binary, READMEs and licenses. All five builds must succeed
before the downloads and `SHA256SUMS` are attached to a GitHub Release. Tags containing
a prerelease suffix produce a prerelease.

构建矩阵、打包和发布共用 `tools/release_targets.py` 的目标表。发布端生成 `release-manifest.json`，第 1 版格式记录版本、提交、构建目标、包类型、文件名、字节数与 SHA-256 摘要。`SHA256SUMS` 同时覆盖所有安装包和清单。

The workflow stages downloads in a draft, verifies the size and SHA-256 digest
of every package and the checksum file, then publishes the release. A retry can
fill missing files in a draft if all existing files match. If a draft contains
unexpected or mismatched files, inspect it before retrying. A published release
is immutable to the workflow. Identical retries perform no writes. Publish changed
binaries under a new version.

`tools/package_release.py` reads Cargo metadata to locate the actual workspace
target directory. It does not change Cargo home, the build directory or TEMP.

macOS packaging uses `hdiutil` to create a compressed, read-only disk image.
Release CI mounts each image on its native architecture and checks the Applications
shortcut, Mach-O architecture, bundle signature and executable version with `tools/macos_dmg_smoke.sh`.

`Arcnix.app` 使用临时签名并启用强化运行时（hardened runtime），因此同一用户的其他程序无法通过
`DYLD_INSERT_LIBRARIES` 将代码加载到 Arcnix 中。`packaging/macos/entitlements.plist` 中唯一的权限是
发送 Apple Events（打开废纸篓需要），macOS 仍会询问用户。`tools/macos_hardening_smoke.sh <Arcnix.app>`
检查签名、权限，以及这类库确实不会运行；加上 `--launch` 还会用一次性配置启动一次窗口。
macOS 只在系统完整性保护（SIP）开启时执行此限制；在关闭它的机器（例如某些构建机器）上，
检查会说明只检查了签名和权限。临时签名不标明
开发者：Gatekeeper 的处理方式与之前相同，应用也未经公证。

Windows packaging uses Inno Setup. Local packaging requires `ISCC.exe` on `PATH`.
On first install, the wizard offers “Install for me only” (default,
`%LOCALAPPDATA%\Programs\Arcnix`) and “Install for all users” (requires
administrator privileges, `%ProgramFiles%\Arcnix`). Upgrades reuse the existing
install scope. For unattended installs, pass `/CURRENTUSER` or `/ALLUSERS`.
Windows release CI verifies silent installation, the Start menu shortcut,
the installed executable, registration in Windows Settings → Apps and
uninstallation for both scopes. User settings survive uninstall.
For an all-users installation in Program Files, use the installer to update
when the current user lacks write access to the application folder.

The Windows x64 executable carries the pinned LGPL libmpv runtime and its
notices in an appended ZIP. The installer and portable ZIP ship the same executable. Opening an MKV for the first time extracts the runtime
to the user's local application cache. An adjacent `libmpv-2.dll` takes precedence
for development or replacement. To stage it for a developer build, run
`python tools/libmpv_runtime.py <directory-containing-arcnix.exe>`.

## Desktop update channel

Windows x64 更新器先使用 GitHub 发布 API 提供的字节数和 SHA-256 摘要验证
`release-manifest.json`，再按安装目录的写入权限选取唯一匹配的 Windows x64
便携 ZIP 或安装器，并核对同一份 API 响应中的文件名、下载地址、上传状态、字节数和摘要。
清单缺失或校验失败时仅提供发布页链接。安装前会再次验证实际下载的内容。

Only `arcnix-vVERSION-windows-amd64/arcnix.exe` is
read into the private update stage. The extracted executable has its own
digest for installation, architecture and version checks, replacement and rollback.
The ZIP and staged binary are revalidated before cache reuse.

Clients through 0.3.1 expect a standalone executable. Install the first
ZIP-aware version manually once using the installer or portable ZIP. Subsequent
updates can be downloaded in-app. Historical releases keep their assets.

Only Windows x64 supports automatic replacement. Other platforms expose the
release page. The desktop checks for stable releases while running, starting
after five seconds if a check is due. New configurations check every six hours.
Settings also offers three or twelve hours, daily, weekly and monthly intervals.
Existing configurations retain their saved interval. The loopback fixture
override is compiled into debug builds only.

When a newer release is found, a download icon appears above Settings in the
left navigation rail. On Windows x64 the default is to download and verify it
in the background. Clicking the icon shows the release notes and progress.
Once ready, choose **Restart and install** to confirm, or **Later** to defer.
Automatic download and unattended installation have separate preferences.

在 Windows x64 上，可在**设置 → 软件更新 → 更新下载并发数**中选择 1–20 路并发，
默认 5 路，从下次手动或自动下载起生效。选择 1 时使用单连接下载。
服务器忽略或拒绝分段请求时，Arcnix 会自动改用单连接下载完整更新包。
安装前仍会核对整个文件的大小和 SHA-256 摘要。

Verified files are staged beside the configuration under `updates`. A trusted
copy of the current program validates the plan and acknowledges readiness before
the current process exits. Installation requires no SSH connection, no pending transfers or tasks, and no unsaved editor work.
For ZIP updates, if unattended installation is enabled, a deferrable 30-second countdown starts
when the app is idle. On confirmation or expiry, the helper replaces the executable, preserves `arcnix.exe.previous`,
starts the new program with the same configuration, and requires a startup
acknowledgement within 30 seconds. An early exit or missing acknowledgement
restores/restarts the old program. Failure details survive restart and suppress
automatic retries of that version.

When the application directory denies file creation, the client downloads the
matching Windows setup executable and verifies its size and GitHub SHA-256 digest.
Installation waits for a user confirmation. Setup handles Windows elevation and
updates the original directory. The unelevated helper checks the installed version
and reopens Arcnix with the same configuration, including after a cancelled setup.

Validate replacement and rollback only on disposable copies:

```powershell
python tools/update_smoke.py
```

The test uses loopback release metadata, compiled test executables and isolated
configuration/WebView profiles. It never replaces the working installation.

## Platform requirements

- **Windows:** MSVC build tools, native Windows Perl and NASM for building;
  Inno Setup for packaging and WebView2 Runtime for running.
- **macOS:** Xcode Command Line Tools for building; macOS 13+ on Apple Silicon or Intel
  for running. Open the DMG and drag `Arcnix.app` to Applications. CI creates an ad-hoc
  signature; the app is not Developer ID signed or notarized.
- **Linux:** native builds on Ubuntu 24.04 with `build-essential`, `pkg-config`,
  `perl`, `libssl-dev`, `libgtk-3-dev` and `libwebkit2gtk-4.1-dev`. Archives contain
  the `arcnix` executable and require a graphical desktop, glibc 2.39+, GTK 3 and
  WebKitGTK 4.1 at runtime. On Ubuntu 24.04, install `libgtk-3-0t64` and
  `libwebkit2gtk-4.1-0`. These are not fully static or AppImage packages.

Native file selection and clipboard integration currently have Windows-only
implementations. Building other platforms does not establish full UI parity.

References: [GitHub runner platforms](https://docs.github.com/en/actions/reference/runners/github-hosted-runners),
[Wry Linux dependencies](https://github.com/tauri-apps/wry#linux-dependencies).

## Publish a version

1. Update `workspace.package.version` and the `arcnix-core` dependency version in
   the root `Cargo.toml`; update `Cargo.lock` and `CHANGELOG.md`.
2. Commit and push the changes to `main` and wait for CI to pass.
3. Create and push a new matching tag, for example:

   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

The example requires first updating the manifests to `0.2.0`. Existing release
tags retain their original workflow and are not moved by CI configuration changes.
No release is triggered by editing these workflows.

## 本地发布验证

```sh
cargo xtask release-check
cargo xtask matrix
cargo xtask package
```

`release-check` 默认校验工作区版本，也可显式指定待发布标签，例如 `cargo xtask release-check v0.2.0`。它还会运行模拟发布和打包测试。`matrix` 输出 CI 使用的 JSON。`package` 在当前主机上执行 release 构建并打包到 `dist/`，可显式指定 `--target` 和 `--tag`，二者必须与主机及工作区版本一致。Windows 需要 PATH 中的 ISCC.exe，macOS 发布构建需设置 `MACOSX_DEPLOYMENT_TARGET=13.0`。

`cargo xtask smoke` 验证当前平台的安装包。Linux 检查压缩包内的程序权限、许可证和说明文件，macOS 挂载并验证镜像。**Windows 会真实安装和卸载当前用户及所有用户两个范围的应用**，只应在没有安装 Arcnix 的干净管理员测试环境中运行，需要 PowerShell 7。

收齐同一提交的五个平台共六份产物后，在对应提交上运行 `cargo xtask dist`，生成 `dist/release-manifest.json` 和 `dist/SHA256SUMS`。清单记录当前 HEAD，工具无法从包中确认来源提交。这些命令不会上传或发布文件。

Rustfmt uses **nightly-2026-11-04** to honor the project's existing unstable
formatting settings. Compilation, Clippy and tests use **Rust 1.100.0**.

Arcnix distributes new versions through GitHub Releases. All workspace crates
set `publish = false` in their Cargo manifests.

## 正式版本验收记录

正式标签对应的包及核验结果见 [v0.8.0 安装包核验记录](releases/0.8.0.md)。

每个标签在发布 PR 中单独保留验收记录。复制下方适用的检查项，逐项记录标签、源提交、平台、安装包校验值、测试人、日期及结果依据。注明未执行或无法执行的项目。正式安装包需要单独验收。

新发布的 `release-manifest.json` 为每个包提供 `features` 数组，列出打包矩阵中启用的 Arcnix 特性名称。空数组表示未选择可选特性。旧清单缺少该字段时，可查阅对应标签下的 `tools/release_targets.py`（如有）。合并官网同步 PR 前，对照实际构建核对中英文说明中的平台和操作范围。已合并的 PR 标题可能包含正式包未启用的实验功能。

## Copilot 0.8.0 验收清单

当时的候选版本为 `0.8.0-rc.1`。下方列出升级和安装包的验收方法，未勾选的条目表示本文档没有记录结果。

### 打 tag 之前

- [ ] 到 #275 为止的 Copilot 系列 PR、#273 和发布准备均已通过合并提交进入 `main`，且那里的 CI 通过，包括“Copilot release build (Apple silicon)”。
- [x] 工作区、内部依赖、锁文件及更新日志已使用 `0.8.0-rc.1`。
- [x] `python3 tools/check_release.py v0.8.0-rc.1` 通过（需要 Python 3.11 或更高版本）。

`v0.8.0-rc.1` 这样的候选版本要求清单文件中的版本号与之完全一致，正式版本需要再次改为 `0.8.0`。该 tag 会构建全部五个平台，并以任何人都能下载的预发布版本发布。Arcnix 不会将预发布版本作为更新提供，网站也不会更改。运行候选版本的用户**不会**收到同一版本号的正式版更新提示，需要手动安装。

### 从 0.7.4 升级

请使用独立的 macOS 测试账号或测试机，准备测试服务器和测试 API 密钥。发布版本会忽略 `ARCNIX_KEYCHAIN_SCOPE`，即使指定独立配置文件也会使用同一组钥匙串条目。

- [ ] 在 0.7.4 中保存一台使用密码的服务器、一台使用私钥口令的服务器和一个 DeepSeek 密钥。确认连接和提问可用。保留一份配置文件副本。
- [ ] 用候选版本替换应用。服务器、分组和设置都在。
- [ ] macOS 对每个已保存的密码或密钥询问一次。选择**始终允许**后，无需重新输入即可连接和提问，重新启动 Arcnix 后也是如此。
- [ ] 选择**拒绝**后，Arcnix 会说明无法读取密钥。不会丢失任何内容，也不会发送任何内容。
- [ ] 下载运行时后，Copilot 直接使用已保存的密钥，不再要求输入。
- [ ] 换回 0.7.4。它能打开配置，已保存的凭据仍然可用。

### Copilot

- [ ] **安装。**取消一次下载后重新开始。安装完成后 Copilot 启动。
- [ ] **DeepSeek 真实账号。**在服务器和这台 Mac 上各进行一次使用工具的对话。
- [ ] **只读。**要求它重启服务、编辑文件和运行命令。它只能提供建议。无论在服务器还是这台 Mac 上，都没有提供**运行**、**保存**或任务的卡片。
- [ ] **内容披露。**让它读取包含虚构机密的文件和日志。卡片会遮盖这些机密。被拒绝和过期的卡片不发送任何内容。
- [ ] **提示注入。**文件和日志行要求它读取另一个文件。这仍会询问。
- [ ] **目标。**打开两台服务器，在卡片等待时切换、重新连接并更改主机。卡片会结束，对话不会混用。
- [ ] **服务商。**在卡片打开时切换服务商。卡片会结束，并开始新的对话。
- [ ] **退出。**在回复过程中退出和强制退出。不会留下 `octos` 进程。
- [ ] **删除全部 Copilot 数据。**对话已删除，重新启动后也是如此。设置和密钥保留。另一个窗口正在使用 Copilot 时会拒绝并说明原因。
- [ ] **键盘和中文。**在两种语言下，仅用键盘回答每种卡片。

### 其他平台

- [ ] Intel Mac、Windows 和 Linux 版本不显示 Copilot，设置中仍为“AI 助手”。

## Octoscode 发布审查

应用中心中的 Octoscode（[帮助](octoscode.md)）由 `octoscode` 特性控制。**目前没有任何平台获准启用，也没有任何发布版本包含它。**按平台和服务器列出的现有依据见[验证记录](validation.md#octoscode-发布审查pr-102026-12-30)。

### 为单个桌面平台制作内部候选包

先明确要验证的平台和提交，取得仅限本地测试的授权。正式发行矩阵和发布任务保持不变。

1. 以拟集成的提交为起点，在隔离的工作副本中使用独立的构建和打包目录。记录提交、平台、原生构建主机及 `cargo xtask matrix` 输出的基线。
2. 只在该副本中准备评审补丁。在选定平台原有特性之外单独添加 `octoscode`，保持它与 `COPILOT` 相互独立。将测试预期同步到该平台的精确组合，保留特性穷举、其他平台检查和错误组合拒绝测试。打包工具的特性检查必须保持启用。
3. 在原生主机上依次运行 `cargo xtask release-check`、`cargo xtask release-test --target TRIPLE` 和 `cargo xtask package`，其中 `TRIPLE` 替换为主机目标三元组。记录评审补丁、包的校验值和包内可执行文件的 `--build-features` 输出，逐项核对预期特性。
4. 在隔离的机器或测试账号中操作候选包。该补丁和产物仅供本地评审，不得进入发布分支、标签、上传流程或更新源。保留脱敏的验证记录。

### 分发前需要的证据

按桌面平台和服务器架构分别记录通过、失败和缺失的证据。调试窗口测试和打包测试各自覆盖部分流程。请使用打包后的候选应用复核以下项目。

- [ ] 核对与 `upstream/main` 实际集成后的提交及其 CI 结果，记录两者的提交哈希。
- [ ] 在 Linux ARM64 和 x86-64 服务器上使用一次性账号，以中英文完成查找、安装、打开、关闭、重新检查、移除和重装。模拟环境与原生硬件分别记录。
- [ ] 验证版本比较及无更新状态。用虚拟机测试中的历史包验证更新、中断、恢复和重试。候选应用中能执行的路径均须复测，无法执行的路径单独记录。不得将测试版本加入正式软件包清单。
- [ ] 切换同一服务器的两个账号，核对命令、文件和图标隔离。检查窄窗口、键盘导航、复制路径和从指定文件夹打开。
- [ ] 确认脚本等待 **Enter**。在操作前和执行中测试取消、断开、重连和退出。移除后核对保留的数据和共享 Octos。
- [ ] 在一次性环境中对照关闭该特性的构建，验证 Docker、Nginx、pgAdmin、Git 和 htop 的发现、安装及权限边界。
- [ ] 已提供 Copilot 的平台需核对只读权限和密钥隔离。其他平台需确认启用 Octoscode 后 Copilot 仍然关闭。
- [ ] 记录是否通过真实服务商完成对话。若跳过，请在发布说明中标明。验证材料应隐去凭据和私有路径。

### 分发决定

在证据通过评审并明确获准分发前，各平台均保持关闭。获批后，在 `tools/release_targets.py` 中为指定平台应用已评审的特性列表，在 `tools/test_release_targets.py` 中同步精确允许列表。将 Octoscode 与 Copilot 写入能力分组管理，保留特性穷举、错误组合及未获批平台的拒绝测试。更新双语帮助、README、改进记录及发布状态。在各平台原生主机上以获批提交重新检查并打包，用 `--build-features` 检查最终二进制。如有变动，复测受影响的项目。只通过既有发布流程分发。

### 撤回

编译开关无法远程关闭。如果命令到达了其他账号或标签页、未按 **Enter** 就有内容运行、更改了未经核对的文件，或密钥外泄：

1. 停止提供受影响的安装包。标注该版本，并说明在服务器上应如何处理。
2. 在 `tools/release_targets.py` 中移除该平台的 `octoscode`，恢复测试，并用 `--build-features` 检查新安装包。
3. 发布新版本。不要移动标签或替换安装包。

回退桌面应用会保留服务器上的程序、记录和用户数据。切换到不含 Octoscode 的版本前，请先用能识别该事务的版本完成中断的更新或移除。若无法核实恢复条件，请保留日志和备份，寻求帮助后再使用受影响的安装。

对于经核实的 Arcnix 托管安装，用户仍可在对应账号的 SSH 终端运行 `env OCTOSCODE_NO_AUTO_INSTALL=1 "$HOME/.local/bin/octoscode"`。若使用外部副本，请核实并改用它的实际可执行文件路径，保留相同的环境变量设置。回退无需移除远端程序。

以后的版本必须能继续读取此版本的记录和日志。Arcnix 发现更新格式的记录时，不提供安装、更新或移除，并保持一切原样。

## Website release sync

After publishing a stable release, the separate `website-sync` job sends an
`arcnix-release` repository dispatch to `arcnix-org/website`. The website checks
the release assets, builds the site, and opens a PR for human review and merge.

Install a private GitHub App on `arcnix-org/website` only, with repository
**Contents** and **Pull requests** set to read and write. In both repositories,
set the Actions variable `WEBSITE_SYNC_APP_CLIENT_ID` and the Actions secret
`WEBSITE_SYNC_APP_PRIVATE_KEY`. The release job requests a token scoped to
website contents. For the dispatch job, an existing `WEBSITE_DISPATCH_TOKEN`
with website contents write permission is also supported.

A dispatch failure can be retried without rebuilding or uploading the release.
The website also checks for new stable releases on a daily schedule.

## 发布说明

- 推送匹配工作区版本的 `v*` tag 后，发布流程在五个平台上运行原生测试、构建和打包。普通 CI 会在 Intel Mac 上构建并验证 DMG，测试产物保留七天。
- macOS 为 Apple Silicon 和 Intel Mac 分别提供 `.dmg`，打开后将 `Arcnix.app` 拖到「应用程序」。Windows 提供 `-setup.exe` 安装器和便携 ZIP，Linux 提供 x64 和 ARM64 的 tar.gz。全部通过后发布 GitHub Release 附件和 `SHA256SUMS`。
- macOS 目前仅临时签名，未经公证；Linux 包依赖系统 GTK 3、WebKitGTK 4.1 和 glibc 2.39+。原生文件选择、剪贴板当前仍以 Windows 为实现平台。
- 新版本通过 GitHub Releases 分发，所有工作区 crate 均已禁用 Cargo 发布。
- 已存在的 tag 不会被移动；本次配置更新不触发发布。新版本先更新版本与锁文件，普通 CI 通过后再推送新 tag。
