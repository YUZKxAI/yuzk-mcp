use std::fs;
use std::path::{Path, PathBuf};

use clap::ValueEnum;

use crate::client::{validate_slug, RoleEntry, YuzkClient};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum InstallTarget {
    /// Portable Agent Skill (.agents/skills/<id>/SKILL.md)
    Skill,
    /// Repository-level AGENTS.md rule block (idempotent update)
    AgentsMd,
    /// Cursor rule file (.cursor/rules/<id>.mdc)
    Cursor,
    /// Claude Code subagent spec (.claude/agents/<id>.md)
    Claude,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallOutcome {
    pub path: PathBuf,
    pub updated_existing: bool,
}

pub async fn install_role(
    client: &YuzkClient,
    role_id: &str,
    target: InstallTarget,
    root_dir: &Path,
    force: bool,
) -> Result<InstallOutcome, String> {
    let id = validate_slug(role_id)?;

    match target {
        InstallTarget::Skill => {
            let content = client.skill_markdown(id).await?;
            let path = root_dir
                .join(".agents")
                .join("skills")
                .join(id)
                .join("SKILL.md");
            write_file_checked(&path, &content, force)
        }
        InstallTarget::Cursor => {
            let role = find_role(client, id).await?;
            let content = render_cursor_mdc(&role);
            let path = root_dir
                .join(".cursor")
                .join("rules")
                .join(format!("{id}.mdc"));
            write_file_checked(&path, &content, force)
        }
        InstallTarget::Claude => {
            let role = find_role(client, id).await?;
            let content = render_claude_agent(&role);
            let path = root_dir
                .join(".claude")
                .join("agents")
                .join(format!("{id}.md"));
            write_file_checked(&path, &content, force)
        }
        InstallTarget::AgentsMd => {
            let role = find_role(client, id).await?;
            let path = root_dir.join("AGENTS.md");
            upsert_agents_md(&path, &role, client.base_url())
        }
    }
}

async fn find_role(client: &YuzkClient, id: &str) -> Result<RoleEntry, String> {
    let ds = client.roles().await?;
    ds.roles
        .iter()
        .find(|r| r.id == id)
        .cloned()
        .ok_or_else(|| format!("Unknown role id '{id}'"))
}

fn write_file_checked(path: &Path, content: &str, force: bool) -> Result<InstallOutcome, String> {
    let existed = path.exists();
    if existed && !force {
        return Err(format!(
            "{} already exists (pass --force to overwrite)",
            path.display()
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed creating directory {}: {err}", parent.display()))?;
    }
    fs::write(path, content).map_err(|err| format!("failed writing {}: {err}", path.display()))?;
    Ok(InstallOutcome {
        path: path.to_path_buf(),
        updated_existing: existed,
    })
}

pub fn render_cursor_mdc(role: &RoleEntry) -> String {
    format!(
        "---\ndescription: {} ({}) — {}\nglobs:\nalwaysApply: false\n---\n\n# {} / {}\n\n{}\n",
        role.name_en,
        role.name_zh,
        role.summary_en,
        role.name_zh,
        role.name_en,
        role.prompt_markdown.trim()
    )
}

pub fn render_claude_agent(role: &RoleEntry) -> String {
    let desc = role.summary_en.replace('"', "\\\"");
    format!(
        "---\nname: {}\ndescription: \"{}\"\n---\n\n# {} ({})\n\n{}\n",
        role.id,
        desc,
        role.name_en,
        role.name_zh,
        role.prompt_markdown.trim()
    )
}

pub fn render_agents_md_block(role: &RoleEntry, base_url: &str) -> String {
    let start = format!("<!-- yuzk-mcp:role:{}:start -->", role.id);
    let end = format!("<!-- yuzk-mcp:role:{}:end -->", role.id);
    format!(
        "{start}\n## {} / {} (`{}`)\n\n> {} (v{} · {}/agents/?role={})\n\n{}\n{end}\n",
        role.name_en,
        role.name_zh,
        role.id,
        role.summary_en,
        role.version,
        base_url.trim_end_matches('/'),
        role.id,
        role.prompt_markdown.trim()
    )
}

pub fn upsert_agents_md(
    path: &Path,
    role: &RoleEntry,
    base_url: &str,
) -> Result<InstallOutcome, String> {
    let block = render_agents_md_block(role, base_url);
    let start_marker = format!("<!-- yuzk-mcp:role:{}:start -->", role.id);
    let end_marker = format!("<!-- yuzk-mcp:role:{}:end -->", role.id);

    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("failed creating directory {}: {err}", parent.display()))?;
        }
        let doc = format!("# AGENTS.md\n\n{block}");
        fs::write(path, doc).map_err(|err| format!("failed writing {}: {err}", path.display()))?;
        return Ok(InstallOutcome {
            path: path.to_path_buf(),
            updated_existing: false,
        });
    }

    let existing = fs::read_to_string(path)
        .map_err(|err| format!("failed reading {}: {err}", path.display()))?;

    let (next, updated_existing) = if let (Some(start_idx), Some(end_rel)) =
        (existing.find(&start_marker), existing.find(&end_marker))
    {
        if end_rel >= start_idx {
            let end_idx = end_rel + end_marker.len();
            let suffix = existing[end_idx..].trim_start_matches('\n');
            let prefix = &existing[..start_idx];
            let combined = if suffix.is_empty() {
                format!("{prefix}{block}")
            } else {
                format!("{prefix}{block}\n{suffix}")
            };
            (combined, true)
        } else {
            (format!("{}\n\n{block}", existing.trim_end()), false)
        }
    } else {
        (format!("{}\n\n{block}", existing.trim_end()), false)
    };

    fs::write(path, next).map_err(|err| format!("failed writing {}: {err}", path.display()))?;
    Ok(InstallOutcome {
        path: path.to_path_buf(),
        updated_existing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_role(version: &str) -> RoleEntry {
        RoleEntry {
            id: "code-reviewer".into(),
            name_zh: "严苛代码审查员".into(),
            name_en: "Principal Code Reviewer".into(),
            category: "engineering".into(),
            category_zh: "全栈研发".into(),
            category_en: "Full-Stack Engineering".into(),
            summary_zh: "聚焦正确性与安全".into(),
            summary_en: "Focuses on correctness and security.".into(),
            tags: vec!["review".into()],
            model_tier: "reasoning".into(),
            version: version.into(),
            updated: "2026-12-10".into(),
            prompt_markdown: "## 角色定位\n\nCode Reviewer body.".into(),
            related_theories: vec![],
            related_projects: vec![],
            related_roles: vec![],
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("yuzk_mcp_install_{name}_{nanos}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn renders_cursor_and_claude_formats_and_enforces_force_flag() {
        let dir = temp_dir("formats");
        let role = sample_role("1.0.0");

        let mdc_path = dir.join(".cursor/rules/code-reviewer.mdc");
        let mdc = render_cursor_mdc(&role);
        assert!(mdc.contains("alwaysApply: false"));
        assert!(mdc.contains("Code Reviewer body."));

        let first = write_file_checked(&mdc_path, &mdc, false).expect("first write");
        assert!(!first.updated_existing);
        assert!(write_file_checked(&mdc_path, &mdc, false).is_err());
        let forced = write_file_checked(&mdc_path, &mdc, true).expect("forced write");
        assert!(forced.updated_existing);

        let claude = render_claude_agent(&role);
        assert!(claude.contains("name: code-reviewer"));
        assert!(claude.contains("description: \"Focuses on correctness and security.\""));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn upserts_agents_md_idempotently() {
        let dir = temp_dir("agents_md");
        let path = dir.join("AGENTS.md");
        fs::write(&path, "# Project Rules\n\nKeep code clean.\n").expect("seed AGENTS.md");

        let r1 = sample_role("1.0.0");
        let out1 = upsert_agents_md(&path, &r1, "https://yuzk.ai").expect("append role");
        assert!(!out1.updated_existing);
        let body1 = fs::read_to_string(&path).expect("read");
        assert!(body1.contains("Keep code clean."));
        assert!(body1.contains("v1.0.0"));

        let r2 = sample_role("1.1.0");
        let out2 = upsert_agents_md(&path, &r2, "https://yuzk.ai").expect("update role");
        assert!(out2.updated_existing);
        let body2 = fs::read_to_string(&path).expect("read");
        assert!(body2.contains("Keep code clean."));
        assert!(body2.contains("v1.1.0"));
        assert!(!body2.contains("v1.0.0"));
        assert_eq!(
            body2.matches("yuzk-mcp:role:code-reviewer:start").count(),
            1
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
