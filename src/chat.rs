//! Chat gateway frames over the Socket.IO `message` event.

use serde_json::{json, Map, Value};

// Wire keys are camelCase; the gateway answers an error to snake_case.
pub fn to_wire(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(camelize(k), to_wire(v));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(to_wire).collect()),
        other => other.clone(),
    }
}

/// Convert a snake_case key to camelCase, leaving already-camel keys untouched.
pub fn camelize(key: &str) -> String {
    if !key.contains('_') {
        return key.to_string();
    }
    let mut out = String::with_capacity(key.len());
    let mut upper_next = false;
    for ch in key.chars() {
        if ch == '_' {
            upper_next = true;
        } else if upper_next {
            out.push(ch.to_ascii_uppercase());
            upper_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Build the `user_message` frame for a text prompt.
#[allow(clippy::too_many_arguments)]
pub fn user_message(
    id: &str,
    session_id: &str,
    content: &str,
    task_mode: &str,
    message_type: &str,
    delivery_mode: &str,
    country_iso: Option<&str>,
    extra: Option<Value>,
) -> Value {
    let mut payload = json!({
        "type": "user_message",
        "id": id,
        "sessionId": session_id,
        "timestamp": timestamp_ms(),
        "messageType": message_type,
        "taskMode": task_mode,
        "content": content,
        "contents": [{ "type": "text", "value": content }],
        "attachments": [],
        "deliveryMode": delivery_mode,
    });
    if let Some(iso) = country_iso {
        payload["countryIsoCode"] = Value::from(iso);
    }
    // The web client always sends `extData`. Measured: a payload without it is
    payload["extData"] = json!({
        "mode": "standard",
        "executionTarget": { "kind": "sandbox" },
        "psBindings": [],
        "capabilities": { "enabledSkills": [] },
    });
    if let Some(Value::Object(extra_map)) = extra {
        if let Value::Object(base) = &mut payload {
            for (k, v) in extra_map {
                base.insert(k.clone(), v);
            }
        }
    }
    payload
}

/// Build the `join_session` frame.
pub fn join_session(session_id: &str, last_message_id: &str) -> Value {
    json!({
        "type": "join_session",
        "sessionId": session_id,
        "lastMessageId": last_message_id,
        "version": 2,
    })
}

/// Milliseconds since the Unix epoch.
pub fn timestamp_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// A 22-character identifier in the same shape the client generates
/// (`Date.now().toString(36).substring(3)` + random base36). It identifies the
pub fn message_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    // Measured: the server rejects ids that are not exactly 22 base62 characters
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);

    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut state = millis
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407)
        .wrapping_add(seq.wrapping_mul(0x9E3779B97F4A7C15));
    let mut out = String::with_capacity(22);
    for _ in 0..22 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        out.push(ALPHABET[(state >> 60) as usize & 0x3F] as char);
    }
    out
}
