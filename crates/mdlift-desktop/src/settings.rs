use std::{env, fs, io, path::PathBuf};

fn config_dir() -> io::Result<PathBuf> {
    let config_dir = env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "Could not locate config directory")
        })?;
    Ok(config_dir.join("mdlift"))
}

fn api_key_path() -> io::Result<PathBuf> {
    Ok(config_dir()?.join("firecrawl_api_key"))
}

pub fn load_api_key() -> io::Result<Option<String>> {
    let path = api_key_path()?;
    match fs::read_to_string(path) {
        Ok(key) if !key.trim().is_empty() => Ok(Some(key.trim().to_owned())),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn save_api_key(key: &str) -> io::Result<()> {
    let path = api_key_path()?;
    let directory = path.parent().expect("API key path has a parent");
    fs::create_dir_all(directory)?;
    fs::write(&path, key.trim())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn load_last_input() -> io::Result<Option<PathBuf>> {
    let path = config_dir()?.join("last_input_path");
    match fs::read_to_string(path) {
        Ok(value) if !value.trim().is_empty() => Ok(Some(PathBuf::from(value.trim()))),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn save_last_input(path: &std::path::Path) -> io::Result<()> {
    let config_dir = config_dir()?;
    fs::create_dir_all(&config_dir)?;
    let path_file = config_dir.join("last_input_path");
    fs::write(&path_file, path.to_string_lossy().as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path_file, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}
