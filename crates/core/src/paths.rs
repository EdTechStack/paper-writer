use std::path::{Path, PathBuf};

use crate::product;

/// Every well-known location on disk (overview §5.1). Construct once at startup
/// and pass around; never compute these paths ad hoc.
#[derive(Debug, Clone)]
pub struct Paths {
    /// `~/Library/Application Support/Paper Writer/`,
    /// `%LOCALAPPDATA%\io.github.edtechstack.paperwriter\`, on Linux
    /// `$XDG_DATA_HOME/paper-writer` (or `$TMPDIR/tw-demo/` in demo mode)
    pub data: PathBuf,
    /// Settings and profile. On Linux `$XDG_CONFIG_HOME/paper-writer`; on the Mac and
    /// Windows the config folder is the data folder (nothing moved for them).
    pub config: PathBuf,
    /// `~/Library/Logs/Paper Writer/`, `<data>\logs\` on Windows, on Linux
    /// `$XDG_STATE_HOME/paper-writer/logs`.
    pub logs: PathBuf,
    /// Thumbnails, tiles, downloads; safe to delete. On Linux `$XDG_CACHE_HOME/paper-writer`.
    pub cache: PathBuf,
    /// `<data>/components/`
    pub components: PathBuf,
    /// Default parent folder for new projects (`~/Thesis`)
    pub projects_default: PathBuf,
}

/// A path as people know it: `~/Thesis/x` on the Mac, `C:\Users\lena\Thesis\x` on Windows.
pub fn display(path: &Path) -> String {
    match dirs::home_dir()
        .filter(|_| !cfg!(windows))
        .and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf))
    {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Folder of the files a Linux package ships beside the app (`tw-typst-engine`,
/// `libpdfium.so`): `/usr/lib/paper-writer` for .deb and .rpm, the same place in a
/// mounted AppImage. `None` for a build that runs from the source tree.
pub fn package_dir() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.parent()?.join("lib").join(product::BINARY);
    dir.is_dir().then_some(dir)
}

pub const APP_DIR_NAME: &str = product::NAME;

impl Paths {
    /// Production locations.
    pub fn system() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        Self::system_in(&home, |key| std::env::var_os(key))
    }

    /// Resolve production paths from a home and an environment lookup (testable).
    fn system_in(home: &Path, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Self {
        if cfg!(target_os = "linux") {
            // XDG Base Directory: absolute values only, relative ones are ignored.
            // Linux uses the lowercase XDG folder name (`paper-writer`), not the
            // Mac/Windows display folder `Paper Writer`.
            let name = product::BINARY;
            let data = xdg_dir(&var, "XDG_DATA_HOME", home.join(".local/share")).join(name);
            let config = xdg_dir(&var, "XDG_CONFIG_HOME", home.join(".config")).join(name);
            let cache = xdg_dir(&var, "XDG_CACHE_HOME", home.join(".cache")).join(name);
            let state = xdg_dir(&var, "XDG_STATE_HOME", home.join(".local/state")).join(name);
            let logs = state.join("logs");
            let components = data.join("components");
            return Self { data, config, logs, cache, components, projects_default: home.join("Thesis") };
        }
        // Windows: `%LOCALAPPDATA%`, not the roaming profile (components are large and per
        // machine), and not `Paper Writer` in it: that is where the installer puts the app.
        let data = if cfg!(windows) {
            dirs::data_local_dir().unwrap_or_else(|| home.join("AppData/Local")).join(product::BUNDLE_ID)
        } else {
            dirs::data_dir().unwrap_or_else(|| home.join("Library/Application Support")).join(APP_DIR_NAME)
        };
        let logs =
            if cfg!(target_os = "macos") { home.join("Library/Logs").join(APP_DIR_NAME) } else { data.join("logs") };
        Self {
            config: data.clone(),
            cache: data.join("cache"),
            components: data.join("components"),
            data,
            logs,
            projects_default: home.join("Thesis"),
        }
    }

    /// Isolated demo world: `$TMPDIR/tw-demo/` (overview §12), or `$TW_DEMO_DIR`
    /// so parallel worktrees don't share (and re-seed) one demo world.
    pub fn demo() -> Self {
        let root = std::env::var_os("TW_DEMO_DIR")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("tw-demo"));
        Self::under(&root)
    }

    /// Fully custom root (tests): every folder stays under `root`.
    pub fn under(root: &Path) -> Self {
        let data = root.join("data");
        Self {
            config: root.join("config"),
            cache: root.join("cache"),
            components: data.join("components"),
            data,
            logs: root.join("logs"),
            projects_default: root.join("Thesis"),
        }
    }

    pub fn db(&self) -> PathBuf {
        self.data.join("app.db")
    }
    pub fn settings(&self) -> PathBuf {
        self.config.join("settings.toml")
    }
    pub fn profile(&self) -> PathBuf {
        self.config.join("profile.toml")
    }
    pub fn installed_components(&self) -> PathBuf {
        self.components.join("installed.toml")
    }
    /// `<data>/blocks/`: one small TOML file per reusable block (Issue 12).
    pub fn blocks(&self) -> PathBuf {
        self.data.join("blocks")
    }
    pub fn packages(&self) -> PathBuf {
        self.components.join("packages")
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for p in [&self.data, &self.config, &self.logs, &self.cache, &self.components] {
            std::fs::create_dir_all(p)?;
        }
        Ok(())
    }
}

