use std::{fs, path::Path, process::Command};

pub fn isolated<'a>(cmd: &'a mut Command, home: &Path) -> &'a mut Command {
    cmd.current_dir(home)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env_remove("GIT_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_WORK_TREE")
}

pub fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    for args in [
        vec!["init"],
        vec!["config", "commit.gpgsign", "false"],
        vec!["config", "core.hooksPath", "/dev/null"],
        vec!["config", "user.name", "Alice"],
        vec!["config", "user.email", "alice@example.org"],
    ] {
        assert!(isolated(&mut Command::new("git"), path)
            .args(args)
            .output()
            .unwrap()
            .status
            .success());
    }
    fs::write(path.join("gitcake.toml"), "name = 'fixture'").unwrap();
    let config = config_file(path);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, format!("repo_path = {:?}\n", path)).unwrap();
    dir
}

pub fn config_file(path: &Path) -> std::path::PathBuf {
    path.join(if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".config"
    })
    .join("gitcake")
    .join("config.toml")
}
