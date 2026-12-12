use super::*;
impl App {
    pub(super) fn open_create_screen(&mut self) {
        let info = self.repo.as_ref().map(|r| {
            let username = r.info.username.clone();
            let mut users = r.list_users().ok().unwrap_or_default();
            if !users.contains(&username) {
                users.insert(0, username.clone());
            }
            let user_sel = users.iter().position(|u| u == &username).unwrap_or(0);
            (users, user_sel)
        });
        if let Some((users, user_sel)) = info {
            let cakes = self.cached_cakes.clone();
            self.screen = Screen::Create {
                title: Input::default(),
                focus: CreateFocus::Title,
                task_type: TaskType::Task,
                priority: Priority::Normal,
                users,
                user_filter: String::new(),
                user_sel,
                cakes,
                cake_filter: String::new(),
                cake_sel: 0,
            };
        }
    }

    // ── create ────────────────────────────────────────────────────────────────

    pub(super) fn handle_create(&mut self, key: KeyEvent) {
        if is_key(&key, &self.config.keys.quit) {
            self.should_quit = true;
            return;
        }
        let no_mod = key.modifiers == KeyModifiers::NONE;
        let focus = match &self.screen {
            Screen::Create { focus, .. } => *focus,
            _ => return,
        };
        if key.code == KeyCode::Enter && no_mod {
            self.create_task_from_form();
            return;
        }
        if is_key(&key, &self.config.keys.create) {
            self.open_create_editor();
            return;
        }
        if key.code == KeyCode::Esc {
            match focus {
                CreateFocus::Title => {
                    self.enter_task_list(None, None);
                    return;
                }
                _ => {
                    if let Screen::Create {
                        focus,
                        user_filter,
                        cake_filter,
                        ..
                    } = &mut self.screen
                    {
                        user_filter.clear();
                        cake_filter.clear();
                        *focus = CreateFocus::Title;
                    }
                    return;
                }
            }
        }
        if self.handle_create_num_keys(key, focus) {
            return;
        }
        match focus {
            CreateFocus::Title => self.create_title_key(key),
            CreateFocus::Assignee => self.create_assignee_key(key),
            CreateFocus::Cake => self.create_cake_key(key),
        }
    }

    fn handle_create_num_keys(&mut self, key: KeyEvent, focus: CreateFocus) -> bool {
        if key.modifiers != KeyModifiers::NONE {
            return false;
        }
        match key.code {
            KeyCode::Char('1') => {
                if let Screen::Create { task_type, .. } = &mut self.screen {
                    *task_type = match task_type {
                        TaskType::Task => TaskType::Bug,
                        TaskType::Bug => TaskType::Incident,
                        TaskType::Incident => TaskType::Task,
                    };
                }
            }
            KeyCode::Char('2') => {
                if let Screen::Create { priority, .. } = &mut self.screen {
                    *priority = match priority {
                        Priority::Normal => Priority::High,
                        Priority::High => Priority::Urgent,
                        Priority::Urgent => Priority::Normal,
                    };
                }
            }
            KeyCode::Char('3') => match focus {
                CreateFocus::Assignee => self.advance_user_sel(),
                _ => {
                    if let Screen::Create {
                        focus, cake_filter, ..
                    } = &mut self.screen
                    {
                        cake_filter.clear();
                        *focus = CreateFocus::Assignee;
                    }
                }
            },
            KeyCode::Char('4') => match focus {
                CreateFocus::Cake => self.advance_cake_sel(),
                _ => {
                    if let Screen::Create {
                        focus, user_filter, ..
                    } = &mut self.screen
                    {
                        user_filter.clear();
                        *focus = CreateFocus::Cake;
                    }
                }
            },
            _ => {
                return false;
            }
        }
        true
    }

    fn create_title_key(&mut self, key: KeyEvent) {
        use tui_input::backend::crossterm::EventHandler;
        if let Screen::Create { title, .. } = &mut self.screen {
            title.handle_event(&crossterm::event::Event::Key(key));
        }
    }

