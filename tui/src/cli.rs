use clap::{Parser, Subcommand, ValueEnum};
use gitcake_core::{
    models::task::{NewTask, Priority, Task, TaskPatch, TaskStatus, TaskType},
    repo::TaskRepo,
};

use crate::config::Config;

mod args;
mod output;
use args::CliStatus;
pub use args::{Cli, Command};
use output::{print_task_detail, print_task_table};
pub fn run(command: Command, repo_flag: Option<String>) -> Result<(), String> {
    let repo_path = match repo_flag {
        Some(path) => path,
        None => {
            let (config, warning) = Config::load();
            if let Some(w) = warning {
                eprintln!("warning: {w}");
            }
            config
                .repo_path
                .ok_or("No repo configured. Run gitcake without arguments to set one up.")?
        }
    };
    let repo = TaskRepo::open(&repo_path).map_err(|e| e.to_string())?;

    match command {
        Command::List {
            json,
            status,
            backlog,
        } => {
            let (tasks, warnings) = if backlog {
                repo.list_backlog_tasks().map_err(|e| e.to_string())?
            } else {
                repo.list_tasks().map_err(|e| e.to_string())?
            };
            if !warnings.is_empty() {
                eprintln!("warning: skipped {}", warnings.join(", "));
            }
            let tasks = filter_by_status(tasks, status);
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&tasks).map_err(|e| e.to_string())?
                );
            } else {
                print_task_table(&tasks);
            }
        }

        Command::Create {
            title,
            r#type,
            assign,
            priority,
            order,
            parent,
        } => {
            let task = repo
                .create_task(NewTask {
                    title,
                    task_type: r#type.into(),
                    priority: priority.into(),
                    order,
                    parent_id: parent,
                    ..Default::default()
                })
                .map_err(|e| e.to_string())?;
            if let Some(username) = assign {
                repo.assign_task(&task.id, Some(username))
                    .map_err(|e| e.to_string())?;
            }
            println!("created {}", task.id);
        }

        Command::Start { id } => {
            repo.set_task_in_progress(&id).map_err(|e| e.to_string())?;
            println!("{id}: in-progress");
        }

        Command::Done { id } => {
            repo.mark_task_done(&id).map_err(|e| e.to_string())?;
            println!("{id}: done");
        }

        Command::Delete { id } => {
            repo.delete_task(&id).map_err(|e| e.to_string())?;
            println!("{id}: deleted");
        }

        Command::Assign { id, to } => {
            repo.assign_task(&id, Some(to.clone()))
                .map_err(|e| e.to_string())?;
            println!("{id}: assigned to {to}");
        }

        Command::Show { id, json } => {
            let task = repo.get_task(&id).map_err(|e| e.to_string())?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&task).map_err(|e| e.to_string())?
                );
            } else {
                print_task_detail(&task);
            }
        }

        Command::Set {
            id,
            title,
            description,
            priority,
            block,
            unblock,
            order,
            parent,
        } => {
            if title.is_none()
                && description.is_none()
                && priority.is_none()
                && !block
                && !unblock
                && order.is_none()
                && parent.is_none()
            {
                return Err("provide at least one field to update".into());
            }
            if block && unblock {
                return Err("--block and --unblock are mutually exclusive".into());
            }
            let ai_flagged = if block {
                Some(true)
            } else if unblock {
                Some(false)
            } else {
                None
            };
            let patch = TaskPatch::from_input(
                title,
                description,
                priority.map(Into::into),
                ai_flagged,
                order,
                parent,
            );
            let task = repo.update_task(&id, patch).map_err(|e| e.to_string())?;
            println!("{}: updated", task.id);
        }

        Command::Sync => {
            let out = repo.sync().map_err(|e| e.to_string())?;
            if !out.is_empty() {
                println!("{out}");
            }
        }
    }

    Ok(())
}

fn filter_by_status(tasks: Vec<Task>, status: Option<CliStatus>) -> Vec<Task> {
    let Some(s) = status else { return tasks };
    let target = match s {
        CliStatus::Open => TaskStatus::Open,
        CliStatus::InProgress => TaskStatus::InProgress,
        CliStatus::Done => TaskStatus::Done,
    };
    tasks.into_iter().filter(|t| t.status == target).collect()
}
