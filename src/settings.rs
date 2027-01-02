use super::*;
use std::collections::HashSet;
const OFFICIAL: &str = "Qwen4-35B-A3B-NVFP4.basalt";
const NANO: &str = "Mistral-5-Nano-Preview-MXFP4.basalt";
const QUICK_MODELS: [&str; 5] = [OFFICIAL, OFFICIAL, NANO, OFFICIAL, NANO];
pub const QUICK_COUNT: usize = QUICK_MODELS.len();
pub const CONFIG: &str = "basalt-control-config.json";
const KEYS: [&str; 10] = [
    "extra",
    "maxContext",
    "kv",
    "spec",
    "vision",
    "residentExperts",
    "residentBudgetGib",
    "checkpointPoolMib",
    "conversationCacheMib",
    "vramReserveMib",
];
pub fn defaults() -> Value {
    let install_dir = env::var_os("BASALT_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let exe = env::current_exe().ok()?;
            let dir = exe.parent()?;
            dir.join("bin/basalt.exe").is_file().then(|| dir.to_owned())
        })
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Basalt-Ada")
        });
    json!({"extra":advanced::empty(),"upstreamJson":"","modelOverrides":{},"installDir":install_dir,"models":[],"port":8082,"maxContext":102400,"kv":"int8","spec":8,"drafter":"auto","vision":"dynamic","residentExperts":true,"residentBudgetGib":0,"checkpointPoolMib":0,"conversationCacheMib":0,"vramReserveMib":0,"useControlVector":false,"controlVectorFile":"","apiKeyFile":"","presets":[]})
}
pub fn available(root: &Path) -> Vec<String> {
    let mut list = fs::read_dir(root.join("models"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|x| x.path().is_file())
        .filter_map(|x| x.file_name().into_string().ok())
        .filter(|n| n.to_lowercase().ends_with(".basalt"))
        .collect::<Vec<_>>();
    list.sort();
    list
}
fn legacy(s: &mut Value) {
    match s["kv"].as_str() {
        Some("q4_0") => s["kv"] = json!("k8v4"),
        _ => (),
    }
}
// Publish a complete file without replacing settings created by a concurrent launch.
pub fn initialize() -> Result<()> {
    use std::{io::Write, os::windows::ffi::OsStrExt};
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;
    let path = settings_file();
    if path.try_exists()? {
        return Ok(());
    }
    let bytes = serde_json::to_vec_pretty(&read()?)?;
    fs::create_dir_all(path.parent().context("Dossier manquant")?)?;
    // Older installations without a language file defaulted to French.
    if !path.with_file_name("settings.json").try_exists()? {
        match fs::File::create_new(path.with_file_name("language.txt")) {
            Ok(mut language) => language.write_all(b"en")?,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = (|| -> Result<()> {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let (from, to) = (wide(&tmp), wide(&path));
        // Both UTF-16 buffers are NUL-terminated and live through the call.
        if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(error.into());
            }
        }
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    result
}

fn select_first_profile(s: &mut Value, files: &[String]) {
    let ps = merge(s);
    if let Some(p) = ps
        .as_array()
        .unwrap()
        .iter()
        .find(|p| files.iter().any(|file| p["modelFile"] == file.as_str()))
    {
        profile(s, p);
    }
}

pub fn read() -> Result<Value> {
    let mut s = defaults();
    let mut path = settings_file();
    if !path.try_exists()? {
        path.set_file_name("settings.json");
    }
    let first = !path.try_exists()?;
    if !first {
        let text = fs::read_to_string(path)?;
        let saved: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .context("Le fichier de réglages est invalide")?;
        ensure!(saved.is_object(), "Réglages invalides.");
        for (k, v) in s.as_object_mut().unwrap() {
            if !saved[k].is_null() {
                *v = saved[k].clone()
            }
        }
        if saved["useControlVector"].is_null() {
            s["useControlVector"] = json!(!string(&s, "controlVectorFile").is_empty())
        }
        if saved["models"].is_null() && saved["model"].is_string() {
            s["models"] = json!([saved["model"]])
        }
    }
    legacy(&mut s);
    if first {
        let files = available(root(&s));
        select_first_profile(&mut s, &files);
    }
    if let Some(ps) = s["presets"].as_array_mut() {
        ps.retain(|p| p["name"].is_string() && (p["builtin"] != true || p["customized"] == true));
        for p in ps {
            legacy(p)
        }
    } else {
        s["presets"] = json!([])
    }
    if s["models"].as_array().is_none_or(Vec::is_empty) {
        s["models"] = json!(available(root(&s)).into_iter().take(1).collect::<Vec<_>>())
    }
    Ok(s)
}
pub fn validate_options(s: &Value) -> Result<()> {
    if let Some(extra) = s.get("extra") {
        advanced::validate(extra)?;
    }
    for (key, min, max, zero) in [
        ("spec", 0, 16, false),
        ("maxContext", 4096, 1048576, false),
        ("conversationCacheMib", 0, 262144, false),
        ("checkpointPoolMib", 256, 32768, true),
        ("vramReserveMib", 256, 8192, true),
    ] {
        ensure!(
            s[key]
                .as_u64()
                .is_some_and(|n| (min..=max).contains(&n) || (zero && n == 0)),
            "{key} doit être entre {min} et {max}{}.",
            if zero { " ou zéro" } else { "" }
        );
    }
    ensure!(
        s["residentBudgetGib"]
            .as_f64()
            .is_some_and(|n| (0.0..=256.).contains(&n)),
        "Mémoire résidente entre 0 et 256 Gio."
    );
    ensure!(
        s["residentExperts"].is_boolean(),
        "Sélection des experts invalide."
    );
    ensure!(
        matches!(
            string(s, "kv"),
            "int8" | "k8v5" | "k8v4" | "nvfp4" | "fp16" | "fp8" | "zha" | "f32"
        ),
        "Cache KV invalide."
    );
    ensure!(
        matches!(string(s, "vision"), "off" | "dynamic" | "cpu")
            || string(s, "vision").parse::<u16>().is_ok(),
        "Mode vision invalide."
    );
    Ok(())
}
pub fn validate(s: &Value) -> Result<()> {
    let dir = root(s);
    ensure!(
        dir.is_absolute() && dir.join("bin\\basalt.exe").is_file(),
        "Sélectionne le dossier Basalt-Ada contenant bin\\basalt.exe."
    );
    ensure!(
        s["port"]
            .as_u64()
            .is_some_and(|n| (1024..=65535).contains(&n)),
        "Port entre 1024 et 65535."
    );
    if upstream::active(s) {
        upstream::validate(s)?;
        let key = string(s, "apiKeyFile");
        ensure!(
            key.is_empty() || (Path::new(key).is_absolute() && Path::new(key).is_file()),
            "Fichier de clé API introuvable."
        );
        return Ok(());
    }
    let names = s["models"].as_array().context("Modèles manquants")?;
    ensure!(!names.is_empty(), "Sélectionne au moins un modèle.");
    let mut unique = HashSet::new();
    let files = available(dir);
    for f in names {
        let file = f.as_str().unwrap_or_default();
        ensure!(
            files.iter().any(|a| a == file) && unique.insert(file.to_lowercase()),
            "Modèle absent ou en double : {file}"
        );
    }
    validate_options(s)?;
    network::validate(s)?;
    advanced::validate_outputs(s)?;
    adapters::validate(s)?;
    ensure!(
        matches!(string(s, "drafter"), "auto" | "mtp" | "dflash2" | "dmtp"),
        "Choix du modèle de brouillon invalide."
    );
    ensure!(
        s["useControlVector"].is_boolean(),
        "Vecteur de contrôle invalide."
    );
    let vec = string(s, "controlVectorFile");
    let key = string(s, "apiKeyFile");
    if s["useControlVector"] == true
        && names.iter().filter_map(Value::as_str).any(|file| {
            let o = &s["modelOverrides"][file];
            file.to_lowercase().starts_with("qwen4-35b-a3b")
                && o["plain"] != true
                && o["adapters"].as_array().is_none_or(Vec::is_empty)
        })
    {
        ensure!(
            s["kv"] != "k8v4",
            "K8V4 est incompatible avec le vecteur de contrôle. Choisis K8V5 ou NVFP4."
        );
        ensure!(
            Path::new(vec).is_absolute()
                && Path::new(vec).is_file()
                && vec.to_lowercase().ends_with(".gguf")
                && !vec.contains(','),
            "Choisis un fichier GGUF valide, sans virgule dans le chemin."
        );
    }
    ensure!(
        key.is_empty() || (Path::new(key).is_absolute() && Path::new(key).is_file()),
        "Fichier de clé API introuvable."
    );
    Ok(())
}
pub fn is_nano(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    lower.starts_with("mistral-5-nano-") || lower.starts_with("nemochonk-nano-")
}
pub fn preset_drafter(p: &Value) -> &'static str {
    if is_nano(string(p, "modelFile")) {
        "auto"
    } else {
        "mtp"
    }
}
pub fn config(s: &Value) -> Value {
    if upstream::active(s) {
        return upstream::parse(string(s, "upstreamJson")).unwrap_or(Value::Null);
    }
    let mut engine = json!({});
    if s["residentExperts"] == true {
        // Mistral 5 manages residency automatically and accepts the RAM budget alone.
        if !s["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(is_nano)
        {
            engine["resident-experts"] = json!(true);
        }
        if s["residentBudgetGib"].as_f64().unwrap_or_default() > 0.0 {
            engine["resident-budget-gib"] = s["residentBudgetGib"].clone()
        }
    }
    for (k, flag) in [
        ("checkpointPoolMib", "checkpoint-pool-mib"),
        ("conversationCacheMib", "conversation-cache-disk-mib"),
        ("vramReserveMib", "vram-reserve-mib"),
    ] {
        if k == "conversationCacheMib" || s[k].as_u64().unwrap_or_default() > 0 {
            engine[flag] = s[k].clone()
        }
    }
    let models=s["models"].as_array().unwrap().iter().map(|name|{
        let file=name.as_str().unwrap();
        let mut m=json!({"model":format!("models/{file}"),"alias":file.strip_suffix(".basalt").unwrap_or(file),"max-context":s["maxContext"],"kv":s["kv"],"vision":s["vision"],"spec":s["spec"],"fit-max-tokens":true});
        if let Ok(index)=string(s,"vision").parse::<u16>(){m["vision"]=json!(index);}
        if file.to_lowercase().starts_with("qwen4-35b-a3b"){
            if s["drafter"]!="auto"{m["drafter"]=s["drafter"].clone()}
            if s["useControlVector"]==true{m["adapter"]=json!({"file":s["controlVectorFile"],"scale":1,"layers":[1,39],"mode":"project"})}
        }
        m
    }).collect::<Vec<_>>();
    let mut result = json!({"version":2,"models":models,"engine":engine,"server":{"host":"127.0.0.1","port":s["port"]}});
    advanced::apply(s, &mut result);
    adapters::apply(s, &mut result);
    advanced::expand_profiles(s, &mut result);
    result
}
pub fn merge(s: &Value) -> Value {
    let mut presets = vec![];
    for (name, ctx) in [
        ("Basalt officiel 512K · NVFP4 xhigh", 524288),
        ("Basalt officiel 256K · NVFP4 xhigh", 262144),
    ] {
        presets.push(json!({
            "name": name,
            "builtin": true,
            "maxContext": ctx,
            "kv": "nvfp4",
            "vision": "off",
            "spec": 8,
            "residentExperts": true,
            "residentBudgetGib": 12,
            "vramReserveMib": 384,
            "checkpointPoolMib": 1024,
            "conversationCacheMib": 0,
            "useControlVector": false,
            "extra": {
                "model": {"reasoning-effort": "xhigh"},
                "engine": {},
                "server": {"totals-file": "off"}
            }
        }));
    }
    presets.push(json!({
        "name": "NemoChonk Nano 256K · E2 FP8",
        "builtin": true,
        "maxContext": 262144,
        "kv": "fp8",
        "useControlVector": false,
        "vision": "off",
        "spec": 1,
        "residentExperts": true,
        "residentBudgetGib": 16,
        "vramReserveMib": 384,
        "checkpointPoolMib": 0,
        "conversationCacheMib": 0,
        "extra": {
            "model": {"reasoning-effort": "low"},
            "engine": {"expert-cache": "1120", "prompt-cache-root": 128},
            "server": {"totals-file": "off"}
        }
    }));
    // Derive vision from the stock 256K configurations before applying user
    // customizations. Existing names stay in the user's list on collision.
    let text_count = presets.len();
    for (index, name) in [
        (1, "Qwen 4 35B · Vision 256K · NVFP4 xhigh"),
        (2, "NemoChonk Nano · Vision 256K · E2 FP8"),
    ] {
        let mut vision = presets[index].clone();
        vision["name"] = json!(name);
        vision["vision"] = json!("dynamic");
        presets.push(vision);
    }
    for custom in s["presets"].as_array().into_iter().flatten() {
        let mut p = custom.clone();
        let d = defaults();
        for k in KEYS {
            if p[k].is_null() {
                p[k] = d[k].clone()
            }
        }
        if let Some(base) = presets[..text_count]
            .iter_mut()
            .find(|x| string(x, "name").to_lowercase() == string(&p, "name").to_lowercase())
        {
            p["name"] = base["name"].clone();
            if p["useControlVector"].is_null() {
                p["useControlVector"] = base["useControlVector"].clone();
            }
            p["builtin"] = json!(true);
            p["customized"] = json!(true);
            *base = p;
        } else {
            presets.push(p)
        }
    }
    for (p, file) in presets.iter_mut().zip(QUICK_MODELS) {
        p["modelFile"] = json!(file);
    }
    json!(presets)
}
pub fn has_overrides(s: &Value) -> bool {
    s["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|file| {
            s["modelOverrides"][file]
                .as_object()
                .is_some_and(|o| o.keys().any(|key| key != "alias"))
        })
}
pub fn profile(s: &mut Value, p: &Value) {
    for k in KEYS {
        s[k] = p[k].clone();
    }
    if let Some(model) = p["modelFile"].as_str() {
        s["models"] = json!([model]);
        s["drafter"] = json!(preset_drafter(p));
    }
    // Neither quick profile family uses the Qwen4 NHT vector. Keep its path for later.
    if let Some(enabled) = p["useControlVector"].as_bool() {
        s["useControlVector"] = json!(enabled);
    }
}
pub fn matches_profile(s: &Value, p: &Value) -> bool {
    !upstream::active(s)
        && !has_overrides(s)
        && KEYS.iter().all(|k| p[*k] == s[*k])
        && (p["useControlVector"].is_null() || s["useControlVector"] == p["useControlVector"])
        && (p["modelFile"].is_null()
            || (s["drafter"] == preset_drafter(p)
                && s["models"].as_array().is_some_and(|models| {
                    models.as_slice() == std::slice::from_ref(&p["modelFile"])
                })))
}
pub fn apply_presets(s: &mut Value) {
    let ps = merge(s);
    s["activePreset"] = ps
        .as_array()
        .unwrap()
        .iter()
        .find(|p| matches_profile(s, p))
        .map(|p| p["name"].clone())
        .unwrap_or_default();
    s["presets"] = ps;
}
pub fn with_draft(saved: &Value, body: &Value) -> Result<Value> {
    ensure!(body.is_object(), "Réglages manquants.");
    let mut s = saved.clone();
    for (key, value) in s.as_object_mut().context("Réglages invalides")? {
        if key != "presets"
            && let Some(v) = body.get(key)
        {
            ensure!(!v.is_null(), "Valeur manquante pour {key}.");
            *value = v.clone();
        }
    }
    Ok(s)
}
pub fn edit_preset(s: &mut Value, b: &Value) -> Result<()> {
    let name = string(b, "name").trim();
    ensure!(
        (1..=40).contains(&name.chars().count()),
        "Le nom doit contenir 1 à 40 caractères."
    );
    let list = s["presets"].as_array_mut().unwrap();
    let len = list.len();
    list.retain(|p| string(p, "name").to_lowercase() != name.to_lowercase());
    match string(b, "action") {
        "save" => {
            validate_options(b)?;
            let mut p = json!({"name":name});
            for k in KEYS {
                p[k] = b[k].clone()
            }
            if p["extra"].is_null() {
                p["extra"] = advanced::empty();
            }
            list.push(p)
        }
        "delete" => ensure!(
            len != list.len(),
            "Ce profil intégré ne peut pas être supprimé."
        ),
        _ => bail!("Action de profil inconnue."),
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_profiles() {
        let mut s = defaults();
        s["drafter"] = json!("mtp");
        for (i, p) in merge(&s).as_array().unwrap().iter().enumerate() {
            let file = if matches!(i, 2 | 4) { NANO } else { OFFICIAL };
            assert_eq!(p["modelFile"], file);
            profile(&mut s, p);
            let mut view = s.clone();
            apply_presets(&mut view);
            assert_eq!(view["activePreset"], p["name"]);
            assert_eq!(config(&s)["models"][0]["model"], format!("models/{file}"));
        }
    }
    #[test]
    fn vision_256k_exports_and_switches_back_to_text() {
        let mut s = defaults();
        let ps = merge(&s);
        for (text, vision) in [(1, 3), (2, 4)] {
            profile(&mut s, &ps[text]);
            let original = config(&s);
            let mut expected = original.clone();
            expected["models"][0]["vision"] = json!("dynamic");
            profile(&mut s, &ps[vision]);
            validate_options(&s).unwrap();
            assert_eq!(s["maxContext"], 262144);
            assert!(matches_profile(&s, &ps[vision]));
            assert!(!matches_profile(&s, &ps[text]));
            assert_eq!(config(&s), expected);
            profile(&mut s, &ps[text]);
            assert_eq!(original, config(&s));
        }
        s["modelOverrides"][NANO] = json!({"alias":"my-nano"});
        profile(&mut s, &ps[4]);
        assert_eq!(config(&s)["models"][0]["alias"], "my-nano");
    }
    #[test]
    fn vision_presets_preserve_personal_profiles() {
        let mut s = defaults();
        let ps = merge(&s);
        let mut custom = ps[1].clone();
        custom["maxContext"] = json!(65536);
        custom["name"] = ps[3]["name"].clone();
        custom["action"] = json!("save");
        edit_preset(&mut s, &custom).unwrap();
        custom["name"] = ps[2]["name"].clone();
        edit_preset(&mut s, &custom).unwrap();
        let merged = merge(&s);
        assert_eq!(merged[3], ps[3]);
        assert_eq!(merged[4], ps[4]);
        assert_eq!(merged[2]["maxContext"], 65536);
        assert_eq!(merged[QUICK_COUNT]["name"], ps[3]["name"]);
        assert_eq!(merged[QUICK_COUNT]["maxContext"], 65536);
        assert_eq!(merged[QUICK_COUNT]["vision"], "off");
    }
    #[test]
    fn official_xhigh_projection() {
        let mut s = defaults();
        let ps = merge(&s);
        for (i, ctx) in [524288, 262144].into_iter().enumerate() {
            let p = &ps[i];
            s["useControlVector"] = json!(true);
            s["controlVectorFile"] = json!("local.gguf");
            profile(&mut s, p);
            validate_options(&s).unwrap();
            assert!(matches_profile(&s, p));
            assert_eq!(s["controlVectorFile"], "local.gguf");
            let cfg = config(&s);
            assert_eq!(
                cfg["models"],
                json!([{
                    "model": format!("models/{OFFICIAL}"),
                    "alias":"Qwen4-35B-A3B-NVFP4", "max-context": ctx, "kv":"nvfp4",
                    "drafter":"mtp", "spec":8, "vision":"off", "fit-max-tokens":true,
                    "reasoning-effort":"xhigh"
                }])
            );
            assert_eq!(
                cfg["engine"],
                json!({
                    "resident-experts":true, "resident-budget-gib":12,
                    "vram-reserve-mib":384, "checkpoint-pool-mib":1024,
                    "conversation-cache-disk-mib":0
                })
            );
            assert_eq!(cfg["server"]["totals-file"], "off");
            s["useControlVector"] = json!(true);
            assert!(!matches_profile(&s, p));
        }
    }
    #[test]
    fn first_start_prefers_official_then_nano() {
        let mut s = defaults();
        let ps = merge(&s);
        assert_eq!(ps.as_array().unwrap().len(), QUICK_COUNT);
        select_first_profile(&mut s, &[]);
        assert!(s["models"].as_array().unwrap().is_empty());
        select_first_profile(&mut s, &[NANO.into()]);
        assert!(matches_profile(&s, &ps[2]));
        select_first_profile(&mut s, &[NANO.into(), OFFICIAL.into()]);
        assert!(matches_profile(&s, &ps[0]));
    }
    #[test]
    fn switch_profiles_without_carrying_over_settings() {
        let mut s = defaults();
        let ps = merge(&s);
        profile(&mut s, &ps[0]);
        s["useControlVector"] = json!(true);
        profile(&mut s, &ps[2]);
        assert_eq!(s["useControlVector"], false);
        assert_eq!(s["extra"]["model"]["reasoning-effort"], "low");
        assert_eq!(s["checkpointPoolMib"], 0);
        profile(&mut s, &ps[1]);
        assert_eq!(s["extra"]["engine"], json!({}));
        assert_eq!(s["extra"]["model"]["reasoning-effort"], "xhigh");
        assert_eq!(s["drafter"], "mtp");
    }
    #[test]
    fn existing_nano_profile_merges_and_resets_to_e2() {
        let mut s = defaults();
        let mut previous = merge(&s)[2].clone();
        previous.as_object_mut().unwrap().remove("builtin");
        previous["name"] = json!("NemoChonk Nano 256K · E2 FP8");
        previous["residentBudgetGib"] = json!(12);
        s["presets"] = json!([previous]);
        let merged = merge(&s);
        assert_eq!(merged.as_array().unwrap().len(), QUICK_COUNT);
        assert_eq!(merged[0]["modelFile"], OFFICIAL);
        assert_eq!(merged[2]["modelFile"], NANO);
        assert_eq!(merged[2]["residentBudgetGib"], 12);
        assert_eq!(merged[2]["customized"], true);
        edit_preset(&mut s, &json!({"action":"delete","name":previous["name"]})).unwrap();
        assert_eq!(merge(&s)[2]["residentBudgetGib"], 16);
    }
    #[test]
    fn settings_projection() {
        let mut s = defaults();
        s["models"] = json!(["Qwen4-35B-A3B.basalt", "other.basalt"]);
        s["useControlVector"] = json!(true);
        s["controlVectorFile"] = json!("C:/m.gguf");
        s["drafter"] = json!("mtp");
        let cfg = config(&s);
        assert_eq!(
            cfg["models"][0]["adapter"],
            json!({"file":"C:/m.gguf","scale":1,"layers":[1,39],"mode":"project"})
        );
        assert_eq!(cfg["models"][0]["alias"], "Qwen4-35B-A3B");
        assert!(cfg["models"][1]["adapter"].is_null());
        assert_eq!(cfg["server"]["host"], "127.0.0.1");
        assert!(!cfg.to_string().contains("control-vector"));
    }
    #[test]
    fn presets_keep_customizations() {
        let mut s = defaults();
        let mut p = merge(&s)[0].clone();
        p["action"] = json!("save");
        p["spec"] = json!(5);
        edit_preset(&mut s, &p).unwrap();
        assert_eq!(merge(&s)[0]["spec"], 5);
        p["action"] = json!("delete");
        edit_preset(&mut s, &p).unwrap();
        assert_eq!(merge(&s)[0]["spec"], 8);
        assert!(edit_preset(&mut s, &p).is_err());
    }
    #[test]
    fn bad_options_rejected() {
        let mut s = defaults();
        assert!(validate_options(&s).is_ok());
        s["spec"] = json!(-1);
        assert!(validate_options(&s).is_err());
        s["spec"] = json!(8);
        s["checkpointPoolMib"] = json!(128);
        assert!(validate_options(&s).is_err());
    }
}
