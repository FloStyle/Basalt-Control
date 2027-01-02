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

fn multiple(key: &str) -> bool {
    matches!(
        key,
        "allowed-host" | "cors-origin" | "image-dir" | "image-url-host"
    )
}
fn list(v: &Value) -> impl Iterator<Item = &str> {
    v.as_str().unwrap_or_default().split(';').map(str::trim)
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
            if multiple(key) {
                for part in list(value) {
                    ensure!(
                        !part.is_empty() && !part.starts_with("--"),
                        "Liste invalide pour {key}."
                    );
                    if key == "image-dir" {
                        ensure!(
                            Path::new(part).is_absolute(),
                            "{key} demande un chemin absolu."
                        );
                    }
                }
            }
            if key == "totals-file" && !matches!(value.as_str(), Some("off" | "none")) {
                ensure!(
                    Path::new(value.as_str().unwrap_or_default()).is_absolute(),
                    "{key} demande un chemin absolu."
                );
            }
            if let Some(list) = rule["choices"].as_array() {
                ensure!(list.contains(value), "Valeur inconnue pour {scope}.{key}.");
            }
            if matches!(
                key.as_str(),
                "expert-profile"
                    | "expert-profile-save"
                    | "draft-log"
                    | "trace-dir"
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

fn profile_path(pattern: &str, file: &str) -> String {
    let stem = Path::new(file)
        .file_stem()
        .and_then(|v| v.to_str())
        .unwrap_or_default();
    pattern.replace("{model}", stem)
}
pub fn validate_outputs(s: &Value) -> Result<()> {
    let extra = &s["extra"];
    let engine = &extra["engine"];
    let server = &extra["server"];
    if let Some(span) = engine["trace-ring"].as_f64() {
        ensure!(
            span > 0. && span <= 60.,
            "La durée des traces doit être supérieure à 0 et au plus de 60 secondes."
        );
    }
    if let Some(ms) = engine["trace-gap-ms"].as_f64() {
        ensure!(
            ms > 0. && (engine["trace-ring"].is_number() || server["debug"] == true),
            "Le seuil de trace doit être positif et le tampon de trace activé."
        );
    }
    if let Some(value) = engine["gap-warnings"].as_str() {
        ensure!(
            value == "all" || value.parse::<f64>().is_ok_and(|v| v.is_finite() && v > 0.),
            "Indiquez un seuil positif ou all pour les avertissements."
        );
    }
    let save = string(engine, "expert-profile-save");
    if let Some(minutes) = engine["expert-profile-save-every"].as_f64() {
        ensure!(
            !save.is_empty() && minutes >= 0.,
            "Indiquez un fichier de placement et un intervalle positif ou nul."
        );
    }
    let files = s["models"].as_array().context("Modèles manquants")?;
    for file in files.iter().filter_map(Value::as_str) {
        let target = &s["modelOverrides"][file]["settings"];
        let path = target["expert-profile-save"].as_str().unwrap_or(save);
        if let Some(n) = target["expert-profile-save-every"].as_f64() {
            ensure!(
                n >= 0. && !path.is_empty(),
                "Indiquez un fichier de placement et un intervalle positif ou nul."
            );
        }
    }
    validate_destinations(s)
}

// Inspect the configuration after guided overrides and {model} expansion, or
// after native key normalization. Both launch paths run from the install folder.
pub fn validate_destinations(s: &Value) -> Result<()> {
    let cfg = absolute_config(s)?;
    let engine = &cfg["engine"];
    let server = &cfg["server"];
    let models = cfg["models"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut paths = Vec::new();
    for section in std::iter::once(engine).chain(models) {
        for key in [
            "draft-log",
            "dump-residual",
            "dump-routing",
            "dump-mixed",
            "dump-final-r",
            "ppl-out",
            "diag-gpu-trace",
            "diag-logits",
            "shared-expert-arena",
        ] {
            if let Some(path) = section[key].as_str() {
                paths.push(path);
            }
        }
    }
    // Independent packs need distinct placement files. Adapter variants share
    // their base engine and therefore do not create an additional writer.
    let shared = engine["expert-profile-save"].as_str();
    let mut packs = models
        .iter()
        .filter(|row| row.get("model").is_some())
        .peekable();
    if packs.peek().is_none() {
        paths.extend(shared);
    }
    for pack in packs {
        paths.extend(pack["expert-profile-save"].as_str().or(shared));
    }
    if let Some(dest) = server["totals-file"].as_str()
        && !dest.is_empty()
        && !dest.eq_ignore_ascii_case("off")
        && !dest.eq_ignore_ascii_case("none")
    {
        paths.push(dest);
    }
    if paths.is_empty() {
        return Ok(());
    }
    let mut reserved = std::collections::HashSet::new();
    let dir = root(s);
    for file in [
        settings_file(),
        settings_file().with_file_name("settings.json"),
        settings_file().with_file_name("settings-ud.json"),
        settings_file().with_file_name("language.txt"),
        settings_file().with_file_name("last-run.json"),
        dir.join(settings::CONFIG),
        dir.join("server-control.log"),
        dir.join("bin/basalt.exe"),
    ] {
        reserved.insert(export_config::normalized(&file)?);
        let mut backup = file.into_os_string();
        backup.push(".bak-basalt-control");
        reserved.insert(export_config::normalized(Path::new(&backup))?);
    }
    let mut protect = |input: &str| -> Result<()> {
        if !input.is_empty() {
            reserved.insert(export_config::normalized(&dir.join(input))?);
        }
        Ok(())
    };
    protect(string(s, "apiKeyFile"))?;
    protect(string(s, "controlVectorFile"))?;
    protect(string(server, "tokenizer"))?;
    protect(string(server, "script"))?;
    for section in std::iter::once(engine).chain(models) {
        for key in [
            "model",
            "expert-profile",
            "chat-template-file",
            "vision-exe",
            "draft-vocab",
            "loop",
            "lptune-file",
            "tokens-file",
            "ppl-base",
            "diag-gpu-ref",
            "spec-oracle",
            "image",
            "ablate",
        ] {
            protect(string(section, key))?;
        }
        let adapters = &section["adapter"];
        for entry in adapters
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(adapters))
        {
            protect(entry.as_str().unwrap_or_else(|| string(entry, "file")))?;
        }
    }
    for output in paths {
        let p = dir.join(output);
        // Drive-relative paths and NTFS alternate streams must not bypass
        // canonical comparisons. Windows strips trailing dots and spaces.
        ensure!(
            !output.trim().is_empty()
                && !output.ends_with(['.', ' '])
                && p.is_absolute()
                && !p.components().any(|c| matches!(c, std::path::Component::Normal(name) if name.to_string_lossy().contains(':')))
                && !p.is_dir()
                && !p.is_symlink()
                && !matches!(
                    p.extension()
                        .and_then(|x| x.to_str())
                        .unwrap_or_default()
                        .to_ascii_lowercase()
                        .as_str(),
                    "basalt" | "exe" | "dll" | "gguf" | "safetensors"
                )
                && reserved.insert(export_config::normalized(&p)?),
            "Chemin de sortie réservé, dupliqué ou invalide."
        );
    }
    Ok(())
}

pub fn expand_profiles(s: &Value, cfg: &mut Value) {
    let shared = string(&s["extra"]["engine"], "expert-profile-save");
    if shared.contains("{model}") {
        cfg["engine"]
            .as_object_mut()
            .unwrap()
            .remove("expert-profile-save");
    }
    for (entry, file) in cfg["models"].as_array_mut().into_iter().flatten().zip(
        s["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str),
    ) {
        let p = entry["expert-profile-save"].as_str().unwrap_or(shared);
        if p.contains("{model}") {
            entry["expert-profile-save"] = json!(profile_path(p, file));
        }
    }
}

pub fn apply(s: &Value, config: &mut Value) {
    // The launcher owns the model, API port and common controls.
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
                config[scope][key] = if key == "expert-cache"
                    && let Some(count) = v.as_str().and_then(|n| n.parse::<u64>().ok())
                {
                    json!(count)
                } else if multiple(key) {
                    json!(list(v).collect::<Vec<_>>())
                } else {
                    v.clone()
                }
            }
        }
    }
}

