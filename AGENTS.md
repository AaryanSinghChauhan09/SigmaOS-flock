# AGENTS.md — SigmaOS-flock

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code in `main.rs` (`#![forbid(unsafe_code)]`); libc FFI lives in `lib.rs`.
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- Faithful port of util-linux `flock(1)`; lock backend is `flock(2)`
  or `fcntl(F_OFD_SETLK)` with `--fcntl`.
- `getopt_long("+sexnoFuw:E:hV?")`: `+` = stop at first non-option,
  `?` is a valid option char returning '?' → errtryhelp.
- `-c`/`--command` is a *positional* check on argv[optind+1], not a
  getopt option.
- `SIGEV_SIGNAL` is 0 (not 1) — the sigevent shim must match the
  64-byte glibc `struct sigevent` layout.
- `-w` timeout uses `timer_create(CLOCK_MONOTONIC)` + SIGALRM
  (si_code==SI_TIMER=-2); `-w 0` ≡ `-n`.
- All stdout goes through buffered `stdout_write_bytes` so `/dev/full`
  surfaces `write error` at exit like C stdio.

## Repository Skill

- Read `.agents/skills/sigmaos-flock-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
