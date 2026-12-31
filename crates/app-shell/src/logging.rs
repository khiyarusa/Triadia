use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Redact anything that looks like a bearer token or provider API key.
/// Applied to every log field by construction, including error strings.
pub fn redact(input: &str) -> String {
    let scrubbed = ir::security::redact_secrets(input);
    let input = scrubbed.as_str();
    let mut out = String::with_capacity(input.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        if token.is_empty() {
            return;
        }
        let lowered = token.to_ascii_lowercase();
        let looks_secret = lowered.starts_with("sk-")
            || lowered.starts_with("sk_")
            || lowered.starts_with("ghp_")
            || lowered.starts_with("github_pat_")
            || lowered.starts_with("aiza")
            || lowered.starts_with("xoxb-")
            || lowered.starts_with("bearer")
            || lowered.starts_with("akia")
            || lowered.starts_with("-----begin");
        if looks_secret {
            out.push_str("[redacted]");
        } else {
            out.push_str(token);
        }
        token.clear();
    };
    for ch in input.chars() {
        if ch.is_whitespace()
            || ch == '"'
            || ch == ','
            || ch == ';'
            || ch == '\''
            || ch == ')'
            || ch == '('
        {
            flush(&mut token, &mut out);
            out.push(ch);
        } else {
            token.push(ch);
        }
    }
    flush(&mut token, &mut out);
    out
}

/// Redact by field name as well as by value shape.
pub fn redact_field(name: &str, value: &str) -> String {
    let lowered = name.to_ascii_lowercase();
    if lowered.contains("key")
        || lowered.contains("token")
        || lowered.contains("secret")
        || lowered.contains("authorization")
        || lowered.contains("password")
    {
        "[redacted]".to_string()
    } else {
        redact(value)
    }
}

pub fn redact_json(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) => serde_json::Value::String(redact(s)),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(redact_json).collect())
        }
        serde_json::Value::Object(map) => {
            let mut next = serde_json::Map::new();
            for (k, v) in map {
                let lowered = k.to_ascii_lowercase();
                if lowered.contains("key")
                    || lowered.contains("token")
                    || lowered.contains("secret")
                    || lowered.contains("authorization")
                    || lowered.contains("password")
                {
                    next.insert(k.clone(), serde_json::Value::String("[redacted]".into()));
                } else {
                    next.insert(k.clone(), redact_json(v));
                }
            }
            serde_json::Value::Object(next)
        }
        other => other.clone(),
    }
}

#[derive(Clone)]
struct SharedFile(Arc<Mutex<fs::File>>);

impl Write for SharedFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut file = self
            .0
            .lock()
            .map_err(|_| io::Error::other("log lock poisoned"))?;
        file.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut file = self
            .0
            .lock()
            .map_err(|_| io::Error::other("log lock poisoned"))?;
        file.flush()
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SharedFile {
    type Writer = SharedFile;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Initialise structured JSON logging to `<data>/logs/app.log`.
pub fn init_logging(log_path: PathBuf) {
    if let Some(parent) = log_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let file = OpenOptions::new().create(true).append(true).open(&log_path);
    if let Ok(file) = file {
        let shared = SharedFile(Arc::new(Mutex::new(file)));
        let _ = tracing_subscriber::fmt()
            .json()
            .flatten_event(false)
            .with_current_span(false)
            .with_span_list(false)
            .with_ansi(false)
            .with_writer(shared)
            .try_init();
    }
    tracing::info!(event = "app.start", path = %redact(&log_path.display().to_string()), "shell started");
}

/// Emit a structured event with every string field redacted.
pub fn log_event(level: &str, event: &str, fields: &[(&str, &str)]) {
    let mut map = serde_json::Map::new();
    for (k, v) in fields {
        map.insert(
            (*k).to_string(),
            serde_json::Value::String(redact_field(k, v)),
        );
    }
    let payload = serde_json::Value::Object(map).to_string();
    match level {
        "error" => tracing::error!(event = %event, fields = %payload, "{}", event),
        "warn" => tracing::warn!(event = %event, fields = %payload, "{}", event),
        "debug" => tracing::debug!(event = %event, fields = %payload, "{}", event),
        _ => tracing::info!(event = %event, fields = %payload, "{}", event),
    }
}

/// Last `limit` log lines, newest last.
pub fn read_tail(log_path: &std::path::Path, limit: usize) -> Vec<String> {
    let Ok(text) = fs::read_to_string(log_path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(limit);
    lines[start..].iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_and_secret_named_fields() {
        assert_eq!(redact("use sk-abc123 to login"), "use [redacted] to login");
        assert_eq!(
            redact("Authorization: Bearer ghp_secret"),
            "Authorization: [redacted] [redacted]"
        );
        assert_eq!(redact_field("api_key", "hello"), "[redacted]");
        let json = serde_json::json!({"name": "ok", "token": "abc", "nested": {"apiKey": "x"}});
        let red = redact_json(&json);
        assert_eq!(red["token"], "[redacted]");
        assert_eq!(red["nested"]["apiKey"], "[redacted]");
        assert_eq!(red["name"], "ok");
    }
}
