use super::*;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

const CATALOG: &str = include_str!("catalog.json");
static RULES: LazyLock<Vec<Value>> =
    LazyLock::new(|| serde_json::from_str(CATALOG).expect("catalog.json"));

pub fn empty() -> Value {
    json!({"engine":{}, "model":{}, "server":{}})
}

pub fn validate(extra: &Value) -> Result<()> {
    for (scope, fields) in extra.as_object().context("Options avancées invalides.")? {
        ensure!(
            matches!(scope.as_str(), "model" | "server" | "engine"),
            "Groupe de réglages inconnu : {scope}"
        );
        for (key, value) in fields.as_object().context("Groupe de réglages invalide.")? {
            let rule = RULES
                .iter()
                .find(|r| r["scope"] == *scope && r["key"] == *key)
                .with_context(|| format!("Réglage non disponible : {scope}.{key}"))?;
            let ok = match string(rule, "type") {
                "string" => value.as_str().is_some_and(|s| {
                    !s.trim().is_empty()
                        && !s.contains(['\0', '\r', '\n'])
                        && !s.trim_start().starts_with("--")
                }),
                "boolean" => value.is_boolean(),
                "integer" => value.is_i64() || value.is_u64(),
                "number" => value.is_number(),
                "json" => value.is_boolean() || value.is_number(),
                _ => false,
            };
            ensure!(ok, "Format invalide pour {scope}.{key}.");
            if let Some(list) = rule["choices"].as_array() {
                ensure!(list.contains(value), "Valeur inconnue pour {scope}.{key}.");
            }
            if matches!(
                key.as_str(),
                "expert-profile"
                    | "chat-template-file"
                    | "kv-disk"
                    | "conversation-cache-dir"
                    | "loop"
                    | "draft-vocab"
                    | "lptune-file"
            ) {
                let path = Path::new(value.as_str().context("Chemin attendu")?);
                ensure!(path.is_absolute(), "{key} demande un chemin absolu.");
            }
        }
    }
    Ok(())
}

pub fn apply(s: &Value, config: &mut Value) {
    // The launcher owns the model, security boundary, port and common controls.
    // Only copy options from the serve catalog, never arbitrary user-supplied keys.
    let extra = &s["extra"];
    for rule in RULES.iter() {
        let key = string(rule, "key");
        let scope = string(rule, "scope");
        if let Some(v) = extra[scope].get(key) {
            if scope == "model" {
                for entry in config["models"].as_array_mut().into_iter().flatten() {
                    entry[key] = v.clone();
                }
            } else {
                config[scope][key] = v.clone()
            }
        }
    }
}

pub fn absolute_config(s: &Value) -> Result<Value> {
    let mut config = settings::config(s);
    for model in config["models"].as_array_mut().context("Aucun modèle")? {
        let path = root(s).join(string(model, "model"));
        model["model"] = json!(path.to_string_lossy().replace('\\', "/"));
    }
    Ok(config)
}

struct TemporaryConfig(PathBuf);
impl Drop for TemporaryConfig {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn check_file(dir: &Path, config: &Value) -> Result<()> {
    let path = env::temp_dir().join(format!(
        "basalt-ctrl-{}-{}.json",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let mut file = fs::File::create_new(&path)
        .context("Impossible de créer le fichier de vérification temporaire.")?;
    let tmp = TemporaryConfig(path);
    file.write_all(&serde_json::to_vec(config)?)?;
    drop(file);
    let output = Command::new(dir.join("bin\\basalt.exe"))
        .current_dir(dir)
        .args(["config", "check"])
        .arg(&tmp.0)
        .arg("--json")
        .env("PYTHONUTF8", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .output()
        .context("Impossible de vérifier la configuration avec Basalt.")?;
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
    if !output.status.success() || report["ok"] != true {
        let errors = report["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| {
                e["message"]
                    .as_str()
                    .map(|message| match e["path"].as_str() {
                        Some(path) => format!("{path} — {message}"),
                        None => message.to_string(),
                    })
            })
            .take(3)
            .collect::<Vec<_>>()
            .join(" · ");
        let details = if errors.is_empty() {
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(480)
                .collect()
        } else {
            errors
        };
        bail!(
            "Vérification Basalt impossible ou configuration refusée. {}",
            details.trim()
        );
    }
    Ok(())
}

pub fn check(s: &Value) -> Result<()> {
    settings::validate(s)?;
    check_file(root(s), &absolute_config(s)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_unique_keys() {
        let mut keys = std::collections::BTreeSet::new();
        for r in RULES.iter() {
            assert!(keys.insert(string(r, "key")));
            assert!(!string(r, "help").is_empty());
        }
        assert!(keys.len() > 100);
    }
    #[test]
    fn scopes_are_kept_separate() {
        let mut s = settings::defaults();
        s["models"] = json!(["Qwen4-35B-A3B-NVFP4.basalt", "other.basalt"]);
        s["extra"] = json!({"model":{"temperature":0.2,"fit-max-tokens":false},"server":{"max-queue":12},"engine":{"mtp-window":8192}});
        validate(&s["extra"]).unwrap();
        let c = settings::config(&s);
        assert_eq!(c["engine"]["mtp-window"], 8192);
        assert_eq!(c["server"]["max-queue"], 12);
        for m in c["models"].as_array().unwrap() {
            assert_eq!(m["temperature"], 0.2);
            assert_eq!(m["fit-max-tokens"], false);
        }
        assert!(c["server"]["temperature"].is_null());
        let mut custom = settings::merge(&s)[0].clone();
        custom["name"] = json!("Essai");
        custom["action"] = json!("save");
        custom["extra"] = s["extra"].clone();
        settings::edit_preset(&mut s, &custom).unwrap();
        assert_eq!(
            settings::merge(&s).as_array().unwrap().last().unwrap()["extra"],
            s["extra"]
        );
        assert_eq!(settings::merge(&s)[0]["extra"], empty());
    }
    #[test]
    fn protected_and_invalid_fields_rejected() {
        for value in [
            json!({"server":{"host":"0.0.0.0"}}),
            json!({"model":{"vision-exe":"other.exe"}}),
            json!({"engine":{"kv":"int8"}}),
            json!({"server":{"temperature":1}}),
            json!({"model":{"seed":2.5}}),
            json!({"model":{"reasoning-effort":"missing"}}),
            json!({"engine":{"kv-disk":"relative"}}),
            json!({"engine":{"route-tail-skip":[]}}),
        ] {
            assert!(validate(&value).is_err(), "{value}");
        }
    }
    #[test]
    #[ignore = "Requires a local Basalt installation and model. Checks configuration without starting the server."]
    fn installed_config_check() {
        let mut s = settings::defaults();
        s["models"] = json!(["Qwen4-35B-A3B-NVFP4.basalt"]);
        s["extra"] = json!({"model":{"temperature":0.2,"fit-max-tokens":false},"server":{"max-queue":12},"engine":{"mtp-window":8192}});
        check(&s).unwrap();
        s["extra"]["model"]["max-running"] = json!("invalid");
        let err = check(&s).unwrap_err().to_string();
        assert!(err.contains("max-running"), "{err}");
    }
}
