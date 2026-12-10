use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::schemars;
use rmcp::{tool, tool_router, ErrorData};
use serde::{Deserialize, Serialize};

use crate::client::{
    filter_projects, filter_roles, filter_theories, ProjectSummary, RoleSummary, TheoryEntry,
    TheorySummary, YuzkClient,
};

#[derive(Clone)]
pub struct YuzkMcpServer {
    client: YuzkClient,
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
    /// Optional category filter (commerce, engineering, product)
    pub category: Option<String>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct ListRolesOutput {
    pub count: usize,
    pub roles: Vec<RoleSummary>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetRolePromptParams {
    /// Role ID (e.g. code-reviewer, fullstack-architect)
    pub id: String,
}

impl schemars::JsonSchema for TheorySummary {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TheorySummary".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({
            "type": "object"
        })
    }
}

impl schemars::JsonSchema for ProjectSummary {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ProjectSummary".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({
            "type": "object"
        })
    }
}

impl schemars::JsonSchema for RoleSummary {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "RoleSummary".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({
            "type": "object"
        })
    }
}

impl schemars::JsonSchema for TheoryEntry {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TheoryEntry".into()
    }

    fn json_schema(gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let _ = gen;
        schemars::json_schema!({
            "type": "object"
        })
    }
}

#[tool_router(server_handler)]
impl YuzkMcpServer {
    pub fn new(client: YuzkClient) -> Self {
        Self { client }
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
        description = "Fetch the full markdown content, metadata, and BibTeX citation of a YUZK.AI theory entry by ID."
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
}
