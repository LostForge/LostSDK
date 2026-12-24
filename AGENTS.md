# LostSDK engineering rules

- Read STATUS.md before resuming. Update it after each milestone and commit tested increments.
- Maintain ROADMAP.md and ABI.md. Keep this file under 100 lines.
- Write first-party logic in Rust. Prefer core and alloc. Justify new dependencies.
- Keep unsafe code and C layouts in orbis-sys. State invariants on each unsafe block.
- Verify symbols, calling conventions and layouts against pinned public headers and stubs.
- Never mix runtimes. Exclude proprietary SDKs, bypasses, signing and packaging tools.
- Prioritize working, small Jaguar builds and explicit failure paths. No silent mock fallback.
- Separate host tests, ELF checks and on-device evidence. No unverified model claims.
- Run cargo fmt, cargo clippy with warnings denied, cargo test and clean cross-build comparison.
- Search symbols first. Read targeted ranges, filter logs and keep reports short.
