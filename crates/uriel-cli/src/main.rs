mod copilot;

use std::io::{self, Read};
use std::sync::Arc;
use std::time::Duration;

use clap::{Parser, ValueEnum};
use uriel_core::{
    ConsensusPolicy, EmbeddingProvider, MemoryStore, NewAgent, NewRoom, ParticipantRole, Result,
    TurnPolicy, Visibility,
};
use uriel_engine::{
    ConversationConfig, ConversationalAgent, ConversationalSession, DiscussionRoom,
};
use uriel_providers::DeterministicEmbedder;
use uriel_surreal::{BroadcastEventBus, ConnectConfig, SurrealStore};

use crate::copilot::CopilotCliProvider;

#[derive(Debug, Parser)]
#[command(
    name = "uriel",
    version,
    about = "Run bounded, evidence-aware deliberation using the GitHub Copilot CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, clap::Subcommand)]
enum Command {
    /// Send a question to Copilot for one response or a three-pass review and synthesis.
    Reason {
        /// Question or task. If omitted, read it from standard input.
        prompt: Option<String>,
        /// Use one call (`quick`) or analyst, critic, and synthesis passes (`deliberate`).
        #[arg(long, value_enum, default_value_t = Depth::Deliberate)]
        depth: Depth,
        /// Copilot model identifier. Omit to use the CLI's configured default.
        #[arg(long)]
        model: Option<String>,
        /// Maximum time allowed for each Copilot CLI call.
        #[arg(long, default_value_t = 300, value_parser = clap::value_parser!(u64).range(1..))]
        timeout_seconds: u64,
        /// Print the analyst and critic messages before the final synthesis.
        #[arg(long)]
        show_reviews: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Depth {
    Quick,
    Deliberate,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Reason {
            prompt,
            depth,
            model,
            timeout_seconds,
            show_reviews,
        } => {
            let prompt = read_prompt(prompt)?;
            run_reasoning(
                &prompt,
                depth,
                model,
                Duration::from_secs(timeout_seconds),
                show_reviews,
            )
            .await
        }
    }
}

fn read_prompt(prompt: Option<String>) -> Result<String> {
    let prompt = match prompt {
        Some(prompt) => prompt,
        None => {
            let mut input = String::new();
            io::stdin()
                .read_to_string(&mut input)
                .map_err(|error| uriel_core::UrielError::Storage(error.to_string()))?;
            input
        }
    };
    if prompt.trim().is_empty() {
        return Err(uriel_core::UrielError::Validation(
            "provide a question as an argument or through standard input".into(),
        ));
    }
    Ok(prompt)
}

async fn run_reasoning(
    prompt: &str,
    depth: Depth,
    model: Option<String>,
    timeout: Duration,
    show_reviews: bool,
) -> Result<()> {
    let embedder = Arc::new(DeterministicEmbedder::default());
    let store = Arc::new(
        SurrealStore::connect(ConnectConfig::memory(
            embedder.model_id(),
            embedder.dimension(),
        ))
        .await?,
    );
    let event_bus = Arc::new(BroadcastEventBus::default());
    let human = register_agent(&store, "you", "human").await?;

    let provider = Arc::new(CopilotCliProvider::new(model, timeout));
    let agent_specs = match depth {
        Depth::Quick => vec![(
            "Responder",
            "Answer directly. Separate repository evidence from assumptions, and state important uncertainty.",
        )],
        Depth::Deliberate => vec![
            (
                "Analyst",
                "Analyze the request independently. Give a concise initial recommendation, concrete evidence, assumptions, and open questions.",
            ),
            (
                "Skeptic",
                "Critically review the preceding analysis. Find unsupported claims, risks, edge cases, and alternatives. Disagree when evidence warrants it.",
            ),
            (
                "Synthesizer",
                "Produce the final answer using the request, analysis, and critique. Preserve unresolved uncertainty; distinguish evidence from inference; do not invent facts or citations.",
            ),
        ],
    };
    let mut agents = Vec::with_capacity(agent_specs.len());
    for (name, system_prompt) in agent_specs {
        let record = register_agent(&store, name, name).await?;
        agents.push(ConversationalAgent::new(
            record.id,
            name,
            Some(system_prompt.to_owned()),
            provider.clone(),
        ));
    }

    let room_record = store
        .create_room(NewRoom {
            title: "Uriel CLI reasoning session".into(),
            goal: prompt.to_owned(),
            visibility: Visibility::Room,
            turn_policy: TurnPolicy::FreeForm,
            consensus_policy: ConsensusPolicy::default(),
            moderator: None,
            created_by: human.id.clone(),
        })
        .await?;
    let room = DiscussionRoom::new(
        room_record.id.clone(),
        store.clone(),
        embedder.clone(),
        event_bus.clone(),
    );
    room.join(&human.id, ParticipantRole::Contributor).await?;
    for agent in &agents {
        room.join(&agent.id, ParticipantRole::Contributor).await?;
    }

    let mut session = ConversationalSession::new(
        room,
        agents,
        Vec::new(),
        ConversationConfig {
            max_agent_turns: if matches!(depth, Depth::Quick) { 1 } else { 3 },
            max_history_messages: 8,
            max_output_tokens: 512,
        },
    )?;
    session
        .submit_human_message(human.id, prompt.to_owned())
        .await?;
    while session.respond_next_agent().await?.is_some() {}

    let responses: Vec<_> = session
        .history()
        .iter()
        .filter(|message| message.kind == uriel_core::MessageKind::Statement)
        .collect();
    let agent_responses: Vec<_> = responses.into_iter().skip(1).collect();
    if agent_responses.is_empty() {
        return Err(uriel_core::UrielError::Validation(
            "reasoning session completed without an agent response".into(),
        ));
    }
    if show_reviews {
        for (index, response) in agent_responses.iter().enumerate() {
            let label = match (depth, index) {
                (Depth::Deliberate, 0) => "Analyst",
                (Depth::Deliberate, 1) => "Critic",
                (Depth::Deliberate, _) => "Synthesis",
                (Depth::Quick, _) => "Response",
            };
            println!("## {label}\n{}\n", response.content);
        }
    } else if let Some(final_response) = agent_responses.last() {
        println!("{}", final_response.content);
    }
    Ok(())
}

async fn register_agent(
    store: &SurrealStore,
    name: &str,
    role: &str,
) -> Result<uriel_core::AgentRecord> {
    store
        .register_agent(NewAgent {
            id: None,
            name: name.to_owned(),
            role: role.to_owned(),
            capabilities: Vec::new(),
            model_meta: serde_json::Value::Null,
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_supplied_prompt_and_rejects_empty_prompt() {
        assert_eq!(
            read_prompt(Some("Review this patch".into())).unwrap(),
            "Review this patch"
        );
        assert!(read_prompt(Some("  ".into())).is_err());
    }

    #[test]
    fn reason_defaults_to_deliberate_and_accepts_quick_mode() {
        let default = Cli::try_parse_from(["uriel", "reason", "Review this patch"]).unwrap();
        assert!(matches!(
            default.command,
            Command::Reason {
                depth: Depth::Deliberate,
                ..
            }
        ));

        let quick =
            Cli::try_parse_from(["uriel", "reason", "--depth", "quick", "Review this patch"])
                .unwrap();
        assert!(matches!(
            quick.command,
            Command::Reason {
                depth: Depth::Quick,
                ..
            }
        ));
    }
}
