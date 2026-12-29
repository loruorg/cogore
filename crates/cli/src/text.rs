use crate::Result;
use serde_json::Value;

pub fn validate_translation(source: &Value, translated: &Value, path: &str) -> Result<()> {
    if cogore_llm::content_translation::same_structure(source, translated) {
        Ok(())
    } else {
        Err(format!("{path}: translated keys, arrays, fixed values, placeholders, or punctuation do not match English").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placeholders_keys_and_array_lengths_are_preserved() {
        let source = serde_json::json!({"hint":"Keep p99 under {p99} ms.","hints":["a","b","c"]});
        let translated = serde_json::json!({"hint":"p99 doit rester sous {p99} ms.","hints":["un","deux","trois"]});
        validate_translation(&source, &translated, "fr").unwrap();
        let wrong = serde_json::json!({"hint":"p99 doit rester sous {latency} ms.","hints":["un","deux","trois"]});
        assert!(validate_translation(&source, &wrong, "fr").is_err());
        assert!(validate_translation(&source, &serde_json::json!({"hint":"{p99}"}), "fr").is_err());
    }
}
