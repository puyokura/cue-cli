// SPDX-License-Identifier: AGPL-3.0-or-later
//! Argument parsing for the `cue` CLI.
//!
//! Hand-written on purpose: the grammar is a flat
//! `command [subcommand] [positional...] [--flag [value]]` shape and the
//! dependency list stays small.
//!
//! Encoding note: values arrive through argv, which Windows passes as UTF-16
//! and Rust decodes losslessly. JSON through stdin is only used when the caller
//! writes `--json -`, because Windows PowerShell 5.1 defaults `$OutputEncoding`
//! to us-ascii and rewrites non-ASCII to `?` on the way into a native process.

use std::collections::BTreeMap;

/// Switches that never take a value.
///
/// The parser cannot tell `--live` (a bare switch) from `--frames 40` (a flag
/// with a value) by shape alone, so this list is authoritative. Without it,
/// `cue doctor --live --json` would consume `--json` as the value of `--live`.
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
                    // A bare `--` means "end of flags"; nothing here uses that
                    // convention, so accepting it silently would hide a mistake.
                    switches.push("--".to_string());
                    index += 1;
                    continue;
                }
                // `--flag=value` carries the value in the same token, so it
                // survives a value that starts with a dash:
                //   --text=-- leading dashes
                if let Some((name, value)) = rest.split_once('=') {
                    flags
                        .entry(name.to_string())
                        .or_default()
                        .push(value.to_string());
                    index += 1;
                    continue;
                }
                // A value is taken unless the next token is itself a flag.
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
                    // A known flag with no value. Recorded as well as treated as
                    // a switch, so the caller can reject it for a non-boolean.
                    switches.push(rest.to_string());
                    valueless.push(rest.to_string());
                    index += 1;
                }
            } else if token == "-h" {
                // Single-dash help. Without this it stays a positional, so
                // `webdev-deploy ... -h` looked like a normal run.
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
    ///
    /// Kept separately from `supplied` so a caller can tell "flag with no value"
    /// from "switch". They are different mistakes: a valueless `--limit` should
    /// be an error, a valueless `--live` is correct.
    pub fn without_value(&self) -> Vec<String> {
        self.valueless.clone()
    }

    /// Whether the bare `--confirm` was the final token.
    ///
    /// `--confirm` takes no value, so anything after it is either a mistake or
    /// an answer the flag is not supposed to read. Requiring it to be last makes
    /// both cases the same case: rejected, with the same message.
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
