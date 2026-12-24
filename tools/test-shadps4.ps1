#requires -Version 7.0
# Windows SDL v0.21.0. Requires an interactive desktop and a Vulkan device.
[CmdletBinding()]
param(
    [string]$Emulator = "$PSScriptRoot/../target/shadps4/v0.21.0/shadPS4.exe",
    [ValidateRange(1, 300)][int]$TimeoutSeconds = 30
)

$ErrorActionPreference = 'Stop'
$exe = [IO.Path]::GetFullPath($Emulator, $PWD.Path)
$root = Split-Path -Parent $PSScriptRoot
$run = "$root/target/shadps4/run-$([guid]::NewGuid().ToString('N'))"
$summary = "$root/target/orbis/shadps4-results.txt"

function Invoke-LostSdkSmoke([string]$App) {
    $dir = "$run/$App"
    $log = "$dir/out.txt"
    # Portable profile. An empty home directory triggers an interactive migration prompt.
    foreach ($subdir in 'inputs', 'savedata', 'trophy') {
        New-Item -ItemType Directory -Path "$dir/user/home/1000/$subdir" | Out-Null
    }
    @{
        Log = @{ enable = $true; sync = $true; flush_level = 'info' }
        GPU = @{ window_width = 960; window_height = 540 }
        General = @{ discord_rpc_enabled = $false }
        Network = @{ enable_upnp = $false; connected_to_network = $false; enable_device_discovery = $false }
    } | ConvertTo-Json | Set-Content "$dir/user/config.json" -Encoding utf8NoBOM

    $build = cargo run -q --locked -p cargo-orbis -- shadps4 $App --test 2>&1
    $exit = $LASTEXITCODE
    $build | Set-Content "$dir/build.txt"
    if ($exit -ne 0) { throw "Build failed. See $dir/build.txt" }
    $elf = "$root/target/orbis/shadps4-test/$App/$App.elf"
    $hash = (Get-FileHash -LiteralPath $elf).Hash
    $proc = Start-Process -FilePath $exe -WindowStyle Hidden -WorkingDirectory $dir -PassThru `
        -ArgumentList @('-f', 'false', '-i', '-g', ('"' + $elf + '"')) `
        -RedirectStandardOutput $log -RedirectStandardError "$dir/err.txt"
    try {
        # The guest parks after DONE. Close only this emulator window.
        $timer = [Diagnostics.Stopwatch]::StartNew()
        while (!$proc.WaitForExit(200)) {
            if (Select-String -LiteralPath $log -SimpleMatch 'LostSDK SHADPS4 DONE' -Quiet) { break }
            if ($timer.Elapsed.TotalSeconds -ge $TimeoutSeconds) { throw "$App timed out" }
        }
    } finally {
        if (!$proc.HasExited) {
            $proc.Refresh()
            $null = $proc.CloseMainWindow()
            if (!$proc.WaitForExit(4000)) { $proc.Kill(); $proc.WaitForExit(); throw "$App did not shut down" }
        }
        $proc.WaitForExit()
    }
    if ($proc.ExitCode -ne 0) { throw "$App emulator exit $($proc.ExitCode)" }
    $lines = Get-Content -LiteralPath $log
    # HLE logs optional title modules and its pad init stub as errors.
    $known = '/app0/sce_module/(libSceFios2|libc)\.prx( does not exist)?$|scePadInit: \(STUBBED\) called$'
    $errors = $lines -match '<(Error|Critical|Fatal)>' -notmatch $known
    if ($errors) { throw ($errors | Select-Object -First 1) }
    $tty = ($lines -cmatch '\[stdout\] LostSDK ') -creplace '^.*\[stdout\] LostSDK ', ''
    $tag = $App.ToUpperInvariant()
    $checks = @('PAD OPEN OK', 'VIDEO OPEN OK', 'AUDIO OPEN OK', 'PAD READ OK connected=true',
        'PRESENT OK', 'AUDIO CLOSE OK', 'VIDEO CLOSE OK', 'PAD CLOSE OK')
    $code = '000'
    if ($App -eq 'playground') {
        $checks += 'limit=120 synthetic=true', 'AUDIO WRITE OK source=synthetic', 'EXIT code=0 frames=120'
    } else {
        $code = '002'
        $checks += 'limit=120 shadps4_test=true', 'AUDIO WRITE OK', 'EXIT code=2 frames=120 tones=1',
            'REPORT OK "/temp/lostsdk-report-00.txt"'
        $report = Get-Content "$dir/user/temp/lostsdk-report-00.txt"
        if ($report -cnotcontains 'automatic=8/8 test_flags=2' -or
            !($report -cmatch ' / SHADPS4 / rounds=1$') -or ($report -cmatch '^PASS +').Count -ne 8) {
            throw 'Unexpected probe results'
        }
        foreach ($check in 'VIDEO', 'STEREO', 'CONTROLLER') {
            if (!($report -cmatch "^PENDING +$check$")) { throw "$check must await manual confirmation" }
        }
    }
    foreach ($check in $checks) {
        if ($tty -cnotcontains "$tag $check") { throw "Missing $tag $check" }
    }
    if ($tty -cnotcontains "SHADPS4 DONE code=$code") { throw "$App guest exit mismatch" }
    "$App SHA256 $hash" | Add-Content $summary
    $tty -cmatch ' EXIT |^SHADPS4 DONE' | Add-Content $summary
    if ($App -eq 'diagnostics') { $report | Add-Content $summary }
    Write-Host "$App passed. Emulator exit 0, guest $code."
}

Push-Location $root
try {
    New-Item -ItemType Directory -Force -Path 'target/orbis' | Out-Null
    "Run $(Split-Path -Leaf $run)" | Set-Content $summary
    if ((Get-FileHash -LiteralPath $exe).Hash -ne 'A2ED2E18EC5998D23B72A627815F42575C6CB40402E61B2BE4641C3A638A4324') {
        throw 'Expected the official shadPS4 v0.21.0 Windows SDL executable'
    }
    if ($env:LOSTSDK_SMOKE_FILE -or $env:LOSTSDK_REPORT_FILE) { throw 'Unset LostSDK file overrides first' }
    . "$PSScriptRoot/windows.ps1" -WithLLVM
    Write-Host "Logs in $run"
    Invoke-LostSdkSmoke playground
    Invoke-LostSdkSmoke diagnostics
    'PASS shadPS4 v0.21.0. Hardware unverified.' | Add-Content $summary
} catch {
    'FAIL' | Add-Content $summary
    throw
} finally {
    Pop-Location
}
