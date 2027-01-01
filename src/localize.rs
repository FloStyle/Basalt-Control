//! Translate launcher errors while leaving paths and external diagnostics intact.
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock};

static MESSAGES: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("messages-en.json")).expect("messages-en.json")
});
static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{[^}]*\}").unwrap());

struct Rule {
    pattern: Regex,
    output: &'static str,
    fields: Vec<&'static str>,
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    MESSAGES
        .iter()
        .filter(|(source, _)| source.contains('{'))
        .map(|(source, output)| {
            let mut pattern = String::from(r"(?s)\A");
            let mut fields = Vec::new();
            let mut cursor = 0;
            for field in FIELD.find_iter(source) {
                pattern.push_str(&regex::escape(&source[cursor..field.start()]));
                pattern.push_str(match field.as_str() {
                    // The upper bound directly precedes an optional "or zero".
                    "{min}" | "{max}" => r"([0-9]+)",
                    "{key}" | "{scope}" => r"([^\s:]+?)",
                    _ => "(.*?)",
                });
                fields.push(field.as_str());
                cursor = field.end();
            }
            pattern.push_str(&regex::escape(&source[cursor..]));
            pattern.push_str(r"\z");
            Rule {
                pattern: Regex::new(&pattern).expect("message pattern"),
                output,
                fields,
            }
        })
        .collect()
});

fn translate(text: &str, depth: u8) -> Option<String> {
    if depth == 0 {
        return None;
    }
    if let Some(message) = MESSAGES.get(text) {
        return Some(message.clone());
    }
    for rule in RULES.iter() {
        let Some(values) = rule.pattern.captures(text) else {
            continue;
        };
        let rendered = FIELD.replace_all(rule.output, |field: &regex::Captures<'_>| {
            let Some(index) = rule.fields.iter().position(|name| *name == &field[0]) else {
                return field[0].to_owned();
            };
            let value = &values[index + 1];
            match &field[0] {
                "{e}" => translate(value, depth - 1).unwrap_or_else(|| value.to_owned()),
                "{}" if value == " ou zéro" => MESSAGES[value].clone(),
                _ => value.to_owned(),
            }
        });
        return Some(rendered.into_owned());
    }
    // anyhow's alternate Display joins contexts with ": ". Match templates
    // first because several French messages contain the same delimiter.
    let (context, cause) = text.split_once(": ")?;
    let context = MESSAGES.get(context)?;
    let translated = translate(cause, depth - 1);
    Some(format!(
        "{context}: {}",
        translated.as_deref().unwrap_or(cause)
    ))
}

pub fn error(text: &str, en: bool) -> String {
    if en && let Some(message) = translate(text, 8) {
        return message;
    }
    text.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_handle_both_optional_suffixes() {
        for (fr, en) in [("", ""), (" ou zéro", " or zero")] {
            let msg = format!("pool doit être entre 256 et 32768{fr}.");
            assert_eq!(
                error(&msg, true),
                format!("pool must be between 256 and 32768{en}.")
            );
            assert_eq!(error(&msg, false), msg);
        }
    }

    #[test]
    fn nested_errors_preserve_external_data() {
        assert_eq!(
            error(
                "Impossible de lancer basalt.exe: Chargement refusé. Réponse HTTP 503",
                true
            ),
            "Could not start basalt.exe: Could not load the model. HTTP response 503"
        );
        let file = r"C:\models\$1-{key}.basalt";
        assert_eq!(
            error(&format!("Modèle absent ou en double\u{2009}: {file}"), true),
            format!("Missing or duplicate model ({file}).")
        );
        assert_eq!(error(file, true), file);
        assert_eq!(
            error("Impossible d’ouvrir la fenêtre d’export (0x1234).", true),
            "Could not open the export dialog (0x1234)."
        );
    }
}
