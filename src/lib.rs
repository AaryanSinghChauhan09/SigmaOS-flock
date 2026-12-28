// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-chmem engine — faithful port of util-linux 2.41.3
//! `sys-utils/chmem.c` (460 lines) + lib/strutils.c + lib/strv.c semantics.
//!
//! `unsafe` is used for the libc calls — no safe-std equivalent exists.

#![warn(missing_docs)]

use std::ffi::CStr;
use std::sync::OnceLock;

static PROG: OnceLock<Vec<u8>> = OnceLock::new();

/// Set the program name used in diagnostics (raw argv bytes).
pub fn set_prog(name: &[u8]) {
    let _ = PROG.set(name.to_vec());
}

fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"chmem")
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a string to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    warnx_b(msg.as_bytes());
}

/// `warnx` on raw bytes — C `%s` writes bytes verbatim.
pub fn warnx_b(msg: &[u8]) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn`: `<prog>: <msg>: <strerror(errno)>` with the given errno.
pub fn warn_errno(msg: &str, errno: i32) {
    warn_errno_b(msg.as_bytes(), errno);
}

/// `warn` on raw bytes.
pub fn warn_errno_b(msg: &[u8], errno: i32) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn` reading the current errno — call immediately after the
/// failing libc call, before any formatting can clobber it.
pub fn warn_now(msg: &str) {
    warn_now_b(msg.as_bytes());
}

/// `warn_now` on raw bytes.
pub fn warn_now_b(msg: &[u8]) {
    warn_errno_b(msg, errno_now());
}

/// `errx`: `<prog>: <msg>` then exit `code`.
pub fn errx(code: i32, msg: &str) -> ! {
    errx_b(code, msg.as_bytes())
}

/// `errx` on raw bytes.
pub fn errx_b(code: i32, msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    err_errno_b(code, msg.as_bytes(), errno)
}

/// `err` on raw bytes.
pub fn err_errno_b(code: i32, msg: &[u8], errno: i32) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// Bare `Try 'prog --help' ...` line then exit `code`.
pub fn tryhelp_exit(code: i32) -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"Try '");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" --help' for more information.\n");
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `errtryhelp`: diagnostic + Try-line then exit `code`.
pub fn errtryhelp(code: i32, msg: &str) -> ! {
    warnx(msg);
    tryhelp_exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    String::from_utf8_lossy(&errno_str_b(e)).into_owned()
}

