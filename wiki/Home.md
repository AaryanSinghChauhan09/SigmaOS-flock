# SigmaOS-flock

`flock` — manage file locks from shell scripts. Faithful Rust port of
the util-linux `flock(1)` tool (util-linux 2.41.3 `sys-utils/flock.c`
plus the `lib/strutils.c`/`lib/timer.c` semantics it depends on),
verified byte-identical against the system util-linux oracle — stdout,
stderr, and exit codes.

## Usage

```sh
sigmaos-flock /tmp/lockfile -c 'make all'
sigmaos-flock -n -E 42 /tmp/lockfile true
sigmaos-flock -w 10 /tmp/lockfile ./worker
sigmaos-flock 9                 # lock an already-open fd
```

Two forms: `flock [options] <file>|<directory> <command> [args...]`
(fork+exec or `-c` shell string), and `flock [options] <fd>` to lock an
existing file descriptor.

## Options

| Option | Effect |
| --- | --- |
| `-s`, `--shared` | Shared lock |
| `-x`, `--exclusive` | Exclusive lock (default; `-e` alias) |
| `-u`, `--unlock` | Drop the lock |
| `-n`, `--nonblock` | Fail instead of waiting |
| `-w`, `--timeout <secs>` | Wait up to N seconds (`strtod`-parsed) |
| `-E`, `--conflict-exit-code <n>` | Exit code on lock conflict |
| `-o`, `--close` | Close the file before running the command |
| `-c` | Command string operand (`argv[optind+1]`, run via `sh -c`) |
| `-F`, `--no-fork` | Exec without forking |
| `--fcntl` | Use OFD locks via `fcntl(F_OFD_SETLK)` |
| `--verbose` | Diagnostic output |

## Fidelity notes

- `timer_create(CLOCK_MONOTONIC, SIGEV_SIGNAL/SIGALRM)` timeout with
  repeating interval and EINTR lock-retry loop.
- NFSv4 EIO/EBADF reopen fallback; `waitpid` status decoding
  (exit code / signal+128).
- `strtod`-based timeout parsing with 80-bit long-double range
  emulation: overflow → EINVAL timer path, subnormal → ERANGE,
  `-w 0` ≡ `-n`.
- Permuting-blocked `getopt_long("+sexnoFuw:E:hV?")`: `+` stops at the
  first non-option, `?` is a valid option char, unique-prefix long-option
  abbreviation with ambiguity lists, `POSIXLY_CORRECT` support.

## Verification

- 320 CLI + 45 edge + 15 timeout-boundary + ~20 contention/dev-full/argv0
  cases — all byte-identical (stdout, stderr, rc, signal), including
  real lock conflicts against the C oracle.
- `cargo test`: 6 integration tests green; clippy `-D warnings` and
  `cargo fmt --check` clean.

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-flock)
- [Component registry page](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Component-SigmaOS-flock)
- License: GPL-3.0-or-later
