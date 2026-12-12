use super::*;
impl TaskRepo {
    pub fn create_task(&self, args: NewTask) -> Result<Task, AppError> {
        self.create(args, Some(self.info.username.clone()))
    }
    pub fn create_backlog_task(&self, args: NewTask) -> Result<Task, AppError> {
        self.create(args, None)
    }
    fn create(&self, args: NewTask, owner: Option<String>) -> Result<Task, AppError> {
        let root = Path::new(&self.info.path);
        let _guard = write_guard(root)?;
        let folder = type_folder(root, &args.task_type);
        let id = hex_id(root, &["tasks", "bugs", "incidents"])?;
        let task = Task {
            id: id.clone(),
            task_type: args.task_type,
            title: args.title,
            status: TaskStatus::Open,
            created: Local::now().naive_local(),
            done: None,
            description: args.description,
            owner,
            priority: args.priority,
            ai_flagged: false,
            order: args.order,
            parent_id: args.parent_id,
            cake_id: args.cake_id,
            bites: Vec::new(),
            crumbs: Vec::new(),
        };

        let path = folder.join(format!("{id}.md"));
        task_file::create_task(&path, &task)?;
        task_file::read_task(&path, task.task_type)
    }

    fn mutate(
        &self,
        id: &str,
        stage: bool,
        change: impl FnOnce(&mut Task) -> Result<(), AppError>,
    ) -> Result<Task, AppError> {
        let root = Path::new(&self.info.path);
        let _guard = write_guard(root)?;
        let mut task = self.get_task(id)?;
        let path = type_folder(root, &task.task_type).join(format!("{id}.md"));
        change(&mut task)?;
        task_file::write_task(&path, &task)?;
        if stage {
            self.git
                .stage(&rel_path(root, &path))
                .map_err(|e| AppError::Git(format!("Saved {id}, staging failed: {e}")))?;
        }
        task_file::read_task(&path, task.task_type)
    }

    pub fn update_task(&self, id: &str, patch: TaskPatch) -> Result<Task, AppError> {
        self.patch(id, None, patch)
    }
    pub fn update_if_current(&self, expected: &Task, patch: TaskPatch) -> Result<Task, AppError> {
        self.patch(&expected.id, Some(expected), patch)
    }
    fn patch(&self, id: &str, expected: Option<&Task>, patch: TaskPatch) -> Result<Task, AppError> {
        self.mutate(id, false, |task| {
            if expected.is_some_and(|t| t != task) {
                return Err(AppError::InvalidRepo(format!(
                    "Slice {id} changed during editing"
                )));
            }
            if let Some(t) = patch.title {
                task.title = t;
            }
            if let Some(d) = patch.description {
                task.description = d;
            }
            if let Some(p) = patch.priority {
                task.priority = p;
            }
            if let Some(b) = patch.ai_flagged {
                task.ai_flagged = b;
            }
            if let Some(o) = patch.order {
                task.order = o;
            }
            if let Some(p) = patch.parent_id {
                task.parent_id = p;
            }
            if let Some(c) = patch.cake_id {
                task.cake_id = c;
            }

            Ok(())
        })
    }
    /// Alias for update_task — backlog tasks live in the same type folders.
    pub fn update_backlog_task(&self, id: &str, patch: TaskPatch) -> Result<Task, AppError> {
        self.update_task(id, patch)
    }

    /// Sets a task to in-progress, clearing the done timestamp.
    pub fn set_task_in_progress(&self, id: &str) -> Result<Task, AppError> {
        self.status(id, TaskStatus::InProgress)
    }
    /// Alias for consistency — all tasks are in type folders now.
    pub fn set_backlog_task_in_progress(&self, id: &str) -> Result<Task, AppError> {
        self.set_task_in_progress(id)
    }

    /// Sets a task's status to done with a timestamp. The file stays in place.
    pub fn mark_task_done(&self, id: &str) -> Result<Task, AppError> {
        self.status(id, TaskStatus::Done)
    }
    fn status(&self, id: &str, status: TaskStatus) -> Result<Task, AppError> {
        self.mutate(id, false, |task| {
            task.done = (status == TaskStatus::Done).then(|| Local::now().naive_local());
            task.status = status;
            Ok(())
        })
    }
    /// Alias for consistency.
    pub fn mark_backlog_task_done(&self, id: &str) -> Result<Task, AppError> {
        self.mark_task_done(id)
    }

    /// Claims an unowned task by setting its owner to the current user.
    /// No file move — the task stays in its type folder.
    pub fn claim_backlog_task(&self, id: &str) -> Result<Task, AppError> {
        self.mutate(id, true, |task| {
            if task.owner.is_some() {
                return Err(AppError::InvalidRepo("task is already owned".into()));
            }
            task.owner = Some(self.info.username.clone());
            task.status = TaskStatus::Open;
            task.done = None;

            Ok(())
        })
    }
    pub fn move_task_to_backlog(&self, id: &str) -> Result<(), AppError> {
        self.mutate(id, true, |task| {
            task.owner = None;
            task.status = TaskStatus::Open;
            task.done = None;
            Ok(())
        })?;
        Ok(())
    }
    pub fn assign_task(&self, id: &str, owner: Option<String>) -> Result<Task, AppError> {
        self.mutate(id, true, |task| {
            task.owner = owner;
            Ok(())
        })
    }
    /// Deletes a task permanently (git rm).
    pub fn delete_task(&self, id: &str) -> Result<(), AppError> {
        let root = Path::new(&self.info.path);

        let _guard = write_guard(root)?;
        self.get_task(id)?;
        let (path, _) = find_task_path(root, id)?;
        let rel = rel_path(root, &path);
        self.git.remove_tracked(&rel)
    }

    /// Alias — all tasks are in type folders now.
    pub fn delete_backlog_task(&self, id: &str) -> Result<(), AppError> {
        self.delete_task(id)
    }
    /// Moves a task to a different type folder, preserving all other fields.
    pub fn change_task_type(&self, id: &str, new_type: TaskType) -> Result<Task, AppError> {
        let root = Path::new(&self.info.path);

        let _guard = write_guard(root)?;
        self.get_task(id)?;
        let (old_path, old_type) = find_task_path(root, id)?;
        if old_type == new_type {
            return task_file::read_task(&old_path, old_type);
        }
        let new_folder = type_folder(root, &new_type);
        fs::create_dir_all(&new_folder)?;
        let new_path = new_folder.join(format!("{id}.md"));
        let old_rel = rel_path(root, &old_path);
        let new_rel = rel_path(root, &new_path);

        if self.git.tracked(&old_rel)? {
            self.git
                .move_file(Path::new(&old_rel), Path::new(&new_rel))?;
        } else {
            storage::write(&new_path, &fs::read_to_string(&old_path)?, false)?;
            fs::remove_file(old_path)?;
        }
        task_file::read_task(&new_path, new_type)
    }
}
