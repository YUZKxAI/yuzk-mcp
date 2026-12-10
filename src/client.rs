use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{ETAG, IF_NONE_MATCH};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::sync::OnceCell;

use crate::cache::DiskCache;

pub const DEFAULT_BASE_URL: &str = "https://yuzk.ai";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TheoriesDataset {
    pub count: usize,
    pub entries: Vec<TheoryEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TheoryEntry {
    pub id: String,
    pub title_zh: String,
    pub title_en: String,
    pub domain: String,
    pub domain_zh: String,
    pub domain_en: String,
    pub year: i32,
    pub published: String,
    pub authors: String,
    pub org: String,
    pub summary_zh: String,
    pub summary_en: String,
    pub scope_zh: String,
    pub scope_en: String,
    pub impact_zh: String,
    pub impact_en: String,
    pub paper_title: String,
    pub paper_url: String,
    #[serde(default)]
    pub website_url: String,
    #[serde(default)]
    pub repo_url: String,
    pub tags: Vec<String>,
    pub citation_key: String,
    #[serde(default)]
    pub subtopic: String,
    pub citation_bibtex: String,
    pub body_markdown: String,
    #[serde(default)]
    pub related_theories: Vec<String>,
    #[serde(default)]
    pub related_projects: Vec<String>,
    #[serde(default)]
    pub related_roles: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProjectsDataset {
    pub count: usize,
    pub projects: Vec<ProjectEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProjectEntry {
    pub id: String,
    pub repo: String,
    pub url: String,
    pub category: String,
    pub kind: String,
    pub stars: u64,
    pub language: String,
    pub license: String,
    pub pushed_at: String,
    pub summary_zh: String,
    pub summary_en: String,
    pub best_for_zh: String,
    pub best_for_en: String,
    pub tags: Vec<String>,
    pub install_cmd: String,
    pub category_zh: String,
    pub category_en: String,
    pub kind_zh: String,
    pub kind_en: String,
    #[serde(default)]
    pub related_theories: Vec<String>,
    #[serde(default)]
    pub related_projects: Vec<String>,
    #[serde(default)]
    pub related_roles: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RolesDataset {
    pub count: usize,
    pub roles: Vec<RoleEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RoleEntry {
    pub id: String,
    pub name_zh: String,
    pub name_en: String,
    pub category: String,
    pub category_zh: String,
    pub category_en: String,
    pub summary_zh: String,
    pub summary_en: String,
    pub tags: Vec<String>,
    pub model_tier: String,
    pub version: String,
    pub updated: String,
    pub prompt_markdown: String,
    #[serde(default)]
    pub related_theories: Vec<String>,
    #[serde(default)]
    pub related_projects: Vec<String>,
    #[serde(default)]
    pub related_roles: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TracksDataset {
    pub count: usize,
    pub tracks: Vec<TrackEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TrackStep {
    pub theory_id: String,
    pub note_zh: String,
    pub note_en: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TrackEntry {
    pub id: String,
    pub title_zh: String,
    pub title_en: String,
    pub summary_zh: String,
    pub summary_en: String,
    pub audience_zh: String,
    pub audience_en: String,
    pub steps: Vec<TrackStep>,
    pub projects: Vec<String>,
    pub roles: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TheorySummary {
    pub id: String,
    pub title_en: String,
    pub title_zh: String,
    pub domain: String,
    pub year: i32,
    pub org: String,
    pub summary_en: String,
    pub paper_url: String,
    pub url: String,
    pub raw_markdown_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectSummary {
    pub id: String,
    pub repo: String,
    pub category: String,
    pub kind: String,
    pub stars: u64,
    pub language: String,
    pub license: String,
    pub pushed_at: String,
    pub summary_en: String,
    pub install_cmd: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoleSummary {
    pub id: String,
    pub name_en: String,
    pub name_zh: String,
    pub category: String,
    pub model_tier: String,
    pub version: String,
    pub updated: String,
    pub summary_en: String,
    pub raw_markdown_url: String,
    pub skill_markdown_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrackSummary {
    pub id: String,
    pub title_en: String,
    pub title_zh: String,
    pub summary_en: String,
    pub audience_en: String,
    pub theories: Vec<String>,
    pub projects: Vec<String>,
    pub roles: Vec<String>,
    pub url: String,
}

#[derive(Clone)]
pub struct YuzkClient {
    base_url: String,
    http: Client,
    cache: Option<DiskCache>,
    theories: Arc<OnceCell<TheoriesDataset>>,
    projects: Arc<OnceCell<ProjectsDataset>>,
    roles: Arc<OnceCell<RolesDataset>>,
    tracks: Arc<OnceCell<TracksDataset>>,
}

pub fn validate_slug(raw: &str) -> Result<&str, String> {
    let clean = raw.trim();
    if clean.is_empty()
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "invalid identifier '{raw}': expected ASCII letters, digits, '-', or '_'"
        ));
    }
    Ok(clean)
}

impl YuzkClient {
    pub fn with_cache(
        base_url: impl Into<String>,
        cache: Option<DiskCache>,
    ) -> Result<Self, String> {
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("yuzk-mcp/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|err| format!("failed to build HTTP client: {err}"))?;

        let base = base_url.into().trim_end_matches('/').to_string();
        Ok(Self {
            base_url: if base.is_empty() {
                DEFAULT_BASE_URL.to_string()
            } else {
                base
            },
            http,
            cache,
            theories: Arc::new(OnceCell::new()),
            projects: Arc::new(OnceCell::new()),
            roles: Arc::new(OnceCell::new()),
            tracks: Arc::new(OnceCell::new()),
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub async fn theories(&self) -> Result<&TheoriesDataset, String> {
        self.theories
            .get_or_try_init(|| self.fetch_json::<TheoriesDataset>("/api/theories.json"))
            .await
    }

    pub async fn projects(&self) -> Result<&ProjectsDataset, String> {
        self.projects
            .get_or_try_init(|| self.fetch_json::<ProjectsDataset>("/api/projects.json"))
            .await
    }

    pub async fn roles(&self) -> Result<&RolesDataset, String> {
        self.roles
            .get_or_try_init(|| self.fetch_json::<RolesDataset>("/api/roles.json"))
            .await
    }

    pub async fn tracks(&self) -> Result<&TracksDataset, String> {
        self.tracks
            .get_or_try_init(|| self.fetch_json::<TracksDataset>("/api/tracks.json"))
            .await
    }

    pub async fn raw_endpoint(&self, path: &str) -> Result<String, String> {
        self.fetch_text(path).await
    }

    pub async fn theory_markdown(&self, id: &str) -> Result<String, String> {
        let clean = validate_slug(id)?;
        self.fetch_text(&format!("/theories/{clean}.md")).await
    }

    pub async fn role_markdown(&self, id: &str) -> Result<String, String> {
        let clean = validate_slug(id)?;
        self.fetch_text(&format!("/roles/{clean}.md")).await
    }

    pub async fn skill_markdown(&self, id: &str) -> Result<String, String> {
        let clean = validate_slug(id)?;
        self.fetch_text(&format!("/skills/{clean}/SKILL.md")).await
    }

    async fn fetch_json<T: for<'de> Deserialize<'de>>(&self, path: &str) -> Result<T, String> {
        let raw = self.fetch_text(path).await?;
        serde_json::from_str::<T>(&raw)
            .map_err(|err| format!("invalid JSON from {}{}: {err}", self.base_url, path))
    }

    async fn fetch_text(&self, path: &str) -> Result<String, String> {
        let url = format!("{}{}", self.base_url, path);
        let cached = self.cache.as_ref().and_then(|c| c.read(&url));

        let mut req = self.http.get(&url);
        if let Some(ref entry) = cached {
            if let Some(ref etag) = entry.etag {
                req = req.header(IF_NONE_MATCH, etag);
            }
        }

        match req.send().await {
            Ok(resp) => {
                if resp.status() == StatusCode::NOT_MODIFIED {
                    if let Some(entry) = cached {
                        return Ok(entry.body);
                    }
                    return Err(format!(
                        "received HTTP 304 for {url} without local cache body"
                    ));
                }
                if !resp.status().is_success() {
                    return Err(format!("HTTP {} fetching {url}", resp.status()));
                }
                let etag = resp
                    .headers()
                    .get(ETAG)
                    .and_then(|v| v.to_str().ok())
                    .map(ToString::to_string);
                let body = resp
                    .text()
                    .await
                    .map_err(|err| format!("failed reading response body from {url}: {err}"))?;
                if let Some(ref cache) = self.cache {
                    if let Err(err) = cache.write(&url, etag.as_deref(), &body) {
                        eprintln!("yuzk-mcp cache warning: {err}");
                    }
                }
                Ok(body)
            }
            Err(err) => {
                if let Some(entry) = cached {
                    eprintln!("yuzk-mcp offline fallback for {url} ({err})");
                    return Ok(entry.body);
                }
                Err(format!("request failed for {url}: {err}"))
            }
        }
    }
}

pub fn filter_theories(
    entries: &[TheoryEntry],
    query: &str,
    domain: Option<&str>,
    limit: usize,
    base_url: &str,
) -> Vec<TheorySummary> {
    let q = query.trim().to_ascii_lowercase();
    let dom = domain.map(|d| d.trim().to_ascii_lowercase());
    let cap = limit.clamp(1, 50);

    entries
        .iter()
        .filter(|e| {
            if let Some(ref d) = dom {
                if !d.is_empty() && e.domain.to_ascii_lowercase() != *d {
                    return false;
                }
            }
            if q.is_empty() {
                return true;
            }
            let haystack = [
                e.id.as_str(),
                e.title_en.as_str(),
                e.title_zh.as_str(),
                e.authors.as_str(),
                e.org.as_str(),
                e.summary_en.as_str(),
                e.summary_zh.as_str(),
                &e.tags.join(" "),
            ]
            .join(" ")
            .to_ascii_lowercase();
            haystack.contains(&q)
        })
        .take(cap)
        .map(|e| TheorySummary {
            id: e.id.clone(),
            title_en: e.title_en.clone(),
            title_zh: e.title_zh.clone(),
            domain: e.domain.clone(),
            year: e.year,
            org: e.org.clone(),
            summary_en: e.summary_en.clone(),
            paper_url: e.paper_url.clone(),
            url: format!("{base_url}/theories/{}/", e.id),
            raw_markdown_url: format!("{base_url}/theories/{}.md", e.id),
        })
        .collect()
}

pub fn filter_projects(
    projects: &[ProjectEntry],
    query: Option<&str>,
    category: Option<&str>,
    kind: Option<&str>,
    limit: usize,
) -> Vec<ProjectSummary> {
    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let cat = category.unwrap_or("").trim().to_ascii_lowercase();
    let knd = kind.unwrap_or("").trim().to_ascii_lowercase();
    let cap = limit.clamp(1, 50);

    projects
        .iter()
        .filter(|p| {
            if !cat.is_empty() && p.category.to_ascii_lowercase() != cat {
                return false;
            }
            if !knd.is_empty() && p.kind.to_ascii_lowercase() != knd {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            let haystack = [
                p.id.as_str(),
                p.repo.as_str(),
                p.language.as_str(),
                p.summary_en.as_str(),
                p.summary_zh.as_str(),
                p.best_for_en.as_str(),
                &p.tags.join(" "),
            ]
            .join(" ")
            .to_ascii_lowercase();
            haystack.contains(&q)
        })
        .take(cap)
        .map(|p| ProjectSummary {
            id: p.id.clone(),
            repo: p.repo.clone(),
            category: p.category.clone(),
            kind: p.kind.clone(),
            stars: p.stars,
            language: p.language.clone(),
            license: p.license.clone(),
            pushed_at: p.pushed_at.clone(),
            summary_en: p.summary_en.clone(),
            install_cmd: p.install_cmd.clone(),
            url: p.url.clone(),
        })
        .collect()
}

pub fn filter_roles(
    roles: &[RoleEntry],
    category: Option<&str>,
    base_url: &str,
) -> Vec<RoleSummary> {
    let cat = category.unwrap_or("").trim().to_ascii_lowercase();

    roles
        .iter()
        .filter(|r| cat.is_empty() || r.category.to_ascii_lowercase() == cat)
        .map(|r| RoleSummary {
            id: r.id.clone(),
            name_en: r.name_en.clone(),
            name_zh: r.name_zh.clone(),
            category: r.category.clone(),
            model_tier: r.model_tier.clone(),
            version: r.version.clone(),
            updated: r.updated.clone(),
            summary_en: r.summary_en.clone(),
            raw_markdown_url: format!("{base_url}/roles/{}.md", r.id),
            skill_markdown_url: format!("{base_url}/skills/{}/SKILL.md", r.id),
        })
        .collect()
}

pub fn summarize_tracks(tracks: &[TrackEntry], base_url: &str) -> Vec<TrackSummary> {
    tracks
        .iter()
        .map(|t| TrackSummary {
            id: t.id.clone(),
            title_en: t.title_en.clone(),
            title_zh: t.title_zh.clone(),
            summary_en: t.summary_en.clone(),
            audience_en: t.audience_en.clone(),
            theories: t.steps.iter().map(|s| s.theory_id.clone()).collect(),
            projects: t.projects.clone(),
            roles: t.roles.clone(),
            url: format!("{base_url}/tracks/#{}", t.id),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn filters_theories_projects_roles_and_tracks_with_canonical_urls() {
        let theories = vec![TheoryEntry {
            id: "flashattention-io-aware".into(),
            title_zh: "FlashAttention".into(),
            title_en: "FlashAttention".into(),
            domain: "systems".into(),
            domain_zh: "系统推理".into(),
            domain_en: "AI Systems".into(),
            year: 2022,
            published: "2022-05-27".into(),
            authors: "Tri Dao".into(),
            org: "Stanford".into(),
            summary_zh: "IO 感知注意力".into(),
            summary_en: "IO-aware exact attention".into(),
            scope_zh: "注意力".into(),
            scope_en: "Attention".into(),
            impact_zh: "加速".into(),
            impact_en: "Speedup".into(),
            paper_title: "FlashAttention".into(),
            paper_url: "https://arxiv.org/abs/2205.14135".into(),
            website_url: String::new(),
            repo_url: String::new(),
            tags: vec!["attention".into(), "cuda".into()],
            citation_key: "dao2022flash".into(),
            subtopic: String::new(),
            citation_bibtex: "@article{dao2022flash}".into(),
            body_markdown: "## 理论简介\n\ntest".into(),
            related_theories: vec![],
            related_projects: vec![],
            related_roles: vec![],
        }];

        let hits = filter_theories(&theories, "flash", Some("systems"), 10, DEFAULT_BASE_URL);
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].url,
            "https://yuzk.ai/theories/flashattention-io-aware/"
        );
        assert_eq!(
            hits[0].raw_markdown_url,
            "https://yuzk.ai/theories/flashattention-io-aware.md"
        );
        assert!(
            filter_theories(&theories, "flash", Some("agents"), 10, DEFAULT_BASE_URL).is_empty()
        );

        let projects = vec![ProjectEntry {
            id: "codex".into(),
            repo: "openai/codex".into(),
            url: "https://github.com/openai/codex".into(),
            category: "coding-agents".into(),
            kind: "agent".into(),
            stars: 50000,
            language: "Rust".into(),
            license: "Apache-2.0".into(),
            pushed_at: "2026-12-01".into(),
            summary_zh: "终端编码代理".into(),
            summary_en: "Terminal coding agent".into(),
            best_for_zh: "终端".into(),
            best_for_en: "Terminal".into(),
            tags: vec!["cli".into()],
            install_cmd: "npm i -g @openai/codex".into(),
            category_zh: "编码代理".into(),
            category_en: "Coding Agents".into(),
            kind_zh: "代理".into(),
            kind_en: "Agent".into(),
            related_theories: vec![],
            related_projects: vec![],
            related_roles: vec![],
        }];

        let p_hits = filter_projects(&projects, Some("rust"), Some("coding-agents"), None, 10);
        assert_eq!(p_hits.len(), 1);
        assert_eq!(p_hits[0].repo, "openai/codex");

        let roles = vec![RoleEntry {
            id: "code-reviewer".into(),
            name_zh: "代码审查".into(),
            name_en: "Code Reviewer".into(),
            category: "engineering".into(),
            category_zh: "全栈研发".into(),
            category_en: "Engineering".into(),
            summary_zh: "评审".into(),
            summary_en: "Reviews PRs".into(),
            tags: vec!["review".into()],
            model_tier: "reasoning".into(),
            version: "1.0.0".into(),
            updated: "2026-12-01".into(),
            prompt_markdown: "## 角色定位\n\nCode Reviewer".into(),
            related_theories: vec![],
            related_projects: vec![],
            related_roles: vec![],
        }];

        let r_hits = filter_roles(&roles, Some("engineering"), DEFAULT_BASE_URL);
        assert_eq!(r_hits.len(), 1);
        assert_eq!(
            r_hits[0].raw_markdown_url,
            "https://yuzk.ai/roles/code-reviewer.md"
        );
        assert_eq!(
            r_hits[0].skill_markdown_url,
            "https://yuzk.ai/skills/code-reviewer/SKILL.md"
        );

        let tracks = vec![TrackEntry {
            id: "agent-harness-engineering".into(),
            title_zh: "Agent Harness 工程".into(),
            title_en: "Agent Harness Engineering".into(),
            summary_zh: "简介".into(),
            summary_en: "Summary".into(),
            audience_zh: "工程师".into(),
            audience_en: "Engineers".into(),
            steps: vec![TrackStep {
                theory_id: "swe-agent-aci".into(),
                note_zh: "笔记".into(),
                note_en: "Note".into(),
            }],
            projects: vec!["codex".into()],
            roles: vec!["code-reviewer".into()],
        }];
        let t_hits = summarize_tracks(&tracks, DEFAULT_BASE_URL);
        assert_eq!(t_hits.len(), 1);
        assert_eq!(
            t_hits[0].url,
            "https://yuzk.ai/tracks/#agent-harness-engineering"
        );
    }

    #[test]
    fn rejects_invalid_slugs() {
        assert!(validate_slug("code-reviewer").is_ok());
        assert!(validate_slug("../etc/passwd").is_err());
        assert!(validate_slug("foo/bar").is_err());
        assert!(validate_slug("   ").is_err());
    }

    #[tokio::test]
    async fn falls_back_to_disk_cache_when_offline() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("yuzk_mcp_offline_{nanos}"));
        let cache = DiskCache::new(dir.clone());
        let base = "http://127.0.0.1:1";
        cache
            .write(
                &format!("{base}/roles/code-reviewer.md"),
                Some("\"v1\""),
                "## 角色定位\n\nCached offline prompt",
            )
            .expect("seed cache");

        let client = YuzkClient::with_cache(base, Some(cache)).expect("client");
        let md = client
            .role_markdown("code-reviewer")
            .await
            .expect("should serve cached payload when unreachable");
        assert!(md.contains("Cached offline prompt"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
