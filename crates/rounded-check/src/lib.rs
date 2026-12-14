//! Exhaustive checks of binary32 functions.
//!
//! The 2^32 inputs are split into chunks of 2^16 consecutive bit patterns.
//! Worker threads take chunks from a shared counter. Each finished chunk is
//! appended to a progress file, so a run that is stopped can be resumed and
//! skips the chunks already done.
//!
//! For each input the expected result is computed independently of the
//! library: a binary64 estimate from the platform's own `exp`, `exp2`, `ln`
//! or `log2`, given a wide
//! error allowance (2^-47, against the under-one-ulp accuracy such libraries
//! document), rounded with this crate's own bit-level rounding code. When
//! that estimate cannot decide the rounding, the arbitrary-precision
//! reference decides it. Regions with a closed-form answer (overflow,
//! underflow, tiny arguments) use bounds that are themselves checked
//! against the reference when a run starts.

use rounded_ref::{Format, Round};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

pub const CHUNK_BITS: u32 = 16;
pub const CHUNK: u64 = 1 << CHUNK_BITS;

/// Functions the runner knows how to check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Func {
    Expf,
    Exp2f,
    Logf,
    Log2f,
}

impl Func {
    pub const ALL: [Func; 4] = [Func::Expf, Func::Exp2f, Func::Logf, Func::Log2f];

    pub fn parse(s: &str) -> Option<Func> {
        Func::ALL.into_iter().find(|f| f.name() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Func::Expf => "expf",
            Func::Exp2f => "exp2f",
            Func::Logf => "logf",
            Func::Log2f => "log2f",
        }
    }

    fn library(self, x: f32, mode: Round) -> f32 {
        match self {
            Func::Expf => rounded::expf_mode(x, mode),
            Func::Exp2f => rounded::exp2f_mode(x, mode),
            Func::Logf => rounded::logf_mode(x, mode),
            Func::Log2f => rounded::log2f_mode(x, mode),
        }
    }

    fn expected(self, x: f32, mode: Round) -> (f32, bool) {
        match self {
            Func::Expf => expected_expf(x, mode),
            Func::Exp2f => expected_exp2f(x, mode),
            Func::Logf => expected_log(x, mode, f64::ln, |x, m| {
                rounded_ref::log(f64::from(x), Format::F32, m) as f32
            }),
            Func::Log2f => expected_log(x, mode, f64::log2, |x, m| {
                rounded_ref::log2(f64::from(x), Format::F32, m) as f32
            }),
        }
    }
}

/// Round a nonzero finite binary64 value to binary32 bits, written with
/// integer operations on the significand (independent of the library's
/// own rounding routine).
pub fn round_to_f32(v: f64, mode: Round) -> f32 {
    if v == 0.0 {
        return v as f32;
    }
    let neg = v < 0.0;
    let bits = v.abs().to_bits();
    let field = (bits >> 52) as i64;
    let (m, e) = if field == 0 {
        (bits & ((1 << 52) - 1), -1074i64)
    } else {
        ((bits & ((1 << 52) - 1)) | (1 << 52), field - 1075)
    };
    let msb = e + 63 - i64::from(m.leading_zeros());
    let lsb = (msb - 23).max(-149);
    let shift = lsb - e;
    let (mut q, half, lower) = if shift <= 0 {
        (m << (-shift), false, false)
    } else if shift > 60 {
        (0, false, true)
    } else {
        let s = shift as u32;
        (
            m >> s,
            (m >> (s - 1)) & 1 == 1,
            m & ((1u64 << (s - 1)) - 1) != 0,
        )
    };
    let inexact = half || lower;
    let away = match mode {
        Round::Nearest => half && (lower || q & 1 == 1),
        Round::Zero => false,
        Round::Down => neg && inexact,
        Round::Up => !neg && inexact,
    };
    if away {
        q += 1;
    }
    let sign = if neg { 0x8000_0000u32 } else { 0 };
    if q == 0 {
        return f32::from_bits(sign);
    }
    let (mut q, mut lsb) = (q, lsb);
    if q == 1 << 24 {
        q >>= 1;
        lsb += 1;
    }
    // Overflow: the rounded value is at least 2^128.
    if q >= 1 << 23 && lsb + 23 > 127 {
        let inf = match mode {
            Round::Nearest => true,
            Round::Zero => false,
            Round::Down => neg,
            Round::Up => !neg,
        };
        let mag = if inf { 0x7f80_0000 } else { 0x7f7f_ffff };
        return f32::from_bits(sign | mag);
    }
    let out = if q < 1 << 23 {
        // Subnormal: lsb is -149.
        q as u32
    } else {
        let biased = (lsb + 23 + 127) as u32;
        (biased << 23) | (q as u32 & 0x7f_ffff)
    };
    f32::from_bits(sign | out)
}

