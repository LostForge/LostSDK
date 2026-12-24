# Contributing to LostSDK

LostSDK is an alpha Rust SDK for Orbis OS maintained by LostForge. Host and emulator tests do not establish physical console compatibility.

## Getting started

Fork the repository and create a focused branch. On Windows, from the repository root:

```powershell
. ./tools/windows.ps1 -WithLLVM
cargo install --locked --path crates/cargo-orbis
cargo orbis doctor
```

## Development

- Use the pinned Rust toolchain and public SDK.
- Preserve native `no_std` compatibility.
- Document safety invariants for unsafe Rust and FFI; validate ABI layouts against public headers.
- Add regression tests and document public APIs.
- Discuss breaking changes before implementation.

## Validation

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo orbis verify hello
cargo orbis verify smoke
```

Follow the README, ABI.md and HARDWARE.md for device-specific validation. Distinguish host, emulator and physical hardware results. Report untested checks explicitly.

## Pull requests

Describe the problem, approach, compatibility impact and test results. Include sanitized logs and reproduction steps for bugs. Keep commits focused and descriptive.

## Security and licensing

Report vulnerabilities privately to maintainers. Contributions must be compatible with the MIT license. Respect upstream licenses; do not submit proprietary SDK files, secrets or console binaries. Keep discussions respectful and constructive.
