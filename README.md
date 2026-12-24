<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/lostsdk-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/lostsdk-light.svg">
  <img alt="LostSDK" src="assets/lostsdk-light.svg" width="340">
</picture>

**Rust Development Kit for Orbis OS**

<sub>BY LOSTFORGE</sub>

![Version](https://img.shields.io/badge/version-0.1.0--alpha-18181b?style=flat-square)
![Rust](https://img.shields.io/badge/language-Rust-18181b?style=flat-square&logo=rust&logoColor=white)
![Target](https://img.shields.io/badge/target-Orbis%20OS-18181b?style=flat-square)
![License](https://img.shields.io/badge/license-MIT-18181b?style=flat-square)

Build native Rust homebrew applications for Orbis OS.

[Getting started](#getting-started) · [API](#api-overview) · [Validation](#validation) · [Contributing](CONTRIBUTING.md) · [License](#license)

</div>

---

LostSDK is an experimental Rust development kit for PlayStation 4 homebrew. It provides a Rust runtime, platform abstractions and a Cargo-based workflow for building unsigned ELF executables against the public PS4 Homebrew SDK.

> [!IMPORTANT]
> LostSDK is in alpha. Windows host tests and cross-link checks have passed according to the project documentation. No physical PS4 model has been validated. Unsigned ELF output is not an installable PKG. Signing, packaging and deployment are outside the current scope.

## Getting started

### Requirements

- Windows with PowerShell.
- Rust toolchain pinned in `rust-toolchain.toml`.
- LLVM and the public PS4 Homebrew SDK v0.11.
- The FreeBSD cross-compilation target configured by the project.

From the repository root:

```powershell
. ./tools/windows.ps1 -WithLLVM
cargo install --locked --path crates/cargo-orbis
cargo orbis doctor
```

Run the host examples and build an Orbis executable:

```powershell
cargo run --locked -p hello
cargo run --locked -p smoke
cargo orbis build hello
cargo orbis verify smoke
```

Build output: `target/orbis/<binary>.elf`.

`doctor` cross-links and inspects a temporary project. `verify` performs two fresh builds, compares their bytes and inspects the ELF output.

### SDK configuration

The project uses PS4 Homebrew SDK v0.11. For a manually configured SDK, set `PS4_HOMEBREW_SDK` to the directory containing `target/lib/crt1.o`.

Expected SDK archive SHA-256:

```text
de2f481e28c2bf100b1809c88848044721651593707b3c13317ffed2b6c4e5de
```

Avoid blanket `cargo clean` operations if you want to retain portable tools stored under `target`.

## Your first application

```powershell
cargo orbis new first-app
Set-Location first-app
cargo run --locked
cargo orbis verify first-app
```

```rust
#![cfg_attr(orbis, no_std, no_main)]

orbis::entry!(run);

fn run() -> i32 {
    i32::from(orbis::rt::debug(c"Hello from LostSDK!\n").is_err())
}
```

For a manually configured application, the following illustrates the relevant `Cargo.toml` settings. Adjust the dependency path to your checkout.

```toml
[dependencies]
orbis = { path = "../LostSDK/crates/orbis" }

[lints.rust]
unexpected_cfgs = { level = "deny", check-cfg = ['cfg(orbis)'] }

[profile.release]
panic = "abort"
opt-level = "s"
lto = "fat"
codegen-units = 1
```

The generator refuses to overwrite existing directories and generates the lockfile offline. Standalone projects use an absolute local LostSDK dependency path; repository examples use the workspace. Use `LOSTSDK_ROOT` or `--lostsdk` to specify the SDK source checkout when needed.

## API overview

| Module | Responsibility |
| :--- | :--- |
| `orbis::rt` | Entry point and runtime diagnostics |
| `orbis::memory` | Memory management |
| `orbis::fs` | Filesystem operations |
| `orbis::net` | Nonblocking IPv4 UDP networking |
| `orbis::thread` | Thread operations |
| `orbis::pad` | Controller input |
| `orbis::gfx` | 1080p double-buffered VideoOut |
| `orbis::audio` | 48 kHz signed 16-bit stereo audio |

Native applications use `core` and `alloc`; native Rust `std` is not currently supported.

### Architecture

```text
Rust application
       |
LostSDK / orbis
       |
Runtime and platform adapters
       |
PS4 Homebrew SDK
       |
Orbis OS
```

### Development status

| Capability | Status |
| :--- | :--- |
| Windows host tests | Passed (reported) |
| Orbis cross-link checks | Passed (reported) |
| Unsigned ELF generation | Supported |
| Device adapters | Experimental; added after the alpha tag |
| Physical PS4 compatibility | Not validated |
| Native Rust standard library | Not supported |
| PKG signing and packaging | Out of scope |

The device adapter documentation below describes post-tag development and should not be interpreted as a guarantee of availability in the `0.1.0-alpha` release.

## Examples

| Example | Purpose |
| :--- | :--- |
| `hello` | Minimal application and debug output |
| `smoke` | Basic runtime smoke tests |
| `controller` | Controller polling |
| `sound` | Stereo audio output |
| `display` | Double-buffered display demo |
| `playground` | Synthetic input, pixels and audio samples |
| `diagnostics` | Repeatable diagnostics and preview generation |

The display adapter uses 16 MiB of direct memory; its demo runs for 180 frames. Audio output uses 256 stereo frames per buffer. Device resources should be closed during teardown.

The smoke example uses an exclusive temporary file. Set `LOSTSDK_SMOKE_FILE` to override its location.

## Emulation

Experimental shadPS4 integration targets v0.21.0 (SDL, Windows). Python 3 and Vulkan support are required for the documented workflow.

```powershell
pwsh -File tools/test-shadps4.ps1
cargo orbis shadps4 playground
cargo orbis shadps4 diagnostics
```

The emulator is stored under `target/shadps4/v0.21.0`. Automated checks run for 120 frames and write results to `target/orbis/shadps4-results.txt`. A diagnostics exit code of `2` indicates pending manual validation.

Generate unsigned ELF files for separate emulator startup:

```powershell
cargo orbis elf diagnostics
cargo orbis elf playground
```

Output directory: `target/orbis/unsigned`.

For interactive testing:

```powershell
shadPS4.exe -i -f false -g <absolute-elf-path>
```

The documented keyboard controls include arrow keys, WASD, IJKL, E/O, N, B, C and Enter. Emulator checks do not establish physical console compatibility.

## Validation

Run the standard host checks from the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

Validate the Orbis examples:

```powershell
foreach ($app in @('hello', 'smoke', 'controller', 'sound', 'display', 'playground', 'diagnostics')) {
    cargo orbis clippy $app
    cargo orbis verify $app
}
pwsh -File tools/check-device-imports.ps1
```

Generate a host diagnostics report and bitmap preview:

```powershell
cargo run --locked -p diagnostics -- --repeat 100 --report target/results.txt --preview target/panel.bmp
cargo orbis verify diagnostics
```

ABI validation uses Clang and C headers. OpenOrbis headers are pinned to commit `0a1aaf9dd4a92695538bdeb09fb056d06dd11725` for ABI reference only; they do not provide the LostSDK runtime.

## Contributing

Issues and contributions are welcome. Include the toolchain version, host OS, reproduction steps and relevant diagnostic output when reporting a problem. Distinguish host, cross-link, emulator and physical hardware results.

## License

LostSDK source code is licensed under the MIT License. See [LICENSE](LICENSE). Upstream SDKs, headers and tools retain their respective licenses.

LostSDK is an independent project and is not affiliated with or endorsed by Sony Interactive Entertainment.

---

<div align="center">

**LostForge** · LostSDK

<sub>Independent development tools.</sub>

</div>


## Community

- [Contribution guidelines](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)
- [Roadmap](ROADMAP.md)
