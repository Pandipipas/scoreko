use serde_json::Value;

pub fn json_str(payload: &Value, key: &str) -> String {
    let Some(obj) = payload.as_object() else {
        return String::new();
    };
    let Some(val) = obj.get(key) else {
        return String::new();
    };
    match val {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => other.to_string().trim().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extracts_json_strings_safely() {
        let payload = json!({
            "slug": "  evo-2026  ",
            "id": 42,
            "empty": null
        });
        assert_eq!(json_str(&payload, "slug"), "evo-2026");
        assert_eq!(json_str(&payload, "id"), "42");
        assert_eq!(json_str(&payload, "empty"), "");
        assert_eq!(json_str(&payload, "missing"), "");
    }
}
