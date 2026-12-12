use super::*;
impl App {
    pub(super) fn enter_planner_view(&mut self) {
        self.enter_planner_view_msg(None);
    }

    pub(super) fn enter_planner_view_msg(&mut self, message: Option<String>) {
        let (cakes, cake_err) = read_cakes(self.repo.as_ref());
        let message = merge_messages(message, cake_err);
        let tasks = self
            .repo
            .as_ref()
            .and_then(|r| r.list_team_tasks().ok())
            .unwrap_or_default();
        self.cached_cakes = cakes.clone();
        self.screen = Screen::PlannerView {
            cakes,
            tasks,
            selected: 0,
            message,
        };
    }

    pub(super) fn handle_planner_view(&mut self, key: KeyEvent) {
        let km = self.config.keys.clone();
        if is_key(&key, &km.quit) {
            self.try_quit();
            return;
        }
        if is_key(&key, &km.push) {
            self.screen = Screen::SyncConfirm;
            return;
        }
        if is_key(&key, &km.pull) {
            self.handle_list_pull();
            return;
        }
        if self.filter_active {
            self.handle_planner_filter_active(key);
            return;
        }
        if key.code == KeyCode::Esc && !self.filter.is_empty() {
            self.filter.clear();
            if let Screen::PlannerView { selected, .. } = &mut self.screen {
                *selected = 0;
            }
            return;
        }
        if is_key(&key, &km.hide_done) {
            self.hide_done = !self.hide_done;
            if let Screen::PlannerView { selected, .. } = &mut self.screen {
                *selected = 0;
            }
            return;
        }
        if self.handle_planner_action(key, &km) {
            return;
        }
        let f = if self.filter.is_empty() {
            String::new()
        } else {
            self.filter.to_lowercase()
        };
        let hd = self.hide_done;
        let visible_count = if let Screen::PlannerView { cakes, tasks, .. } = &self.screen {
            planner_visible_tasks(cakes, tasks, &f, hd, true).len()
        } else {
            return;
        };
        self.handle_planner_nav(key, &km, visible_count);
    }

    fn handle_planner_filter_active(&mut self, key: KeyEvent) {
        let Screen::PlannerView { selected, .. } = &mut self.screen else {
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

    fn handle_planner_action(&mut self, key: KeyEvent, km: &crate::config::KeyMap) -> bool {
        let f = if self.filter.is_empty() {
            String::new()
        } else {
            self.filter.to_lowercase()
        };
        let hd = self.hide_done;
        if is_key(&key, &km.detail) {
            let task = if let Screen::PlannerView {
                cakes,
                tasks,
                selected,
                ..
            } = &self.screen
            {
                planner_visible_tasks(cakes, tasks, &f, hd, true)
                    .get(*selected)
                    .map(|(_, t)| t.clone())
            } else {
                None
            };
            if let Some(t) = task {
                let siblings = self.siblings_for(&t);
                self.enter_detail(t, siblings, true);
            }
            return true;
        }
        if is_key(&key, &km.create_cake) {
            self.screen = Screen::CreateCake {
                title: String::new(),
                from_planner: true,
            };
            return true;
        }
        if is_key(&key, &km.create) {
            self.open_create_screen();
            return true;
        }
        if is_key(&key, &km.assign) {
            let task_id = if let Screen::PlannerView {
                cakes,
                tasks,
                selected,
                ..
            } = &self.screen
            {
                planner_visible_tasks(cakes, tasks, &f, hd, true)
                    .get(*selected)
                    .map(|(_, t)| t.id.clone())
            } else {
                None
            };
            if let Some(id) = task_id {
                let users = self
                    .repo
                    .as_ref()
                    .and_then(|r| r.list_users().ok())
                    .unwrap_or_default();
                self.screen = Screen::AssignTask {
                    task_id: id,
                    users,
                    selected: 0,
                    filter: String::new(),
                };
            }
            return true;
        }
        if is_key(&key, &km.backlog) {
            self.do_planner_backlog();
            return true;
        }
        if is_key(&key, &km.delete) {
            let sel = if let Screen::PlannerView {
                cakes,
                tasks,
                selected,
                ..
            } = &self.screen
            {
                planner_visible_tasks(cakes, tasks, &f, hd, true)
                    .get(*selected)
                    .map(|(_, t)| (t.id.clone(), t.title.clone()))
            } else {
                None
            };
            if let Some((id, title)) = sel {
                self.screen = Screen::DeleteConfirm {
                    task_id: id,
                    task_title: title,
                };
            }
            return true;
        }
        false
    }

    fn handle_planner_nav(
        &mut self,
        key: KeyEvent,
        km: &crate::config::KeyMap,
        visible_count: usize,
    ) {
        let no_mod = key.modifiers == KeyModifiers::NONE;
        let up_k = km.up.chars().next().unwrap_or('w');
        let dn_k = km.down.chars().next().unwrap_or('s');
        let is_up = key.code == KeyCode::Up
            || (matches!(key.code, KeyCode::Char(c) if c == up_k) && km.up.len() == 1 && no_mod);
        let is_dn = key.code == KeyCode::Down
            || (matches!(key.code, KeyCode::Char(c) if c == dn_k) && km.down.len() == 1 && no_mod);
        if is_key(&key, &km.filter) || key.code == KeyCode::Char('/') {
            self.filter_active = true;
            self.filter.clear();
            if let Screen::PlannerView { selected, .. } = &mut self.screen {
                *selected = 0;
            }
            return;
        }
        let Screen::PlannerView { selected, .. } = &mut self.screen else {
            return;
        };
        if is_up && visible_count > 0 {
            *selected = selected.checked_sub(1).unwrap_or(visible_count - 1);
            return;
        }
        if is_dn && visible_count > 0 {
            *selected = (*selected + 1) % visible_count;
            return;
        }
        match key.code {
            KeyCode::Tab => {
                self.filter.clear();
                self.filter_active = false;
                self.context = TaskContext::Backlog;
                self.enter_task_list(None, None);
            }
            KeyCode::BackTab => {
                self.filter.clear();
                self.filter_active = false;
                self.context = TaskContext::Personal;
                self.enter_task_list(None, None);
            }
            _ => {}
        }
    }

    fn do_planner_backlog(&mut self) {
        let f = if self.filter.is_empty() {
            String::new()
        } else {
            self.filter.to_lowercase()
        };
        let hd = self.hide_done;
        let task_id = if let Screen::PlannerView {
            cakes,
            tasks,
            selected,
            ..
        } = &self.screen
        {
            planner_visible_tasks(cakes, tasks, &f, hd, true)
                .get(*selected)
                .map(|(_, t)| t.id.clone())
        } else {
            None
        };
        let Some(id) = task_id else { return };

        let message = self
            .repo
            .as_ref()
            .and_then(|r| r.move_task_to_backlog(&id).err())
            .map(|e| e.to_string());
        self.enter_planner_view_msg(message);
    }
}
