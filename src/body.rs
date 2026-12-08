//! Build the request body for `rpc` / `raw` from the caller's arguments.

use crate::cli::parse_scalar;
use serde_json::Value;

/// Read a JSON body from `--set`, `--json`, or `--json-file`.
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
pub fn is_destructive_command(command: &str, args: &crate::cli::Args) -> bool {
    match command {
        "webdev-deploy" => true,
        "new" | "send" => true,
        "mfa" => {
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
            matches!(
                args.positional(0).unwrap_or(""),
                "start" | "verify" | "password" | "reset"
            )
        }
        "login" => true,
        "rpc" => state_changing_method(args.positional(0).unwrap_or("")),
        "raw" => state_changing_method(args.positional(0).unwrap_or("")),
        "discover" => true,
        _ => false,
    }
}

/// Leaders whose first word makes a method a read.
const READ_PREFIXES: &[&str] = &[
    "get",
    "list",
    "search",
    "page",
    "check",
    "query",
    "view",
    "read",
    "user",
    "autocompleteaddress",
    "oauth2authorize",
];

/// Leaders that are reads despite not being in `READ_PREFIXES`.
const READ_EXCEPTIONS: &[&str] = &["activeimuser"];

/// Methods whose name starts with a read prefix but hands back a credential or
/// a write-capable URL.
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
        return true;
    }
    let tail = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
    if CREDENTIAL_MINTERS.contains(&tail.as_str()) {
        return true;
    }
    if READ_PREFIXES.iter().any(|read| tail.starts_with(read)) {
        return false;
    }
    !READ_EXCEPTIONS.contains(&tail.as_str())
}

/// Whether the method path is shaped like `<package>.<Service>/<Method>`.
pub fn is_well_formed_method(name: &str) -> bool {
    if name.contains('#') || name.contains('?') {
        return false;
    }
    let trimmed = name.strip_prefix('/').unwrap_or(name);
    trimmed.matches('/').count() == 1
}
