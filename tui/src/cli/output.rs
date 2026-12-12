use super::*;
pub(super) fn print_task_detail(task: &Task) {
    let status = match task.status {
        TaskStatus::Open => "open",
        TaskStatus::InProgress => "in-progress",
        TaskStatus::Done => "done",
    };
    let type_str = match task.task_type {
        TaskType::Task => "task",
        TaskType::Bug => "bug",
        TaskType::Incident => "incident",
    };
    let priority_str = match task.priority {
        Priority::Urgent => "urgent",
        Priority::High => "high",
        Priority::Normal => "normal",
    };
    println!("id:       {}", task.id);
    println!("type:     {type_str}");
    println!("status:   {status}");
    println!("priority: {priority_str}");
    if task.ai_flagged {
        println!("ai_flagged: yes");
    }
    println!("title:    {}", task.title);
    println!("created:  {}", task.created.format("%Y-%m-%dT%H:%M:%S"));
    if let Some(d) = task.done {
        println!("done:     {}", d.format("%Y-%m-%dT%H:%M:%S"));
    }
    if let Some(owner) = &task.owner {
        println!("owner:    {owner}");
    }
    if let Some(o) = task.order {
        println!("order:    {o}");
    }
    if let Some(p) = &task.parent_id {
        println!("parent:   {p}");
    }
    if let Some(desc) = &task.description {
        println!("\n{desc}");
    }
}

pub(super) fn print_task_table(tasks: &[Task]) {
    for task in tasks {
        let status = match task.status {
            TaskStatus::Open => "open       ",
            TaskStatus::InProgress => "in-progress",
            TaskStatus::Done => "done       ",
        };
        let type_str = match task.task_type {
            TaskType::Task => "task    ",
            TaskType::Bug => "bug     ",
            TaskType::Incident => "incident",
        };
        let owner = task.owner.as_deref().unwrap_or("");
        if owner.is_empty() {
            println!("{}  {}  {}  {}", task.id, type_str, status, task.title);
        } else {
            println!(
                "{}  {}  {}  {}  → {}",
                task.id, type_str, status, task.title, owner
            );
        }
    }
}
