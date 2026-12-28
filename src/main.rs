// SPDX-License-Identifier: GPL-3.0-or-later
//! `flock` — manage file locks from shell scripts.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/flock.c`.

#![forbid(unsafe_code)]

use sigmaos_flock as fl;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<Vec<u8>> = OnceLock::new();
static PROG: OnceLock<Vec<u8>> = OnceLock::new();

fn argv0_raw() -> &'static [u8] {
    ARGV0.get().map(Vec::as_slice).unwrap_or(b"flock")
}
fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"flock")
}

const USAGE: &str = "\nUsage:\n flock [options] <file>|<directory> <command> [<argument>...]\n flock [options] <file>|<directory> -c <command>\n flock [options] <file descriptor number>\n\nManage file locks from shell scripts.\n\nOptions:\n -s, --shared             get a shared lock\n -x, --exclusive          get an exclusive lock (default)\n -u, --unlock             remove a lock\n -n, --nonblock           fail rather than wait\n -w, --timeout <secs>     wait for a limited amount of time\n -E, --conflict-exit-code <number>  exit code after conflict or timeout\n -o, --close              close file descriptor before running command\n -c, --command <command>  run a single command string through the shell\n -F, --no-fork            execute command without forking\n     --fcntl              use fcntl(F_OFD_SETLK) rather than flock()\n     --verbose            increase verbosity\n\n -h, --help               display this help\n -V, --version            display version\n\nFor more details see flock(1).\n";

const VERSION: &str = "flock from util-linux 2.41.3\n";

fn usage() -> ! {
    // USAGE_HEADER("\nUsage:\n") + prog-invocation lines + body.
    let mut b = Vec::new();
    b.extend_from_slice(b"\nUsage:\n ");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" [options] <file>|<directory> <command> [<argument>...]\n ");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" [options] <file>|<directory> -c <command>\n ");
    b.extend_from_slice(prog());
    b.extend_from_slice(
        b" [options] <file descriptor number>\n\nManage file locks from shell scripts.\n\nOptions:\n -s, --shared             get a shared lock\n -x, --exclusive          get an exclusive lock (default)\n -u, --unlock             remove a lock\n -n, --nonblock           fail rather than wait\n -w, --timeout <secs>     wait for a limited amount of time\n -E, --conflict-exit-code <number>  exit code after conflict or timeout\n -o, --close              close file descriptor before running command\n -c, --command <command>  run a single command string through the shell\n -F, --no-fork            execute command without forking\n     --fcntl              use fcntl(F_OFD_SETLK) rather than flock()\n     --verbose            increase verbosity\n\n -h, --help               display this help\n -V, --version            display version\n\nFor more details see flock(1).\n",
    );
    let _ = USAGE;
    fl::stdout_write_bytes(&b);
    fl::close_stdout_or_exit(0);
}

fn version() -> ! {
    fl::stdout_write(VERSION);
    fl::close_stdout_or_exit(0);
}

/// getopt diagnostic: `<argv0>: <msg>` + Try-line, exit `code`.
fn gopt_err(code: i32, msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(argv0_raw().len() + msg.len() + 3);
    b.extend_from_slice(argv0_raw());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    fl::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    fl::stderr_write_bytes(&t);
    exit(code);
}

/// Invalid short option — glibc prints `<argv0>: invalid option -- 'x'`
/// then getopt returns '?' → errtryhelp.
fn invalid_short(c: u8) -> ! {
    let mut b = argv0_raw().to_vec();
    b.extend_from_slice(b": invalid option -- '");
    b.push(c);
    b.extend_from_slice(b"'\n");
    fl::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    fl::stderr_write_bytes(&t);
    exit(fl::EX_USAGE);
}

/// Long option table in declaration order: (name, val, has_arg).
/// val: option char, or 256+ for long-only options.
const OPT_VERBOSE: u16 = 256;
const OPT_FCNTL: u16 = 257;

const LONGOPTS: &[(&str, u16, bool)] = &[
    ("shared", b's' as u16, false),
    ("exclusive", b'x' as u16, false),
    ("unlock", b'u' as u16, false),
    ("nonblocking", b'n' as u16, false),
    ("nb", b'n' as u16, false),
    ("timeout", b'w' as u16, true),
    ("wait", b'w' as u16, true),
    ("conflict-exit-code", b'E' as u16, true),
    ("close", b'o' as u16, false),
    ("no-fork", b'F' as u16, false),
    ("verbose", OPT_VERBOSE, false),
    ("fcntl", OPT_FCNTL, false),
    ("help", b'h' as u16, false),
    ("version", b'V' as u16, false),
];

#[derive(Default)]
struct Params {
    lock_type: i32,
    block: i32,
    have_timeout: bool,
    timeout: (i64, i64),
    conflict_exit_code: i32,
    do_close: bool,
    no_fork: bool,
    verbose: bool,
    api: i32,
    operands: Vec<Vec<u8>>,
}