const TINY: f32 = f32::from_bits(0x3080_0000); // 2^-30
const FILTER_EPS: f64 = 1.0 / 140_737_488_355_328.0; // 2^-47

/// Expected exp result and whether the reference was needed.
pub fn expected_expf(x: f32, mode: Round) -> (f32, bool) {
    if x.is_nan() {
        return (f32::NAN, false);
    }
    if x == 0.0 {
        return (1.0, false);
    }
    if x == f32::INFINITY {
        return (f32::INFINITY, false);
    }
    if x == f32::NEG_INFINITY {
        return (0.0, false);
    }
    if x >= 89.0 {
        // exp(x) >= exp(89) > f32::MAX (checked at start-up).
        let r = match mode {
            Round::Nearest | Round::Up => f32::INFINITY,
            _ => f32::MAX,
        };
        return (r, false);
    }
    if x <= -104.0 {
        // 0 < exp(x) <= exp(-104) < 2^-150 (checked at start-up).
        let r = if mode == Round::Up {
            f32::from_bits(1)
        } else {
            0.0
        };
        return (r, false);
    }
    if x.abs() < TINY {
        // 1 < exp(x) < 1 + 2|x| for x > 0; 1 - |x| < exp(x) < 1 for x < 0.
        let r = match (x > 0.0, mode) {
            (true, Round::Up) => f32::from_bits(0x3f80_0001),
            (false, Round::Down) | (false, Round::Zero) => f32::from_bits(0x3f7f_ffff),
            _ => 1.0,
        };
        return (r, false);
    }
    let y = f64::from(x).exp();
    let d = y * FILTER_EPS;
    let a = round_to_f32(y - d, mode);
    let b = round_to_f32(y + d, mode);
    if a.to_bits() == b.to_bits() {
        return (a, false);
    }
    let r = rounded_ref::exp(f64::from(x), Format::F32, mode) as f32;
    (r, true)
}

/// Expected exp2 result and whether the reference was needed.
pub fn expected_exp2f(x: f32, mode: Round) -> (f32, bool) {
    if x.is_nan() {
        return (f32::NAN, false);
    }
    if x == 0.0 {
        return (1.0, false);
    }
    if x == f32::INFINITY {
        return (f32::INFINITY, false);
    }
    if x == f32::NEG_INFINITY {
        return (0.0, false);
    }
    if x >= 128.0 {
        // 2^x >= 2^128 overflows (checked at start-up).
        let r = match mode {
            Round::Nearest | Round::Up => f32::INFINITY,
            _ => f32::MAX,
        };
        return (r, false);
    }
    if x <= -150.0 {
        // 0 < 2^x <= 2^-150, half the smallest subnormal (checked at start-up).
        let r = if mode == Round::Up {
            f32::from_bits(1)
        } else {
            0.0
        };
        return (r, false);
    }
    if x.abs() < TINY {
        let r = match (x > 0.0, mode) {
            (true, Round::Up) => f32::from_bits(0x3f80_0001),
            (false, Round::Down) | (false, Round::Zero) => f32::from_bits(0x3f7f_ffff),
            _ => 1.0,
        };
        return (r, false);
    }
    let y = f64::from(x).exp2();
    let d = y * FILTER_EPS;
    let a = round_to_f32(y - d, mode);
    let b = round_to_f32(y + d, mode);
    if a.to_bits() == b.to_bits() {
        return (a, false);
    }
    (
        rounded_ref::exp2(f64::from(x), Format::F32, mode) as f32,
        true,
    )
}

