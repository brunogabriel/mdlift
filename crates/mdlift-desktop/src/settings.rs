use std::{env, fs, io, path::PathBuf};

fn api_key_path() -> io::Result<PathBuf> {
    let config_dir = env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "Could not locate config directory")
        })?;
    Ok(config_dir.join("mdlift").join("firecrawl_api_key"))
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
