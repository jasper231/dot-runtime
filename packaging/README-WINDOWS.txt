Dot Runtime — Windows x64 portable
===================================

1. Extract the entire ZIP to a folder; do not double-click inside the archive.
2. Double-click "Dot Runtime.exe". No terminal, Python or browser tab is needed.
3. If the app cannot open its window, ensure the Microsoft Edge WebView2 Evergreen
   Runtime is installed. Download the official x64 runtime from:
   https://developer.microsoft.com/microsoft-edge/webview2/
   The portable package does not automatically install or download this dependency.
4. For Dot enrollment and actual report publishing, open CONNECT-DESKTOP.md.
   The included dot-runtime-report.exe is the separate command-line reporter;
   you do not need to open it to launch the app.
5. Use the existing main dashboard / edge monitor controls; the app owns a local
   loopback service that ends when the application quits.

Optional ZIP integrity verification in PowerShell:
  Get-FileHash .\Dot-Runtime-Windows-x64.zip -Algorithm SHA256
Compare the hash with the adjacent .zip.sha256 release file.

This is a portable x64 Windows build, not an installer or a registered Windows
service. The app is not represented as Authenticode-signed. Download source and
binaries from the official project release page only.

CI builds and tests source on a Windows runner. Actual pointer hover, taskbar
restore, and full desktop interaction must be verified on native Windows;
a successful headless build/test is not an interactive GUI acceptance test.
