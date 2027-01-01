//! Agent registry - loads manifests and detects installed agents.

use anyhow::Result;
use ringlet_core::{AgentInfo, AgentManifest, RingletPaths, expand_tilde};
use std::collections::HashMap;
use std::process::Command;
use tracing::{debug, warn};

/// Built-in agent manifests (embedded at compile time).
const BUILTIN_AGENTS: &[(&str, &str)] = &[
    ("claude", include_str!("../../manifests/agents/claude.toml")),
    ("grok", include_str!("../../manifests/agents/grok.toml")),
    ("codex", include_str!("../../manifests/agents/codex.toml")),
    ("droid", include_str!("../../manifests/agents/droid.toml")),
    (
        "opencode",
        include_str!("../../manifests/agents/opencode.toml"),
    ),
];

/// Usage across all profiles configured for one agent.
#[derive(Clone, Copy, Default)]
pub struct AgentProfiles {
    count: usize,
    last_used: Option<chrono::DateTime<chrono::Utc>>,
}

/// Collect counts and latest run times in a single scan of the profiles directory.
pub fn profiles_by_agent(paths: &RingletPaths) -> HashMap<String, AgentProfiles> {
    let mut profiles = HashMap::<String, AgentProfiles>::new();
    let profiles_dir = paths.profiles_dir();

    if let Ok(entries) = std::fs::read_dir(&profiles_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "json")
                && let Ok(content) = std::fs::read_to_string(&path)
                && let Ok(profile) = serde_json::from_str::<ringlet_core::Profile>(&content)
            {
                let summary = profiles.entry(profile.agent_id).or_default();
                summary.count += 1;
                summary.last_used = summary.last_used.max(profile.metadata.last_used);
            }
        }
    }

    profiles
}

/// Agent registry.
pub struct AgentRegistry {
    agents: HashMap<String, AgentManifest>,
    detection_cache: HashMap<String, DetectionResult>,
}

/// Result of agent detection.
#[derive(Debug, Clone)]
pub struct DetectionResult {
    pub installed: bool,
    pub version: Option<String>,
    pub binary_path: Option<String>,
}

impl AgentRegistry {
    /// Create a new agent registry, loading all manifests.
    pub fn new(paths: &RingletPaths) -> Result<Self> {
        let mut agents = HashMap::new();

        // Load built-in manifests
        for (id, toml) in BUILTIN_AGENTS {
            match AgentManifest::from_toml(toml) {
                Ok(manifest) => {
                    debug!("Loaded built-in agent: {}", id);
                    agents.insert(id.to_string(), manifest);
                }
                Err(e) => {
                    warn!("Failed to parse built-in agent {}: {}", id, e);
                }
            }
        }

        // Load user-defined manifests from agents.d/
        let agents_d = paths.agents_d();
        if agents_d.exists()
            && let Ok(entries) = std::fs::read_dir(&agents_d)
        {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "toml") {
                    match std::fs::read_to_string(&path) {
                        Ok(content) => match AgentManifest::from_toml(&content) {
                            Ok(manifest) => {
                                debug!("Loaded user agent from {:?}: {}", path, manifest.id);
                                agents.insert(manifest.id.clone(), manifest);
                            }
                            Err(e) => {
                                warn!("Failed to parse {:?}: {}", path, e);
                            }
                        },
                        Err(e) => {
                            warn!("Failed to read {:?}: {}", path, e);
                        }
                    }
                }
            }
        }

        Ok(Self {
            agents,
            detection_cache: HashMap::new(),
        })
    }

    /// Get an agent manifest by ID.
    pub fn get(&self, id: &str) -> Option<&AgentManifest> {
        self.agents.get(id)
    }

    /// Get all agent IDs.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.agents.keys().map(|s| s.as_str())
    }

    /// Detect if an agent is installed.
    pub fn detect(&mut self, id: &str) -> Option<DetectionResult> {
        // Check cache first
        if let Some(cached) = self.detection_cache.get(id) {
            return Some(cached.clone());
        }

        let manifest = self.agents.get(id)?;
        let result = detect_agent(manifest);
        self.detection_cache.insert(id.to_string(), result.clone());
        Some(result)
    }

    /// Get agent info for all agents.
    pub fn list_all(&mut self, profiles: &HashMap<String, AgentProfiles>) -> Vec<AgentInfo> {
        let mut infos: Vec<AgentInfo> = self
            .agents
            .values()
            .map(|manifest| {
                let detection = self
                    .detection_cache
                    .get(&manifest.id)
                    .cloned()
                    .unwrap_or_else(|| {
                        let result = detect_agent(manifest);
                        self.detection_cache
                            .insert(manifest.id.clone(), result.clone());
                        result
                    });

                let usage = profiles.get(&manifest.id).copied().unwrap_or_default();
                AgentInfo {
                    id: manifest.id.clone(),
                    name: manifest.name.clone(),
                    installed: detection.installed,
                    version: detection.version,
                    binary_path: detection.binary_path,
                    profile_count: usage.count,
                    default_model: manifest.models.default.clone(),
                    default_provider: manifest.profile.default_provider.clone(),
                    supports_hooks: manifest.supports_hooks,
                    last_used: usage.last_used,
                }
            })
            .collect();

        // Sort by ID for consistent ordering
        infos.sort_by(|a, b| a.id.cmp(&b.id));
        infos
    }

    /// Get info for a single agent.
    pub fn get_info(
        &mut self,
        id: &str,
        profiles: &HashMap<String, AgentProfiles>,
    ) -> Option<AgentInfo> {
        let manifest = self.agents.get(id)?;
        let detection = self.detection_cache.get(id).cloned().unwrap_or_else(|| {
            let result = detect_agent(manifest);
            self.detection_cache.insert(id.to_string(), result.clone());
            result
        });

        let usage = profiles.get(id).copied().unwrap_or_default();
        Some(AgentInfo {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            installed: detection.installed,
            version: detection.version,
            binary_path: detection.binary_path,
            profile_count: usage.count,
            default_model: manifest.models.default.clone(),
            default_provider: manifest.profile.default_provider.clone(),
            supports_hooks: manifest.supports_hooks,
            last_used: usage.last_used,
        })
    }
}

