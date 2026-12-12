use super::*;
#[derive(Parser)]
#[command(name = "gitcake", about = "Terminal slice tracker backed by git")]
pub struct Cli {
    /// Open a specific repo by path (session only — does not change saved config)
    #[arg(long, value_name = "PATH")]
    pub repo: Option<String>,

    /// Start fresh — show repo setup screen regardless of saved config
    #[arg(long)]
    pub new: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// List slices
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
        /// Filter by status
        #[arg(long)]
        status: Option<CliStatus>,
        /// Show backlog instead of personal slices
        #[arg(long)]
        backlog: bool,
    },
    /// Create a new slice
    Create {
        /// Slice title
        title: String,
        /// Slice type
        #[arg(long, default_value = "task")]
        r#type: CliType,
        /// Assign to this username
        #[arg(long)]
        assign: Option<String>,
        /// Priority: urgent, high, or normal
        #[arg(long, default_value = "normal")]
        priority: CliPriority,
        /// Sequence number for ordering within a plan
        #[arg(long)]
        order: Option<u32>,
        /// ID of a parent slice
        #[arg(long)]
        parent: Option<String>,
    },
    /// Set a slice in-progress
    Start { id: String },
    /// Mark a slice done
    Done { id: String },
    /// Delete a slice
    Delete { id: String },
    /// Assign a slice to a user
    Assign {
        id: String,
        #[arg(long)]
        to: String,
    },
    /// Show a single slice (full detail including description)
    Show {
        id: String,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Edit a slice title and/or description
    Set {
        id: String,
        /// New title
        #[arg(long)]
        title: Option<String>,
        /// New description body
        #[arg(long)]
        description: Option<String>,
        /// New priority: urgent, high, or normal
        #[arg(long)]
        priority: Option<CliPriority>,
        /// ai_flagged (needs human input)
        #[arg(long)]
        block: bool,
        /// ai_flagged
        #[arg(long)]
        unblock: bool,
        /// Sequence number for ordering within a plan
        #[arg(long)]
        order: Option<u32>,
        /// ID of a parent slice (use empty string to clear)
        #[arg(long)]
        parent: Option<String>,
    },
    /// Pull, commit changes in gitcake folders and push to the upstream
    Sync,
}

#[derive(ValueEnum, Clone)]
pub enum CliStatus {
    Open,
    #[value(name = "in-progress")]
    InProgress,
    Done,
}

#[derive(ValueEnum, Clone)]
pub enum CliType {
    Task,
    Bug,
    Incident,
}

#[derive(ValueEnum, Clone)]
pub enum CliPriority {
    High,
    Normal,
    Urgent,
}

impl From<CliType> for TaskType {
    fn from(t: CliType) -> Self {
        match t {
            CliType::Task => TaskType::Task,
            CliType::Bug => TaskType::Bug,
            CliType::Incident => TaskType::Incident,
        }
    }
}

impl From<CliPriority> for Priority {
    fn from(p: CliPriority) -> Self {
        match p {
            CliPriority::High => Priority::High,
            CliPriority::Normal => Priority::Normal,
            CliPriority::Urgent => Priority::Urgent,
        }
    }
}
