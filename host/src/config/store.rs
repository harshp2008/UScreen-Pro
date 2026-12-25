//! Reading and writing config.toml without losing anything:
//!
//! * a change is made to what is on disk now ([`FileConfig::update`]), never to a copy loaded
//!   earlier, so it cannot revert what the tray, the app or the desktop app wrote in between;
//! * the daemon and the desktop app take the same lock (`config.toml.lock`) around a change;
//! * a file that cannot be read or parsed is never replaced, so one typo does not reset every
//!   setting to its default;
//! * the new file is written beside the old one and renamed over it.

use super::{changes, config_path, FileConfig};
use anyhow::{Context, Result};
use std::os::fd::AsRawFd;
use std::path::Path;

/// Hold the lock the daemon and the desktop app share for changing `config`. Released when the
/// returned file is dropped. Do not call `save` or `update` while holding it.
fn lock(config: &Path) -> Result<std::fs::File> {
    if let Some(parent) = config.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(config.with_extension("toml.lock"))
        .context("open the config lock file")?;
    // SAFETY: flock on a descriptor that `file` keeps open.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error()).context("lock the config file");
    }
    Ok(file)
}

impl FileConfig {
    /// Read and sanitise the config file.
    ///
    /// A missing or unparsable file yields defaults, and out-of-range values are
    /// clamped (with a warning) so a bad number pushed once cannot poison every
    /// later run.
    pub fn load() -> Self {
        Self::load_from(&config_path())
    }

    /// [`Self::load`] from a given path.
    fn load_from(path: &Path) -> Self {
        let mut cfg = match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
                tracing::warn!("Invalid config at {:?}: {} — using defaults", path, e);
                Self::default()
            }),
            Err(_) => Self::default(),
        };
        cfg.sanitize();
        cfg
    }

    /// Write this config over the file. Use it only where `self` was just loaded; to change a
    /// setting use [`Self::update`].
    pub fn save(&self) -> Result<()> {
        let path = config_path();
        let _lock = lock(&path)?;
        self.write_to(&path)
    }

    /// Change the config as it is on disk now: `change` edits it and returns whether there is
    /// anything to write. Returns that. `change` must not load or save the config itself.
    pub fn update(change: impl FnOnce(&mut FileConfig) -> bool) -> Result<bool> {
        Self::update_at(&config_path(), change)
    }

    /// [`Self::update`] on a given path.
    fn update_at(path: &Path, change: impl FnOnce(&mut FileConfig) -> bool) -> Result<bool> {
        let _lock = lock(path)?;
        let mut cfg = Self::load_from(path);
        if !change(&mut cfg) {
            return Ok(false);
        }
        cfg.write_to(path)?;
        Ok(true)
    }

    /// Write the config as pretty TOML, logging which settings changed so that ones that drift
    /// unexpectedly can be traced. The caller holds the lock.
    fn write_to(&self, path: &Path) -> Result<()> {
        let text = toml::to_string_pretty(self).context("serialize config")?;
        match std::fs::read_to_string(path) {
            Ok(old) => {
                if let Err(e) = toml::from_str::<FileConfig>(&old) {
                    anyhow::bail!(
                        "{} is not valid, so it was left as it is (fix or delete it): {}",
                        path.display(),
                        e.message()
                    );
                }
                let changed = changes::describe(&old, &text);
                if !changed.is_empty() {
                    tracing::info!("Config written: {}", changed.join(", "));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(e).with_context(|| format!("cannot read {}", path.display()));
            }
        }
        // Write-then-rename: a reader must never see a half-written file.
        let tmp = path.with_extension(format!("toml.{}.tmp", std::process::id()));
        std::fs::write(&tmp, text).context("write config file")?;
        std::fs::rename(&tmp, path).context("replace config file")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A config path in a fresh directory of its own.
    fn temp_config(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("uscreen-store-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("config.toml")
    }

    /// A file with a typo keeps every byte: it is not replaced by defaults.
    #[test]
    fn an_unparsable_file_is_never_overwritten() {
        let path = temp_config("typo");
        let broken = "fps = 90\nwifi_address = \"10.0.0.2:5555\nbitrate = 30000\n";
        std::fs::write(&path, broken).unwrap();
        let result = FileConfig::update_at(&path, |c| {
            c.fps = 30;
            true
        });
        assert!(result.is_err(), "the write is refused");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
    }

    /// Nothing to change means nothing is written, and a missing file is created on a change.
    #[test]
    fn writes_only_when_there_is_a_change() {
        let path = temp_config("new");
        assert!(!FileConfig::update_at(&path, |_| false).unwrap());
        assert!(!path.exists());
        assert!(FileConfig::update_at(&path, |c| {
            c.fps = 30;
            true
        })
        .unwrap());
        assert_eq!(FileConfig::load_from(&path).fps, 30);
    }

    /// Many writers, each changing its own setting at the same time: none is lost.
    #[test]
    fn writers_at_the_same_time_lose_nothing() {
        let path = temp_config("race");
        let writers: Vec<_> = (0..16)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || {
                    FileConfig::update_at(&path, |c| {
                        c.tablets.entry(format!("D{i}")).or_default().label = "x".into();
                        true
                    })
                    .unwrap();
                })
            })
            .collect();
        for w in writers {
            w.join().unwrap();
        }
        assert_eq!(FileConfig::load_from(&path).tablets.len(), 16);
    }
}
