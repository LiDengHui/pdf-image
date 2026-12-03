use std::path::PathBuf;

pub fn executable_names(stem: &str) -> Vec<String> {
    let mut names = Vec::new();

    #[cfg(windows)]
    {
        names.push(format!("{stem}.exe"));
        names.push(format!("{stem}.cmd"));
        names.push(format!("{stem}.bat"));
    }

    names.push(stem.to_string());
    names
}

pub fn primary_executable_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

pub fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;

    for directory in std::env::split_paths(&path) {
        if directory.as_os_str().is_empty() {
            continue;
        }
        for name in names {
            let candidate = directory.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}