/// getopt_long("+sexnoFuw:E:hV?") — leading '+' = POSIX stop-at-first-
/// non-option; '?' is a valid option char that returns '?' → errtryhelp.
fn getopt(args: &[Vec<u8>], p: &mut Params) {
    let mut i = 0usize;
    let mut boundary = false;
    while i < args.len() {
        let a = &args[i];
        if boundary {
            p.operands.push(a.clone());
            i += 1;
            continue;
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            // '+' mode: first non-option ends option processing.
            p.operands.extend_from_slice(&args[i..]);
            break;
        }
        if b[1] == b'-' {
            // ---- long option ----
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(pp) => (&body[..pp], Some(&body[pp + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                let mut m = Vec::with_capacity(b.len() + 22);
                m.extend_from_slice(b"unrecognized option '");
                m.extend_from_slice(b);
                m.push(b'\'');
                gopt_err(fl::EX_USAGE, &m);
            } else {
                let mut m = Vec::with_capacity(b.len() + 60);
                m.extend_from_slice(b"option '");
                m.extend_from_slice(b);
                m.extend_from_slice(b"' is ambiguous; possibilities:");
                for c in &cands {
                    m.extend_from_slice(b" '--");
                    m.extend_from_slice(c.as_bytes());
                    m.push(b'\'');
                }
                gopt_err(fl::EX_USAGE, &m);
            };
            let (_, val, req) = *LONGOPTS.iter().find(|(l, _, _)| *l == chosen).unwrap();
            let mut arg: Option<Vec<u8>> = None;
            if let Some(v) = attached {
                if !req {
                    let mut m = Vec::with_capacity(chosen.len() + 40);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' doesn't allow an argument");
                    gopt_err(fl::EX_USAGE, &m);
                }
                arg = Some(v.to_vec());
            } else if req {
                i += 1;
                if i >= args.len() {
                    let mut m = Vec::with_capacity(chosen.len() + 30);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' requires an argument");
                    gopt_err(fl::EX_USAGE, &m);
                }
                arg = Some(args[i].clone());
            }
            apply(p, val, arg.as_deref());
            i += 1;
            continue;
        }
        // ---- short cluster: optstring "+sexnoFuw:E:hV?" ----
        let mut j = 1usize;
        while j < b.len() {
            let c = b[j];
            let (val, req) = match c {
                b's' | b'x' | b'e' | b'u' | b'o' | b'F' | b'n' | b'h' | b'V' | b'?' => {
                    (c as u16, false)
                }
                b'w' | b'E' => (c as u16, true),
                _ => invalid_short(c),
            };
            let arg: Option<Vec<u8>> = if req {
                if j + 1 < b.len() {
                    Some(b[j + 1..].to_vec())
                } else {
                    i += 1;
                    if i >= args.len() {
                        let mut m = Vec::with_capacity(40);
                        m.extend_from_slice(b"option requires an argument -- '");
                        m.push(c);
                        m.push(b'\'');
                        gopt_err(fl::EX_USAGE, &m);
                    }
                    Some(args[i].clone())
                }
            } else {
                None
            };
            apply(p, val, arg.as_deref());
            if req {
                j = b.len();
            }
            j += 1;
        }
        i += 1;
    }
}

fn apply(p: &mut Params, val: u16, arg: Option<&[u8]>) {
    match val {
        v if v == b's' as u16 => p.lock_type = fl::LOCK_SH,
        v if v == b'x' as u16 || v == b'e' as u16 => p.lock_type = fl::LOCK_EX,
        v if v == b'u' as u16 => p.lock_type = fl::LOCK_UN,
        v if v == b'o' as u16 => p.do_close = true,
        v if v == b'F' as u16 => p.no_fork = true,
        v if v == b'n' as u16 => p.block |= fl::LOCK_NB,
        v if v == b'w' as u16 => {
            p.have_timeout = true;
            p.timeout = fl::strtotimeval_or_err(arg.unwrap_or(b""), b"invalid timeout value");
        }
        v if v == b'E' as u16 => {
            p.conflict_exit_code = fl::strtos32_or_err(arg.unwrap_or(b""), b"invalid exit code");
            if p.conflict_exit_code < 0 || p.conflict_exit_code > 255 {
                fl::errx_b(fl::EX_USAGE, b"exit code out of range (expected 0 to 255)");
            }
        }
        v if v == OPT_FCNTL => p.api = fl::API_FCNTL_OFD,
        v if v == OPT_VERBOSE => p.verbose = true,
        v if v == b'h' as u16 => usage(),
        v if v == b'V' as u16 => version(),
        // '?' and any other getopt return → errtryhelp(EX_USAGE)
        _ => {
            fl::tryhelp_exit(fl::EX_USAGE);
        }
    }
}

fn basename(a0: &[u8]) -> Vec<u8> {
    match a0.iter().rposition(|&c| c == b'/') {
        Some(i) => a0[i + 1..].to_vec(),
        None => a0.to_vec(),
    }
}

fn main() {
    let raw0: Vec<u8> = env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"flock".to_vec());
    let _ = ARGV0.set(raw0);
    let _ = PROG.set(basename(argv0_raw()));
    fl::set_prog(prog());
    fl::init();

    let raw_args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();

    // argc < 2 → "not enough arguments" + Try-line, exit EX_USAGE.
    if raw_args.is_empty() {
        fl::warnx("not enough arguments");
        fl::tryhelp_exit(fl::EX_USAGE);
    }

    let mut p = Params {
        lock_type: fl::LOCK_EX,
        block: 0,
        have_timeout: false,
        timeout: (0, 0),
        conflict_exit_code: 1,
        do_close: false,
        no_fork: false,
        verbose: false,
        api: fl::API_FLOCK,
        operands: Vec::new(),
    };
    getopt(&raw_args, &mut p);

    let status = fl::execute(&fl::ExecOpts {
        lock_type: p.lock_type,
        block: p.block,
        have_timeout: p.have_timeout,
        timeout: p.timeout,
        conflict_exit_code: p.conflict_exit_code,
        do_close: p.do_close,
        no_fork: p.no_fork,
        verbose: p.verbose,
        api: p.api,
        operands: &p.operands,
    });
    fl::close_stdout_or_exit(status);
}
