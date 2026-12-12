use schemars::JsonSchema;
use serde::Deserialize;
// ── tool parameter types ──────────────────────────────────────────────────────

#[derive(Deserialize, JsonSchema)]
pub(super) struct ListSlicesArgs {
    /// List backlog slices instead of personal slices
    pub(super) backlog: Option<bool>,
    /// Filter by status: open, in-progress, or done
    pub(super) status: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct CreateSliceArgs {
    /// Slice title
    pub(super) title: String,
    /// Slice type: task, bug, or incident (default: task)
    pub(super) r#type: Option<String>,
    /// Assign to this username
    pub(super) assignee: Option<String>,
    /// Optional markdown description / plan body
    pub(super) description: Option<String>,
    /// Priority: urgent, high, or normal (default: normal)
    pub(super) priority: Option<String>,
    /// Sequence number for ordering within a plan
    pub(super) order: Option<u32>,
    /// ID of a parent slice (for grouping subtasks)
    pub(super) parent_id: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct EditSliceArgs {
    /// 8-character hex slice ID
    pub(super) id: String,
    /// New title — omit to leave unchanged
    pub(super) title: Option<String>,
    /// New description body — omit to leave unchanged, pass "" to clear
    pub(super) description: Option<String>,
    /// New priority: urgent, high, or normal — omit to leave unchanged
    pub(super) priority: Option<String>,
    /// Set to true to ai_flagged (needs human input), false to unblock — omit to leave unchanged
    pub(super) ai_flagged: Option<bool>,
    /// Sequence number — omit to leave unchanged
    pub(super) order: Option<u32>,
    /// Parent slice ID — omit to leave unchanged, pass "" to clear
    pub(super) parent_id: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct IdArg {
    /// 8-character hex slice ID
    pub(super) id: String,
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct AssignSliceArgs {
    /// 8-character hex slice ID
    pub(super) id: String,
    /// Username to assign to
    pub(super) username: String,
}