/// `strerror(3)` raw bytes.
pub fn errno_str_b(e: i32) -> Vec<u8> {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            Vec::new()
        } else {
            CStr::from_ptr(p).to_bytes().to_vec()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    // C's flush_standard_stream zeroes errno first: a pre-set ferror
    // flag returns EOF with errno == 0 → bare "write error".
    unsafe {
        *libc::__errno_location() = 0;
        if libc::ferror(stdout) != 0 {
            return Err(0);
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            let mut b = Vec::new();
            b.extend_from_slice(prog());
            b.extend_from_slice(b": write error\n");
            stderr_write_bytes(&b);
        } else {
            let mut m = Vec::new();
            m.extend_from_slice(b"write error");
            err_errno_b(1, &m, e);
        }
        // C: _exit(CLOSE_EXIT_CODE) — write error always exits 1.
        std::process::exit(1);
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

// ---------------------------------------------------------------------------
// flock(1) engine — faithful port of util-linux 2.41.3 `sys-utils/flock.c`.
// ---------------------------------------------------------------------------

/// sysexits.h codes used by flock.
pub const EX_USAGE: i32 = 64;
/// sysexits/flock constant.
pub const EX_DATAERR: i32 = 65;
/// sysexits/flock constant.
pub const EX_NOINPUT: i32 = 66;
/// sysexits/flock constant.
pub const EX_UNAVAILABLE: i32 = 69;
/// sysexits/flock constant.
pub const EX_OSERR: i32 = 71;
/// sysexits/flock constant.
pub const EX_CANTCREAT: i32 = 73;

/// flock(2) operation codes.
pub const LOCK_SH: i32 = 1;
/// sysexits/flock constant.
pub const LOCK_EX: i32 = 2;
/// sysexits/flock constant.
pub const LOCK_NB: i32 = 4;
/// sysexits/flock constant.
pub const LOCK_UN: i32 = 8;

/// API selectors.
/// sysexits/flock constant.
pub const API_FLOCK: i32 = 0;
/// sysexits/flock constant.
pub const API_FCNTL_OFD: i32 = 1;

/// `F_OFD_SETLK` / `F_OFD_SETLKW` (linux/fcntl.h).
const F_OFD_SETLK: i32 = 37;
const F_OFD_SETLKW: i32 = 38;
const F_RDLCK: i16 = 0;
const F_WRLCK: i16 = 1;
const F_UNLCK: i16 = 2;

fn cstr(s: &[u8]) -> std::ffi::CString {
    std::ffi::CString::new(s).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// strutils.c ports
// ---------------------------------------------------------------------------

/// `ul_strtos64(str, 10)` — Ok(num) or Err(errno).
fn ul_strtos64(s: &[u8]) -> Result<i64, i32> {
    if s.is_empty() {
        return Err(libc::EINVAL);
    }
    let c = cstr(s);
    let mut end: *mut libc::c_char = std::ptr::null_mut();
    let num = unsafe {
        *libc::__errno_location() = 0;
        libc::strtoll(c.as_ptr(), &mut end, 10)
    };
    let e = errno_now();
    if e != 0 {
        return Err(e);
    }
    let start = c.as_ptr() as usize;
    let endp = end as usize;
    if endp == start || unsafe { *end } != 0 {
        return Err(libc::EINVAL);
    }
    Ok(num)
}

/// `str2num_or_err(str, 10, errmesg, INT32_MIN, INT32_MAX)` (strtos32_or_err).
pub fn strtos32_or_err(s: &[u8], errmesg: &[u8]) -> i32 {
    let rc = ul_strtos64(s);
    let num = match rc {
        Ok(n) => {
            if n < i64::from(i32::MIN) || n > i64::from(i32::MAX) {
                Err(libc::ERANGE)
            } else {
                Ok(n)
            }
        }
        Err(e) => Err(e),
    };
    match num {
        Ok(n) => n as i32,
        Err(e) => {
            let mut m = errmesg.to_vec();
            m.extend_from_slice(b": '");
            m.extend_from_slice(s);
            m.push(b'\'');
            if e == libc::ERANGE {
                err_errno_b(EX_USAGE, &m, e);
            }
            errx_b(EX_USAGE, &m);
        }
    }
}

/// Rough decimal magnitude of a numeric literal already validated by
/// strtod — returns (exponent_of_leading_digit, mantissa in [1,10)).
/// Used to decide whether a value that overflowed f64 could still be
/// finite in 80-bit long double (max ~1.19e4932).
fn dec_magnitude(s: &[u8]) -> Option<(i32, f64)> {
    let t = std::str::from_utf8(s).ok()?;
    let t = t.trim_start();
    let t = t.strip_prefix(['+', '-']).unwrap_or(t);
    if t.starts_with("0x") || t.starts_with("0X") || t.contains(['i', 'n', 'a', 'N']) {
        return None; // hex / inf / nan handled elsewhere
    }
    let (mant, exp) = match t.find(['e', 'E']) {
        Some(i) => (&t[..i], t[i + 1..].parse::<i64>().unwrap_or(i64::MAX)),
        None => (t, 0),
    };
    let (intp, fracp) = match mant.find('.') {
        Some(i) => (&mant[..i], &mant[i + 1..]),
        None => (mant, ""),
    };
    let all: String = intp.chars().chain(fracp.chars()).collect();
    let digits: String = all.trim_start_matches('0').chars().take(18).collect();
    if digits.is_empty() {
        return None;
    }
    let lz_total = all.len() - digits.len();
    let _ = lz_total;
    // value = int(digits_full) * 10^(exp - frac_len); normalize to d.ddd*10^E
    let frac_len = fracp.len() as i64;
    let l = digits.len() as i64;
    let e10 = exp - frac_len + l - 1;
    let mstr = format!("{}.{}", &digits[..1], &digits[1..]);
    let m: f64 = mstr.parse().ok()?;
    Some((e10.clamp(i32::MIN as i64, i32::MAX as i64) as i32, m))
}

/// Binary (hex-float) magnitude estimate in powers of two.
fn hex_magnitude(s: &[u8]) -> Option<i64> {
    let t = std::str::from_utf8(s).ok()?;
    let t = t
        .trim_start()
        .strip_prefix(['+', '-'])
        .unwrap_or(t.trim_start());
    if !(t.starts_with("0x") || t.starts_with("0X")) {
        return None;
    }
    let body = &t[2..];
    let (mant, exp) = match body.find(['p', 'P']) {
        Some(i) => (&body[..i], body[i + 1..].parse::<i64>().ok()?),
        None => (body, 0),
    };
    let (intp, fracp) = match mant.find('.') {
        Some(i) => (&mant[..i], &mant[i + 1..]),
        None => (mant, ""),
    };
    // value = int(frac bits) * 2^(exp - 4*frac_hex_digits)
    let mut val: u128 = 0;
    let mut bits = 0i64;
    for c in intp.chars().chain(fracp.chars()) {
        let d = c.to_digit(16)? as u128;
        if bits < 120 {
            val = val * 16 + d;
            bits += 4;
        }
    }
    if val == 0 {
        return Some(i64::MIN / 2);
    }
    let lead = 127 - val.leading_zeros() as i64;
    Some(exp - 4 * fracp.len() as i64 + lead)
}

const LDBL_MAX_LOG10: f64 = 4932.0755; // log10(LDBL_MAX) ~ 4932.0717

/// `ul_strtold` + `strtotimeval_or_err`: returns (tv_sec, tv_usec) or exits.
/// Replicates the C cast chain `(time_t)v` / `(suseconds_t)((v-sec)*1e6)`
/// including x86 indefinite-integer (i64::MIN) overflow results.
pub fn strtotimeval_or_err(s: &[u8], errmesg: &[u8]) -> (i64, i64) {
    if s.is_empty() {
        let mut m = errmesg.to_vec();
        m.extend_from_slice(b": '");
        m.extend_from_slice(s);
        m.push(b'\'');
        errx_b(EX_USAGE, &m);
    }
    let c = cstr(s);
    let mut end: *mut libc::c_char = std::ptr::null_mut();
    let v = unsafe {
        *libc::__errno_location() = 0;
        libc::strtod(c.as_ptr(), &mut end)
    };
    let e = errno_now();
    let start = c.as_ptr() as usize;
    let endp = end as usize;
    if endp == start || unsafe { *end } != 0 {
        let mut m = errmesg.to_vec();
        m.extend_from_slice(b": '");
        m.extend_from_slice(s);
        m.push(b'\'');
        if e == libc::ERANGE {
            err_errno_b(EX_USAGE, &m, e);
        }
        errx_b(EX_USAGE, &m);
    }
    // long double has ~4932 decimal digits of range vs f64's ~308.
    // strtod ERANGE on overflow may still be finite in strtold.
    let mut huge = false;
    if e == libc::ERANGE {
        if v.is_infinite() {
            // overflow: finite in long double iff decimal magnitude < ~4932.07
            if let Some((exp10, m)) = dec_magnitude(s) {
                // value ≈ m * 10^exp10 with m in [1,10)
                let logv = exp10 as f64 + m.log10();
                if logv <= LDBL_MAX_LOG10 {
                    huge = true;
                } else {
                    let mut mm = errmesg.to_vec();
                    mm.extend_from_slice(b": '");
                    mm.extend_from_slice(s);
                    mm.push(b'\'');
                    err_errno_b(EX_USAGE, &mm, libc::ERANGE);
                }
            } else if let Some(e2) = hex_magnitude(s) {
                // log10(2) ≈ 0.30103; LDBL_MAX ≈ 2^16384
                if e2 <= 16383 {
                    huge = true;
                } else {
                    let mut mm = errmesg.to_vec();
                    mm.extend_from_slice(b": '");
                    mm.extend_from_slice(s);
                    mm.push(b'\'');
                    err_errno_b(EX_USAGE, &mm, libc::ERANGE);
                }
            } else {
                let mut mm = errmesg.to_vec();
                mm.extend_from_slice(b": '");
                mm.extend_from_slice(s);
                mm.push(b'\'');
                err_errno_b(EX_USAGE, &mm, libc::ERANGE);
            }
        } else if v == 0.0 {
            // underflow: strtold sets ERANGE for subnormal-inexact results
            // (below min normal ~3.36e-4932 = 2^-16382) and for flush-to-0;
            // exact binary fractions stay finite. Values that remain finite
            // are ~0 → cast to timeval 0 → equivalent to -n.
            let mut tiny_finite = false;
            if let Some(e2) = hex_magnitude(s) {
                if e2 >= -16445 {
                    tiny_finite = true;
                }
            } else if let Some((exp10, m)) = dec_magnitude(s) {
                // log10|v| = exp10 + log10(m); min normal ~3.36e-4932
                if exp10 as f64 + m.log10() >= -4931.4733 {
                    tiny_finite = true;
                }
            }
            if tiny_finite {
                return (0, 0);
            }
            let mut mm = errmesg.to_vec();
            mm.extend_from_slice(b": '");
            mm.extend_from_slice(s);
            mm.push(b'\'');
            err_errno_b(EX_USAGE, &mm, libc::ERANGE);
        }
    }
    let _ = huge;
    // C cast chain: (time_t)v then (suseconds_t)((v - sec) * 1e6).
    // x86 out-of-range float→int gives i64::MIN (indefinite).
    let to_i64 = |x: f64| -> i64 {
        if x.is_nan() || x >= 9.223372036854776e18 || x <= -9.223372036854776e18 {
            i64::MIN
        } else {
            x as i64
        }
    };
    let vv = if huge { f64::INFINITY } else { v };
    let sec = to_i64(vv);
    let usec = to_i64((vv - sec as f64) * 1_000_000.0);
    (sec, usec)
}

// ---------------------------------------------------------------------------
// timer.c port — timer_create(CLOCK_MONOTONIC, SIGEV_SIGNAL/SIGALRM)
// ---------------------------------------------------------------------------

static TIMEOUT_EXPIRED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

extern "C" fn timeout_handler(_sig: i32, info: *mut libc::c_void, _ctx: *mut libc::c_void) {
    // si_code is the third int32 of struct siginfo (offset 8).
    let code = unsafe { *(info as *const i32).add(2) };
    if code == -2 {
        // SI_TIMER
        TIMEOUT_EXPIRED.store(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[repr(C)]
struct sigevent_shim {
    sigev_value: u64,
    sigev_signo: i32,
    sigev_notify: i32,
    pad: [u64; 6], // glibc struct sigevent is 64 bytes
}

extern "C" {
    fn timer_create(
        clockid: libc::clockid_t,
        evp: *const sigevent_shim,
        timerid: *mut libc::timer_t,
    ) -> i32;
    fn timer_settime(
        timerid: libc::timer_t,
        flags: i32,
        new_value: *const libc::itimerspec,
        old_value: *mut libc::itimerspec,
    ) -> i32;
    fn timer_delete(timerid: libc::timer_t) -> i32;
}

/// `struct ul_timer` — just the timer id.
pub struct UlTimer {
    t_id: libc::timer_t,
}

/// `setup_timer` — returns Ok(()) or Err(errno).
pub fn setup_timer(tv_sec: i64, tv_usec: i64) -> Result<UlTimer, i32> {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = libc::SA_SIGINFO;
        sa.sa_sigaction = timeout_handler as *const () as usize;
        if libc::sigaction(libc::SIGALRM, &sa, std::ptr::null_mut()) != 0 {
            return Err(errno_now());
        }
        let sev = sigevent_shim {
            sigev_value: 0,
            sigev_signo: libc::SIGALRM,
            sigev_notify: 0, // SIGEV_SIGNAL
            pad: [0; 6],
        };
        let mut id: libc::timer_t = std::ptr::null_mut();
        if timer_create(libc::CLOCK_MONOTONIC, &sev, &mut id) != 0 {
            return Err(errno_now());
        }
        let val = libc::itimerspec {
            it_interval: libc::timespec {
                tv_sec: tv_sec / 100,
                tv_nsec: (if tv_sec != 0 { tv_sec % 100 } else { 1 }) * 10_000_000,
            },
            it_value: libc::timespec {
                tv_sec,
                tv_nsec: tv_usec.wrapping_mul(1000),
            },
        };
        if timer_settime(id, 0, &val, std::ptr::null_mut()) != 0 {
            let e = errno_now();
            timer_delete(id);
            return Err(e);
        }
        Ok(UlTimer { t_id: id })
    }
}

/// `cancel_timer`.
pub fn cancel_timer(timer: &UlTimer) {
    unsafe {
        timer_delete(timer.t_id);
    }
}

// ---------------------------------------------------------------------------
// flock.c helpers
// ---------------------------------------------------------------------------

/// `open_file` — opens with O_NOCTTY|O_CREAT (+ caller flags), EISDIR retry.
/// Returns (fd, effective_flags); exits with sysexits codes on failure.
pub fn open_file(filename: &[u8], flags: &mut i32) -> i32 {
    let mut fl = if *flags == 0 { libc::O_RDONLY } else { *flags };
    fl |= libc::O_NOCTTY | libc::O_CREAT;
    let c = cstr(filename);
    let mut fd = unsafe { libc::open(c.as_ptr(), fl, 0o666) };
    if fd < 0 && errno_now() == libc::EISDIR {
        fl = libc::O_RDONLY | libc::O_NOCTTY;
        fd = unsafe { libc::open(c.as_ptr(), fl) };
    }
    if fd < 0 {
        let e = errno_now();
        let mut m = b"cannot open lock file ".to_vec();
        m.extend_from_slice(filename);
        warn_errno_b(&m, e);
        if e == libc::ENOMEM || e == libc::EMFILE || e == libc::ENFILE {
            std::process::exit(EX_OSERR);
        }
        if e == libc::EROFS || e == libc::ENOSPC {
            std::process::exit(EX_CANTCREAT);
        }
        std::process::exit(EX_NOINPUT);
    }
    *flags = fl;
    fd
}

/// `flock_to_fcntl_type`.
fn flock_to_fcntl_type(op: i32) -> i16 {
    match op {
        LOCK_EX => F_WRLCK,
        LOCK_SH => F_RDLCK,
        LOCK_UN => F_UNLCK,
        _ => errx_b(EX_SOFTWARE_CONST, b"internal error, unknown operation"),
    }
}

const EX_SOFTWARE_CONST: i32 = 70;

/// `fcntl_lock`.
fn fcntl_lock(fd: i32, op: i32, block: i32) -> i32 {
    let arg = libc::flock {
        l_type: flock_to_fcntl_type(op),
        l_whence: 0, // SEEK_SET
        l_start: 0,
        l_len: 0,
        l_pid: 0,
    };
    let cmd = if block & LOCK_NB != 0 {
        F_OFD_SETLK
    } else {
        F_OFD_SETLKW
    };
    let r = unsafe { libc::fcntl(fd, cmd, &arg as *const libc::flock) };
    if r < 0 {
        -errno_now()
    } else {
        0
    }
}

/// `do_lock` — returns 0 on success or -errno.
pub fn do_lock(api: i32, fd: i32, op: i32, block: i32) -> i32 {
    match api {
        API_FLOCK => {
            let r = unsafe { libc::flock(fd, op | block) };
            if r < 0 {
                -errno_now()
            } else {
                0
            }
        }
        API_FCNTL_OFD => fcntl_lock(fd, op, block),
        _ => errx_b(EX_SOFTWARE_CONST, b"internal error, unknown api"),
    }
}

/// `run_program` — execvp; on failure warn + _exit.
pub fn run_program(cmd_argv: &[Vec<u8>]) -> ! {
    let c0 = cstr(&cmd_argv[0]);
    let cargs: Vec<std::ffi::CString> = cmd_argv.iter().map(|a| cstr(a)).collect();
    let mut ptrs: Vec<*const libc::c_char> = cargs.iter().map(|c| c.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    unsafe {
        libc::execvp(c0.as_ptr(), ptrs.as_ptr());
    }
    let e = errno_now();
    let mut m = b"failed to execute ".to_vec();
    m.extend_from_slice(&cmd_argv[0]);
    warn_errno_b(&m, e);
    std::process::exit(if e == libc::ENOMEM {
        EX_OSERR
    } else {
        EX_UNAVAILABLE
    });
}

/// CLOCK_MONOTONIC now → (sec, usec) for the verbose timing line.
fn monotonic() -> (i64, i64) {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts);
    }
    (ts.tv_sec, ts.tv_nsec / 1000)
}

/// Post-getopt flock parameters (mirrors main()'s locals).
#[derive(Default)]
pub struct ExecOpts<'a> {
    /// LOCK_SH / LOCK_EX / LOCK_UN
    pub lock_type: i32,
    /// LOCK_NB bit
    pub block: i32,
    /// -w given (and nonzero)
    pub have_timeout: bool,
    /// parsed -w value (tv_sec, tv_usec)
    pub timeout: (i64, i64),
    /// -E value
    pub conflict_exit_code: i32,
    /// -o
    pub do_close: bool,
    /// -F
    pub no_fork: bool,
    /// --verbose
    pub verbose: bool,
    /// API_FLOCK / API_FCNTL_OFD
    pub api: i32,
    /// non-option operands
    pub operands: &'a [Vec<u8>],
}

/// Post-getopt flock logic. Returns the process exit status.
pub fn execute(o: &ExecOpts) -> i32 {
    let lock_type = o.lock_type;
    let mut block = o.block;
    let have_timeout = o.have_timeout;
    let timeout = o.timeout;
    let conflict_exit_code = o.conflict_exit_code;
    let do_close = o.do_close;
    let no_fork = o.no_fork;
    let verbose = o.verbose;
    let api = o.api;
    let operands = o.operands;
    if no_fork && do_close {
        errx_b(
            EX_USAGE,
            b"the --no-fork and --close options are incompatible",
        );
    }

    // fcntl(F_OFD_SETLK) exclusive requires a write fd.
    let mut open_flags: i32 = if api != API_FLOCK && lock_type == LOCK_EX {
        libc::O_WRONLY
    } else {
        0
    };

    let mut filename: Option<&[u8]> = None;
    let mut cmd_argv: Option<Vec<Vec<u8>>> = None;
    let mut fd: i32;

    if operands.len() > 1 {
        // Run command
        let second = &operands[1];
        if second.as_slice() == b"-c" || second.as_slice() == b"--command" {
            if operands.len() != 3 {
                let mut m = second.clone();
                m.extend_from_slice(b" requires exactly one command argument");
                errx_b(EX_USAGE, &m);
            }
            let shell = std::env::var_os("SHELL")
                .map(|s| {
                    use std::os::unix::ffi::OsStringExt;
                    s.into_vec()
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| b"/bin/sh".to_vec());
            cmd_argv = Some(vec![shell, b"-c".to_vec(), operands[2].clone()]);
        } else {
            cmd_argv = Some(operands[1..].to_vec());
        }
        filename = Some(operands[0].as_slice());
        fd = open_file(&operands[0], &mut open_flags);
    } else if operands.len() == 1 {
        // Use provided file descriptor
        fd = strtos32_or_err(&operands[0], b"bad file descriptor");
    } else {
        errx_b(EX_USAGE, b"requires file descriptor, file or directory");
    }

    let mut timer: Option<UlTimer> = None;
    if have_timeout {
        if timeout.0 == 0 && timeout.1 == 0 {
            // -w 0 is equivalent to -n
            block |= LOCK_NB;
        } else {
            match setup_timer(timeout.0, timeout.1) {
                Ok(t) => timer = Some(t),
                Err(e) => err_errno(EX_OSERR, "cannot set up timer", e),
            }
        }
    }

    let time_start = if verbose { monotonic() } else { (0, 0) };

    // Lock loop — C: while (do_lock(...)) { switch(errno) {...} }
    loop {
        let r = do_lock(api, fd, lock_type, block);
        if r == 0 {
            break;
        }
        let e = -r;
        match e {
            libc::EWOULDBLOCK | libc::EACCES => {
                if verbose {
                    warnx("failed to get lock");
                }
                std::process::exit(conflict_exit_code);
            }
            libc::EINTR => {
                if TIMEOUT_EXPIRED.load(std::sync::atomic::Ordering::SeqCst) != 0 {
                    if verbose {
                        warnx("timeout while waiting to get lock");
                    }
                    std::process::exit(conflict_exit_code);
                }
                continue;
            }
            libc::EIO | libc::EBADF => {
                // NFSv4-style emulation: retry read-write if possible.
                if open_flags & libc::O_RDWR == 0 && lock_type != LOCK_SH {
                    if let Some(f) = filename {
                        let c = cstr(f);
                        if (unsafe { libc::access(c.as_ptr(), libc::R_OK | libc::W_OK) }) == 0 {
                            unsafe {
                                libc::close(fd);
                            }
                            open_flags = libc::O_RDWR;
                            fd = open_file(f, &mut open_flags);
                            if open_flags & libc::O_RDWR != 0 {
                                continue;
                            }
                        }
                    }
                }
                lock_error_exit(e, filename, fd);
            }
            _ => {
                lock_error_exit(e, filename, fd);
            }
        }
    }

    if let Some(t) = &timer {
        cancel_timer(t);
    }
    if verbose {
        let (ds, du) = monotonic();
        let mut sec = ds - time_start.0;
        let mut usec = du - time_start.1;
        if usec < 0 {
            sec -= 1;
            usec += 1_000_000;
        }
        let mut b = Vec::new();
        b.extend_from_slice(prog());
        b.extend_from_slice(b": getting lock took ");
        b.extend_from_slice(sec.to_string().as_bytes());
        b.push(b'.');
        b.extend_from_slice(format!("{:06}", usec).as_bytes());
        b.extend_from_slice(b" seconds\n");
        stdout_write_bytes(&b);
    }
    let mut status = 0;

    if let Some(cmd) = &cmd_argv {
        // Clear any inherited settings
        unsafe {
            libc::signal(libc::SIGCHLD, libc::SIG_DFL);
        }
        if verbose {
            let mut b = Vec::new();
            b.extend_from_slice(prog());
            b.extend_from_slice(b": executing ");
            b.extend_from_slice(&cmd[0]);
            b.push(b'\n');
            stdout_write_bytes(&b);
        }

        if !no_fork {
            let f = unsafe { libc::fork() };
            if f < 0 {
                err_errno(EX_OSERR, "fork failed", errno_now());
            } else if f == 0 {
                // child
                if do_close {
                    unsafe {
                        libc::close(fd);
                    }
                }
                run_program(cmd);
            } else {
                // parent
                let mut st: i32 = 0;
                let mut w: libc::pid_t;
                loop {
                    w = unsafe { libc::waitpid(f, &mut st, 0) };
                    if w == -1 && errno_now() != libc::EINTR {
                        break;
                    }
                    if w == f {
                        break;
                    }
                }
                if w == -1 {
                    status = 1; // EXIT_FAILURE
                    warn_errno("waitpid failed", errno_now());
                } else if st & 0x7f == 0 {
                    // WIFEXITED
                    status = (st >> 8) & 0xff;
                } else if st & 0x7f != 0x7f {
                    // WIFSIGNALED
                    status = (st & 0x7f) + 128;
                } else {
                    // WTF?
                    status = EX_OSERR_CONST;
                }
            }
        } else {
            // no-fork execution — replaces the process image
            run_program(cmd);
        }
    }

    status
}

const EX_OSERR_CONST: i32 = 71;

/// default: case of the lock loop — warn(filename|fd) + exit.
fn lock_error_exit(e: i32, filename: Option<&[u8]>, fd: i32) -> ! {
    match filename {
        Some(f) => {
            let m = f.to_vec();
            // C: warn("%s", filename) — message IS the filename.
            warn_errno_b(&m, e);
        }
        None => {
            warn_errno(&fd.to_string(), e);
        }
    }
    std::process::exit(if e == libc::ENOLCK || e == libc::ENOMEM {
        EX_OSERR
    } else {
        EX_DATAERR
    });
}
