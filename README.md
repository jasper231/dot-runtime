# Dot Runtime (DR) · 本地 Agent 状态监控器

[简体中文](#简体中文) | [English](#english) | [下载 / Download v2.0.0](https://github.com/jasper231/dot-runtime/releases/tag/v2.0.0)

## 简体中文

Dot Runtime 是一款轻量、开源、以本地为先的 Rust 桌面状态监控工具，适用于 ChatGPT Dot 和其他获授权的 Agent。它显示 Agent 主动回传的真实任务快照，不负责发现或调度 Agent。DR 是独立的非官方项目，与 OpenAI 无隶属关系。

### 主要功能

- 完整任务面板与轻量贴边监控，一键切换；鼠标悬停自动展开，移开自动收起，双击空白处恢复大屏。
- 主任务使用较大的呼吸绿点，子任务使用较小绿点；展开后完整显示实际执行任务，任务完成后灰点保留三秒，空闲时只留一个静止灰点。
- 中英文界面、深浅主题同步、简洁 DR 应用图标。
- 状态回传仅写入授权本机目录，通过本地只读 HTTP/SSE 展示，无需 API Key、Python 或常驻终端。

### 下载与安装

前往唯一的公开发行版 [Dot Runtime v2.0.0](https://github.com/jasper231/dot-runtime/releases/tag/v2.0.0)，在 Assets 下载对应系统 ZIP 及 SHA256 校验文件。

**macOS（Apple Silicon / ARM64）**

解压后双击 **Dot Runtime.app**。黄色最小化按钮切换至浮窗，Dock 图标恢复大屏，红色关闭按钮退出服务。Mac 本机验收通过；安装包为本地 ad-hoc 签名，**没有 Apple Developer ID 签名或公证**。其他 Mac 可能限制未公证的下载，必要时可自行从源码构建。

```sh
cargo test --locked --all-targets
./packaging/macos.sh
```

**Windows（x64，预览版）**

解压整个 ZIP，双击 **Dot Runtime.exe**。需要系统已安装 [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)，若缺失请单独安装官方 x64 版本。Windows 原生 CI 编译、测试和 ZIP/SHA256 验证均已通过；**实机悬停、任务栏恢复、最小化等桌面交互尚未验收**，未声明 Authenticode 签名。

原生 Windows 构建需 Rust MSVC、Visual Studio 的 C++ 桌面开发工作负载及 Windows SDK：

```powershell
rustup target add x86_64-pc-windows-msvc
./packaging/windows-msvc-env.ps1
cargo test --locked --target x86_64-pc-windows-msvc --all-targets
./packaging/windows.ps1
```

### 连接与真实回传

在 DR 主界面点击「连接我的 Dot」，复制双语接入规则。完整步骤参见 [CONNECT-DESKTOP.md](CONNECT-DESKTOP.md)。桌面版使用 Rust 原生回传器：Mac 为 `dot-runtime-report`，Windows 为 `dot-runtime-report.exe`。只回传经过核验的任务状态，未知模型及环境信息明确标记，不伪造执行状态。

### 隐私与开源协议

MIT 开源协议；本机状态文件和环回地址只在本机使用，不向外网发送秘密、私有文件或原始日志。DR 不绕过模型账户限制，也不直接调度 Agent。旧 Python 版 Release 已撤下，历史源码标签保留。

---

## English

### Dot Runtime (DR) · Rust desktop runtime monitor

A lightweight, local-first, open-source status monitor for ChatGPT Dot and other authorized agents. It receives explicitly reported snapshots rather than controlling or discovering agents. It is independent and unofficial; it is not affiliated with OpenAI.

## What it does

- A complete native dashboard, with a one-click switch to a lightweight screen-edge indicator.
- A native edge panel that expands on hover and collapses when the pointer leaves. Double-click blank space to return to the dashboard.
- The main execution item comes first when running, with a larger breathing green dot. Child execution items contribute smaller dots. The expanded panel displays every actual running task, adapting to the number of tasks; idle is one static grey dot. A verified completion turns grey for three seconds.
- Bilingual Chinese/English interface, theme synchronization and DR lettermark app icon.
- Reports stay on the approved local machine. The loopback read-only HTTP/SSE service validates snapshots; the native reporter publishes them. No API key, Python interpreter or permanent terminal is required for the desktop app.

## macOS (Apple Silicon)

The accepted native ARM64 build starts by double-clicking **Dot Runtime.app**. The app manages its own loopback service. Closing the main dashboard quits it, and the yellow button switches to the edge monitor. Clicking the Dock icon restores the dashboard.

The build is locally ad-hoc signed, not Developer ID signed or notarized. Other Macs may restrict unnotarized downloads. This repository does not recommend bypassing macOS security checks. Build it locally if necessary.

Build locally:
```sh
cargo test --locked --all-targets
./packaging/macos.sh
```

## Windows x64 portable build


The Windows edition shares the Rust core, dashboard and edge monitor with macOS.
When a Windows package is available, extract the entire `Dot-Runtime-Windows-x64.zip`
and double-click **Dot Runtime.exe**; no terminal, Python or browser tab is needed.
Windows requires the system [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
If missing, install the official x64 runtime separately; the package never downloads or installs it.
The reporter and enrollment instructions are included for subsequent real report publishing.

To build on native Windows x64, install Rust MSVC, the Visual Studio **Desktop development with C++** workload and a Windows SDK. Start **Developer PowerShell for VS** (x64) or ordinary PowerShell and run:

```powershell
rustup target add x86_64-pc-windows-msvc
./packaging/windows-msvc-env.ps1
cargo test --locked --target x86_64-pc-windows-msvc --all-targets
./packaging/windows.ps1
```

The script checks for WebView2 and creates the portable ZIP and adjacent SHA256 checksum in
`dist`. GitHub Actions' Windows x64 CI job builds, runs Rust tests, and verifies the ZIP contents
and checksum; its run must pass before the artifact is considered CI-verified. Interactive
hover, taskbar restore, minimization and other actual desktop behavior require separate
native Windows GUI acceptance. No Authenticode signing is claimed.

## Reporting and connection

Open the desktop dashboard and select **Connect my Dot** to copy its bilingual connection rules. Read [CONNECT-DESKTOP.md](CONNECT-DESKTOP.md) for the actual Rust reporter, approved local status destination and example commands. The monitor only displays reported observations. Unknown model/runtime metadata must remain unknown.

## Layout

- `assets/v1.html`: historical V1 dashboard source; desktop connection instructions are replaced at build time.
- `assets/floating.html`: current adaptive edge panel.
- `src/status.rs`: validation and atomic local report publishing.
- `src/server.rs`: read-only loopback HTTP and SSE.
- `src/bin/dot-runtime.rs`: native Tao/Wry shell.
- `packaging/`: platform build scripts and DR icon resources.
- `tests/parity.rs`: protocol, validation, and lifecycle tests.

The historical Python source remains available at the [v1.0.0 tag](https://github.com/jasper231/dot-runtime/tree/v1.0.0), but its old public Release was removed. v2.0.0 is the sole public distribution; the Windows package is a CI-verified preview pending desktop acceptance.

## Privacy and licensing

MIT licensed. Report snapshots are stored in the current user's app-data directory and served only on loopback. The app does not transmit private files, API keys, or logs. It does not directly schedule agents, bypass account limits, or imply any relationship with OpenAI.
