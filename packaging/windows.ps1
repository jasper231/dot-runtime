# Native Windows x64 portable packaging. Build dependencies: Rust MSVC, Windows SDK.
# WebView2 is checked for availability but is never installed by this script.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    $target = 'x86_64-pc-windows-msvc'
    $arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    if (![System.Runtime.InteropServices.RuntimeInformation]::IsOSPlatform([System.Runtime.InteropServices.OSPlatform]::Windows) -or $arch -ne 'X64') {
        throw "This packaging recipe must run on native Windows x64 (found $arch)."
    }

    & (Join-Path $PSScriptRoot 'windows-msvc-env.ps1')

    # Evergreen runtime may be installed per-user or per-machine in either registry view.
    # Detect by registered product name and version rather than assuming a fixed install directory.
    $clientPaths = @(
        'HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients',
        'HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients',
        'HKCU:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients'
    )
    $runtime = @(
        foreach ($path in $clientPaths) {
            if (Test-Path -LiteralPath $path) {
                Get-ChildItem -LiteralPath $path -ErrorAction SilentlyContinue | ForEach-Object {
                    $entry = Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue
                    if ($null -ne $entry -and
                        $entry.PSObject.Properties['name'] -and
                        $entry.PSObject.Properties['pv'] -and
                        $entry.name -like '*WebView2*Runtime*' -and
                        $entry.pv -and $entry.pv -ne '0.0.0.0') {
                        $entry.pv
                    }
                }
            }
        }
    )
    if ($runtime.Count -eq 0) {
        Write-Warning 'Microsoft Edge WebView2 Evergreen Runtime was not detected. Build can proceed; the packaged app requires this runtime to launch. See README-WINDOWS.txt.'
    } else {
        Write-Host "Detected Microsoft Edge WebView2 Runtime: $($runtime -join ', ')"
    }

    $dest = Join-Path $root 'dist\Dot-Runtime-Windows-x64'
    $zip = Join-Path $root 'dist\Dot-Runtime-Windows-x64.zip'
    $sha = "$zip.sha256"
    foreach ($path in @($dest,$zip,$sha)) {
        if (Test-Path -LiteralPath $path) { throw "Refusing to overwrite $path" }
    }

    & cargo build --release --locked --target $target --bins
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }

    $bin = Join-Path $root "target\$target\release"
    foreach ($required in @('dot-runtime.exe','dot-runtime-report.exe')) {
        if (!(Test-Path -LiteralPath (Join-Path $bin $required) -PathType Leaf)) {
            throw "Missing release binary: $required"
        }
    }
    New-Item -ItemType Directory -Path $dest | Out-Null
    Copy-Item -LiteralPath (Join-Path $bin 'dot-runtime.exe') -Destination (Join-Path $dest 'Dot Runtime.exe')
    Copy-Item -LiteralPath (Join-Path $bin 'dot-runtime-report.exe') -Destination $dest
    foreach ($doc in @('CONNECT-DESKTOP.md','LICENSE')) {
        Copy-Item -LiteralPath (Join-Path $root $doc) -Destination $dest
    }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'README-WINDOWS.txt') -Destination $dest

    # Include exactly one named top-level portable app directory, not build caches or user data.
    Compress-Archive -Path $dest -DestinationPath $zip -CompressionLevel Optimal
    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($zip))" | Set-Content -LiteralPath $sha -Encoding ASCII
    Write-Host "Portable Windows x64: $zip"
    Write-Host "SHA256: $sha"
} finally {
    Pop-Location
}
