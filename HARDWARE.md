# Hardware validation

| PS4 model | Hardware status | Evidence |
| --- | --- | --- |
| FAT | Untested | None |
| Slim | Untested | None |
| Pro | Untested | None |

A cross-linked ELF establishes no device compatibility. Use only an authorized
homebrew environment that can run the application through its supported workflow.
If that environment is unavailable, leave the corresponding result untested.

## Run separately on each model

- [ ] Record CUH model, firmware, environment version, date, commit, Rust version,
      SDK ZIP hash and the SHA-256 of each exact ELF. Retain debug logs.
- [ ] Choose a new file in an app-owned writable directory. Set LOSTSDK_SMOKE_FILE
      before building. Confirm local networking is initialized.
- [ ] Run the README validation commands. Review imports and segment alignment
      against ABI.md. Record the scratch path used in the build.
- [ ] Launch hello. Capture the greeting and zero exit code. Check repeat launch
      and exit without hanging, crashing or leaving a process behind.
- [ ] Launch smoke. Require heap ok, file ok, UDP ok and zero exit. Verify the
      scratch file is absent afterward. Record any returned failure bits
      (1 allocation, 2 file round trip, 4 loopback).
- [ ] Repeat with a preexisting disposable scratch file. Expect file failure
      with bit 2 set. Verify its contents remain unchanged.
- [ ] Repeat 100 launches. Record peak memory, any growth, descriptor leaks,
      latency and failures. Test low-memory and unavailable-network behavior
      separately if supported by the environment.
- [ ] Attach the logs and results for that configuration. Keep issues open for
      missing tests. Do not extrapolate between models or firmware versions.

## Native device checks per model

All three checks are pending. Retain the exact ELF hashes and failure codes.

- [ ] Run [diagnostics](examples/diagnostics/README.md). Confirm color order,
      movement and stereo routing manually. Exercise both sticks, both triggers
      and the four D-pad directions. Save the report and return code. Repeat
      with an unconfirmed test to verify pending results.
- [ ] Run playground. Compare perceived stereo position, pitch and cursor
      movement. Check simultaneous input, presentation, sound and exit.

- [ ] Run controller with the initial user signed in. Hold Cross for several
      polls and expect one press. Release and press again. Disconnect and
      reconnect, then exit with Options. The polling loop ends after roughly
      ten seconds. Exit codes 1–4 indicate open, poll, sleep or close failure.
      Check stick extremes, triggers and timestamps in a diagnostic build.
- [ ] Run display. Verify red, green, blue and white bars from left to right
      with a black marker moving across 180 frames. Check row pitch, tearing,
      frame pacing, stuck flips and clean shutdown. Exit codes 1–4 indicate
      open, back-buffer access, presentation or close failure.
- [ ] Run sound at low playback volume. Verify a 500 Hz tone for 256 ms on
      the left followed by 256 ms on the right. Check for underruns and
      truncated tails. Exit codes 1–3 indicate open, write or close failure.
- [ ] Repeat after suspend and resume. Confirm handle reuse and memory
      recovery across repeated opens and closes. Record failures separately
      for each device, model and firmware.
