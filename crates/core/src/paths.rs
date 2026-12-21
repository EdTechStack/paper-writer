use std::path::{Path, PathBuf};

use crate::product;

/// Every well-known location on disk (overview §5.1). Construct once at startup
/// and pass around; never compute these paths ad hoc.
#[derive(Debug, Clone)]
pub struct Paths {
    /// `~/Library/Application Support/Paper Writer/` (or `$TMPDIR/tw-demo/` in demo mode)
    pub data: PathBuf,
    /// `~/Library/Logs/Paper Writer/`
    pub logs: PathBuf,
    /// `<data>/cache/`: thumbnails, tiles; safe to delete
    pub cache: PathBuf,
    /// `<data>/components/`
    pub components: PathBuf,
    /// Default parent folder for new projects (`~/Thesis`)
    pub projects_default: PathBuf,
}

pub const APP_DIR_NAME: &str = product::NAME;

impl Paths {
    /// Production locations.
    pub fn system() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let data = dirs::data_dir().unwrap_or_else(|| home.join("Library/Application Support")).join(APP_DIR_NAME);
        let logs =
            if cfg!(target_os = "macos") { home.join("Library/Logs").join(APP_DIR_NAME) } else { data.join("logs") };
        Self::with_root(data, logs, home.join("Thesis"))
    }

    /// Isolated demo world: `$TMPDIR/tw-demo/` (overview §12), or `$TW_DEMO_DIR`
    /// so parallel worktrees don't share (and re-seed) one demo world.
    pub fn demo() -> Self {
        let root = std::env::var_os("TW_DEMO_DIR")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("tw-demo"));
        Self::with_root(root.join("data"), root.join("logs"), root.join("Thesis"))
    }

    /// Fully custom root (tests).
    pub fn under(root: &Path) -> Self {
        Self::with_root(root.join("data"), root.join("logs"), root.join("Thesis"))
    }

    fn with_root(data: PathBuf, logs: PathBuf, projects_default: PathBuf) -> Self {
        Self { cache: data.join("cache"), components: data.join("components"), data, logs, projects_default }
    }

    pub fn db(&self) -> PathBuf {
        self.data.join("app.db")
    }
    pub fn settings(&self) -> PathBuf {
        self.data.join("settings.toml")
    }
    pub fn profile(&self) -> PathBuf {
        self.data.join("profile.toml")
    }
    pub fn installed_components(&self) -> PathBuf {
        self.components.join("installed.toml")
    }
    pub fn packages(&self) -> PathBuf {
        self.components.join("packages")
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for p in [&self.data, &self.logs, &self.cache, &self.components] {
            std::fs::create_dir_all(p)?;
        }
        Ok(())
    }
}
