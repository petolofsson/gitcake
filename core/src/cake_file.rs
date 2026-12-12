use std::fs;
use std::path::Path;

use chrono::NaiveDateTime;
use gray_matter::{engine::YAML, Matter};
use serde::Deserialize;

use crate::error::AppError;
use crate::models::cake::Cake;
use crate::{storage, task_file::yaml_str};

const DATETIME_FMT: &str = "%Y-%m-%dT%H:%M:%S";

#[derive(Debug, Deserialize)]
struct CakeFrontmatter {
    id: String,
    title: String,
    created: String,
    #[serde(default)]
    owner: Option<String>,
}

pub fn read_cake(path: &Path) -> Result<Cake, AppError> {
    storage::check_file(path)?;
    let content = fs::read_to_string(path)?;
    parse_cake_content(&content).map_err(|e| AppError::Parse(format!("{}: {}", path.display(), e)))
}

pub fn write_cake(path: &Path, cake: &Cake) -> Result<(), AppError> {
    storage::write(path, &serialize_cake(cake), true)
}

pub(crate) fn create_cake(path: &Path, cake: &Cake) -> Result<(), AppError> {
    storage::write(path, &serialize_cake(cake), false)
}

pub fn scan_cakes(folder: &Path) -> (Vec<Cake>, Vec<String>) {
    let mut cakes = Vec::new();
    let mut warnings = Vec::new();
    let paths = match storage::markdown_files(folder) {
        Ok(paths) => paths,
        Err(e) => return (cakes, vec![format!("{}: {e}", folder.display())]),
    };
    for path in paths {
        match read_cake(&path) {
            Ok(cake) if path.file_stem().and_then(|s| s.to_str()) == Some(&cake.id) => {
                cakes.push(cake)
            }
            _ => warnings.push(path.display().to_string()),
        }
    }
    (cakes, warnings)
}

fn parse_cake_content(content: &str) -> Result<Cake, AppError> {
    let matter = Matter::<YAML>::new();
    let parsed = matter.parse(content);
    let fm: CakeFrontmatter = parsed
        .data
        .ok_or_else(|| AppError::Parse("missing frontmatter".into()))?
        .deserialize()
        .map_err(|e| AppError::Parse(e.to_string()))?;
    let body = parsed.content.trim().to_string();
    let description = if body.is_empty() { None } else { Some(body) };
    let created = NaiveDateTime::parse_from_str(fm.created.trim(), DATETIME_FMT)
        .map_err(|e| AppError::Parse(format!("invalid datetime '{}': {}", fm.created, e)))?;
    Ok(Cake {
        id: fm.id,
        title: fm.title,
        created,
        owner: fm.owner,
        description,
    })
}

fn serialize_cake(cake: &Cake) -> String {
    let owner_line = cake
        .owner
        .as_deref()
        .map(|o| format!("owner: {}\n", yaml_str(o)))
        .unwrap_or_default();
    let mut out = format!(
        "---\nid: {}\ntitle: {}\ncreated: {}\n{}---\n",
        yaml_str(&cake.id),
        yaml_str(&cake.title),
        cake.created.format(DATETIME_FMT),
        owner_line,
    );
    if let Some(desc) = &cake.description {
        out.push('\n');
        out.push_str(desc.trim());
        out.push('\n');
    }
    out
}
