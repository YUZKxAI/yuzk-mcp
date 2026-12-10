mod cache;
mod client;
mod install;
mod server;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::cache::DiskCache;
use crate::client::{
    filter_projects, filter_roles, filter_theories, summarize_tracks, YuzkClient, DEFAULT_BASE_URL,
};
use crate::install::{install_role, InstallTarget};
use crate::server::YuzkMcpServer;

#[derive(Parser, Debug)]
#[command(
    name = "yuzk-mcp",
    version,
    about = "MCP server (stdio: tools, resources, prompts) and CLI for YUZK.AI"
)]
struct Cli {
    /// Base URL for YUZK.AI endpoints
    #[arg(long, env = "YUZK_BASE_URL", default_value = DEFAULT_BASE_URL)]
    base_url: String,

    /// Directory for local ETag disk cache (defaults to ~/.cache/yuzk-mcp)
    #[arg(long, env = "YUZK_CACHE_DIR")]
    cache_dir: Option<PathBuf>,

    /// Disable local disk cache
    #[arg(long, default_value_t = false)]
    no_cache: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Run the MCP server over stdio (default when no subcommand is provided)
    Serve,
    /// Search theories, open-source agent projects, and roles from the terminal
    Search {
        /// Keyword to search for
        query: String,
        /// Maximum items per section
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
    /// List curated reading & engineering tracks
    Tracks,
    /// Print the raw Markdown system prompt for a role ID
    Role {
        /// Role ID (e.g. code-reviewer)
        id: String,
    },
    /// Install a YUZK.AI agent role into your workspace (SKILL.md, AGENTS.md, Cursor, or Claude Code)
    Install {
        /// Role ID (e.g. code-reviewer, agent-harness-designer)
        id: String,
        /// Target agent format
        #[arg(long, value_enum, default_value_t = InstallTarget::Skill)]
        target: InstallTarget,
        /// Target workspace directory (defaults to current working directory)
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        /// Overwrite existing file when installing skill/cursor/claude targets
        #[arg(long, default_value_t = false)]
        force: bool,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let cache = if cli.no_cache {
        None
    } else {
        cli.cache_dir
            .or_else(DiskCache::default_dir)
            .map(DiskCache::new)
    };

    let client = match YuzkClient::with_cache(cli.base_url, cache) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };

    match cli.command.unwrap_or(Commands::Serve) {
        Commands::Serve => {
            let service = match rmcp::serve_server(
                YuzkMcpServer::new(client),
                rmcp::transport::stdio(),
            )
            .await
            {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("MCP server initialization failed: {err}");
                    return ExitCode::FAILURE;
                }
            };
            if let Err(err) = service.waiting().await {
                eprintln!("MCP server error: {err}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Commands::Search { query, limit } => {
            let (theories_res, projects_res, roles_res) =
                tokio::join!(client.theories(), client.projects(), client.roles());

            let theories = match theories_res {
                Ok(ds) => filter_theories(&ds.entries, &query, None, limit, client.base_url()),
                Err(err) => {
                    eprintln!("Failed fetching theories: {err}");
                    return ExitCode::FAILURE;
                }
            };
            let projects = match projects_res {
                Ok(ds) => filter_projects(&ds.projects, Some(&query), None, None, limit),
                Err(err) => {
                    eprintln!("Failed fetching projects: {err}");
                    return ExitCode::FAILURE;
                }
            };
            let roles = match roles_res {
                Ok(ds) => {
                    let q = query.to_ascii_lowercase();
                    filter_roles(&ds.roles, None, client.base_url())
                        .into_iter()
                        .filter(|r| {
                            r.id.to_ascii_lowercase().contains(&q)
                                || r.name_en.to_ascii_lowercase().contains(&q)
                                || r.name_zh.to_ascii_lowercase().contains(&q)
                                || r.summary_en.to_ascii_lowercase().contains(&q)
                        })
                        .take(limit)
                        .collect::<Vec<_>>()
                }
                Err(err) => {
                    eprintln!("Failed fetching roles: {err}");
                    return ExitCode::FAILURE;
                }
            };

            println!("Theories ({}):", theories.len());
            for t in theories {
                println!("  - [{}] {} ({}) -> {}", t.id, t.title_en, t.org, t.url);
            }
            println!("\nOpen-Source Repos ({}):", projects.len());
            for p in projects {
                println!(
                    "  - {} (★ {}, {}) -> {}",
                    p.repo, p.stars, p.language, p.url
                );
            }
            println!("\nAgent Roles ({}):", roles.len());
            for r in roles {
                println!(
                    "  - [{}] {} -> {} (skill: {})",
                    r.id, r.name_en, r.raw_markdown_url, r.skill_markdown_url
                );
            }
            ExitCode::SUCCESS
        }
        Commands::Tracks => match client.tracks().await {
            Ok(ds) => {
                let tracks = summarize_tracks(&ds.tracks, client.base_url());
                println!("Curated Tracks ({}):", tracks.len());
                for t in tracks {
                    println!(
                        "  - [{}] {} ({} essays, {} repos, {} roles) -> {}",
                        t.id,
                        t.title_en,
                        t.theories.len(),
                        t.projects.len(),
                        t.roles.len(),
                        t.url
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Failed fetching tracks: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::Role { id } => match client.role_markdown(&id).await {
            Ok(md) => {
                print!("{md}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        },
        Commands::Install {
            id,
            target,
            dir,
            force,
        } => match install_role(&client, &id, target, &dir, force).await {
            Ok(outcome) => {
                let verb = if outcome.updated_existing {
                    "Updated"
                } else {
                    "Installed"
                };
                println!("{verb} role '{id}' -> {}", outcome.path.display());
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        },
    }
}
