//! `screen-diff` binary: compare one actual snapshot against a Paper reference.
//!
//!   screen-diff --actual a.png --reference b.png --code 01A \
//!     --exceptions scripts/screens/exceptions.toml \
//!     --out .context/screens/05/diff/01A.png
//!
//! Prints one JSON object (see [`screen_diff::DiffReport`]); exit code 0 when the
//! screen passes, 1 when it misses the target, 2 on error.

use std::path::PathBuf;
use std::process::ExitCode;

use screen_diff::{CompareOptions, Mask, compare, load_policy};

const USAGE: &str = "usage: screen-diff --actual <png> --reference <png> [--code XX] \
[--exceptions file.toml] [--out heatmap.png] [--threshold 0.02] [--size 1520x930] [--mask x,y,w,h]";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("screen-diff: {e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut actual: Option<PathBuf> = None;
    let mut reference: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut code: Option<String> = None;
    let mut exceptions: Option<PathBuf> = None;
    let mut threshold: Option<f64> = None;
    let mut size: Option<(u32, u32)> = None;
    let mut masks: Vec<Mask> = Vec::new();

    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--actual" => actual = Some(value("--actual")?.into()),
            "--reference" => reference = Some(value("--reference")?.into()),
            "--out" => out = Some(value("--out")?.into()),
            "--code" => code = Some(value("--code")?),
            "--exceptions" => exceptions = Some(value("--exceptions")?.into()),
            "--threshold" => {
                threshold = Some(value("--threshold")?.parse().map_err(|_| "--threshold must be a number")?)
            }
            "--size" => {
                let v = value("--size")?;
                let (w, h) = v.split_once('x').ok_or("--size must look like 1520x930")?;
                size = Some((
                    w.parse().map_err(|_| "--size width must be a number")?,
                    h.parse().map_err(|_| "--size height must be a number")?,
                ));
            }
            "--mask" => {
                let v = value("--mask")?;
                masks.push(parse_mask(&v)?);
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("unknown argument {other}\n{USAGE}")),
        }
    }

    let actual = actual.ok_or_else(|| format!("--actual is required\n{USAGE}"))?;
    let reference = reference.ok_or_else(|| format!("--reference is required\n{USAGE}"))?;

    let mut policy =
        if let Some(path) = &exceptions { load_policy(path, code.as_deref())? } else { Default::default() };
    if let Some(t) = threshold {
        policy.threshold = t;
    }
    let mut all_masks = policy.masks;
    all_masks.append(&mut masks);

    let opts = CompareOptions {
        code: code.clone(),
        threshold: policy.threshold,
        reason: policy.reason,
        masks: all_masks,
        size,
    };
    let mut report = compare(&actual, &reference, &opts)?;

    if let Some(out) = out {
        let (w, h) = (report.size[0], report.size[1]);
        screen_diff::save_heatmap(&actual, &reference, (w, h), &opts.masks, &out)?;
        report.heatmap = Some(out.display().to_string());
    }

    println!("{}", serde_json::to_string(&report).map_err(|e| e.to_string())?);
    Ok(if report.pass { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

fn parse_mask(v: &str) -> Result<Mask, String> {
    let parts: Vec<f64> = v
        .split(',')
        .map(|p| p.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("mask '{v}' must be x,y,w,h in 0..1"))?;
    if parts.len() != 4 {
        return Err(format!("mask '{v}' must be x,y,w,h in 0..1"));
    }
    Ok(Mask { x: parts[0], y: parts[1], w: parts[2], h: parts[3] })
}
