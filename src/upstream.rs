//! Native Basalt v2 JSON. The engine is the authority for flag names and types.
use super::*;

pub fn active(s: &Value) -> bool {
    !string(s, "upstreamJson").is_empty()
}

pub fn parse(text: &str) -> Result<Value> {
    // Match serve/util/config_json.py without treating URLs as comments.
    let mut bytes = text.trim_start_matches('\u{feff}').as_bytes().to_vec();
    let mut quoted = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if quoted => i += 1,
            b'"' => quoted = !quoted,
            b'/' if !quoted && bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    bytes[i] = b' ';
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let mut value: Value = serde_json::from_slice(&bytes)?;
    ensure!(value.is_object(), "Configuration JSON invalide.");
    reject_credentials(&value)?;
    for group in ["server", "engine"] {
        if let Some(section) = value.get_mut(group) {
            normalize(section)?;
        }
    }
    if let Some(entries) = value.get_mut("models").and_then(Value::as_array_mut) {
        for model in entries {
            normalize(model)?;
        }
    }
    Ok(value)
}
fn reject_credentials(v: &Value) -> Result<()> {
    match v {
        Value::Object(map) => {
            for (k, v) in map {
                let key = k.trim().to_ascii_lowercase().replace(['-', '_'], "");
                ensure!(
                    !key.starts_with("apikey"),
                    "La clé API doit rester dans un fichier séparé."
                );
                reject_credentials(v)?;
            }
        }
        Value::Array(values) => {
            for v in values {
                reject_credentials(v)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn normalize(section: &mut Value) -> Result<()> {
    if let Some(map) = section.as_object_mut() {
        for (k, v) in std::mem::take(map) {
            let name = k.trim().to_ascii_lowercase().replace('_', "-");
            let name = name.strip_prefix("--").unwrap_or(&name);

            ensure!(
                map.insert(name.to_string(), v).is_none(),
                "Option JSON en double."
            );
        }
    }
    Ok(())
}
fn path_value(base: &Path, v: &mut Value) {
    match v {
        Value::Array(values) => {
            for x in values {
                path_value(base, x)
            }
        }
        Value::Object(o) => {
            if let Some(file) = o.get_mut("file") {
                path_value(base, file)
            }
        }
        Value::String(raw)
            if !raw.is_empty() && !raw.starts_with('~') && !Path::new(raw).is_absolute() =>
        {
            *raw = base.join(&*raw).to_string_lossy().replace('\\', "/");
        }
        _ => {}
    }
}
pub fn resolve(mut config: Value, base: &Path) -> Value {
    // These are the config-relative flags in data/flags.toml. Other engine
    // paths are relative to Basalt's working directory, not the config file.
    for entry in ["server", "engine"] {
        for key in ["image-dir", "tokenizer", "chat-template-file"] {
            if let Some(v) = config.get_mut(entry).and_then(|o| o.get_mut(key)) {
                path_value(base, v);
            }
        }
    }
    for model in config
        .get_mut("models")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        for key in ["model", "adapter", "chat-template-file"] {
            if let Some(v) = model.get_mut(key) {
                path_value(base, v);
            }
        }
    }
    config
}
pub fn import(path: &Path) -> Result<String> {
    let data = fs::read_to_string(path)?;
    let v = parse(&data)?;
    Ok(serde_json::to_string_pretty(&resolve(
        v,
        path.parent().context("Dossier manquant")?,
    ))?)
}
pub fn effective(s: &Value) -> Result<Value> {
    let raw = parse(string(s, "upstreamJson"))?;
    let mut local = settings::defaults();
    local["installDir"] = s["installDir"].clone();
    local["apiKeyFile"] = s["apiKeyFile"].clone();
    local["port"] = json!(8080);
    for group in ["server", "engine"] {
        if let Some(v) = raw.get(group) {
            ensure!(v.is_object(), "Configuration JSON invalide.");
            local["extra"][group] = v.clone();
        }
    }
    let srv = &mut local["extra"]["server"];
    for field in ["port", "web-port"] {
        if let Some(n) = srv
            .get(field)
            .and_then(Value::as_str)
            .and_then(|v| v.parse::<u16>().ok())
        {
            srv[field] = json!(n);
        }
    }
    if let Some(port) = srv.get("port") {
        let port = port.clone();
        local["port"] = port;
    }
    local["models"] = json!(
        raw["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["model"].as_str())
            .collect::<Vec<_>>()
    );
    Ok(local)
}
pub fn validate(s: &Value) -> Result<()> {
    let data = effective(s)?;
    network::validate(&data)?;
    network::endpoint(&data, false)?;
    advanced::validate_destinations(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_modes_protect_settings_and_runtime_files() {
        let mut s = settings::defaults();
        s["installDir"] = json!(env::temp_dir());
        s["models"] = json!(["base.basalt"]);
        s["extra"]["engine"]["draft-log"] = json!(settings_file());
        assert!(advanced::validate_outputs(&s).is_err());
        s["upstreamJson"] = json!(advanced::absolute_config(&s).unwrap().to_string());
        assert!(validate(&s).is_err());
        s["apiKeyFile"] = json!(env::temp_dir().join("key.txt"));
        s["upstreamJson"] = json!(r#"{"engine":{"draft-log":"key.txt"}}"#);
        assert!(advanced::validate_destinations(&s).is_err());
        s["apiKeyFile"] = json!("");
        for doc in [
            json!({"engine":{"--draft_log":"./SERVER-CONTROL.LOG"}}),
            json!({"engine":{"draft-log":"key.txt:stream"}}),
            json!({"server":{"totals-file":settings::CONFIG}}),
            json!({"models":[{"model":"a.basalt","expert-profile-save":"./server-control.log.bak-basalt-control"}]}),
            json!({"models":[{"model":"a.basalt","adapter":{"file":"weights.dat"},"draft-log":"weights.dat"}]}),
            json!({"models":[{"model":"a.basalt"},{"model":"b.basalt"}],"engine":{"expert-profile-save":"shared.json"}}),
            json!({"models":[{"model":"a.basalt","draft-log":"./shared.log"}],"server":{"totals-file":"shared.log"}}),
        ] {
            s["upstreamJson"] = json!(doc.to_string());
            let err = validate(&s).unwrap_err();
            assert!(err.to_string().contains("Chemin de sortie"), "{doc}: {err}");
        }
        let safe = json!({"models":[{"model":"a.basalt","alias":"a"},{"base":"a","alias":"variant"}],
                           "engine":{"expert-profile-save":"placement.json","draft-log":"debug.log"},
                           "server":{"totals-file":"off"}});
        s["upstreamJson"] = json!(safe.to_string());
        validate(&s).unwrap();
    }
    #[test]
    fn comments_and_variants() {
        let v=parse(r#"{"server":{"cors_origin":"https://example.test"}, // remark
 "models":[{"model":"models/base.basalt","alias":"base"},{"base":"base","alias":"alt","adapter":[{"file":"v.gguf"}]}]}"#).unwrap();
        let c = resolve(v, Path::new("C:/App"));
        assert_eq!(c["server"]["cors-origin"], "https://example.test");
        assert_eq!(c["models"][1]["adapter"][0]["file"], "C:/App/v.gguf");
        assert!(c["models"][1].get("model").is_none());
        assert!(parse(r#"{"server":{"--api_key":"secret"}}"#).is_err());
    }
    #[test]
    #[ignore = "Requires the Basalt source schema in BASALT_HOME. Does not start the engine."]
    fn schema_round_trip() {
        let home = PathBuf::from(env::var_os("BASALT_HOME").unwrap());
        let schema: Value = serde_json::from_slice(
            &fs::read(home.join("docs/configuration/basalt_config.schema.json")).unwrap(),
        )
        .unwrap();
        let mut cfg = json!({"version":2,"models":[{}],"server":{},"engine":{}});
        let mut count = 0;
        for (path, props) in [
            ("/server", &schema["properties"]["server"]["properties"]),
            ("/models/0", &schema["$defs"]["modelSettings"]["properties"]),
            ("/engine", &schema["$defs"]["engineFlags"]["properties"]),
        ] {
            for key in props.as_object().unwrap().keys() {
                // Numeric sentinels verify transport independently of engine type checks.
                count += 1;
                cfg.pointer_mut(path).unwrap()[key] = json!(count);
            }
        }
        assert_eq!(count, 229);
        let mut s = settings::defaults();
        s["upstreamJson"] = json!(cfg.to_string());
        assert_eq!(advanced::absolute_config(&s).unwrap(), cfg);
    }
    #[test]
    fn omitted_groups_stay_absent() {
        let v = json!({"version":2,"models":[]});
        assert_eq!(
            resolve(parse(&v.to_string()).unwrap(), Path::new("C:/App")),
            v
        );
    }
    #[test]
    fn upstream_defaults_and_paths() {
        let mut s = settings::defaults();
        s["upstreamJson"] = json!(
            r#"{"models":[{"model":"m.basalt","max-context":12345}],"engine":{"image-pad-id":42}}"#
        );
        assert_eq!(effective(&s).unwrap()["port"], 8080);
        assert_eq!(settings::config(&s)["engine"]["image-pad-id"], 42);
        assert_eq!(settings::config(&s)["models"][0]["max-context"], 12345);
    }
}
