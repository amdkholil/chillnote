//! Login autostart entry for Linux desktop environments.

use std::path::PathBuf;

use crate::storage::AppError;

pub type Result<T> = std::result::Result<T, AppError>;

fn entry_path() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| directories::BaseDirs::new().map(|d| d.config_dir().to_path_buf()))?;
    Some(base.join("autostart").join("chillnote.desktop"))
}

pub fn is_enabled() -> bool {
    entry_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn enable() -> Result<()> {
    let Some(path) = entry_path() else {
        return Ok(());
    };
    let exe = std::env::current_exe().map_err(|e| AppError::Other(e.to_string()))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| AppError::Other(e.to_string()))?;
    }
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=ChillNote\n\
         Comment=Local-first notes and daily journal\n\
         Exec={}\n\
         Terminal=false\n\
         Categories=Office;TextEditor;\n\
         X-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    std::fs::write(&path, content).map_err(|e| AppError::Other(e.to_string()))
}

pub fn sync(enabled: bool) -> Result<()> {
    if enabled {
        enable()
    } else {
        disable()
    }
}

pub fn disable() -> Result<()> {
    let Some(path) = entry_path() else {
        return Ok(());
    };
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(AppError::Other(e.to_string())),
    }
}
