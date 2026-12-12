use super::*;
impl App {
    // ── setup ─────────────────────────────────────────────────────────────────

    pub(super) fn handle_setup(&mut self, key: KeyEvent) {
        let Screen::Setup {
            input,
            error: _,
            can_cancel,
        } = &mut self.screen
        else {
            return;
        };
        let can_cancel = *can_cancel;
        if is_ctrl_q(&key) {
            self.should_quit = true;
            return;
        }
        match key.code {
            KeyCode::Char(c) => input.push(c),
            KeyCode::Backspace => {
                input.pop();
            }
            KeyCode::Enter => {
                let path = input.trim().to_string();
                self.evaluate_path(path, can_cancel);
            }
            KeyCode::Esc => {
                if can_cancel {
                    self.enter_task_list(None, None);
                } else {
                    self.should_quit = true;
                }
            }
            _ => {}
        }
    }

    // ── init repo ─────────────────────────────────────────────────────────────

    pub(super) fn handle_init_repo(&mut self, key: KeyEvent) {
        let Screen::InitRepo {
            path,
            name,
            error: _,
        } = &mut self.screen
        else {
            return;
        };
        match key.code {
            KeyCode::Char(c) => name.push(c),
            KeyCode::Backspace => {
                name.pop();
            }
            KeyCode::Enter => {
                let path = path.clone();
                let name = name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                match TaskRepo::init(&path, &name) {
                    Ok(repo) => {
                        self.config.repo_path = Some(path);
                        let save_err = self
                            .config
                            .save()
                            .err()
                            .map(|e| format!("config save failed: {e}"));
                        self.repo = Some(repo);
                        let msg = merge_messages(Some("Repo initialized.".into()), save_err);
                        self.enter_task_list(msg, None);
                    }
                    Err(e) => {
                        self.screen = Screen::InitRepo {
                            path,
                            name,
                            error: Some(e.to_string()),
                        };
                    }
                }
            }
            KeyCode::Esc => {
                let path = path.clone();
                self.screen = Screen::Setup {
                    input: path,
                    error: None,
                    can_cancel: false,
                };
            }
            _ => {}
        }
    }

    fn evaluate_path(&mut self, path: String, can_cancel: bool) {
        let path = expand_tilde(&path);
        let p = Path::new(&path);
        if !p.join(".git").exists() {
            self.screen = Screen::Setup {
                input: path,
                error: Some("Not a git repository.".into()),
                can_cancel,
            };
            return;
        }
        if p.join("gitcake.toml").exists() {
            match TaskRepo::open(&path) {
                Ok(repo) => {
                    self.config.repo_path = Some(path);
                    let save_err = self
                        .config
                        .save()
                        .err()
                        .map(|e| format!("config save failed: {e}"));

                    let (lock_path, lock_warning) =
                        acquire_lock(&repo.info.path, &self.glyphs.push);
                    self.repo = Some(repo);
                    self.lock_path = lock_path;
                    self.lock_warning = lock_warning;
                    self.pull_error = None;
                    self.enter_task_list(save_err, None);
                }
                Err(e) => {
                    self.screen = Screen::Setup {
                        input: path,
                        error: Some(e.to_string()),
                        can_cancel,
                    };
                }
            }
            return;
        }
        if is_empty_repo(p) {
            self.screen = Screen::InitRepo {
                path,
                name: String::new(),
                error: None,
            };
        } else {
            self.screen = Screen::Setup {
                input: path,
                error: Some(
                    "This looks like a code repo. Point to a dedicated gitcake repo.".into(),
                ),
                can_cancel,
            };
        }
    }
}
fn expand_tilde(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().into_owned();
        }
    } else if path == "~" {
        if let Some(home) = dirs::home_dir() {
            return home.to_string_lossy().into_owned();
        }
    }
    path.to_string()
}

fn is_empty_repo(path: &Path) -> bool {
    let Ok(entries) = fs::read_dir(path) else {
        return false;
    };
    entries.into_iter().all(|entry| {
        let Ok(entry) = entry else {
            return false;
        };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        matches!(
            name.as_str(),
            ".git"
                | "readme.md"
                | "readme"
                | "readme.txt"
                | ".gitignore"
                | ".gitattributes"
                | ".gitkeep"
        )
    })
}