    fn create_task_from_form(&mut self) {
        let extracted = match &self.screen {
            Screen::Create {
                title,
                task_type,
                priority,
                users,
                user_filter,
                user_sel,
                cakes,
                cake_sel,
                cake_filter,
                ..
            } => {
                let title_str = title.value().trim().to_string();
                if title_str.is_empty() {
                    return;
                }
                Some((
                    title_str,
                    task_type.clone(),
                    priority.clone(),
                    users.clone(),
                    user_filter.clone(),
                    *user_sel,
                    cakes.clone(),
                    *cake_sel,
                    cake_filter.clone(),
                ))
            }
            _ => None,
        };
        let Some((
            title_str,
            tt,
            priority,
            users,
            user_filter,
            user_sel,
            cakes,
            cake_sel,
            cake_filter,
        )) = extracted
        else {
            return;
        };
        let ctx = self.context;
        let f = user_filter.to_lowercase();
        let filt_u: Vec<&String> = users
            .iter()
            .filter(|u| f.is_empty() || u.to_lowercase().contains(&f))
            .collect();
        let assignee = filt_u.get(user_sel).map(|u| (*u).clone());
        let cf = cake_filter.to_lowercase();
        let none_vis = cf.is_empty() || "none".contains(&cf);
        let filt_c: Vec<&Cake> = cakes
            .iter()
            .filter(|c| cf.is_empty() || c.title.to_lowercase().contains(&cf))
            .collect();
        let cake_id = if none_vis {
            if cake_sel == 0 {
                None
            } else {
                filt_c.get(cake_sel - 1).map(|c| c.id.clone())
            }
        } else {
            filt_c.get(cake_sel).map(|c| c.id.clone())
        };
        let new_task = NewTask {
            title: title_str,
            task_type: tt,
            priority,
            cake_id,
            ..Default::default()
        };
        let create_result = match ctx {
            TaskContext::Personal => self.repo.as_ref().map(|r| r.create_task(new_task)),
            TaskContext::Backlog => self.repo.as_ref().map(|r| r.create_backlog_task(new_task)),
        };
        let msg = self.apply_create_extras(create_result, assignee, ctx);
        self.enter_task_list(Some(msg), None);
    }

    fn advance_user_sel(&mut self) {
        if let Screen::Create {
            users,
            user_filter,
            user_sel,
            ..
        } = &mut self.screen
        {
            let f = user_filter.to_lowercase();
            let fc = users
                .iter()
                .filter(|u| f.is_empty() || u.to_lowercase().contains(&f))
                .count();
            if fc > 0 {
                *user_sel = (*user_sel + 1) % fc;
            }
        }
    }

    fn advance_cake_sel(&mut self) {
        if let Screen::Create {
            cakes,
            cake_filter,
            cake_sel,
            ..
        } = &mut self.screen
        {
            let cf = cake_filter.to_lowercase();
            let none_vis = cf.is_empty() || "none".contains(&cf);
            let fc = (if none_vis { 1 } else { 0 })
                + cakes
                    .iter()
                    .filter(|c| cf.is_empty() || c.title.to_lowercase().contains(&cf))
                    .count();
            if fc > 0 {
                *cake_sel = (*cake_sel + 1) % fc;
            }
        }
    }

    fn create_assignee_key(&mut self, key: KeyEvent) {
        let no_mod = key.modifiers == KeyModifiers::NONE;
        let is_alpha = no_mod || key.modifiers == KeyModifiers::SHIFT;
        let Screen::Create {
            users,
            user_filter,
            user_sel,
            ..
        } = &mut self.screen
        else {
            return;
        };
        let f = user_filter.to_lowercase();
        let fc = users
            .iter()
            .filter(|u| f.is_empty() || u.to_lowercase().contains(&f))
            .count();
        match key.code {
            KeyCode::Up if no_mod => {
                *user_sel = user_sel.checked_sub(1).unwrap_or(fc.saturating_sub(1));
            }
            KeyCode::Down if no_mod => {
                if fc > 0 {
                    *user_sel = (*user_sel + 1) % fc;
                }
            }
            KeyCode::Backspace => {
                user_filter.pop();
                *user_sel = 0;
            }
            KeyCode::Char(c) if is_alpha => {
                user_filter.push(c);
                *user_sel = 0;
            }
            _ => {}
        }
    }

