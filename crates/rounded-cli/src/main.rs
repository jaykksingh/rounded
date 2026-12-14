//! `rounded`: evaluate library functions, query the reference, and run
//! exhaustive checks.

use rounded_check::{progress_totals, Config, Func};
use rounded_ref::{Format, Round};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  rounded eval expf <x> [--mode rn|rd|ru|rz]
  rounded ref exp|log <x> [--format f32|f64] [--mode rn|rd|ru|rz]
  rounded ref-batch            read lines \"<func> <format> <mode> <hexbits>\"
                               from stdin, print result bits; func is exp,
                               log or lib-expf
  rounded check expf [--mode rn|rd|ru|rz|all] [--range START..END]
                     [--threads N] [--out DIR] [--fresh]

<x> is a decimal number, or the value's bit pattern in hex (0x...).
--range takes binary32 bit patterns; the default is the whole 0..0x100000000.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("eval") => cmd_eval(&args[1..]),
        Some("ref") => cmd_ref(&args[1..]),
        Some("ref-batch") => cmd_ref_batch(),
        Some("check") => cmd_check(&args[1..]),
        Some("compare") => cmd_compare(&args[1..]),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn mode_arg(args: &[String]) -> Result<Round, String> {
    match flag(args, "--mode") {
        None => Ok(Round::Nearest),
        Some(m) => Round::parse(m).ok_or_else(|| format!("unknown mode {m}")),
    }
}

fn parse_hex_u64(s: &str) -> Result<u64, String> {
    let t = s.trim_start_matches("0x").replace('_', "");
    u64::from_str_radix(&t, 16).map_err(|e| format!("bad hex {s}: {e}"))
}

fn parse_value(s: &str, fmt: Format) -> Result<f64, String> {
    if s.starts_with("0x") {
        let b = parse_hex_u64(s)?;
        return Ok(match fmt {
            Format::F32 => f64::from(f32::from_bits(b as u32)),
            Format::F64 => f64::from_bits(b),
        });
    }
    let v: f64 = s.parse().map_err(|e| format!("bad number {s}: {e}"))?;
    Ok(match fmt {
        Format::F32 => f64::from(v as f32),
        Format::F64 => v,
    })
}

fn bits_of(v: f64, fmt: Format) -> String {
    match fmt {
        Format::F32 => format!("{:#010x}", (v as f32).to_bits()),
        Format::F64 => format!("{:#018x}", v.to_bits()),
    }
}

fn library_fn(name: &str) -> Option<fn(f32, Round) -> f32> {
    match name {
        "expf" => Some(rounded::expf_mode),
        "exp2f" => Some(rounded::exp2f_mode),
        "logf" => Some(rounded::logf_mode),
        "log2f" => Some(rounded::log2f_mode),
        _ => None,
    }
}

fn cmd_eval(args: &[String]) -> Result<(), String> {
    let f = args.first().and_then(|n| library_fn(n));
    let (Some(f), true) = (f, args.len() >= 2) else {
        return Err(USAGE.into());
    };
    let mode = mode_arg(args)?;
    let x = parse_value(&args[1], Format::F32)? as f32;
    let y = f(x, mode);
    println!(
        "{}({x:e}) = {y:e}  [{:#010x}, {}]",
        args[0],
        y.to_bits(),
        mode.name()
    );
    Ok(())
}

fn reference(func: &str, x: f64, fmt: Format, mode: Round) -> Result<f64, String> {
    match func {
        "exp" => Ok(rounded_ref::exp(x, fmt, mode)),
        "exp2" => Ok(rounded_ref::exp2(x, fmt, mode)),
        "log" => Ok(rounded_ref::log(x, fmt, mode)),
        "log2" => Ok(rounded_ref::log2(x, fmt, mode)),
        _ => match func.strip_prefix("lib-").and_then(library_fn) {
            Some(f) if fmt == Format::F32 => Ok(f64::from(f(x as f32, mode))),
            _ => Err(format!("unknown function {func} for {}", fmt.name())),
        },
    }
}

