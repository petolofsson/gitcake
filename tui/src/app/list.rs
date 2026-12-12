use super::*;
impl App {
    // ── task list ─────────────────────────────────────────────────────────────

    pub(super) fn handle_task_list(&mut self, key: KeyEvent) {
        if is_key(&key, &self.config.keys.quit) {
            self.try_quit();
            return;
        }
        if self.filter_active {
            self.handle_filter_input(key);
            return;
        }
        if is_key(&key, &self.config.keys.push) {
            self.screen = Screen::SyncConfirm;
            return;
        }
        if is_key(&key, &self.config.keys.pull) {
            self.handle_list_pull();
            return;
        }
        if key.code == KeyCode::Esc {
            if !self.filter.is_empty() {
                self.filter.clear();
                if let Screen::TaskList { selected, .. } = &mut self.screen {
                    *selected = 0;
                }
                return;
            }
            self.pull_error = None;
            return;
        }
        if is_key(&key, &self.config.keys.filter) || key.code == KeyCode::Char('/') {
            self.filter_active = true;
            self.filter.clear();
            if let Screen::TaskList { selected, .. } = &mut self.screen {
                *selected = 0;
            }
            return;
        }
        if is_key(&key, &self.config.keys.hide_done) {
            self.hide_done = !self.hide_done;
            if let Screen::TaskList { selected, .. } = &mut self.screen {
                *selected = 0;
            }
            return;
        }
        let Screen::TaskList {
            tasks,
            selected,
            message,
        } = &mut self.screen
        else {
            return;
        };
        let filter = self.filter.clone();
        let hide_done = self.hide_done;
        let visible: Vec<usize> =
            tree_visible_indices(tasks, &self.cached_cakes, &filter, hide_done);
        let vc = visible.len();
        let no_mod = key.modifiers == KeyModifiers::NONE;
        let up_k = self.config.keys.up.chars().next().unwrap_or('w');
        let dn_k = self.config.keys.down.chars().next().unwrap_or('s');
        let is_up = key.code == KeyCode::Up
            || (matches!(key.code, KeyCode::Char(c) if c == up_k)
                && self.config.keys.up.len() == 1
                && no_mod);
        let is_dn = key.code == KeyCode::Down
            || (matches!(key.code, KeyCode::Char(c) if c == dn_k)
                && self.config.keys.down.len() == 1
                && no_mod);
        if is_up && vc > 0 {
            *selected = selected.checked_sub(1).unwrap_or(vc - 1);
            *message = None;
            return;
        }
        if is_dn && vc > 0 {
            *selected = (*selected + 1) % vc;
            *message = None;
            return;
        }
        let sel_task = visible.get(*selected).and_then(|&i| tasks.get(i)).cloned();
        self.handle_list_action_keys(key, sel_task);
    }

    fn handle_list_action_keys(&mut self, key: KeyEvent, sel_task: Option<Task>) {
        let km = self.config.keys.clone();
        if is_key(&key, &km.detail) {
            if let Some(t) = sel_task {
                let siblings = self.siblings_for(&t);
                self.enter_detail(t, siblings, false);
            }
            return;
        }
        if is_key(&key, &km.create) {
            self.open_create_screen();
            return;
        }
        if is_key(&key, &km.create_cake) {
            self.screen = Screen::CreateCake {
                title: String::new(),
                from_planner: false,
            };
            return;
        }
        if is_key(&key, &km.assign) {
            if let Some(t) = sel_task {
                let users = self
                    .repo
                    .as_ref()
                    .and_then(|r| r.list_users().ok())
                    .unwrap_or_default();
                self.screen = Screen::AssignTask {
                    task_id: t.id,
                    users,
                    selected: 0,
                    filter: String::new(),
                };
            }
            return;
        }
        if is_key(&key, &km.backlog) {
            if let Some(t) = sel_task {
                if self.context != TaskContext::Backlog {
                    let msg = match self.repo.as_ref().map(|r| r.move_task_to_backlog(&t.id)) {
                        Some(Ok(())) => Some("Moved to backlog.".to_string()),
                        Some(Err(e)) => Some(e.to_string()),
                        None => Some("No repo.".to_string()),
                    };
                    self.enter_task_list(msg, None);
                }
            }
            return;
        }
        if is_key(&key, &km.delete) {
            if let Some(t) = sel_task {
                self.screen = Screen::DeleteConfirm {
                    task_id: t.id,
                    task_title: t.title,
                };
            }
            return;
        }
        self.handle_list_tab_nav(key);
    }