/// Detect if an agent is installed.
fn detect_agent(manifest: &AgentManifest) -> DetectionResult {
    // Try detection commands
    for cmd in &manifest.detect.commands {
        if let Some(result) = try_command(cmd, manifest.version_flag.as_deref()) {
            return result;
        }
    }

    // Try detection files
    for file in &manifest.detect.files {
        let path = expand_tilde(file);
        if path.exists() {
            // File exists, try to find and run the binary
            if let Some(result) = try_binary(&manifest.binary, manifest.version_flag.as_deref()) {
                return result;
            }
            // File exists but can't run binary
            return DetectionResult {
                installed: true,
                version: None,
                binary_path: None,
            };
        }
    }

    // Try the binary directly
    if let Some(result) = try_binary(&manifest.binary, manifest.version_flag.as_deref()) {
        return result;
    }

    DetectionResult {
        installed: false,
        version: None,
        binary_path: None,
    }
}

/// Try running a detection command.
fn try_command(cmd: &str, _version_flag: Option<&str>) -> Option<DetectionResult> {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }

    let output = Command::new(parts[0]).args(&parts[1..]).output().ok()?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let version = extract_version(&stdout);
        let binary_path = which_binary(parts[0]);

        Some(DetectionResult {
            installed: true,
            version,
            binary_path,
        })
    } else {
        None
    }
}

/// Try running a binary with version flag.
fn try_binary(binary: &str, version_flag: Option<&str>) -> Option<DetectionResult> {
    let flag = version_flag.unwrap_or("--version");

    let output = Command::new(binary).arg(flag).output().ok()?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let version = extract_version(&stdout);
        let binary_path = which_binary(binary);

        Some(DetectionResult {
            installed: true,
            version,
            binary_path,
        })
    } else {
        None
    }
}

/// Extract version from output.
fn extract_version(output: &str) -> Option<String> {
    // Try common patterns
    for line in output.lines() {
        let line = line.trim();
        // Look for version numbers like "1.2.3" or "v1.2.3"
        if let Some(version) = extract_semver(line) {
            return Some(version);
        }
    }
    None
}

/// Extract semver-like version.
fn extract_semver(s: &str) -> Option<String> {
    let s = s.trim_start_matches(|c: char| !c.is_ascii_digit() && c != 'v');
    let s = s.trim_start_matches('v');

    let end = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());

    let version = &s[..end];
    if version.contains('.') && version.chars().next()?.is_ascii_digit() {
        Some(version.to_string())
    } else {
        None
    }
}

/// Find binary path using which.
fn which_binary(binary: &str) -> Option<String> {
    #[cfg(unix)]
    {
        let output = Command::new("which").arg(binary).output().ok()?;
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout);
            return Some(path.trim().to_string());
        }
    }

    #[cfg(windows)]
    {
        let output = Command::new("where").arg(binary).output().ok()?;
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout);
            return path.lines().next().map(|s| s.trim().to_string());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_and_inspect_use_the_most_recent_profile_run() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let paths = RingletPaths {
            config_dir: dir.path().join("config"),
            cache_dir: dir.path().join("cache"),
            data_dir: dir.path().join("data"),
        };
        paths.ensure_dirs()?;
        for (alias, agent, last_used) in [
            ("new", "codex", Some("2026-05-03T12:00:00Z")),
            ("old", "codex", Some("2026-05-01T12:00:00Z")),
            ("unused", "claude", None),
        ] {
            let profile = serde_json::json!({
                "alias": alias,
                "agent_id": agent,
                "provider_id": "self",
                "endpoint_id": "default",
                "model": "example",
                "metadata": {
                    "home": dir.path(),
                    "created_at": "2026-04-30T12:00:00Z",
                    "last_used": last_used,
                }
            });
            std::fs::write(
                paths.profiles_dir().join(format!("{alias}.json")),
                profile.to_string(),
            )?;
        }
        let mut registry = AgentRegistry::new(&paths)?;
        // Keep this test independent of locally installed agent binaries.
        for id in registry.agents.keys() {
            registry.detection_cache.insert(
                id.clone(),
                DetectionResult {
                    installed: false,
                    version: None,
                    binary_path: None,
                },
            );
        }

        let profiles = profiles_by_agent(&paths);
        let listed = registry.list_all(&profiles);
        let latest = "2026-05-03T12:00:00Z".parse()?;
        for (id, count, expected) in [
            ("codex", 2, Some(latest)),
            ("claude", 1, None),
            ("grok", 0, None),
        ] {
            let entry = listed.iter().find(|info| info.id == id).unwrap();
            let inspected = registry.get_info(id, &profiles).unwrap();
            assert_eq!(entry.profile_count, count);
            assert_eq!(inspected.profile_count, count);
            assert_eq!(entry.last_used, expected);
            assert_eq!(inspected.last_used, expected);
        }
        Ok(())
    }
}
