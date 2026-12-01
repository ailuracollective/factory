//! Orca integration: installed agents and their metadata.
//!
//! Orca exposes the agent CLIs it can launch through `orca agent installed`.
//! Reading that keeps `factory` in sync with what Orca actually offers without
//! hardcoding agent names.

use serde_json::Value;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct Harness {
    /// Agent id accepted by `orca agent launch --agent`.
    pub name: String,
    pub driver: String,
    pub display_name: String,
    pub version: Option<String>,
    pub status: String,
    /// Model slugs accepted by the agent. Orca does not enumerate these, so
    /// this is always empty; model values are passed through unchanged.
    pub models: Vec<String>,
}

fn orca_bin() -> String {
    std::env::var("ISSUE_FACTORY_ORCA")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| "orca".to_string())
}

pub fn harnesses() -> Vec<Harness> {
    let output = Command::new(orca_bin())
        .arg("agent")
        .arg("installed")
        .arg("--json")
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_installed(&stdout)
}

pub fn harness(name: &str) -> Option<Harness> {
    harnesses()
        .into_iter()
        .find(|h| h.name == name || h.driver == name)
}

/// Map a configured value to an agent id, leaving it untouched when unknown.
pub fn resolve_harness(name: &str) -> String {
    harness(name)
        .map(|h| h.name)
        .unwrap_or_else(|| name.to_string())
}

fn parse_installed(data: &str) -> Vec<Harness> {
    let v: Value = match serde_json::from_str(data) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let agents = match v
        .get("result")
        .and_then(|r| r.get("agents"))
        .and_then(Value::as_array)
    {
        Some(a) => a,
        None => return Vec::new(),
    };
    let mut found: Vec<Harness> = agents
        .iter()
        .filter_map(|a| {
            let name = a.get("id").and_then(Value::as_str)?.to_string();
            Some(Harness {
                driver: a
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or(&name)
                    .to_string(),
                display_name: a
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(&name)
                    .to_string(),
                version: None,
                status: if a.get("default").and_then(Value::as_bool).unwrap_or(false) {
                    "default".to_string()
                } else {
                    "ready".to_string()
                },
                name,
                models: Vec::new(),
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_installed_agents() {
        let data = r#"{"ok":true,"result":{"agents":[{"id":"opencode","name":"OpenCode","default":false},{"id":"pi","name":"Pi","default":true}]}}"#;
        let agents = parse_installed(data);
        assert_eq!(agents.len(), 2);
        assert_eq!(agents[0].name, "opencode");
        assert_eq!(agents[1].name, "pi");
        assert_eq!(agents[1].status, "default");
    }
}