fn cmd_ref(args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err(USAGE.into());
    }
    let fmt = match flag(args, "--format") {
        None => Format::F64,
        Some(f) => Format::parse(f).ok_or_else(|| format!("unknown format {f}"))?,
    };
    let mode = mode_arg(args)?;
    let x = parse_value(&args[1], fmt)?;
    let y = reference(&args[0], x, fmt, mode)?;
    println!(
        "{}({x:e}) = {y:e}  [{}, {}, {}]",
        args[0],
        bits_of(y, fmt),
        fmt.name(),
        mode.name()
    );
    Ok(())
}

fn cmd_ref_batch() -> Result<(), String> {
    let stdin = io::stdin();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let v: Vec<&str> = line.split_whitespace().collect();
        if v.is_empty() {
            continue;
        }
        if v.len() != 4 {
            return Err(format!("bad line: {line}"));
        }
        let fmt = Format::parse(v[1]).ok_or_else(|| format!("bad format in: {line}"))?;
        let mode = Round::parse(v[2]).ok_or_else(|| format!("bad mode in: {line}"))?;
        let x = parse_value(v[3], fmt)?;
        let y = reference(v[0], x, fmt, mode)?;
        writeln!(out, "{}", bits_of(y, fmt)).map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())
}

fn cmd_check(args: &[String]) -> Result<(), String> {
    let func = args
        .first()
        .and_then(|f| Func::parse(f))
        .ok_or_else(|| USAGE.to_string())?;
    let modes: Vec<Round> = match flag(args, "--mode") {
        Some("all") => Round::ALL.to_vec(),
        _ => vec![mode_arg(args)?],
    };
    let (start, end) = match flag(args, "--range") {
        None => (0, 1u64 << 32),
        Some(r) => {
            let (a, b) = r.split_once("..").ok_or_else(|| format!("bad range {r}"))?;
            (parse_hex_u64(a)?, parse_hex_u64(b)?)
        }
    };
    let threads = match flag(args, "--threads") {
        Some(t) => t.parse().map_err(|e| format!("bad thread count: {e}"))?,
        None => std::thread::available_parallelism().map_or(4, |n| n.get()),
    };
    let out = PathBuf::from(flag(args, "--out").unwrap_or("out"));
    let fresh = args.iter().any(|a| a == "--fresh");
    let mut failed = false;
    for mode in modes {
        let stem = format!("check-{}-{}", func.name(), mode.name());
        let progress = out.join(format!("{stem}.progress"));
        let cases = out.join(format!("{stem}.cases"));
        if fresh {
            let _ = std::fs::remove_file(&progress);
            let _ = std::fs::remove_file(&cases);
        }
        let cfg = Config {
            func,
            mode,
            start,
            end,
            threads,
            progress: Some(progress.clone()),
            cases: Some(cases.clone()),
        };
        let s = rounded_check::run(&cfg)?;
        let (chunks, wrong_total, ref_total) = progress_totals(&progress);
        println!(
            "{} {}: {} inputs checked in {:.2} s on {} threads, {} wrong, {} decided by the reference",
            func.name(),
            mode.name(),
            s.inputs,
            s.seconds,
            threads,
            s.wrong,
            s.reference_calls
        );
        if s.chunks_resumed > 0 {
            println!("  resumed: {} chunks were already done", s.chunks_resumed);
        }
        println!(
            "  progress file {}: {} of 65536 chunks done, {} wrong, {} reference calls in total",
            progress.display(),
            chunks,
            wrong_total,
            ref_total
        );
        for (x, got, want) in &s.examples {
            println!("  wrong: x = {x:#010x}, got {got:#010x}, want {want:#010x}");
        }
        failed |= s.wrong > 0;
    }
    if failed {
        Err("wrong results found".into())
    } else {
        Ok(())
    }
}

/// SplitMix64: a well-mixed 64-bit value from a counter, so sample i does
/// not depend on how the samples are split between threads.
fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Position of a binary32 value on the number line, in units of one ulp.
fn ordered(x: f32) -> i64 {
    let b = x.to_bits();
    if b >> 31 == 0 {
        i64::from(b)
    } else {
        -i64::from(b & 0x7fff_ffff)
    }
}