    fn handle_list_tab_nav(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Tab => {
                self.filter.clear();
                self.filter_active = false;
                match self.context {
                    TaskContext::Personal => self.enter_planner_view(),
                    TaskContext::Backlog => {
                        self.context = TaskContext::Personal;
                        self.enter_task_list(None, None);
                    }
                }
            }
            KeyCode::BackTab => {
                self.filter.clear();
                self.filter_active = false;
                match self.context {
                    TaskContext::Personal => {
                        self.context = TaskContext::Backlog;
                        self.enter_task_list(None, None);
                    }
                    TaskContext::Backlog => self.enter_planner_view(),
                }
            }
            _ => {}
        }
    }

    fn handle_filter_input(&mut self, key: KeyEvent) {
        let Screen::TaskList { selected, .. } = &mut self.screen else {
            return;
        };
        match key.code {
            KeyCode::Esc => {
                if self.filter.is_empty() {
                    self.filter_active = false;
                } else {
                    self.filter.clear();
                    *selected = 0;
                }
            }
            KeyCode::Enter => {
                self.filter_active = false;
            }
            KeyCode::Backspace => {
                self.filter.pop();
                *selected = 0;
            }
            KeyCode::Char(c) => {
                self.filter.push(c);
                *selected = 0;
            }
            _ => {}
        }
    }

    pub(super) fn handle_list_pull(&mut self) {
        let current_id = if let Screen::TaskList {
            tasks, selected, ..
        } = &self.screen
        {
            let visible =
                tree_visible_indices(tasks, &self.cached_cakes, &self.filter, self.hide_done);
            visible
                .get(*selected)
                .and_then(|&i| tasks.get(i))
                .map(|t| t.id.clone())
        } else {
            None
        };
        let pull_result = self.repo.as_ref().map(|r| r.pull());
        let (pull_msg, pull_err) = match pull_result {
            Some(r) => classify_pull_result(r),
            None => (None, Some("No repo connected.".to_string())),
        };
        let no_error = pull_err.is_none();
        self.pull_error = pull_err;
        let msg = pull_msg.or_else(|| no_error.then(|| "Already up to date.".to_string()));
        self.enter_task_list(msg, current_id.as_deref());
    }

    pub(super) fn enter_task_list(&mut self, message: Option<String>, preserve_id: Option<&str>) {
        let (tasks, warnings) = self
            .repo
            .as_ref()
            .map(|r| match self.context {
                TaskContext::Personal => r.list_tasks().unwrap_or_default(),
                TaskContext::Backlog => {
                    let (all, w) = r.list_backlog_tasks().unwrap_or_default();
                    let active = all
                        .into_iter()
                        .filter(|t| t.status != TaskStatus::Done)
                        .collect();
                    (active, w)
                }
            })
            .unwrap_or_default();
        let msg = merge_messages(message, warn_summary(&warnings));

        let sorted = sort_for_display(tasks);
        let (cakes, cake_err) = read_cakes(self.repo.as_ref());
        self.cached_cakes = cakes;
        let msg = merge_messages(msg, cake_err);
        let selected = preserve_id
            .and_then(|id| {
                tree_visible_indices(&sorted, &self.cached_cakes, &self.filter, self.hide_done)
                    .iter()
                    .position(|&i| sorted[i].id == id)
            })
            .unwrap_or_default();
        self.screen = Screen::TaskList {
            tasks: sorted,
            selected,
            message: msg,
        };
    }
}
