# Dot-source from Windows PowerShell or pwsh. All downloads stay below target.
[CmdletBinding()]
param([switch]$WithLLVM)

& {
    $ErrorActionPreference = 'Stop'
    $root = Split-Path -Parent $PSScriptRoot
    $cache = Join-Path $root 'target'
    $downloads = Join-Path $cache 'downloads'
    $upstream = Join-Path $cache 'upstream'
    New-Item -ItemType Directory -Force -Path $downloads, $upstream | Out-Null

    function Get-LostSdkDownload($url, $path, $hash) {
        if (!(Test-Path -LiteralPath $path)) {
            curl.exe --fail --silent --show-error --location --retry 2 $url -o "$path.part"
            if ($LASTEXITCODE -ne 0) { throw "Download failed for $url" }
            if ((Get-FileHash -LiteralPath "$path.part").Hash -ne $hash) { throw "Checksum failed for $path.part" }
            Move-Item -LiteralPath "$path.part" -Destination $path
        }
        if ((Get-FileHash -LiteralPath $path).Hash -ne $hash) { throw "Checksum failed for $path" }
    }

    function Expand-LostSdkArchive($file, $destination) {
        New-Item -ItemType Directory -Force -Path $destination | Out-Null
        tar.exe -xf $file -C $destination
        if ($LASTEXITCODE -ne 0) { throw "Failed extracting $file" }
    }

    $env:LOSTSDK_ROOT = $root
    $env:RUSTUP_HOME = Join-Path $cache 'rustup'
    $env:CARGO_HOME = Join-Path $cache 'cargo-home'
    $toolchain = '1.100.1-x86_64-pc-windows-gnu'
    $rust = Join-Path $env:RUSTUP_HOME "toolchains\$toolchain"
    $rustup = Join-Path $downloads 'rustup.exe'
    Get-LostSdkDownload 'https://static.rust-lang.org/rustup/archive/1.29.4/x86_64-pc-windows-msvc/rustup-init.exe' $rustup '0dc87b5146cae6cc2f7dd73ba0c44d5937cdbb50b3937d6a5bb3b9a8f303876b'
    if (!(Test-Path "$rust\lib\rustlib\x86_64-unknown-freebsd\lib") -or !(Test-Path "$rust\bin\cargo-clippy.exe")) {
        & $rustup toolchain install $toolchain --profile minimal --component clippy,rustfmt --target x86_64-unknown-freebsd --no-self-update
        if ($LASTEXITCODE -ne 0) { throw 'Rust installation failed' }
    }

    $sdk = Join-Path $downloads 'sdk.zip'
    $env:PS4_HOMEBREW_SDK = Join-Path $upstream 'release\ps4-homebrew-sdk'
    Get-LostSdkDownload 'https://github.com/ps4-homebrew-dev/sdk/releases/download/v0.11/ps4-homebrew-sdk.zip' $sdk 'de2f481e28c2bf100b1809c88848044721651593707b3c13317ffed2b6c4e5de'
    if (!(Test-Path "$env:PS4_HOMEBREW_SDK\target\lib\crt1.o")) {
        Expand-LostSdkArchive $sdk (Join-Path $upstream 'release')
    }

    if ($WithLLVM) {
        $llvm = Join-Path $downloads 'llvm.zip'
        $bin = Join-Path $upstream 'llvm-mingw-20261215-ucrt-x86_64\bin'
        Get-LostSdkDownload 'https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-x86_64.zip' $llvm '3a8a99a53ba23f48e8f9c41214e3170a97aeb1b0b7d9dd2eb4e2c514669a2797'
        if (!(Test-Path "$bin\clang.exe")) { Expand-LostSdkArchive $llvm $upstream }
        $env:PATH = "$bin;$env:PATH"
    }
    $env:PATH = "$rust\bin;$env:CARGO_HOME\bin;$env:PATH"
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = '-C link-self-contained=yes'
}
