//! Health checks that answer "why is this not working" without guessing.

use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub enum Status {
    Ok,
    Warn,
    Fail,
    Skip,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Warn => "warn",
            Status::Fail => "fail",
            Status::Skip => "skip",
        }
    }

    /// Whether this status makes the overall result a failure.
    fn is_failure(self) -> bool {
        matches!(self, Status::Fail)
    }
}

pub struct Check {
    pub name: &'static str,
    pub status: Status,
    pub detail: String,
}

impl Check {
    fn new(name: &'static str, status: Status, detail: impl Into<String>) -> Self {
        Self {
            name,
            status,
            detail: detail.into(),
        }
    }
}

/// Everything the doctor looked at.
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn failed(&self) -> bool {
        self.checks.iter().any(|check| check.status.is_failure())
    }

    pub fn to_json(&self, live: bool) -> Value {
        let checks: Vec<Value> = self
            .checks
            .iter()
            .map(|check| {
                json!({
                  "name": check.name,
                  "status": check.status.label(),
                  "detail": check.detail,
                })
            })
            .collect();
        let mut counts = json!({"ok": 0, "warn": 0, "fail": 0, "skip": 0});
        for check in &self.checks {
            let key = check.status.label();
            let next = counts[key].as_u64().unwrap_or(0) + 1;
            counts[key] = json!(next);
        }
        json!({
          "live": live,
          "failed": self.failed(),
          "counts": counts,
          "checks": checks,
        })
    }

    /// Human-readable rendering: one line per check, then a verdict.
    pub fn to_text(&self, live: bool) -> String {
        let mut out = String::new();
        for check in &self.checks {
            out.push_str(&format!(
                "  {:<6} {:<12} {}\n",
                check.status.label(),
                check.name,
                check.detail
            ));
        }
        let failed = self.checks.iter().filter(|c| c.status.is_failure()).count();
        let verdict = if failed == 0 {
            "all checks passed".to_string()
        } else {
            format!("{failed} check(s) failed")
        };
        out.push_str(&format!(
            "\n{verdict} ({} checks, live={live})\n",
            self.checks.len()
        ));
        out
    }
}

fn describe_state(paths: &crate::state::StatePaths) -> Check {
    let token = &paths.token;
    let bytes = paths.read_token().map(|s| s.len()).unwrap_or(0);
    let token_exists = bytes > 0;
    let mode = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::metadata(token)
                .map(|m| format!("{:04o}", m.permissions().mode() & 0o777))
                .unwrap_or_else(|_| "-".to_string())
        }
        #[cfg(not(unix))]
        {
            "-".to_string()
        }
    };
    let detail = if token_exists {
        format!("token at {} ({bytes} bytes, mode {mode})", token.display())
    } else {
        format!("no token file at {}", token.display())
    };
    let status = if token_exists {
        Status::Ok
    } else {
        Status::Warn
    };
    Check::new("state", status, detail)
}

fn describe_auth(has_token: bool, token_bytes: usize) -> Check {
    if has_token {
        Check::new(
            "auth",
            Status::Ok,
            format!("token stored ({token_bytes} bytes); value not shown"),
        )
    } else {
        Check::new("auth", Status::Fail, "no token; run `cue login`")
    }
}

