use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{
    GetPromptRequestParams, GetPromptResponse, GetPromptResult, Implementation, ListPromptsResult,
    ListResourceTemplatesResult, ListResourcesResult, PaginatedRequestParams, Prompt,
    PromptArgument, PromptMessage, ReadResourceRequestParams, ReadResourceResponse,
    ReadResourceResult, Resource, ResourceContents, ResourceTemplate, Role, ServerCapabilities,
    ServerConfig,
};
use rmcp::schemars;
use rmcp::service::RequestContext;
use rmcp::{tool, tool_handler, tool_router, ErrorData, RoleServer, ServerHandler};
use serde::{Deserialize, Serialize};

use crate::client::{
    filter_projects, filter_roles, filter_theories, summarize_tracks, ProjectSummary, RoleSummary,
    TheoryEntry, TheorySummary, TrackSummary, YuzkClient,
};

#[derive(Clone)]
pub struct YuzkMcpServer {
    client: YuzkClient,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchTheoriesParams {
    /// Search keyword across titles, authors, tags, and summaries
    pub query: String,
    /// Optional domain filter (e.g. agents, systems, reasoning, retrieval)
    pub domain: Option<String>,
    /// Maximum results to return (1..=50, default 10)
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct SearchTheoriesOutput {
    pub count: usize,
    pub results: Vec<TheorySummary>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetTheoryParams {
    /// Theory entry ID (e.g. flashattention-io-aware)
    pub id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchProjectsParams {
    /// Optional search keyword across repo, language, tags, and summaries
    pub query: Option<String>,
    /// Optional category ID (e.g. coding-agents, mcp-plugins, skills, orchestration)
    pub category: Option<String>,
    /// Optional kind ID (agent, framework, skill, mcp, infra)
    pub kind: Option<String>,
    /// Maximum results to return (1..=50, default 15)
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct SearchProjectsOutput {
    pub count: usize,
    pub results: Vec<ProjectSummary>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListRolesParams {
    /// Optional category filter (engineering, agent-ops, product, research, commerce)
    pub category: Option<String>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct ListRolesOutput {
    pub count: usize,
    pub roles: Vec<RoleSummary>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetRolePromptParams {
    /// Role ID (e.g. code-reviewer, agent-harness-designer)
    pub id: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct ListTracksOutput {
    pub count: usize,
    pub tracks: Vec<TrackSummary>,
}

impl schemars::JsonSchema for TheorySummary {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TheorySummary".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({ "type": "object" })
    }
}

impl schemars::JsonSchema for ProjectSummary {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ProjectSummary".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({ "type": "object" })
    }
}

impl schemars::JsonSchema for RoleSummary {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "RoleSummary".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({ "type": "object" })
    }
}

impl schemars::JsonSchema for TheoryEntry {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TheoryEntry".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({ "type": "object" })
    }
}

impl schemars::JsonSchema for TrackSummary {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TrackSummary".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({ "type": "object" })
    }
}

#[tool_router]
impl YuzkMcpServer {
    pub fn new(client: YuzkClient) -> Self {
        Self {
            client,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        name = "search_theories",
        description = "Search YUZK.AI AI Theory Anthology entries by keyword and optional domain."
    )]
    async fn search_theories(
        &self,
        Parameters(params): Parameters<SearchTheoriesParams>,
    ) -> Result<Json<SearchTheoriesOutput>, ErrorData> {
        let ds = self
            .client
            .theories()
            .await
            .map_err(|msg| ErrorData::internal_error(msg, None))?;
        let results = filter_theories(
            &ds.entries,
            &params.query,
            params.domain.as_deref(),
            params.limit.unwrap_or(10),
            self.client.base_url(),
        );
        Ok(Json(SearchTheoriesOutput {
            count: results.len(),
            results,
        }))
    }

    #[tool(
        name = "get_theory",
        description = "Fetch the full markdown content, metadata, cross-links, and BibTeX citation of a YUZK.AI theory entry by ID."
    )]
    async fn get_theory(
        &self,
        Parameters(params): Parameters<GetTheoryParams>,
    ) -> Result<Json<TheoryEntry>, ErrorData> {
        let ds = self
            .client
            .theories()
            .await
            .map_err(|msg| ErrorData::internal_error(msg, None))?;
        let entry = ds
            .entries
            .iter()
            .find(|e| e.id == params.id.trim())
            .cloned()
            .ok_or_else(|| {
                ErrorData::invalid_params(format!("Unknown theory id '{}'", params.id), None)
            })?;
        Ok(Json(entry))
    }

    #[tool(
        name = "search_projects",
        description = "Search YUZK.AI open-source AI agent repositories by keyword, category, or kind."
    )]
    async fn search_projects(
        &self,
        Parameters(params): Parameters<SearchProjectsParams>,
    ) -> Result<Json<SearchProjectsOutput>, ErrorData> {
        let ds = self
            .client
            .projects()
            .await
            .map_err(|msg| ErrorData::internal_error(msg, None))?;
        let results = filter_projects(
            &ds.projects,
            params.query.as_deref(),
            params.category.as_deref(),
            params.kind.as_deref(),
            params.limit.unwrap_or(15),
        );
        Ok(Json(SearchProjectsOutput {
            count: results.len(),
            results,
        }))
    }

