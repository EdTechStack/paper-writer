//! Command-line flags (overview §12). Parsed by hand to keep the binary small.
//!
//! `paper-writer --demo [--fresh] [--onboarding] [--screen <code>] [--scenario <name>] [--smoke]`
//! `paper-writer --perf-script <name> [--perf-short]` (motion/scroll/palette/typing/preview/pinch/soak).

#[derive(Debug, Clone, Default)]
pub struct Cli {
    /// Isolated data dir `$TMPDIR/tw-demo/` seeded with the design's demo world.
    pub demo: bool,
    /// Wipe the demo dir before seeding.
    pub fresh: bool,
    /// In demo mode, start at onboarding instead of `onboarding_done = true`.
    pub onboarding: bool,
    /// Deterministic deep link to an artboard state, e.g. `00C`, `11D`. Freezes time to the seed date.
    pub screen: Option<String>,
    /// Scripted smoke flow; exit non-zero on failure.
    pub smoke: bool,
    /// Write a PNG of the webview once the UI calls `dev_screen_ready`, then quit.
    pub snapshot: Option<std::path::PathBuf>,
    /// Demo variant, e.g. `compile-error` (03E: unsaved cite-key typo in chapter 3).
    pub scenario: Option<String>,
    /// Performance script to run after boot (`motion`, `scroll`, `palette`, `typing`, `preview`,
    /// `pinch`, `soak`). Implies demo mode and a `perf-<name>` deep link; the run writes
    /// `.context/perf/<name>.json` and quits.
    pub perf_script: Option<String>,
    /// Shorten perf scripts for CI (soak 10 min typing → 20 s, fewer projects).
    pub perf_short: bool,
}

impl Cli {
    pub fn parse() -> Self {
        Self::from_args(std::env::args().skip(1))
    }

    pub fn from_args(args: impl IntoIterator<Item = String>) -> Self {
        let mut cli = Cli::default();
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--demo" => cli.demo = true,
                "--fresh" => cli.fresh = true,
                "--onboarding" => cli.onboarding = true,
                "--smoke" => cli.smoke = true,
                "--perf-short" => cli.perf_short = true,
                "--screen" => cli.screen = it.next(),
                "--snapshot" => cli.snapshot = it.next().map(Into::into),
                "--perf-script" => cli.perf_script = it.next(),
                s if s.starts_with("--screen=") => cli.screen = Some(s["--screen=".len()..].to_string()),
                s if s.starts_with("--perf-script=") => cli.perf_script = Some(s["--perf-script=".len()..].to_string()),
                "--scenario" => cli.scenario = it.next(),
                s if s.starts_with("--scenario=") => cli.scenario = Some(s["--scenario=".len()..].to_string()),
                _ => {}
            }
        }
        // `--perf-script <name>` boots the deterministic `perf-<name>` deep link.
        if let Some(name) = cli.perf_script.clone()
            && cli.screen.is_none()
        {
            cli.screen = Some(format!("perf-{name}"));
        }
        // A deep link implies demo mode (reproducible screenshots).
        if cli.screen.is_some() || cli.snapshot.is_some() || cli.perf_script.is_some() {
            cli.demo = true;
        }
        cli
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_flags() {
        let c = Cli::from_args(["--screen", "00C", "--fresh"].map(String::from));
        assert!(c.demo && c.fresh);
        assert_eq!(c.screen.as_deref(), Some("00C"));
        let c = Cli::from_args(["--demo", "--scenario=compile-error"].map(String::from));
        assert_eq!(c.scenario.as_deref(), Some("compile-error"));
    }

    #[test]
    fn perf_script_implies_demo_and_deep_link() {
        let c = Cli::from_args(["--perf-script", "motion", "--perf-short"].map(String::from));
        assert!(c.demo && c.perf_short);
        assert_eq!(c.perf_script.as_deref(), Some("motion"));
        assert_eq!(c.screen.as_deref(), Some("perf-motion"));
        // An explicit --screen wins.
        let c = Cli::from_args(["--perf-script=soak", "--screen", "03A"].map(String::from));
        assert_eq!(c.screen.as_deref(), Some("03A"));
        assert_eq!(c.perf_script.as_deref(), Some("soak"));
    }
}
