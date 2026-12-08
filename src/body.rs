// SPDX-License-Identifier: AGPL-3.0-or-later
//! Build the request body for `rpc` / `raw` from the caller's arguments.
//!
//! Three routes, in the order a caller should prefer them:
//!
//! 1. `--set key=value` — no quote characters, so no shell can mangle it.
//! 2. `--json-file PATH` — exact UTF-8 bytes from a file.
//! 3. `--json JSON` / `--json -` — inline, or read UTF-8 JSON from stdin.
//!
//! `--set` and `--json-file` exist because Windows PowerShell 5.1 strips
//! double quotes even inside single quotes before a native process sees the
//! argument:
//!
//! ```text
//! '{"sessionUid":"abc"}'  ->  {sessionUid:abc}   (quotes gone, JSON invalid)
//! ```
//!
//! and it defaults `$OutputEncoding` to us-ascii, which rewrites non-ASCII to
//! `?` on the way into a pipe.

use crate::cli::parse_scalar;
use serde_json::Value;

/// Read a JSON body from `--set`, `--json`, or `--json-file`.
///
/// Returns `Ok(None)` when the caller supplied none, which the callers treat as
/// an empty object.
pub fn json_argument(args: &crate::cli::Args) -> Result<Option<Value>, String> {
    let sets = args.flag_all("set");
    if !sets.is_empty() {
        if args.flag("json").is_some() || args.flag("json-file").is_some() {
            return Err("use either --set or --json/--json-file, not both".into());
        }
        let mut map = serde_json::Map::new();
        for entry in sets {
            let (key, raw) = entry
                .split_once('=')
                .ok_or_else(|| format!("--set expects key=value, got `{entry}`"))?;
            let key = key.trim();
            if key.is_empty() {
                return Err(format!("--set needs a key before `=`: `{entry}`"));
            }
            map.insert(key.to_string(), parse_scalar(raw.trim()));
        }
        return Ok(Some(Value::Object(map)));
    }

    if let Some(inline) = args.flag("json") {
        if inline == "-" {
            use std::io::Read;
            let mut buffer = String::new();
            std::io::stdin()
                .read_to_string(&mut buffer)
                .map_err(|e| format!("read stdin: {e}"))?;
            if buffer.trim().is_empty() {
                return Ok(None);
            }
            return serde_json::from_str(&buffer)
                .map(Some)
                .map_err(|e| format!("stdin is not valid JSON: {e}"));
        }
        return serde_json::from_str(inline).map(Some).map_err(|e| {
            format!(
                "--json is not valid JSON: {e}\n\
                 Windows PowerShell strips quotes; use --set key=value or --json-file instead"
            )
        });
    }
    if let Some(path) = args.flag("json-file") {
        let raw = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        return serde_json::from_str(&raw)
            .map(Some)
            .map_err(|e| format!("{path} does not contain valid JSON: {e}"));
    }
    Ok(None)
}

/// Refuse a flag the chosen command does not read, and refuse a flag that needs
/// a value but was given none.
///
/// Without the first check, `cue sessions --limit n` and `cue sessions --limt n`
/// behave identically, so a typo silently returns data the caller did not ask
/// for. Without the second, `cue sessions --limit` looks accepted and quietly
/// falls back to the default page size — the same failure the first check exists
/// to prevent, wearing a different hat.
pub fn reject_unknown_flags(
    command: &str,
    args: &crate::cli::Args,
    global: &[&str],
    known: &[&str],
    booleans: &[&str],
) -> Result<(), String> {
    for name in args.supplied() {
        if global.contains(&name.as_str()) || known.contains(&name.as_str()) {
            continue;
        }
        let mut all: Vec<&str> = global.to_vec();
        all.extend_from_slice(known);
        all.sort();
        let rendered: Vec<String> = all.iter().map(|f| format!("--{f}")).collect();
        return Err(format!(
            "unknown flag `--{name}` for `cue {command}`; known flags: {}",
            rendered.join(", ")
        ));
    }
    // `--json` is a switch for `doctor`/`status` (output mode) but a valued flag
    // for `rpc` (request body), so whether a missing value is an error depends
    // on the command, not on the name alone.
    for name in args.without_value() {
        let known_here = global.contains(&name.as_str()) || known.contains(&name.as_str());
        if known_here && !booleans.contains(&name.as_str()) && !crate::cli::is_boolean_switch(&name)
        {
            return Err(format!(
                "flag `--{name}` requires a value for `cue {command}`"
            ));
        }
    }
    Ok(())
}

/// Flags that are switches for a particular command even though the same name
/// takes a value elsewhere.
pub fn command_booleans(command: &str) -> &'static [&'static str] {
    match command {
        "doctor" | "status" => &["json"],
        "methods" => &["list"],
        _ => &[],
    }
}