/// Run the local checks, then the live ones when `live` is set.
pub fn run(live: bool) -> Report {
    let mut report = Report { checks: Vec::new() };

    // Resolve paths without creating anything: `doctor` must be able to report a
    let paths = match crate::state_paths() {
        Ok(paths) => Some(paths),
        Err(err) => {
            report.checks.push(Check::new("state", Status::Fail, err));
            None
        }
    };

    let (has_token, token_bytes) = match &paths {
        Some(paths) => {
            let bytes = paths.read_token().map(|s| s.len()).unwrap_or(0);
            report.checks.push(describe_state(paths));
            (bytes > 0, bytes)
        }
        None => (false, 0),
    };
    report.checks.push(describe_auth(has_token, token_bytes));

    let base = crate::commands::resolve_origin();

    let base_check = if base.starts_with("https://") || base.starts_with("http://") {
        Check::new("base", Status::Ok, base.clone())
    } else {
        Check::new(
            "base",
            Status::Fail,
            format!("{base} is not an http(s) URL"),
        )
    };
    report.checks.push(base_check);

    if !live {
        report.checks.push(Check::new(
            "gateway",
            Status::Skip,
            "not checked (pass --live)",
        ));
        report.checks.push(Check::new(
            "identity",
            Status::Skip,
            "not checked (pass --live)",
        ));
        report.checks.push(Check::new(
            "region",
            Status::Skip,
            "not checked (pass --live)",
        ));
        return report;
    }

    report.checks.push(
        match crate::client::call_json(
            &base,
            "/user.v1.UserPublicService/GetGlobalSettings",
            None,
            &json!({}),
        ) {
            Ok(value) => {
                let keys = value.as_object().map(|m| m.len()).unwrap_or(0);
                Check::new(
                    "gateway",
                    Status::Ok,
                    format!("public RPC ok ({keys} fields)"),
                )
            }
            Err(err) => Check::new(
                "gateway",
                Status::Fail,
                format!("{err}  (nothing else can work)"),
            ),
        },
    );

    if has_token {
        let token = crate::client::stored_token();
        report.checks.push(
            match crate::client::call_json(
                &base,
                "/user.v1.UserService/UserInfo",
                token.as_deref(),
                &json!({}),
            ) {
                Ok(value) => {
                    let fields = value.as_object().map(|m| m.len()).unwrap_or(0);
                    Check::new(
                        "identity",
                        Status::Ok,
                        format!("token accepted ({fields} fields); values not shown"),
                    )
                }
                Err(err) => {
                    if err.starts_with("HTTP 4") {
                        Check::new("identity", Status::Fail, format!("{err}; run `cue login`"))
                    } else {
                        Check::new(
                            "identity",
                            Status::Warn,
                            format!("service unavailable: {err}"),
                        )
                    }
                }
            },
        );
    } else {
        report
            .checks
            .push(Check::new("identity", Status::Skip, "no token to verify"));
    }

    report.checks.push(
        match crate::client::call_json(
            &base,
            "/user.v1.UserPublicService/CheckRegion",
            None,
            &json!({}),
        ) {
            Ok(value) => {
                let iso = value.get("iso").and_then(Value::as_str).unwrap_or("-");
                let code = value.get("code").and_then(Value::as_str).unwrap_or("-");
                Check::new("region", Status::Ok, format!("{iso} {code}"))
            }
            Err(err) => Check::new("region", Status::Fail, err),
        },
    );

    report
}

/// Status: what the CLI thinks its own state is, without changing anything.
pub fn status() -> Value {
    let (state_path, state_error) = match crate::state_paths().map(|p| p.dir) {
        Ok(dir) => (dir.display().to_string(), None),
        Err(err) => ("-".to_string(), Some(err)),
    };
    let token = crate::client::stored_token();
    let signed_in = token.is_some();
    let base = crate::commands::resolve_origin();

    let identity_check = match (&token, state_error.is_none()) {
        (Some(t), true) => match crate::client::call_json(
            &base,
            "/user.v1.UserService/UserInfo",
            Some(t.as_str()),
            &json!({}),
        ) {
            Ok(value) => {
                let fields = value.as_object().map(|m| m.len()).unwrap_or(0);
                json!({"ok": true, "fields": fields})
            }
            Err(err) => json!({"ok": false, "error": err}),
        },
        _ => json!({"ok": false, "error": "no token"}),
    };

    let mut out = json!({
      "state_path": state_path,
      "signed_in": signed_in,
      "base": base,
      "identity_check": identity_check,
    });
    if let Some(err) = state_error {
        out["state_error"] = json!(err);
    }
    out
}