/// `$XDG_*` value when it is a non-empty absolute path, else the spec default.
fn xdg_dir<F: Fn(&str) -> Option<std::ffi::OsString>>(var: &F, name: &str, default: PathBuf) -> PathBuf {
    var(name).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| std::ffi::OsString::from(*v))
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_uses_xdg_folders_and_ignores_relative_values() {
        let home = Path::new("/home/lena");
        let p = Paths::system_in(
            home,
            env_of(&[
                ("XDG_DATA_HOME", "/data"),
                ("XDG_CONFIG_HOME", "relative/config"),
                ("XDG_CACHE_HOME", "/cache"),
                ("XDG_STATE_HOME", "/state"),
            ]),
        );
        assert_eq!(p.data, Path::new("/data/paper-writer"));
        assert_eq!(p.config, Path::new("/home/lena/.config/paper-writer"));
        assert_eq!(p.cache, Path::new("/cache/paper-writer"));
        assert_eq!(p.logs, Path::new("/state/paper-writer/logs"));
        assert_eq!(p.settings(), Path::new("/home/lena/.config/paper-writer/settings.toml"));
        assert_eq!(p.components, Path::new("/data/paper-writer/components"));
        assert_eq!(p.blocks(), Path::new("/data/paper-writer/blocks"));
        assert_eq!(p.projects_default, Path::new("/home/lena/Thesis"));

        let relative = Paths::system_in(
            home,
            env_of(&[
                ("XDG_DATA_HOME", "local/share"),
                ("XDG_CONFIG_HOME", "config"),
                ("XDG_CACHE_HOME", "cache"),
                ("XDG_STATE_HOME", "state"),
            ]),
        );
        assert_eq!(relative.data, home.join(".local/share/paper-writer"));
        assert_eq!(relative.config, home.join(".config/paper-writer"));
        assert_eq!(relative.cache, home.join(".cache/paper-writer"));
        assert_eq!(relative.logs, home.join(".local/state/paper-writer/logs"));

        let defaults = Paths::system_in(home, env_of(&[]));
        assert_eq!(defaults.data, home.join(".local/share/paper-writer"));
        assert_eq!(defaults.config, home.join(".config/paper-writer"));
        assert_eq!(defaults.cache, home.join(".cache/paper-writer"));
        assert_eq!(defaults.logs, home.join(".local/state/paper-writer/logs"));
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn mac_and_windows_keep_settings_in_data() {
        let home = Path::new("/Users/lena");
        let p = Paths::system_in(home, env_of(&[("XDG_CONFIG_HOME", "/elsewhere")]));
        assert_eq!(p.config, p.data);
        assert_eq!(p.settings(), p.data.join("settings.toml"));
        assert_eq!(p.profile(), p.data.join("profile.toml"));
    }

    #[test]
    fn demo_and_test_roots_are_self_contained() {
        let root = Path::new("/tmp/tw-root");
        for p in [Paths::under(root), {
            let mut d = Paths::under(root);
            d.config = root.join("config");
            d
        }] {
            for dir in [&p.data, &p.config, &p.logs, &p.cache, &p.components, &p.projects_default] {
                assert!(dir.starts_with(root), "{} outside {root:?}", dir.display());
            }
        }
        let demo = Paths::demo();
        let root = demo.data.parent().unwrap();
        for dir in [&demo.data, &demo.config, &demo.logs, &demo.cache, &demo.components] {
            assert!(dir.starts_with(root), "{} outside demo root {}", dir.display(), root.display());
        }
        assert_eq!(demo.settings(), demo.config.join("settings.toml"));
    }
}
