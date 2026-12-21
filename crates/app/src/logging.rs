//! `tracing` setup: stdout in dev, rolling daily file in `~/Library/Logs/Paper Writer/` in release.

use tracing_subscriber::{EnvFilter, fmt, prelude::*};

use tw_core::product;

pub fn init(paths: &tw_core::Paths, filter: &str) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let filter = std::env::var("RUST_LOG").ok().unwrap_or_else(|| filter.to_string());
    let env = EnvFilter::try_new(&filter).unwrap_or_else(|_| EnvFilter::new("info"));
    if cfg!(debug_assertions) {
        let _ = tracing_subscriber::registry().with(env).with(fmt::layer().with_target(true)).try_init();
        None
    } else {
        let appender = tracing_appender::rolling::Builder::new()
            .rotation(tracing_appender::rolling::Rotation::DAILY)
            .max_log_files(7)
            .filename_prefix(product::BINARY)
            .filename_suffix("log")
            .build(&paths.logs)
            .ok()?;
        let (writer, guard) = tracing_appender::non_blocking(appender);
        let _ =
            tracing_subscriber::registry().with(env).with(fmt::layer().with_ansi(false).with_writer(writer)).try_init();
        Some(guard)
    }
}