/// Whether this command can change state, and therefore needs `--confirm`.
///
/// The default is inverted on purpose: a method is treated as state-changing
/// unless its leading verb is on the read list. The other way round needs a
/// code change every time the service adds a verb, and a miss ships silently as
/// "the gate did not catch it". With this shape, a new `DeleteFoo` is gated
/// without anyone remembering to add it.
pub fn is_destructive_command(command: &str, args: &crate::cli::Args) -> bool {
    match command {
        // Publishing to the internet is not undoable from here.
        "webdev-deploy" => true,
        // Posting a prompt writes a session and spends credits. The prompt text
        // is explicit, so this asks once rather than on every call.
        "new" | "send" => true,
        "mfa" => {
            // Both directions change the account's login surface, so both ask.
            // `codes` rotates recovery codes, which invalidates printed copies.
            let sub = args.positional(0).unwrap_or("");
            matches!(
                sub,
                "disable"
                    | "enable"
                    | "passkey-delete"
                    | "passkey-start"
                    | "passkey-finish"
                    | "totp-start"
                    | "totp-finish"
                    | "codes"
            )
        }
        "phone" => {
            // Every phone subcommand sends a state-changing POST: `start` and
            // `reset` send an SMS, `verify` and `password` exchange a code or a
            // password for a session, `reset` sets a new password. The login
            // flow is not exempt, because "it is only logging in" is how a
            // forgotten `--confirm` becomes an accidental account action.
            matches!(
                args.positional(0).unwrap_or(""),
                "start" | "verify" | "password" | "reset"
            )
        }
        // `login` writes a credential: `--token` stores one directly, and the
        // interactive form posts to the phone flow and stores the token it
        // receives. Both are gated.
        "login" => true,
        "rpc" => state_changing_method(args.positional(0).unwrap_or("")),
        "raw" => state_changing_method(args.positional(0).unwrap_or("")),
        // `discover` POSTs method names the caller supplies. Today the server
        // rejects every mutation it can reach without a token, but "the server
        // will refuse" is not a gate: it is a coincidence of the current
        // deployment, and a probe for a POST route should say so.
        "discover" => true,
        _ => false,
    }
}

/// Leaders whose first word makes a method a read.
///
/// Matched as a prefix against the lowercased tail, not as an exact word: the
/// method name is CamelCase and the leader may be several words
/// (`AutocompleteAddress` → `autocompleteaddress`).
const READ_PREFIXES: &[&str] = &[
    "get",
    "list",
    "search",
    "page",
    "check",
    "query",
    "view",
    "read",
    // `UserInfo` is `User…` and the service has no `User` mutation.
    "user",
    // These two read a suggestion and hand back a consent URL; neither alters
    // the account until the caller acts on the result.
    "autocompleteaddress",
    "oauth2authorize",
];

/// Leaders that are reads despite not being in `READ_PREFIXES`.
///
/// `ActiveIMUser` returns the instant-messaging identity bound to this account;
/// the name starts with a verb that is not on the read list. It is the only
/// exception, and it takes no arguments that could carry a mutation.
const READ_EXCEPTIONS: &[&str] = &["activeimuser"];

/// Methods whose name starts with a read prefix but hands back a credential or
/// a write-capable URL.
///
/// A name-based gate cannot see this, so the list is spelled out. Minting an
/// upload URL or a help-centre token is a side effect even though the verb is
/// `Get`.
const CREDENTIAL_MINTERS: &[&str] = &[
    "getsessionfileuploadurl",
    "gethelpcentertoken",
    "geteditspacesitecode",
    "getgithubappinstallations",
    "getappinstallurl",
    "getappauthurl",
];

/// Whether this RPC method changes remote state.
pub fn state_changing_method(name: &str) -> bool {
    if !is_well_formed_method(name) {
        // A malformed path (`…#/Get`, `…?/Get`) could route to one method while
        // satisfying the check for another, so it is never treated as a read.
        return true;
    }
    let tail = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
    if CREDENTIAL_MINTERS.contains(&tail.as_str()) {
        // `Get…` that hands back a credential is not a read.
        return true;
    }
    if READ_PREFIXES.iter().any(|read| tail.starts_with(read)) {
        return false;
    }
    !READ_EXCEPTIONS.contains(&tail.as_str())
}

/// Whether the method path is shaped like `<package>.<Service>/<Method>`.
///
/// Exactly one `/`, no `#` and no `?`. A URL fragment or query would be ignored
/// by the transport's routing but not by this check, which is how
/// `…/DeletePasskey#/Get` could look like a read and still delete.
pub fn is_well_formed_method(name: &str) -> bool {
    if name.contains('#') || name.contains('?') {
        return false;
    }
    // Both `pkg.Service/Method` and `/pkg.Service/Method` are accepted, because
    // the help text and the MCP schema advertise both. Anything else (two
    // separators, a bare method name) is not a route this client understands.
    let trimmed = name.strip_prefix('/').unwrap_or(name);
    trimmed.matches('/').count() == 1
}
