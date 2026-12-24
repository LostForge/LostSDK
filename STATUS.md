# LostSDK · device adapters after v0.1.0-alpha

- Selected ps4-homebrew-dev/sdk v0.11 and Rust 1.100.1. Matched LLVM data layouts.
- Windows MSVC lacks a linker and system libraries. Use tools/windows.ps1 for the tested GNU setup.
- Passed 47 Windows host tests, both C ABI probes, rustfmt, rustdoc and host/native Clippy.
- All seven examples reproduced across two clean builds. Checked device imports.
- Reinstall cargo-orbis from this checkout. cargo orbis doctor checked a generated
  ELF and reported missing SDK dependencies in a negative test.
- CI configured. Remote runners and Unix allocator test have not been exercised locally.
- Added initial-user pad polling. Public C layout checks, mocked lifecycle, native Clippy,
  six SDK imports and two identical controller ELFs passed.
- FAT, Slim and Pro remain unverified. No authorized console is available.
- AudioOut lifecycle and PCM tests passed. Confirmed SDK loader symbols and four export
  names in reproducible sound ELFs. Module availability and playback require hardware.
- Display demo linked twice. Mocked pending flips, delayed completion, mapping and
  teardown failures passed. No on-device presentation or timing evidence.
- cargo orbis new passed standalone and workspace creation checks, including a
  path with spaces, overwrite refusal and two identical standalone ELFs.
- Playground combines controller, video and stereo output. Clipped bitmap text and
  sprite blending passed host tests. The replay and two matching playground ELFs passed.
- Diagnostics passed 100 rounds of eight host probes. Windows marks all three
  devices untested. The Orbis app asks for confirmation and records input ranges.
- Extracted Windows kit passed 100 rounds. Preview and report matched the direct
  run. Existing scratch and output files survived collision tests.
- Added separate reproducible unsigned Orbis and shadPS4 ELF exports. No PKG or
  authorized signing channel. The native SDK CRT fails under shadPS4.
- Windows SDL shadPS4 0.21.0, RX 6500 XT. Both apps completed 120 frames.
  Playground guest 0. Diagnostics 8/8, guest 2 for pending manual checks.
  Verified the diagnostic color bars visually. scePadInit is a stub.
- Next, check short key events, stereo separation and HARDWARE.md on an authorized console.
