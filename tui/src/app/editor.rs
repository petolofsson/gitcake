use super::*;
use std::io::{self, Write};
use tempfile::NamedTempFile;

fn draft(template: &str) -> io::Result<NamedTempFile> {
    let mut file = tempfile::Builder::new()
        .prefix("gitcake-")
        .suffix(".md")
        .tempfile()?;
    file.write_all(template.as_bytes())?;
    Ok(file)
}

pub(super) fn launch(path: &Path) -> io::Result<()> {
    use crossterm::terminal::*;
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".into());
    crossterm::execute!(io::stdout(), LeaveAlternateScreen)?;
    disable_raw_mode()?;
    let status = std::process::Command::new(&editor).arg(path).status();
    enable_raw_mode()?;
    crossterm::execute!(io::stdout(), EnterAlternateScreen)?;
    let status = status?;
    if !status.success() {
        return Err(io::Error::other(format!("{editor} exited with {status}")));
    }
    Ok(())
}

pub(super) fn create(template: &str) -> Result<Option<String>, String> {
    let file = draft(template).map_err(|e| e.to_string())?;
    launch(file.path()).map_err(|e| format!("Editor failed: {e}"))?;
    let content = fs::read_to_string(file.path()).map_err(|e| e.to_string())?;
    Ok((template.trim_end() != content.trim_end()).then_some(content))
}

pub(super) fn edit(
    repo: &TaskRepo,
    id: &str,
    run: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<bool, String> {
    let original = repo.get_task(id).map_err(|e| e.to_string())?;
    let template = format!(
        "# {}\n\n## Description:\n\n{}\n",
        original.title,
        original.description.as_deref().unwrap_or_default()
    );
    let file = draft(&template).map_err(|e| e.to_string())?;
    run(file.path()).map_err(|e| format!("Editor failed: {e}"))?;
    let content = fs::read_to_string(file.path()).map_err(|e| e.to_string())?;
    if content.trim_end() == template.trim_end() {
        return Ok(false);
    }
    let (title, description) = parse_create_editor_output(&content);
    if title.is_empty() {
        return Ok(false);
    }
    let patch = TaskPatch {
        title: Some(title),
        description: Some(description),
        ..Default::default()
    };
    match repo.update_if_current(&original, patch) {
        Ok(_) => Ok(true),
        Err(e) => match file.keep() {
            Ok((_, path)) => Err(format!("Draft {} — {e}", path.display())),
            Err(err) => Err(format!("{e}. Cannot retain draft: {err}")),
        },
    }
}
