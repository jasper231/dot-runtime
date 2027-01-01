# Set up the installed Microsoft Visual Studio x64 developer environment.
# Does not download or install anything, or persist a global environment change.
$ErrorActionPreference = 'Stop'

if (!(Get-Command rc.exe -ErrorAction SilentlyContinue) -or
    !(Get-Command cl.exe -ErrorAction SilentlyContinue) -or
    !(Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (!(Test-Path -LiteralPath $vswhere -PathType Leaf)) {
        throw 'Visual Studio Build Tools not found. Install the Desktop development with C++ workload and Windows SDK.'
    }
    $vsRoot = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($LASTEXITCODE -ne 0 -or !$vsRoot) {
        throw 'No Visual Studio installation with x64 MSVC tools was found.'
    }
    $devCmd = Join-Path ($vsRoot | Select-Object -First 1) 'Common7\Tools\VsDevCmd.bat'
    if (!(Test-Path -LiteralPath $devCmd -PathType Leaf)) {
        throw "Missing Visual Studio developer environment script: $devCmd"
    }

    # Import the environment for this PowerShell process only. No env contents are logged.
    $command = 'call "' + $devCmd + '" -no_logo -arch=x64 -host_arch=x64 >nul && set'
    $vars = & $env:ComSpec /d /c $command
    if ($LASTEXITCODE -ne 0) { throw 'Visual Studio developer environment initialization failed.' }
    foreach ($line in $vars) {
        if ($line -match '^([^=]+)=(.*)$') {
            [Environment]::SetEnvironmentVariable($Matches[1], $Matches[2], 'Process')
        }
    }
}
foreach ($tool in @('rc.exe','cl.exe','link.exe')) {
    $resolved = Get-Command $tool -CommandType Application -ErrorAction Stop
    Write-Host "MSVC tool ready: $($resolved.Source)"
}
