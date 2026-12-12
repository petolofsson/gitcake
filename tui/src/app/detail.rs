use super::*;
impl App {
    // ── detail ────────────────────────────────────────────────────────────────

    pub(super) fn enter_detail(&mut self, task: Task, siblings: Vec<Task>, from_planner: bool) {
        self.git_ahead = self.repo.as_ref().and_then(|r| r.git_status());
        self.screen = Screen::Detail {
            task,
            siblings,
            message: None,
            selected_field: DetailField::Type,
            from_planner,
        };
    }

    pub(super) fn siblings_for(&self, task: &Task) -> Vec<Task> {
        let cake_id = match &task.cake_id {
            Some(id) => id.clone(),
            None => return vec![],
        };
        self.repo
            .as_ref()
            .and_then(|r| r.list_all_tasks().ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t.cake_id.as_deref() == Some(&cake_id))
            .collect()
    }

    pub(super) fn handle_detail(&mut self, key: KeyEvent) {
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
            self.do_detail_pull();
            return;
        }
        if key.code == KeyCode::Tab || key.code == KeyCode::BackTab {
            self.handle_detail_tab(key);
            return;
        }
        let (
            task_id,
            task_type,
            task_status,
            task_priority,
            task_ai_flagged,
            from_planner,
            sel_field,
        ) = match &self.screen {
            Screen::Detail {
                task,
                from_planner,
                selected_field,
                ..
            } => (
                task.id.clone(),
                task.task_type.clone(),
                task.status.clone(),
                task.priority.clone(),
                task.ai_flagged,
                *from_planner,
                *selected_field,
            ),
            _ => return,
        };
        if is_key(&key, &km.back) || key.code == KeyCode::Esc {
            if from_planner {
                self.enter_planner_view();
            } else {
                self.enter_task_list(None, Some(&task_id));
            }
            return;
        }
        if is_key(&key, &km.edit) {
            self.open_detail_editor(task_id, from_planner);
            return;
        }
        if is_key(&key, &km.up) || is_key(&key, &km.down) {
            self.detail_nav_field(sel_field, &km, &key);
            return;
        }
        if is_key(&key, &km.field_cycle) {
            self.do_detail_field_cycle(
                task_id,
                sel_field,
                task_type,
                task_status,
                task_priority,
                task_ai_flagged,
            );
            return;
        }
        if is_key(&key, &km.status_cycle) {
            self.do_detail_field_cycle(
                task_id,
                DetailField::Status,
                task_type,
                task_status,
                task_priority,
                task_ai_flagged,
            );
            return;
        }
        if is_key(&key, &km.assign) {
            let users = self
                .repo
                .as_ref()
                .and_then(|r| r.list_users().ok())
                .unwrap_or_default();
            self.screen = Screen::AssignTask {
                task_id,
                users,
                selected: 0,
                filter: String::new(),
            };
            return;
        }
        self.handle_detail_num_keys(
            key,
            task_id,
            task_type,
            task_status,
            task_priority,
            task_ai_flagged,
        );
    }

    fn handle_detail_num_keys(
        &mut self,
        key: KeyEvent,
        task_id: String,
        task_type: TaskType,
        task_status: TaskStatus,
        task_priority: Priority,
        task_ai_flagged: bool,
    ) {
        if key.modifiers != KeyModifiers::NONE {
            return;
        }
        let mut cycle = |field| {
            self.do_detail_field_cycle(
                task_id.clone(),
                field,
                task_type.clone(),
                task_status.clone(),
                task_priority.clone(),
                task_ai_flagged,
            )
        };
        match key.code {
            KeyCode::Char('1') => cycle(DetailField::Type),
            KeyCode::Char('2') => cycle(DetailField::Status),
            KeyCode::Char('3') => cycle(DetailField::Priority),
            KeyCode::Char('4') => cycle(DetailField::AiFlagged),
            KeyCode::Char('5') => cycle(DetailField::Cake),
            KeyCode::Char('6') => cycle(DetailField::Assign),
            _ => {}
        }
    }

    fn handle_detail_tab(&mut self, key: KeyEvent) {
        let (task_id, siblings, from_planner) = match &self.screen {
            Screen::Detail {
                task,
                siblings,
                from_planner,
                ..
            } => (task.id.clone(), siblings.clone(), *from_planner),
            _ => return,
        };
        let mut sorted = siblings.clone();
        sorted.sort_by_key(|t| {
            (
                match t.status {
                    TaskStatus::InProgress => 0u8,
                    TaskStatus::Open => 1,
                    TaskStatus::Done => 2,
                },
                match t.priority {
                    Priority::Urgent => 0u8,
                    Priority::High => 1,
                    Priority::Normal => 2,
                },
            )
        });
        let n = sorted.len();
        if n > 1 {
            let pos = sorted.iter().position(|s| s.id == task_id).unwrap_or(0);
            let next_pos = if key.code == KeyCode::Tab {
                (pos + 1) % n
            } else {
                pos.checked_sub(1).unwrap_or(n - 1)
            };
            let next_task = sorted[next_pos].clone();
            let new_siblings = self.siblings_for(&next_task);
            self.screen = Screen::Detail {
                task: next_task,
                siblings: new_siblings,
                message: None,
                selected_field: DetailField::Type,
                from_planner,
            };
        }
    }

    fn detail_nav_field(
        &mut self,
        sel_field: DetailField,
        km: &crate::config::KeyMap,
        key: &KeyEvent,
    ) {
        let fields = [
            DetailField::Type,
            DetailField::Status,
            DetailField::Priority,
            DetailField::AiFlagged,
            DetailField::Cake,
            DetailField::Assign,
        ];
        let cur = fields.iter().position(|f| *f == sel_field).unwrap_or(0);
        let next = if is_key(key, &km.up) {
            cur.checked_sub(1).unwrap_or(fields.len() - 1)
        } else {
            (cur + 1) % fields.len()
        };
        if let Screen::Detail { selected_field, .. } = &mut self.screen {
            *selected_field = fields[next];
        }
    }

    fn open_detail_editor(&mut self, task_id: String, from_planner: bool) {
        let Some(repo) = &self.repo else { return };
        let msg = match editor::edit(repo, &task_id, editor::launch) {
            Ok(true) => Some("Task updated.".to_string()),
            Ok(false) => None,
            Err(e) => Some(e),
        };
        self.needs_clear = true;
        match repo.get_task(&task_id) {
            Ok(task) => {
                let siblings = self.siblings_for(&task);
                self.screen = Screen::Detail {
                    task,
                    siblings,
                    message: msg,
                    selected_field: DetailField::Type,
                    from_planner,
                };
            }
            Err(e) => self.enter_task_list(msg.or_else(|| Some(e.to_string())), None),
        }
    }
    fn do_detail_pull(&mut self) {
        let (task_id, from_planner) = if let Screen::Detail {
            task, from_planner, ..
        } = &self.screen
        {
            (task.id.clone(), *from_planner)
        } else {
            return;
        };
        let (pull_msg, pull_err) = match self.repo.as_ref().map(|r| r.pull()) {
            Some(r) => classify_pull_result(r),
            None => (None, Some("No repo connected.".to_string())),
        };
        self.pull_error = pull_err;
        if from_planner {
            self.enter_planner_view();
        } else {
            self.enter_task_list(pull_msg, Some(&task_id));
        }
    }

    fn do_detail_field_cycle(
        &mut self,
        task_id: String,
        field: DetailField,
        task_type: TaskType,
        task_status: TaskStatus,
        task_priority: Priority,
        task_ai_flagged: bool,
    ) {
        let Some(repo) = &self.repo else { return };
        let updated = match field {
            DetailField::Type => repo.change_task_type(&task_id, next_task_type(task_type)),
            DetailField::Status if self.context == TaskContext::Backlog => return,
            DetailField::Status if task_status == TaskStatus::InProgress => {
                repo.mark_task_done(&task_id)
            }
            DetailField::Status => repo.set_task_in_progress(&task_id),
            DetailField::Priority => repo.update_task(
                &task_id,
                TaskPatch {
                    priority: Some(next_priority(task_priority)),
                    ..Default::default()
                },
            ),
            DetailField::AiFlagged => repo.update_task(
                &task_id,
                TaskPatch {
                    ai_flagged: Some(!task_ai_flagged),
                    ..Default::default()
                },
            ),
            DetailField::Cake => {
                let cakes = self.cached_cakes.clone();
                self.screen = Screen::PickCake {
                    task_id,
                    cakes,
                    selected: 0,
                    filter: String::new(),
                };
                return;
            }
            DetailField::Assign => {
                let users = self
                    .repo
                    .as_ref()
                    .and_then(|r| r.list_users().ok())
                    .unwrap_or_default();
                self.screen = Screen::AssignTask {
                    task_id,
                    users,
                    selected: 0,
                    filter: String::new(),
                };
                return;
            }
        };
        if let Screen::Detail { task, message, .. } = &mut self.screen {
            match updated {
                Ok(t) => {
                    *task = t;
                    *message = None;
                }
                Err(e) => *message = Some(e.to_string()),
            }
        }
    }
}