/// The platform's own binary32 function (the C library's expf, exp2f, logf
/// or log2f) and the range its inputs are drawn from: (low, high) for a
/// uniform draw of the value, or None for a uniform draw of the bit pattern
/// of positive finite values.
type Libm = (fn(f32) -> f32, Option<(f32, f32)>);

fn libm_fn(name: &str) -> Option<Libm> {
    match name {
        "expf" => Some((f32::exp, Some((-103.0, 88.0)))),
        "exp2f" => Some((f32::exp2, Some((-149.0, 127.0)))),
        "logf" => Some((f32::ln, None)),
        "log2f" => Some((f32::log2, None)),
        _ => None,
    }
}

fn cmd_compare(args: &[String]) -> Result<(), String> {
    let name = args.first().map(String::as_str).unwrap_or("");
    let (Some(lib), Some((libm, domain))) = (library_fn(name), libm_fn(name)) else {
        return Err(USAGE.into());
    };
    let samples: u64 = match flag(args, "--samples") {
        Some(v) => v.parse().map_err(|e| format!("bad --samples: {e}"))?,
        None => 1_000_000,
    };
    let seed: u64 = match flag(args, "--seed") {
        Some(v) => v.parse().map_err(|e| format!("bad --seed: {e}"))?,
        None => 1,
    };
    let threads: u64 = match flag(args, "--threads") {
        Some(t) => t.parse().map_err(|e| format!("bad thread count: {e}"))?,
        None => std::thread::available_parallelism().map_or(4, |n| n.get() as u64),
    };
    let started = std::time::Instant::now();
    // (differ, max ulp, examples)
    type Part = (u64, u64, Vec<(f32, f32, f32)>);
    let parts: Vec<Part> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads.max(1))
            .map(|t| {
                s.spawn(move || {
                    let mut differ = 0;
                    let mut max_ulp = 0;
                    let mut ex = Vec::new();
                    let mut i = t;
                    while i < samples {
                        let r = splitmix(seed.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ i);
                        let x = match domain {
                            Some((lo, hi)) => {
                                let u = (r >> 11) as f64 / (1u64 << 53) as f64;
                                (f64::from(lo) + u * f64::from(hi - lo)) as f32
                            }
                            None => f32::from_bits(1 + (r % 0x7f7f_ffff) as u32),
                        };
                        let want = lib(x, Round::Nearest);
                        let got = libm(x);
                        if got.to_bits() != want.to_bits() {
                            differ += 1;
                            max_ulp = max_ulp.max(ordered(got).abs_diff(ordered(want)));
                            if ex.len() < 3 {
                                ex.push((x, got, want));
                            }
                        }
                        i += threads.max(1);
                    }
                    (differ, max_ulp, ex)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("compare thread"))
            .collect()
    });
    let differ: u64 = parts.iter().map(|p| p.0).sum();
    let max_ulp = parts.iter().map(|p| p.1).max().unwrap_or(0);
    let what = match domain {
        Some((lo, hi)) => format!("values uniform in [{lo}, {hi}]"),
        None => "positive finite bit patterns uniform".to_string(),
    };
    println!(
        "{name}: {samples} inputs ({what}), seed {seed}, {:.2} s",
        started.elapsed().as_secs_f64()
    );
    println!(
        "  system libm differs from the correctly rounded result on {differ} inputs ({:.4}%), largest difference {max_ulp} ulp",
        100.0 * differ as f64 / samples as f64
    );
    println!("  (the correctly rounded side is rounded's own result, checked on all 2^32 inputs by `rounded check`)");
    for (x, got, want) in parts.iter().flat_map(|p| p.2.iter()).take(3) {
        println!(
            "  e.g. x = {x:e} [{:#010x}]: libm {got:e} [{:#010x}], correctly rounded {want:e} [{:#010x}]",
            x.to_bits(),
            got.to_bits(),
            want.to_bits()
        );
    }
    Ok(())
}
