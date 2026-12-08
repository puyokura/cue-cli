//! Where the CLI keeps its token and base URL.

use std::fs;
use std::path::PathBuf;

pub struct StatePaths {
    pub dir: PathBuf,
    pub token: PathBuf,
    pub base: PathBuf,
}

impl StatePaths {
    /// Resolve without creating anything, so `doctor` can report a path that
    /// does not exist yet instead of creating it as a side effect.
    pub fn resolve() -> Result<Self, String> {
        let candidate = first_env(&["CUE_STATE", "CUE_MCP_STATE"]);
        let raw = match candidate {
            Some(value) => PathBuf::from(value),
            None => match empty_env_var() {
                Some(name) => {
                    return Err(format!(
                        "{name} is set but empty; give it a path or unset it"
                    ))
                }
                None => os_default_dir()?,
            },
        };
        Ok(Self::from_path(raw))
    }

    fn from_path(raw: PathBuf) -> Self {
        if raw.is_file() {
            let dir = match raw.parent() {
                Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
                _ => PathBuf::from("."),
            };
            let base = raw.with_extension("base");
            return Self {
                dir,
                token: raw,
                base,
            };
        }
        Self {
            token: raw.join("token"),
            base: raw.join("base"),
            dir: raw,
        }
    }

    /// Create the directory and tighten its permissions.
    pub fn ensure(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("create {}: {e}", self.dir.display()))?;
        crate::restrict_path(&self.dir)?;
        Ok(())
    }

    pub fn read_token(&self) -> Option<String> {
        let raw = fs::read_to_string(&self.token).ok()?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    pub fn read_base(&self) -> Option<String> {
        let raw = fs::read_to_string(&self.base).ok()?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }
}

/// Whether a state variable was set to an empty value.
pub fn empty_env_var() -> Option<String> {
    for name in ["CUE_STATE", "CUE_MCP_STATE"] {
        if let Ok(value) = std::env::var(name) {
            if value.trim().is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn first_env(names: &[&str]) -> Option<String> {
    for name in names {
        if let Ok(value) = std::env::var(name) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn os_default_dir() -> Result<PathBuf, String> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    let base = base.ok_or(
        "cannot locate a config directory (set APPDATA, XDG_CONFIG_HOME, CUE_STATE or CUE_MCP_STATE)",
    )?;
    Ok(base.join("cue-cli"))
}
