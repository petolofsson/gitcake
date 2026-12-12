use super::*;
impl App {
    // ── sync confirm ──────────────────────────────────────────────────────────

    pub(super) fn handle_sync_confirm(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                let result = self
                    .repo
                    .as_ref()
                    .map(|r| match self.context {
                        TaskContext::Personal => r.push(),
                        TaskContext::Backlog => r.push_backlog(),
                    })
                    .unwrap_or(Err(gitcake_core::error::AppError::NoRepo));
                let msg = match result {
                    Ok(_) => "Successfully pushed.".into(),
                    Err(e) => classify_push_error(&e.to_string(), &self.glyphs.push),
                };
                self.enter_task_list(Some(msg), None);
            }
            KeyCode::Enter
            | KeyCode::Esc
            | KeyCode::Char('q')
            | KeyCode::Char('n')
            | KeyCode::Char('N') => {
                self.enter_task_list(None, None);
            }
            _ => {}
        }
    }

    // ── push prompt (on quit) ─────────────────────────────────────────────────

    pub(super) fn handle_push_prompt(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.exit_message = Some(match self.repo.as_ref().map(|r| r.push()) {
                    Some(Ok(_)) => "Successfully pushed.".into(),
                    Some(Err(e)) => classify_push_error(&e.to_string(), &self.glyphs.push),
                    None => "No repo connected.".into(),
                });
                self.should_quit = true;
            }
            KeyCode::Enter | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.should_quit = true;
            }
            KeyCode::Esc => {
                self.enter_task_list(None, None);
            }
            _ => {}
        }
    }

    // ── planner ───────────────────────────────────────────────────────────────

    pub(super) fn handle_create_cake(&mut self, key: KeyEvent) {
        if is_ctrl_q(&key) {
            self.try_quit();
            return;
        }
        let (title_val, from_planner) = match &self.screen {
            Screen::CreateCake {
                title,
                from_planner,
            } => (title.clone(), *from_planner),
            _ => return,
        };
        match key.code {
            KeyCode::Esc => {
                if from_planner {
                    self.enter_planner_view();
                } else {
                    self.enter_task_list(None, None);
                }
            }
            KeyCode::Enter if !title_val.is_empty() => {
                let owner = self.repo.as_ref().map(|r| r.info.username.clone());
                let result = self.repo.as_ref().map(|r| {
                    r.create_cake(NewCake {
                        title: title_val,
                        owner,
                        ..Default::default()
                    })
                });
                // Surface create_cake errors to the user via the flash row (both origins).
                let msg = match result {
                    Some(Ok(_)) => None,
                    Some(Err(e)) => Some(e.to_string()),
                    None => Some("No repo.".to_string()),
                };
                if from_planner {
                    self.enter_planner_view_msg(msg);
                } else {
                    self.enter_task_list(msg, None);
                }
            }
            KeyCode::Backspace => {
                if let Screen::CreateCake { title, .. } = &mut self.screen {
                    title.pop();
                }
            }
            KeyCode::Char(c) if key.modifiers == KeyModifiers::NONE => {
                if let Screen::CreateCake { title, .. } = &mut self.screen {
                    title.push(c);
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_pick_cake(&mut self, key: KeyEvent) {
        let Screen::PickCake {
            task_id,
            cakes,
            selected,
            filter,
        } = &mut self.screen
        else {
            return;
        };
        let fl = filter.to_lowercase();
        let filtered: Vec<_> = std::iter::once(None)
            .chain(cakes.iter().map(Some))
            .filter(|c| {
                c.map(|c: &Cake| c.title.to_lowercase().contains(&fl))
                    .unwrap_or(true)
            })
            .collect();
        let filtered_len = filtered.len();
        match key.code {
            KeyCode::Up => {
                if *selected > 0 {
                    *selected -= 1;
                }
            }
            KeyCode::Down => {
                if filtered_len > 0 && *selected < filtered_len - 1 {
                    *selected += 1;
                }
            }
            KeyCode::Backspace => {
                filter.pop();
                *selected = 0;
            }
            KeyCode::Char(c) if key.modifiers == KeyModifiers::NONE => {
                filter.push(c);
                *selected = 0;
            }
            KeyCode::Enter => {
                let chosen = filtered
                    .get(*selected)
                    .and_then(|c| *c)
                    .map(|c| c.id.clone());
                let id = task_id.clone();
                let patch = TaskPatch {
                    cake_id: Some(chosen),
                    ..Default::default()
                };
                if let Some(t) = self
                    .repo
                    .as_ref()
                    .and_then(|r| r.update_task(&id, patch).ok())
                {
                    let siblings = self.siblings_for(&t);
                    self.screen = Screen::Detail {
                        task: t,
                        siblings,
                        message: None,
                        selected_field: DetailField::Cake,
                        from_planner: false,
                    };
                } else {
                    self.enter_task_list(None, None);
                }
            }
            KeyCode::Esc => {
                let id = task_id.clone();
                let task = self.repo.as_ref().and_then(|r| r.get_task(&id).ok());
                if let Some(t) = task {
                    let siblings = self.siblings_for(&t);
                    self.screen = Screen::Detail {
                        task: t,
                        siblings,
                        message: None,
                        selected_field: DetailField::Cake,
                        from_planner: false,
                    };
                } else {
                    self.enter_task_list(None, None);
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_assign_task(&mut self, key: KeyEvent) {
        let Screen::AssignTask {
            task_id,
            users,
            selected,
            filter,
        } = &mut self.screen
        else {
            return;
        };
        let filtered_len = users
            .iter()
            .filter(|u| u.to_lowercase().starts_with(&filter.to_lowercase()))
            .count();
        match key.code {
            KeyCode::Up => {
                if *selected > 0 {
                    *selected -= 1;
                }
            }
            KeyCode::Down => {
                if filtered_len > 0 && *selected < filtered_len - 1 {
                    *selected += 1;
                }
            }
            KeyCode::Backspace => {
                filter.pop();
                *selected = 0;
            }
            KeyCode::Char(c) if key.modifiers == KeyModifiers::NONE => {
                filter.push(c);
                *selected = 0;
            }
            KeyCode::Enter => {
                let f = filter.to_lowercase();
                let owner = users
                    .iter()
                    .filter(|u| u.to_lowercase().starts_with(&f))
                    .nth(*selected)
                    .cloned();
                let id = task_id.clone();
                if owner.is_none() {
                    return;
                }
                let result = self
                    .repo
                    .as_ref()
                    .map(|r| r.assign_task(&id, owner.clone()));
                let msg = match result {
                    Some(Ok(_)) => Some("Assigned.".into()),
                    Some(Err(e)) => Some(e.to_string()),
                    None => None,
                };
                if self.context == TaskContext::Backlog && owner.is_some() {
                    self.context = TaskContext::Personal;
                }
                self.enter_task_list(msg, Some(&id));
            }
            KeyCode::Esc => {
                let id = task_id.clone();
                self.enter_task_list(None, Some(&id));
            }
            _ => {}
        }
    }

    pub(super) fn handle_delete_confirm(&mut self, key: KeyEvent) {
        let Screen::DeleteConfirm { task_id, .. } = &self.screen else {
            return;
        };
        let id = task_id.clone();
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                let msg = match self.repo.as_ref().map(|r| r.delete_task(&id)) {
                    Some(Ok(())) => Some("Deleted.".into()),
                    Some(Err(e)) => Some(e.to_string()),
                    None => None,
                };
                self.enter_task_list(msg, None);
            }
            KeyCode::Enter | KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                self.enter_task_list(None, Some(&id));
            }
            _ => {}
        }
    }
}
