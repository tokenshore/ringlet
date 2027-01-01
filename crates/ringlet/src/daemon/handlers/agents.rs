//! Agent-related request handlers.

use crate::daemon::agent_registry::profiles_by_agent;
use crate::daemon::server::ServerState;
use ringlet_core::{Response, rpc::error_codes};

/// List all agents.
pub async fn list(state: &ServerState) -> Response {
    let profiles = profiles_by_agent(&state.paths);
    let mut agent_registry = state.agent_registry.lock().await;
    let agents = agent_registry.list_all(&profiles);
    Response::Agents(agents)
}

/// Inspect a specific agent.
pub async fn inspect(id: &str, state: &ServerState) -> Response {
    let profiles = profiles_by_agent(&state.paths);
    let mut agent_registry = state.agent_registry.lock().await;
    match agent_registry.get_info(id, &profiles) {
        Some(agent) => Response::Agent(agent),
        None => Response::error(
            error_codes::AGENT_NOT_FOUND,
            format!("Agent not found: {}", id),
        ),
    }
}
