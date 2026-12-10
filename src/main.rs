mod client;
mod server;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::client::{filter_projects, filter_roles, filter_theories, YuzkClient, DEFAULT_BASE_URL};
use crate::server::YuzkMcpServer;

#[derive(Parser, Debug)]
#[command(
    name = "yuzk-mcp",
    version,
    about = "MCP server (stdio) and CLI for YUZK.AI static knowledge endpoints"
)]
struct Cli {
    /// Base URL for YUZK.AI endpoints
    #[arg(long, env = "YUZK_BASE_URL", default_value = DEFAULT_BASE_URL)]
    base_url: String,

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
    /// Print the raw Markdown system prompt for a role ID
    Role {
        /// Role ID (e.g. code-reviewer)
        id: String,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let client = match YuzkClient::new(cli.base_url) {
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
                println!("  - [{}] {} -> {}", r.id, r.name_en, r.raw_markdown_url);
            }
            ExitCode::SUCCESS
        }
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
    }
}