    fn create_cake_key(&mut self, key: KeyEvent) {
        let no_mod = key.modifiers == KeyModifiers::NONE;
        let is_alpha = no_mod || key.modifiers == KeyModifiers::SHIFT;
        let Screen::Create {
            cakes,
            cake_filter,
            cake_sel,
            ..
        } = &mut self.screen
        else {
            return;
        };
        let cf = cake_filter.to_lowercase();
        let none_vis = cf.is_empty() || "none".contains(&cf);
        let fc = (if none_vis { 1 } else { 0 })
            + cakes
                .iter()
                .filter(|c| cf.is_empty() || c.title.to_lowercase().contains(&cf))
                .count();
        match key.code {
            KeyCode::Up if no_mod => {
                *cake_sel = cake_sel.checked_sub(1).unwrap_or(fc.saturating_sub(1));
            }
            KeyCode::Down if no_mod => {
                if fc > 0 {
                    *cake_sel = (*cake_sel + 1) % fc;
                }
            }
            KeyCode::Backspace => {
                cake_filter.pop();
                *cake_sel = 0;
            }
            KeyCode::Char(c) if is_alpha => {
                cake_filter.push(c);
                *cake_sel = 0;
            }
            _ => {}
        }
    }

    fn open_create_editor(&mut self) {
        let extracted = match &self.screen {
            Screen::Create {
                title,
                task_type,
                priority,
                users,
                user_filter,
                user_sel,
                cakes,
                cake_sel,
                cake_filter,
                ..
            } => Some((
                title.value().trim().to_string(),
                task_type.clone(),
                priority.clone(),
                users.clone(),
                user_filter.clone(),
                *user_sel,
                cakes.clone(),
                *cake_sel,
                cake_filter.clone(),
            )),
            _ => None,
        };
        let Some((
            title_val,
            tt,
            priority,
            users,
            user_filter,
            user_sel,
            cakes,
            cake_sel,
            cake_filter,
        )) = extracted
        else {
            return;
        };
        let template_str;
        let template = if title_val.is_empty() {
            CREATE_EDITOR_TEMPLATE
        } else {
            template_str = format!("# {title_val}\n\n## Description:\n\n");
            &template_str
        };

        let content = editor::create(template);
        self.needs_clear = true;
        let content = match content {
            Ok(Some(s)) => s,
            Ok(None) => return,
            Err(e) => {
                self.enter_task_list(Some(e), None);
                return;
            }
        };
        let (title_str, desc) = parse_create_editor_output(&content);
        if title_str.is_empty() {
            return;
        }
        if let Some(ref d) = desc {
            let n = d.chars().count();
            if n > DESCRIPTION_MAX_CHARS {
                self.enter_task_list(Some(desc_too_long(n)), None);
                return;
            }
        }
        let ctx = self.context;
        let f = user_filter.to_lowercase();
        let filt_u: Vec<&String> = users
            .iter()
            .filter(|u| f.is_empty() || u.to_lowercase().contains(&f))
            .collect();
        let assignee = filt_u.get(user_sel).map(|u| (*u).clone());
        let cf = cake_filter.to_lowercase();
        let none_vis = cf.is_empty() || "none".contains(&cf);
        let filt_c: Vec<&Cake> = cakes
            .iter()
            .filter(|c| cf.is_empty() || c.title.to_lowercase().contains(&cf))
            .collect();
        let cake_id = if none_vis {
            if cake_sel == 0 {
                None
            } else {
                filt_c.get(cake_sel - 1).map(|c| c.id.clone())
            }
        } else {
            filt_c.get(cake_sel).map(|c| c.id.clone())
        };
        let new_task = NewTask {
            title: title_str,
            description: desc,
            task_type: tt,
            priority,
            cake_id,
            ..Default::default()
        };
        let create_result = match ctx {
            TaskContext::Personal => self.repo.as_ref().map(|r| r.create_task(new_task)),
            TaskContext::Backlog => self.repo.as_ref().map(|r| r.create_backlog_task(new_task)),
        };
        let msg = self.apply_create_extras(create_result, assignee, ctx);
        self.enter_task_list(Some(msg), None);
    }

    fn apply_create_extras(
        &self,
        create_result: Option<Result<Task, gitcake_core::error::AppError>>,
        assignee: Option<String>,
        _ctx: TaskContext,
    ) -> String {
        let task = match create_result {
            Some(Ok(t)) => t,
            Some(Err(e)) => return e.to_string(),
            None => return "No repo.".to_string(),
        };
        let id = &task.id;
        if let Some(a) = assignee {
            if let Some(Err(e)) = self.repo.as_ref().map(|r| r.assign_task(id, Some(a))) {
                return format!("Task created but assign failed: {e}");
            }
        }
        "Task created.".to_string()
    }
}