/// Expected logarithm (natural or base 2, given the platform's binary64
/// estimate and the reference) and whether the reference was needed.
fn expected_log(
    x: f32,
    mode: Round,
    estimate: fn(f64) -> f64,
    reference: fn(f32, Round) -> f32,
) -> (f32, bool) {
    if x.is_nan() || x < 0.0 {
        return (f32::NAN, false);
    }
    if x == 0.0 {
        return (f32::NEG_INFINITY, false);
    }
    if x == f32::INFINITY {
        return (f32::INFINITY, false);
    }
    if x == 1.0 {
        return (0.0, false);
    }
    let y = estimate(f64::from(x));
    let d = y * FILTER_EPS;
    let a = round_to_f32(y - d, mode);
    let b = round_to_f32(y + d, mode);
    if a.to_bits() == b.to_bits() {
        return (a, false);
    }
    (reference(x, mode), true)
}

/// Confirm the closed-form regions with the reference before trusting them.
/// Each rule covers a region where exp is monotone, so checking the
/// region's edge in every direction is enough: for example, if exp(89)
/// already rounds upward to infinity, every larger input overflows too.
pub fn validate_shortcuts(func: Func) -> Result<(), String> {
    let edges: Vec<f32> = match func {
        Func::Expf => vec![89.0, -104.0, next_below(TINY), -next_below(TINY)],
        Func::Exp2f => vec![0.0, 128.0, -150.0, next_below(TINY), -next_below(TINY)],
        // Only the special values (0, 1, infinities, negatives) have rules.
        Func::Logf | Func::Log2f => vec![1.0, 0.0, -1.0, f32::INFINITY],
    };
    for mode in Round::ALL {
        for &x in &edges {
            let (rule, _) = func.expected(x, mode);
            let exact = match func {
                Func::Expf => rounded_ref::exp(f64::from(x), Format::F32, mode) as f32,
                Func::Exp2f => rounded_ref::exp2(f64::from(x), Format::F32, mode) as f32,
                Func::Logf => rounded_ref::log(f64::from(x), Format::F32, mode) as f32,
                Func::Log2f => rounded_ref::log2(f64::from(x), Format::F32, mode) as f32,
            };
            let same = (rule.is_nan() && exact.is_nan()) || rule.to_bits() == exact.to_bits();
            if !same {
                return Err(format!(
                    "closed-form rule wrong for {} at x = {x:e}, mode {}",
                    func.name(),
                    mode.name()
                ));
            }
        }
    }
    Ok(())
}

fn next_below(x: f32) -> f32 {
    f32::from_bits(x.to_bits() - 1)
}

/// One run of the checker.
#[derive(Clone, Debug)]
pub struct Config {
    pub func: Func,
    pub mode: Round,
    /// Bit patterns start..end (end exclusive, at most 2^32). Both must be
    /// multiples of the chunk size unless the range is smaller than one.
    pub start: u64,
    pub end: u64,
    pub threads: usize,
    pub progress: Option<PathBuf>,
    pub cases: Option<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub inputs: u64,
    pub wrong: u64,
    pub reference_calls: u64,
    pub chunks_done: u64,
    pub chunks_resumed: u64,
    pub seconds: f64,
    /// Up to 20 wrong results: (input bits, library bits, expected bits).
    pub examples: Vec<(u32, u32, u32)>,
}

struct Shared {
    wrong: AtomicU64,
    refcalls: AtomicU64,
    inputs: AtomicU64,
    examples: Mutex<Vec<(u32, u32, u32)>>,
    progress: Option<Mutex<File>>,
    cases: Option<Mutex<File>>,
}

