//! Argument parsing for the `cue` CLI.

use std::collections::BTreeMap;

/// Switches that never take a value.
pub const BOOLEAN_SWITCHES: &[&str] = &["confirm", "live", "verbose", "help", "recursive", "all"];

pub fn is_boolean_switch(name: &str) -> bool {
    BOOLEAN_SWITCHES.contains(&name)
}

pub struct Args {
    pub positionals: Vec<String>,
    flags: BTreeMap<String, Vec<String>>,
    switches: Vec<String>,
    /// Names given as a bare `--flag` where a value was expected.
    valueless: Vec<String>,
    /// Whether a bare `--confirm` was the last token on the command line.
    confirm_was_last: bool,
}

impl Args {
    pub fn parse(raw: &[String]) -> Args {
        let mut positionals = Vec::new();
        let mut flags: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut switches = Vec::new();
        let mut valueless: Vec<String> = Vec::new();
        let mut confirm_was_last = false;
        let mut index = 0usize;

        while index < raw.len() {
            let token = &raw[index];
            if let Some(rest) = token.strip_prefix("--") {
                if rest.is_empty() {
                    switches.push("--".to_string());
                    index += 1;
                    continue;
                }
                if let Some((name, value)) = rest.split_once('=') {
                    flags
                        .entry(name.to_string())
                        .or_default()
                        .push(value.to_string());
                    index += 1;
                    continue;
                }
                let has_value = index + 1 < raw.len() && !raw[index + 1].starts_with("--");
                if is_boolean_switch(rest) {
                    if rest == "confirm" && index + 1 == raw.len() {
                        confirm_was_last = true;
                    }
                    switches.push(rest.to_string());
                    index += 1;
                } else if has_value {
                    flags
                        .entry(rest.to_string())
                        .or_default()
                        .push(raw[index + 1].clone());
                    index += 2;
                } else {
                    switches.push(rest.to_string());
                    valueless.push(rest.to_string());
                    index += 1;
                }
            } else if token == "-h" {
                switches.push("h".to_string());
                index += 1;
            } else {
                positionals.push(token.clone());
                index += 1;
            }
        }

        Self {
            positionals,
            flags,
            switches,
            valueless,
            confirm_was_last,
        }
    }

    /// Every flag and switch the caller supplied, for validation.
    pub fn supplied(&self) -> Vec<String> {
        let mut names: Vec<String> = self.flags.keys().cloned().collect();
        names.extend(self.switches.iter().cloned());
        names.sort();
        names.dedup();
        names
    }

    /// Names that were supplied as a bare token (no value, not a switch).
    pub fn without_value(&self) -> Vec<String> {
        self.valueless.clone()
    }

    /// Whether the bare `--confirm` was the final token.
    pub fn confirm_is_last(&self) -> bool {
        self.confirm_was_last
    }

    pub fn has(&self, name: &str) -> bool {
        self.switches.iter().any(|flag| flag == name) || self.flags.contains_key(name)
    }

    pub fn flag(&self, name: &str) -> Option<&str> {
        self.flags
            .get(name)
            .and_then(|values| values.last())
            .map(String::as_str)
    }

    pub fn flag_all(&self, name: &str) -> Vec<String> {
        self.flags.get(name).cloned().unwrap_or_default()
    }

    pub fn positional(&self, index: usize) -> Option<&str> {
        self.positionals.get(index).map(String::as_str)
    }
}

/// Interpret a `--set` value: bare `true`/`false`/`null`, integers, and
/// comma-separated lists become typed JSON; everything else stays a string.
pub fn parse_scalar(raw: &str) -> serde_json::Value {
    use serde_json::{json, Value};
    match raw {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        "null" => return Value::Null,
        _ => {}
    }
    if let Ok(number) = raw.parse::<i64>() {
        return json!(number);
    }
    if raw.contains(',') {
        return Value::Array(raw.split(',').map(|part| json!(part.trim())).collect());
    }
    json!(raw)
}
