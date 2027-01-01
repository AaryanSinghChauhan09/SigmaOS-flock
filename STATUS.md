# STATUS — SigmaOS-flock

- Port of util-linux 2.41.3 `sys-utils/flock.c` (461 lines) +
  `lib/strutils.c` (`str2num_or_err`/`ul_strtold`) + `lib/timer.c`
  semantics.
- Oracle: system `flock` (util-linux 2.41.3).
- Differential verification: **320 CLI + 45 edge + 15 timeout-boundary
  + ~20 contention/dev-full/argv0 cases — all byte-identical**
  (stdout, stderr, rc, signal), including real lock conflicts across
  both binaries, `POSIXLY_CORRECT`, `/dev/full`, non-UTF8 args,
  argv[0] variants, `SHELL` env variants.
- Tests: 6 integration tests green (incl. real lock contention);
  `cargo clippy -- -D warnings` and `cargo fmt --check` clean.
- Known limits: `-w` uses f64 approximation of 80-bit `strtold`;
  exotic hex-float denormal boundary cases may diverge (verified
  decimal/hex power-of-two edges match).

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `stable`
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