fn read_progress(path: &PathBuf) -> std::collections::HashSet<u64> {
    let mut done = std::collections::HashSet::new();
    if let Ok(f) = File::open(path) {
        for line in BufReader::new(f).lines().map_while(Result::ok) {
            let mut it = line.split_whitespace();
            if it.next() == Some("chunk") {
                if let Some(Ok(id)) = it.next().map(str::parse::<u64>) {
                    done.insert(id);
                }
            }
        }
    }
    done
}

fn check_range(func: Func, mode: Round, lo: u64, hi: u64, sh: &Shared) -> (u64, u64) {
    let mut wrong = 0;
    let mut refcalls = 0;
    for b in lo..hi {
        let x = f32::from_bits(b as u32);
        let got = func.library(x, mode);
        let (want, used_ref) = func.expected(x, mode);
        if used_ref {
            refcalls += 1;
            if let Some(c) = &sh.cases {
                let mut f = c.lock().expect("cases file lock");
                let _ = writeln!(f, "hard {:#010x} {:e} {:#010x}", b, x, want.to_bits());
            }
        }
        let ok = (got.is_nan() && want.is_nan()) || got.to_bits() == want.to_bits();
        if !ok {
            wrong += 1;
            let mut ex = sh.examples.lock().expect("examples lock");
            if ex.len() < 20 {
                ex.push((b as u32, got.to_bits(), want.to_bits()));
            }
            if let Some(c) = &sh.cases {
                let mut f = c.lock().expect("cases file lock");
                let _ = writeln!(
                    f,
                    "wrong {:#010x} {:e} got {:#010x} want {:#010x}",
                    b,
                    x,
                    got.to_bits(),
                    want.to_bits()
                );
            }
        }
    }
    (wrong, refcalls)
}

/// Run the check, resuming from the progress file if one exists.
pub fn run(cfg: &Config) -> Result<Summary, String> {
    if cfg.end > 1 << 32 || cfg.start >= cfg.end {
        return Err("range must satisfy start < end <= 2^32".into());
    }
    validate_shortcuts(cfg.func)?;
    let started = Instant::now();
    let done = cfg.progress.as_ref().map(read_progress).unwrap_or_default();
    let open_append = |p: &PathBuf| -> Result<File, String> {
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let shared = Shared {
        wrong: AtomicU64::new(0),
        refcalls: AtomicU64::new(0),
        inputs: AtomicU64::new(0),
        examples: Mutex::new(Vec::new()),
        progress: cfg
            .progress
            .as_ref()
            .map(open_append)
            .transpose()?
            .map(Mutex::new),
        cases: cfg
            .cases
            .as_ref()
            .map(open_append)
            .transpose()?
            .map(Mutex::new),
    };
    // Chunks are aligned to CHUNK so ids stay stable across ranges.
    let first = cfg.start / CHUNK;
    let last = cfg.end.div_ceil(CHUNK);
    let next = AtomicU64::new(first);
    let resumed = AtomicU64::new(0);
    let finished = AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..cfg.threads.max(1) {
            s.spawn(|| loop {
                let id = next.fetch_add(1, Ordering::Relaxed);
                if id >= last {
                    break;
                }
                if done.contains(&id) {
                    resumed.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let lo = (id * CHUNK).max(cfg.start);
                let hi = ((id + 1) * CHUNK).min(cfg.end);
                let (w, r) = check_range(cfg.func, cfg.mode, lo, hi, &shared);
                shared.wrong.fetch_add(w, Ordering::Relaxed);
                shared.refcalls.fetch_add(r, Ordering::Relaxed);
                shared.inputs.fetch_add(hi - lo, Ordering::Relaxed);
                finished.fetch_add(1, Ordering::Relaxed);
                // Only whole chunks are recorded, so partial ranges never
                // mark a chunk as done.
                if hi - lo == CHUNK {
                    if let Some(p) = &shared.progress {
                        let mut f = p.lock().expect("progress lock");
                        let _ = writeln!(f, "chunk {id} {w} {r}");
                        let _ = f.flush();
                    }
                }
            });
        }
    });
    let examples = shared.examples.lock().expect("examples lock").clone();
    Ok(Summary {
        inputs: shared.inputs.load(Ordering::Relaxed),
        wrong: shared.wrong.load(Ordering::Relaxed),
        reference_calls: shared.refcalls.load(Ordering::Relaxed),
        chunks_done: finished.load(Ordering::Relaxed),
        chunks_resumed: resumed.load(Ordering::Relaxed),
        seconds: started.elapsed().as_secs_f64(),
        examples,
    })
}

