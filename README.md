# Dot Runtime (DR) · Rust desktop runtime monitor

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

The historical Python edition remains available at the [v1.0.0 tag](https://github.com/jasper231/dot-runtime/tree/v1.0.0). The current branch does not contain the older Python launcher. The Rust desktop version is intended to supersede V1 after platform validation.

## Privacy and licensing

MIT licensed. Report snapshots are stored in the current user's app-data directory and served only on loopback. The app does not transmit private files, API keys, or logs. It does not directly schedule agents, bypass account limits, or imply any relationship with OpenAI.