pub fn absolute_config(s: &Value) -> Result<Value> {
    if upstream::active(s) {
        return Ok(upstream::resolve(
            upstream::parse(string(s, "upstreamJson"))?,
            root(s),
        ));
    }
    let mut config = settings::config(s);
    for model in config["models"].as_array_mut().context("Aucun modèle")? {
        if model.get("model").is_none() {
            continue;
        }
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
    fn diagnostics_are_opt_in() {
        let mut s = settings::defaults();
        for p in settings::merge(&s).as_array().unwrap() {
            s["models"] = json!([p["modelFile"]]);
            s["extra"] = p.get("extra").cloned().unwrap_or_else(empty);
            let config = settings::config(&s);
            assert_eq!(config["server"]["host"], "127.0.0.1");
            for rule in RULES.iter().filter(|r| r["category"] == "diagnostics") {
                let key = string(rule, "key");
                for section in [&config["engine"], &config["server"], &config["models"][0]] {
                    // Explicitly turning off persistent counters is also safe.
                    assert!(
                        section.get(key).is_none()
                            || (key == "totals-file" && section[key] == "off"),
                        "{key}"
                    );
                }
            }
        }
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
        let original = settings::merge(&s)[0].clone();
        let mut custom = original.clone();
        custom["name"] = json!("Essai");
        custom["action"] = json!("save");
        custom["extra"] = s["extra"].clone();
        settings::edit_preset(&mut s, &custom).unwrap();
        assert_eq!(
            settings::merge(&s).as_array().unwrap().last().unwrap()["extra"],
            s["extra"]
        );
        assert_eq!(settings::merge(&s)[0]["extra"], original["extra"]);
    }
    #[test]
    fn protected_and_invalid_fields_rejected() {
        for value in [
            json!({"server":{"host":"--invalid"}}),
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
        let mut tuned = s.clone();
        let dir = root(&s);
        tuned["extra"] = json!({"engine":{"trace-ring":10,"decode-timing":true,"expert-profile-save":dir.join("placement-test.json"),"expert-profile-save-every":10},"server":{"web-port":8091,"allowed-host":"localhost;127.0.0.1","cors-origin":"http://localhost:3000"},"model":{}});
        let file = dir.join("models/qwen4-35b-a3b-cvec-nht.gguf");
        if file.is_file() {
            tuned["modelOverrides"] = json!({"Qwen4-35B-A3B-NVFP4.basalt":{"alias":"main","variants":[{"alias":"variant","adapters":[{"file":file,"scale":1,"layers":[1,39],"mode":"project"}]}]}});
        }
        check(&tuned).unwrap();
        let native = absolute_config(&tuned).unwrap();
        tuned["upstreamJson"] = json!(format!("// config\n{native:#}"));
        assert_eq!(absolute_config(&tuned).unwrap(), native);
        check(&tuned).unwrap();
        s["extra"]["model"]["max-running"] = json!("invalid");
        let err = check(&s).unwrap_err().to_string();
        assert!(err.contains("max-running"), "{err}");
    }
}