/// Totals over a whole progress file, including chunks from earlier runs.
pub fn progress_totals(path: &PathBuf) -> (u64, u64, u64) {
    let mut chunks = 0;
    let mut wrong = 0;
    let mut refcalls = 0;
    if let Ok(f) = File::open(path) {
        for line in BufReader::new(f).lines().map_while(Result::ok) {
            let v: Vec<&str> = line.split_whitespace().collect();
            if v.len() == 4 && v[0] == "chunk" {
                chunks += 1;
                wrong += v[2].parse::<u64>().unwrap_or(0);
                refcalls += v[3].parse::<u64>().unwrap_or(0);
            }
        }
    }
    (chunks, wrong, refcalls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rounded_ref::{round_to_format, Float};

    #[test]
    fn bit_rounding_matches_the_reference() {
        let mut s = 0x0bad_5eed_u64;
        for _ in 0..50_000 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let e = ((s >> 52) % 320) as i32 - 170;
            let m = 1.0 + (s & ((1 << 52) - 1)) as f64 / 2f64.powi(52);
            let v = if s & 1 == 1 { -m } else { m } * 2f64.powi(e);
            for mode in Round::ALL {
                let want = round_to_format(&Float::from_f64(v), Format::F32, mode) as f32;
                assert_eq!(round_to_f32(v, mode).to_bits(), want.to_bits(), "{v:e}");
            }
        }
    }

    #[test]
    fn shortcuts_are_valid() {
        for f in Func::ALL {
            validate_shortcuts(f).unwrap();
        }
    }

    #[test]
    fn small_range_has_no_wrong_results() {
        for (func, start) in [
            (Func::Expf, 0x3f80_0000),
            (Func::Exp2f, 0x4080_0000),
            (Func::Logf, 0x3f00_0000),
            (Func::Log2f, 0x3f80_0000),
        ] {
            for mode in Round::ALL {
                let cfg = Config {
                    func,
                    mode,
                    start,
                    end: start + 3 * CHUNK,
                    threads: 4,
                    progress: None,
                    cases: None,
                };
                let s = run(&cfg).unwrap();
                assert_eq!(s.inputs, 3 * CHUNK);
                assert_eq!(s.wrong, 0, "{:?}", s.examples);
            }
        }
    }

    #[test]
    fn resume_skips_finished_chunks() {
        let dir = std::env::temp_dir().join(format!("rounded-check-{}", std::process::id()));
        let progress = dir.join("p.progress");
        let _ = fs::remove_file(&progress);
        let mut cfg = Config {
            func: Func::Expf,
            mode: Round::Nearest,
            start: 0x4000_0000,
            end: 0x4000_0000 + 2 * CHUNK,
            threads: 2,
            progress: Some(progress.clone()),
            cases: None,
        };
        let a = run(&cfg).unwrap();
        assert_eq!(a.chunks_done, 2);
        cfg.end += CHUNK;
        let b = run(&cfg).unwrap();
        assert_eq!(b.chunks_resumed, 2);
        assert_eq!(b.chunks_done, 1);
        assert_eq!(progress_totals(&progress).0, 3);
        let _ = fs::remove_dir_all(dir);
    }
}
