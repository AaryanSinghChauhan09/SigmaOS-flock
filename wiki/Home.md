# SigmaOS-flock

flock — manage file locks from shell scripts (util-linux port)

**Status:** stable · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-flock`
- **Depends on:** none declared

## Overview

`flock` — manage file locks from shell scripts. Faithful Rust port of
the util-linux `flock(1)` tool, verified byte-identical against the
system util-linux 2.41.3 oracle (stdout, stderr, and exit codes).

## Features

- `flock [options] <file>|<directory> <command> [<argument>...]` —
  run a command under a lock (fork+exec or `-c` shell string)
- `flock [options] <file descriptor number>` — lock an existing fd
- `-s/--shared`, `-x/--exclusive` (plus undocumented `-e` alias),
  `-u/--unlock`, `-n/--nonblock`, `-w/--timeout <secs>`,
  `-E/--conflict-exit-code <number>`, `-o/--close`,
  `-c/--command`, `-F/--no-fork`, `--fcntl` (OFD locks via
  `fcntl(F_OFD_SETLK)`), `--verbose`
- `timer_create(CLOCK_MONOTONIC, SIGEV_SIGNAL/SIGALRM)` timeout with
  repeating interval, EINTR lock-retry loop, NFSv4 EIO/EBADF reopen
  fallback, `waitpid` status decoding (exit code / signal+128)
- `strtod`-based `strtotimeval_or_err` with 80-bit long-double range
  emulation (overflow→EINVAL timer path, subnormal→ERANGE, `-w 0` ≡ `-n`)
- Permuting-blocked `getopt_long("+sexnoFuw:E:hV?")` replica: `+` stops
  at first non-option, `?` is a valid option char, unique-prefix long
  option abbreviation with ambiguity lists, `POSIXLY_CORRECT` support

## Usage

```sh
sigmaos-flock /tmp/lockfile -c 'make all'
sigmaos-flock -n -E 42 /tmp/lockfile true
sigmaos-flock -w 10 /tmp/lockfile ./worker
```

## License

GPL-3.0-or-later

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-flock)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