    #[tool(
        name = "list_roles",
        description = "List available YUZK.AI agent role prompt specifications, optionally filtered by category."
    )]
    async fn list_roles(
        &self,
        Parameters(params): Parameters<ListRolesParams>,
    ) -> Result<Json<ListRolesOutput>, ErrorData> {
        let ds = self
            .client
            .roles()
            .await
            .map_err(|msg| ErrorData::internal_error(msg, None))?;
        let roles = filter_roles(
            &ds.roles,
            params.category.as_deref(),
            self.client.base_url(),
        );
        Ok(Json(ListRolesOutput {
            count: roles.len(),
            roles,
        }))
    }

    #[tool(
        name = "get_role_prompt",
        description = "Fetch the raw Markdown system prompt specification (/roles/<id>.md) for a YUZK.AI agent role."
    )]
    async fn get_role_prompt(
        &self,
        Parameters(params): Parameters<GetRolePromptParams>,
    ) -> Result<String, ErrorData> {
        self.client
            .role_markdown(&params.id)
            .await
            .map_err(|msg| ErrorData::invalid_params(msg, None))
    }

    #[tool(
        name = "list_tracks",
        description = "List curated YUZK.AI reading and engineering tracks connecting ordered theory essays, open-source repositories, and agent roles."
    )]
    async fn list_tracks(&self) -> Result<Json<ListTracksOutput>, ErrorData> {
        let ds = self
            .client
            .tracks()
            .await
            .map_err(|msg| ErrorData::internal_error(msg, None))?;
        let tracks = summarize_tracks(&ds.tracks, self.client.base_url());
        Ok(Json(ListTracksOutput {
            count: tracks.len(),
            tracks,
        }))
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ResourceRoute<'a> {
    StaticEndpoint {
        path: &'static str,
        mime: &'static str,
    },
    TheoryMarkdown(&'a str),
    RoleMarkdown(&'a str),
    SkillMarkdown(&'a str),
}

fn parse_resource_uri(uri: &str) -> Result<ResourceRoute<'_>, String> {
    let trimmed = uri.trim();
    match trimmed {
        "yuzk://theories" => Ok(ResourceRoute::StaticEndpoint {
            path: "/api/theories.json",
            mime: "application/json",
        }),
        "yuzk://projects" => Ok(ResourceRoute::StaticEndpoint {
            path: "/api/projects.json",
            mime: "application/json",
        }),
        "yuzk://roles" => Ok(ResourceRoute::StaticEndpoint {
            path: "/api/roles.json",
            mime: "application/json",
        }),
        "yuzk://tracks" => Ok(ResourceRoute::StaticEndpoint {
            path: "/api/tracks.json",
            mime: "application/json",
        }),
        _ => {
            if let Some(id) = trimmed.strip_prefix("yuzk://theories/") {
                Ok(ResourceRoute::TheoryMarkdown(id.trim_end_matches('/')))
            } else if let Some(id) = trimmed.strip_prefix("yuzk://roles/") {
                Ok(ResourceRoute::RoleMarkdown(id.trim_end_matches('/')))
            } else if let Some(id) = trimmed.strip_prefix("yuzk://skills/") {
                Ok(ResourceRoute::SkillMarkdown(id.trim_end_matches('/')))
            } else {
                Err(format!("Unsupported resource URI '{uri}'"))
            }
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for YuzkMcpServer {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_prompts()
            .build();
        let mut info = Implementation::new("yuzk-mcp", env!("CARGO_PKG_VERSION"));
        info.title = Some("YUZK.AI Knowledge & Agent Roles MCP".to_string());
        info.website_url = Some("https://yuzk.ai".to_string());

        ServerConfig::new(capabilities)
            .with_server_info(info)
            .with_instructions(
                "Query YUZK.AI theory essays, curated tracks, open-source agent repositories, and agent role specs via tools, yuzk:// resources, or role prompts.",
            )
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let resources = vec![
            Resource::new("yuzk://tracks", "curated-tracks")
                .with_title("Curated Tracks")
                .with_description(
                    "Ordered reading & engineering tracks linking theories, repos, and roles.",
                )
                .with_mime_type("application/json"),
            Resource::new("yuzk://theories", "theories-index")
                .with_title("AI Theory Anthology")
                .with_description("Structured AI theory essays with scope, impact, and BibTeX.")
                .with_mime_type("application/json"),
            Resource::new("yuzk://projects", "projects-directory")
                .with_title("AI Agent Open Source Directory")
                .with_description(
                    "Curated open-source AI agent repos, frameworks, skills, and MCP servers.",
                )
                .with_mime_type("application/json"),
            Resource::new("yuzk://roles", "roles-library")
                .with_title("Agent Role Library")
                .with_description("Structured agent system prompt specifications.")
                .with_mime_type("application/json"),
        ];
        Ok(ListResourcesResult::with_all_items(resources))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        let templates = vec![
            ResourceTemplate::new("yuzk://theories/{id}", "theory-essay")
                .with_title("Theory Essay Markdown")
                .with_description("Individual YUZK.AI theory essay in raw Markdown with YAML frontmatter and BibTeX.")
                .with_mime_type("text/markdown"),
            ResourceTemplate::new("yuzk://roles/{id}", "role-prompt")
                .with_title("Agent Role Prompt Markdown")
                .with_description("Individual YUZK.AI agent system prompt specification.")
                .with_mime_type("text/markdown"),
            ResourceTemplate::new("yuzk://skills/{id}", "agent-skill")
                .with_title("Portable SKILL.md Bundle")
                .with_description("Portable Agent Skills SKILL.md specification generated from a YUZK.AI role.")
                .with_mime_type("text/markdown"),
        ];
        Ok(ListResourceTemplatesResult::with_all_items(templates))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let route =
            parse_resource_uri(&request.uri).map_err(|msg| ErrorData::invalid_params(msg, None))?;

        let (text, mime) = match route {
            ResourceRoute::StaticEndpoint { path, mime } => {
                let body = self
                    .client
                    .raw_endpoint(path)
                    .await
                    .map_err(|msg| ErrorData::internal_error(msg, None))?;
                (body, mime)
            }
            ResourceRoute::TheoryMarkdown(id) => {
                let body = self
                    .client
                    .theory_markdown(id)
                    .await
                    .map_err(|msg| ErrorData::invalid_params(msg, None))?;
                (body, "text/markdown")
            }
            ResourceRoute::RoleMarkdown(id) => {
                let body = self
                    .client
                    .role_markdown(id)
                    .await
                    .map_err(|msg| ErrorData::invalid_params(msg, None))?;
                (body, "text/markdown")
            }
            ResourceRoute::SkillMarkdown(id) => {
                let body = self
                    .client
                    .skill_markdown(id)
                    .await
                    .map_err(|msg| ErrorData::invalid_params(msg, None))?;
                (body, "text/markdown")
            }
        };

        let contents = ResourceContents::text(text, request.uri).with_mime_type(mime);
        Ok(ReadResourceResult::new(vec![contents]).into())
    }

    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        let ds = self
            .client
            .roles()
            .await
            .map_err(|msg| ErrorData::internal_error(msg, None))?;

        let prompts = ds
            .roles
            .iter()
            .map(|r| {
                let task_arg = PromptArgument::new("task")
                    .with_title("Task")
                    .with_description(
                        "Optional task, diff, RFC, or question to apply this role to.",
                    )
                    .with_required(false);
                Prompt::new(
                    r.id.clone(),
                    Some(format!("{} ({})", r.summary_en, r.summary_zh)),
                    Some(vec![task_arg]),
                )
                .with_title(format!("{} / {}", r.name_en, r.name_zh))
            })
            .collect();

        Ok(ListPromptsResult::with_all_items(prompts))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, ErrorData> {
        let ds = self
            .client
            .roles()
            .await
            .map_err(|msg| ErrorData::internal_error(msg, None))?;
        let role = ds
            .roles
            .iter()
            .find(|r| r.id == request.name.trim())
            .ok_or_else(|| {
                ErrorData::invalid_params(format!("Unknown prompt/role '{}'", request.name), None)
            })?;

        let task_text = request
            .arguments
            .as_ref()
            .and_then(|args| args.get("task"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let mut messages = vec![PromptMessage::new_text(
            Role::User,
            format!(
                "Adopt the following YUZK.AI agent role specification (`{}` v{}):\n\n{}",
                role.id,
                role.version,
                role.prompt_markdown.trim()
            ),
        )];
        if let Some(task) = task_text {
            messages.push(PromptMessage::new_text(Role::User, task));
        }

        Ok(GetPromptResult::new(messages)
            .with_description(format!("{} — {}", role.name_en, role.summary_en))
            .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_yuzk_resource_uris() {
        assert_eq!(
            parse_resource_uri("yuzk://tracks").expect("tracks"),
            ResourceRoute::StaticEndpoint {
                path: "/api/tracks.json",
                mime: "application/json",
            }
        );
        assert_eq!(
            parse_resource_uri("yuzk://theories/flashattention-io-aware").expect("theory"),
            ResourceRoute::TheoryMarkdown("flashattention-io-aware")
        );
        assert_eq!(
            parse_resource_uri("yuzk://roles/code-reviewer").expect("role"),
            ResourceRoute::RoleMarkdown("code-reviewer")
        );
        assert_eq!(
            parse_resource_uri("yuzk://skills/agent-harness-designer").expect("skill"),
            ResourceRoute::SkillMarkdown("agent-harness-designer")
        );
        assert!(parse_resource_uri("https://example.com").is_err());
    }
}
