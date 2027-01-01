//! Model-local settings and adapters. Only allowlisted fields reach the engine.
use crate::{
    advanced,
    desktop::{tile, title},
    fields::{KV_FORMATS, extended_kv, kv_options},
};
use anyhow::{Result, ensure};
use egui::{ComboBox, DragValue, TextEdit, Ui};
use serde_json::{Value as V, json};
use std::{collections::HashSet, path::Path, sync::LazyLock};

fn tr<'a>(en: bool, a: &'a str, b: &'a str) -> &'a str {
    if en { a } else { b }
}
fn string(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn remove(v: &mut V, k: &str) {
    if let Some(obj) = v.as_object_mut() {
        obj.remove(k);
    }
}
fn stem(file: &str) -> &str {
    file.get(..file.len().saturating_sub(7)).unwrap_or(file)
}
fn alias<'a>(o: &'a V, fallback: &'a str) -> &'a str {
    let name = string(&o["alias"]).trim();
    if name.is_empty() { fallback } else { name }
}
const LOCAL: &[&str] = &["max-context", "kv", "drafter", "spec", "vision"];
const EXPERTS: &[&str] = &[
    "expert-profile",
    "expert-profile-save",
    "expert-profile-save-every",
];
const SAMPLING: &[&str] = &[
    "temperature",
    "top-p",
    "top-k",
    "min-p",
    "presence-penalty",
    "frequency-penalty",
    "repetition-penalty",
    "penalty-last-n",
    "seed",
    "reasoning-effort",
    "reasoning-budget-tokens",
    "reasoning-wrap-up",
    "thinking-loop-tokens",
    "thinking-max-codeblocks",
    "answer-room",
    "fit-max-tokens",
];
static CATALOG: LazyLock<Vec<V>> =
    LazyLock::new(|| serde_json::from_str(include_str!("catalog.json")).unwrap());
static HELP: LazyLock<[V; 2]> = LazyLock::new(|| {
    [
        serde_json::from_str(include_str!("aide.json")).unwrap(),
        serde_json::from_str(include_str!("english.json")).unwrap(),
    ]
});
fn rule(k: &str) -> Option<&'static V> {
    CATALOG.iter().find(|r| {
        r["key"] == k && (r["scope"] == "model" || (r["scope"] == "engine" && EXPERTS.contains(&k)))
    })
}
fn allowed(key: &str, child: bool) -> bool {
    if child {
        SAMPLING.contains(&key) && rule(key).is_some()
    } else {
        LOCAL.contains(&key) || rule(key).is_some()
    }
}
fn validate_file(item: &V, en: bool) -> Result<()> {
    let path = string(&item["file"]);
    let file = Path::new(path);
    let ext = file
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let vector = item.get("mode").is_some();
    let supported = if vector {
        file.is_file() && ext == "gguf"
    } else {
        (file.is_file()
            && (ext == "gguf"
                || (ext == "safetensors" && file.with_file_name("adapter_config.json").is_file())))
            || (file.is_dir()
                && file.join("adapter_model.safetensors").is_file()
                && file.join("adapter_config.json").is_file())
    };
    ensure!(
        file.is_absolute() && supported && !path.contains([',', '\n', '\r', '\0']),
        "{} {path}",
        tr(
            en,
            "Select an existing GGUF, PEFT directory or safetensors adapter with its config. Use an absolute path without commas.",
            "Choisissez un GGUF, un dossier PEFT ou un adaptateur safetensors avec sa configuration. Utilisez un chemin absolu sans virgule."
        )
    );
    ensure!(
        item.as_object().is_some_and(|o| o.keys().all(|k| matches!(
            k.as_str(),
            "file" | "scale" | "layers" | "mode" | "decode-only"
        ))),
        "{}",
        tr(en, "Unknown adapter field.", "Champ d’adaptateur inconnu.")
    );
    ensure!(
        item.get("scale")
            .is_none_or(|v| v.as_f64().is_some_and(|x| x.is_finite() && x != 0.)),
        "{}",
        tr(
            en,
            "Adapter scale must be nonzero.",
            "Le coefficient de l’adaptateur doit être non nul."
        )
    );
    if let Some(l) = item.get("layers") {
        ensure!(
            list(l).len() == 2 && matches!((l[0].as_u64(),l[1].as_u64()),(Some(a),Some(b)) if a<=b),
            "{}",
            tr(
                en,
                "Layers must be a nonnegative, ordered pair.",
                "Les indices de couches doivent être positifs ou nuls et ordonnés."
            )
        );
    }
    ensure!(
        !vector || matches!(string(&item["mode"]), "add" | "project"),
        "{}",
        tr(en, "Invalid vector mode.", "Mode de vecteur invalide.")
    );
    ensure!(
        item.get("decode-only")
            .is_none_or(|v| vector && v.is_boolean()),
        "{}",
        tr(
            en,
            "Decode-only is reserved for control vectors.",
            "Le décodage seul est réservé aux vecteurs de contrôle."
        )
    );
    Ok(())
}
fn validate_entry(o: &V, child: bool, en: bool) -> Result<()> {
    ensure!(
        o.as_object().is_some_and(|obj| obj.keys().all(|k| matches!(
            k.as_str(),
            "alias" | "settings" | "adapters"
        ) || (!child
            && matches!(k.as_str(), "variants" | "plain"))))
            && o.get("alias").is_none_or(V::is_string)
            && o.get("settings").is_none_or(V::is_object)
            && o.get("plain").is_none_or(V::is_boolean)
            && o.get("adapters").is_none_or(V::is_array)
            && o.get("variants").is_none_or(V::is_array),
        "{}",
        tr(
            en,
            "Invalid model override.",
            "Réglage individuel de modèle invalide."
        )
    );
    let files = list(&o["adapters"]);
    ensure!(
        !child || !files.is_empty(),
        "{}",
        tr(
            en,
            "Each named variant needs an adapter.",
            "Chaque variante nommée nécessite un adaptateur."
        )
    );
    for f in files {
        validate_file(f, en)?;
        ensure!(
            (f["decode-only"] == true) == (files[0]["decode-only"] == true),
            "{}",
            tr(
                en,
                "Decode-only must match across the same group of adapters.",
                "Le décodage seul doit être identique pour tout le groupe d’adaptateurs."
            )
        );
    }
    let mut extra = advanced::empty();
    for (k, v) in o["settings"].as_object().into_iter().flatten() {
        let key = k.as_str();
        let ok = allowed(key, child)
            && match key {
                "max-context" => v.as_u64().is_some_and(|n| (4096..=1048576).contains(&n)),
                "vision" => {
                    matches!(string(v), "off" | "cpu" | "dynamic")
                        || v.as_u64().is_some_and(|n| u16::try_from(n).is_ok())
                }
                "drafter" => matches!(string(v), "auto" | "mtp" | "dflash2" | "dmtp"),
                "spec" => v.as_u64().is_some_and(|n| n <= 32),
                "kv" => KV_FORMATS.contains(&string(v)),
                _ => {
                    let scope = if EXPERTS.contains(&key) {
                        "engine"
                    } else {
                        "model"
                    };
                    extra[scope][k] = v.clone();
                    true
                }
            };
        ensure!(
            ok,
            "{} {key}",
            tr(
                en,
                "Invalid model override for",
                "Réglage individuel invalide pour"
            )
        );
    }
    if extra != advanced::empty() {
        advanced::validate(&extra)?;
    }
    Ok(())
}
pub fn validate(s: &V) -> Result<()> {
    let overrides = &s["modelOverrides"];
    if overrides.is_null() || overrides.as_object().is_some_and(|m| m.is_empty()) {
        return Ok(());
    }
    let en = crate::app::english();
    ensure!(
        overrides.is_object(),
        "{}",
        tr(
            en,
            "Invalid model settings.",
            "Réglages de modèle invalides."
        )
    );
    let mut names = HashSet::new();
    for file in list(&s["models"]).iter().filter_map(V::as_str) {
        let o = &overrides[file];
        if !o.is_null() {
            validate_entry(o, false, en)?;
        }
        let key = alias(o, stem(file));
        for n in std::iter::once(key).chain(list(&o["variants"]).iter().map(|x| alias(x, ""))) {
            ensure!(
                !n.is_empty() && !n.chars().any(char::is_control) && names.insert(n),
                "{} {n}",
                tr(
                    en,
                    "Each API name must be unique and nonempty.",
                    "Chaque nom d’API doit être unique et non vide."
                )
            );
        }
        let kv = o["settings"].get("kv").unwrap_or(&s["kv"]);
        let gpu = o["settings"]
            .get("gpu-mode")
            .unwrap_or(&s["extra"]["model"]["gpu-mode"]);
        if !list(&o["adapters"]).is_empty() || !list(&o["variants"]).is_empty() {
            ensure!(
                kv != "k8v4"
                    && gpu != "tensor"
                    && !(kv == "fp16" && !s["extra"]["engine"]["kv-resident"].is_null()),
                "{}",
                tr(
                    en,
                    "Adapters cannot use K8V4, tensor mode or FP16 with kv-resident.",
                    "Adaptateurs incompatibles avec K8V4, le mode tensor ou FP16 avec kv-resident."
                )
            );
        }
        for variant in list(&o["variants"]) {
            validate_entry(variant, true, en)?;
        }
    }
    Ok(())
}

fn write_entry(m: &mut V, o: &V, child: bool) {
    if !list(&o["adapters"]).is_empty() {
        m["adapter"] = o["adapters"].clone();
    } else if o["plain"] == true {
        remove(m, "adapter");
    }
    for (k, v) in o["settings"].as_object().into_iter().flatten() {
        if !allowed(k, child) {
            continue;
        }
        if k == "drafter" && v == "auto" {
            remove(m, k)
        } else {
            m[k] = v.clone();
        }
    }
}
pub fn apply(s: &V, config: &mut V) {
    let Some(rows) = config["models"].as_array_mut() else {
        return;
    };
    let mut variants = Vec::new();
    for (file, m) in list(&s["models"]).iter().zip(rows.iter_mut()) {
        let o = &s["modelOverrides"][string(file)];
        if !o.is_object() {
            continue;
        }
        let base = alias(o, stem(string(file)));
        m["alias"] = json!(base);
        write_entry(m, o, false);
        for v in list(&o["variants"]) {
            let mut item = json!({"base":base,"alias":alias(v,"")});
            write_entry(&mut item, v, true);
            variants.push(item);
        }
    }
    rows.extend(variants);
}
fn help(key: &str, en: bool) -> (&str, &str) {
    match key {
        "max-context" => (
            tr(en, "Context window", "Fenêtre de contexte"),
            tr(
                en,
                "Maximum tokens in this model's input and reply. Respect the pack’s limit.",
                "Nombre maximal de tokens pour l’entrée et la réponse de ce modèle. Respectez la limite du fichier.",
            ),
        ),
        "kv" => (
            tr(en, "KV cache", "Cache KV"),
            tr(
                en,
                "KV format for this model only. K8V4 is incompatible with adapters.",
                "Format KV propre à ce modèle. K8V4 est incompatible avec les adaptateurs.",
            ),
        ),
        "vision" => (
            "Vision",
            tr(
                en,
                "Off, CPU, dynamic encoding or the index of the GPU running the image encoder.",
                "Vision désactivée, CPU, encodage dynamique ou indice du GPU dédié aux images.",
            ),
        ),
        "spec" => (
            tr(en, "Draft tokens", "Jetons proposés"),
            tr(
                en,
                "Speculation window. Zero disables drafting. Set only values supported by the pack.",
                "Taille de la fenêtre spéculative. Zéro désactive la prédiction. Respectez les limites du modèle.",
            ),
        ),
        "drafter" => (
            tr(en, "Drafter", "Prédicteur"),
            tr(
                en,
                "Choose a module in the pack. Auto lets the engine choose, overriding the global selection.",
                "Choisissez un module du fichier. Auto laisse le moteur décider, même si un prédicteur global est défini.",
            ),
        ),
        _ => {
            let pair = &HELP[en as usize][key];
            (
                pair[0].as_str().unwrap_or(key),
                pair[1].as_str().unwrap_or(key),
            )
        }
    }
}
fn choices(key: &str) -> Vec<V> {
    match key {
        "drafter" => json!(["auto", "mtp", "dflash2", "dmtp"]),
        "vision" => json!(["off", "dynamic", "cpu", 0]),
        _ => {
            return rule(key)
                .map(|r| list(&r["choices"]).to_vec())
                .unwrap_or_default();
        }
    }
    .as_array()
    .unwrap()
    .clone()
}
fn default_setting(key: &str, defaults: &V) -> V {
    match key {
        "max-context" => defaults["maxContext"].clone(),
        "vision" => string(&defaults[key])
            .parse::<u16>()
            .map(V::from)
            .unwrap_or_else(|_| defaults[key].clone()),
        "spec" | "kv" | "drafter" => defaults[key].clone(),
        "temperature" => json!(0.7),
        "top-p" | "repetition-penalty" => json!(1.0),
        "max-running" => json!("1"),
        _ => choices(key).into_iter().next().unwrap_or_else(|| {
            match rule(key).map(|r| string(&r["type"])).unwrap_or("") {
                "boolean" => json!(true),
                "integer" | "number" => json!(0),
                _ => json!(""),
            }
        }),
    }
}
fn input(ui: &mut Ui, o: &mut V, key: &str, hint: &str, tip: &str) {
    let mut text = string(&o[key]).to_owned();
    if ui
        .add(
            TextEdit::singleline(&mut text)
                .hint_text(hint)
                .desired_width(ui.available_width()),
        )
        .on_hover_text(tip)
        .changed()
    {
        if text.is_empty() && key == "alias" {
            remove(o, key)
        } else {
            o[key] = json!(text);
        }
    }
}
fn setting_ui(ui: &mut Ui, k: &str, v: &mut V, file: &str, en: bool) {
    let (label, tip) = help(k, en);
    ui.label(label).on_hover_text(tip);
    let options = if k == "kv" {
        kv_options(extended_kv(file), v)
            .iter()
            .copied()
            .map(V::from)
            .collect()
    } else {
        choices(k)
    };
    if !options.is_empty() {
        let caption = |x: &V| {
            if k == "vision" && x.is_number() {
                "GPU".to_owned()
            } else {
                string(x).to_owned()
            }
        };
        ComboBox::from_id_salt(k)
            .width(92.)
            .selected_text(caption(v).to_owned())
            .show_ui(ui, |ui| {
                for option in options {
                    let text = caption(&option).to_owned();
                    ui.selectable_value(v, option, text);
                }
            })
            .response
            .on_hover_text(tip);
        if k == "vision" && v.is_number() {
            let mut n = v
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .unwrap_or_default();
            if ui
                .add(DragValue::new(&mut n).speed(0.1))
                .on_hover_text(tip)
                .changed()
            {
                *v = json!(n)
            }
        }
        return;
    }
    let kind = rule(k).map(|r| string(&r["type"])).unwrap_or("integer");
    match kind {
        "number" => {
            let mut n = v.as_f64().unwrap_or_default();
            if ui
                .add(DragValue::new(&mut n).speed(0.01).max_decimals(8))
                .on_hover_text(tip)
                .changed()
            {
                *v = json!(n)
            }
        }
        "integer" => {
            let mut n = v.as_i64().unwrap_or_default();
            if ui.add(DragValue::new(&mut n)).on_hover_text(tip).changed() {
                *v = json!(n)
            }
        }
        "boolean" => {
            let mut on = *v == true;
            if ui
                .checkbox(&mut on, tr(en, "Enabled", "Activé"))
                .on_hover_text(tip)
                .changed()
            {
                *v = json!(on)
            }
        }
        _ => {
            let mut t = string(v).to_owned();
            if ui
                .add(TextEdit::singleline(&mut t).desired_width(ui.available_width().max(95.)))
                .on_hover_text(tip)
                .changed()
            {
                *v = json!(t);
            }
        }
    }
}
fn settings_ui(ui: &mut Ui, o: &mut V, file: &str, defaults: &V, child: bool, en: bool) {
    let mut drop = None;
    // IndexMut would insert a null key into the draft on every untouched entry.
    if let Some(fields) = o.get_mut("settings").and_then(V::as_object_mut) {
        for (k, v) in fields.iter_mut() {
            ui.push_id(k, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button("×")
                        .on_hover_text(tr(en, "Remove override", "Retirer le réglage individuel"))
                        .clicked()
                    {
                        drop = Some(k.clone())
                    }
                    setting_ui(ui, k, v, file, en);
                });
            });
        }
    }
    if let Some(k) = drop {
        remove(&mut o["settings"], &k);
        if o["settings"] == json!({}) {
            remove(o, "settings")
        }
    }
    let tip = tr(
        en,
        "Override one setting for this API model. A variant may set its own sampling and reasoning defaults only.",
        "Fixez une valeur propre à ce nom d’API. Une variante peut uniquement ajuster l’échantillonnage et le raisonnement.",
    );
    ComboBox::from_id_salt("setting")
        .selected_text(tr(en, "+ Model setting", "+ Réglage individuel"))
        .width(184.)
        .show_ui(ui, |ui| {
            for k in LOCAL
                .iter()
                .copied()
                .chain(CATALOG.iter().filter_map(|r| r["key"].as_str()))
            {
                if !allowed(k, child) || o["settings"].get(k).is_some() {
                    continue;
                }
                let (label, help) = help(k, en);
                if ui
                    .selectable_label(false, format!("{label}  ·  {k}"))
                    .on_hover_text(help)
                    .clicked()
                {
                    o["settings"][k] = default_setting(k, defaults)
                }
            }
        })
        .response
        .on_hover_text(tip);
}
fn file_ui(ui: &mut Ui, f: &mut V, en: bool) -> bool {
    let mut deleted = false;
    ui.horizontal_wrapped(|ui|{
        let mut mode=string(&f["mode"]).to_owned();
        let vector=tr(en,"Vector","Vecteur");
        let text=if mode.is_empty(){"LoRA".to_owned()}else{format!("{vector} · {mode}")};
        ComboBox::from_id_salt("mode").selected_text(text).width(120.).show_ui(ui,|ui|{
            ui.selectable_value(&mut mode,String::new(),"LoRA");
            for k in ["project","add"]{ui.selectable_value(&mut mode,k.to_owned(),format!("{vector} · {k}"));}
        }).response.on_hover_text(tr(en,"LoRA adjusts weights. Add adds a direction to activations. Project removes that direction.","LoRA modifie les poids. Add ajoute une direction aux activations. Project retire cette direction."));
        if mode.is_empty(){remove(f,"mode");remove(f,"decode-only");}
        else if string(&f["mode"])!=mode{f["mode"]=json!(mode);}
        let mut scale=f["scale"].as_f64().unwrap_or(1.);
        let tip=tr(en,"Multiplier for this file. 1 uses full strength. Zero is invalid.","Coefficient de ce fichier. 1 conserve l’intensité d’origine. Zéro est interdit.");
        ui.label(tr(en,"Scale","Intensité")).on_hover_text(tip);
        if ui.add(DragValue::new(&mut scale).speed(0.01).max_decimals(6)).on_hover_text(tip).changed(){f["scale"]=json!(scale)}
        if ui.small_button(tr(en,"Remove","Retirer")).on_hover_text(tr(en,"Remove this file from the stack.","Retirer ce fichier du groupe.")).clicked(){deleted=true}
    });
    input(
        ui,
        f,
        "file",
        tr(en, "Absolute adapter path", "Chemin absolu de l’adaptateur"),
        tr(
            en,
            "GGUF control vector or LoRA, PEFT folder or adapter_model.safetensors with adapter_config.json. All files in the group are combined.",
            "Vecteur de contrôle ou LoRA GGUF, dossier PEFT ou adapter_model.safetensors avec adapter_config.json. Tous les fichiers du groupe sont combinés.",
        ),
    );
    ui.horizontal_wrapped(|ui|{
        let mut limited=f.get("layers").is_some();
        let tip=tr(en,"Inclusive first and last layer, starting at zero. Uncheck to apply to all layers.","Première et dernière couches incluses à partir de zéro. Décochez pour appliquer à toutes les couches.");
        if ui.checkbox(&mut limited,tr(en,"Layer range","Couches")).on_hover_text(tip).changed(){
            if limited{f["layers"]=json!([0,0]);}else{remove(f,"layers")}
        }
        if limited{
            let mut first=f["layers"][0].as_u64().unwrap_or_default();
            let mut last=f["layers"][1].as_u64().unwrap_or_default();
            let a=ui.add(DragValue::new(&mut first)).on_hover_text(tip).changed();
            ui.label("–");
            let b=ui.add(DragValue::new(&mut last)).on_hover_text(tip).changed();
            if a||b {f["layers"]=json!([first,last])}
        }
        if f.get("mode").is_some(){
            let mut decode=f["decode-only"]==true;
            if ui.checkbox(&mut decode,tr(en,"Decode only","Décodage seul")).on_hover_text(tr(en,"Apply the vector only during generation, sharing prompt caches with the base. Must match across all files in this group.","Appliquer le vecteur uniquement à la génération et partager le cache du prompt avec la base. Tous les fichiers du groupe doivent avoir la même valeur.")).changed(){f["decode-only"]=json!(decode)}
        }
    });
    deleted
}
fn add(o: &mut V, key: &str, v: V) {
    if !o[key].is_array() {
        o[key] = json!([]);
    }
    o[key].as_array_mut().unwrap().push(v)
}
fn erase(o: &mut V, key: &str, index: Option<usize>) {
    if let Some(index) = index
        && let Some(arr) = o.get_mut(key).and_then(V::as_array_mut)
    {
        arr.remove(index);
        if arr.is_empty() {
            remove(o, key)
        }
    }
}
fn entry_ui(ui: &mut Ui, o: &mut V, file: &str, defaults: &V, child: bool, en: bool) {
    ui.horizontal(|ui|{
        let tip=tr(en,"Unique name used in API requests. A base defaults to the filename without .basalt. Variants require a name.","Nom unique pour les requêtes API. Par défaut, la base reprend le nom du fichier sans .basalt. Les variantes exigent un nom.");
        ui.label("Alias").on_hover_text(tip);
        input(ui,o,"alias",if child{tr(en,"Required","Obligatoire")}else{stem(file)},tip);
    });
    settings_ui(ui, o, file, defaults, child, en);
    let mut drop = None;
    if let Some(items) = o.get_mut("adapters").and_then(V::as_array_mut) {
        for (i, f) in items.iter_mut().enumerate() {
            ui.separator();
            if ui.push_id(("adapter", i), |ui| file_ui(ui, f, en)).inner {
                drop = Some(i)
            }
        }
    }
    erase(o, "adapters", drop);
    let global = !child
        && file.to_lowercase().starts_with("qwen4-35b-a3b")
        && defaults["useControlVector"] == true;
    if global && list(&o["adapters"]).is_empty() {
        let mut plain = o["plain"] == true;
        if ui.checkbox(&mut plain,tr(en,"Skip global vector","Ignorer le vecteur global")).on_hover_text(tr(en,"Keep this base neutral. Derived variants always use only their own files.","Conservez une base neutre. Les variantes utilisent toujours leurs propres fichiers.")).changed(){
            if plain{o["plain"]=json!(true)}else{remove(o,"plain")}
        }
    }
    ui.horizontal_wrapped(|ui|{
        let tip=tr(en,"Add a file to this adapter stack. A custom stack replaces the global control vector. Adapter weights occupy VRAM until shutdown.","Ajoutez un fichier au groupe. Un groupe personnalisé remplace le vecteur global. Les poids restent en VRAM jusqu’à l’arrêt.");
        if ui.button("+ LoRA").on_hover_text(tip).clicked(){add(o,"adapters",json!({"file":"","scale":1.0}));}
        if ui.button(tr(en,"+ Control vector","+ Vecteur")).on_hover_text(tip).clicked(){add(o,"adapters",json!({"file":"","scale":1.0,"mode":"project"}));}
        if global&&list(&o["adapters"]).is_empty()&&ui.button(tr(en,"Copy global vector","Copier le vecteur global")).on_hover_text(tr(en,"Copy the current path, strength and layers so this model can be edited separately.","Copiez le chemin, le coefficient et les couches pour les modifier sur ce seul modèle.")).clicked(){
            add(o,"adapters",json!({"file":defaults["controlVectorFile"],"scale":1.0,"layers":[1,39],"mode":"project"}));
        }
    });
}
fn selected(draft: &V, file: &str, query: &str, custom_only: bool) -> bool {
    let o = &draft["modelOverrides"][file];
    let q = query.trim().to_lowercase();
    if custom_only && o.is_null() {
        return false;
    }
    q.is_empty() || "modeles models adapters adaptateurs alias variantes variants lora peft vecteur controle control vector gguf strength intensite scale layers couches mode add project decode-only decodage seul".contains(&q)
    ||file.to_lowercase().contains(&q)||(!o.is_null()&&o.to_string().to_lowercase().contains(&q))
}
pub fn count(draft: &V, query: &str, custom_only: bool) -> usize {
    let models = list(&draft["models"]);
    if models.is_empty() {
        return usize::from(selected(draft, "", query, custom_only));
    }
    models
        .iter()
        .filter(|v| selected(draft, string(v), query, custom_only))
        .count()
}
pub fn show(ui: &mut Ui, draft: &mut V, en: bool, query: &str, custom_only: bool) -> usize {
    let n = count(draft, query, custom_only);
    if n == 0 {
        return 0;
    }
    let mut changes = Vec::new();
    tile().show(ui,|ui|{
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y=6.;
        title(ui,tr(en,"Adapters and model settings","Adaptateurs et réglages par modèle"));
        let models=list(&draft["models"]);
        if models.is_empty(){
            ui.weak(tr(en,"Select a model first.","Sélectionnez d’abord un modèle."));
        }
        for file in models.iter().filter_map(V::as_str).filter(|f|selected(draft,f,query,custom_only)){
            let current=&draft["modelOverrides"][file];
            let mut o=if current.is_object(){current.clone()}else{json!({})};
            let text=format!("{}{}",stem(file),if current.is_object(){"   •"}else{""});
            egui::CollapsingHeader::new(text).id_salt(("overrides",file)).default_open(!query.is_empty()||current.is_object()).show(ui,|ui|{
                entry_ui(ui,&mut o,file,draft,false,en);
                let mut drop=None;
                if let Some(items)=o.get_mut("variants").and_then(V::as_array_mut){
                    for(i,v)in items.iter_mut().enumerate(){
                        ui.separator();
                        ui.push_id(("variant",i),|ui|{
                            ui.horizontal_wrapped(|ui|{
                                ui.strong(format!("{} {}",tr(en,"Variant","Variante"),i+1));
                                if ui.small_button(tr(en,"Remove variant","Retirer la variante")).on_hover_text(tr(en,"Remove this alias and its adapters. Files on disk stay untouched.","Retirez ce nom d’API et ses adaptateurs. Les fichiers restent sur le disque.")).clicked(){drop=Some(i)}
                            });
                            entry_ui(ui,v,file,draft,true,en);
                        });
                    }
                }
                erase(&mut o,"variants",drop);
                ui.separator();
                ui.horizontal_wrapped(|ui|{
                    if ui.button(tr(en,"+ Named variant","+ Variante nommée")).on_hover_text(tr(en,"Add an API alias using this model’s engine and its own adapters. Requests must specify the model name. Restart to apply.","Ajoutez un alias API partageant le moteur de ce modèle et utilisant ses propres adaptateurs. Les requêtes doivent préciser le nom. Redémarrez pour appliquer.")).clicked(){
                        add(&mut o,"variants",json!({"adapters":[{"file":"","scale":1.0}]}));
                    }
                    if !o.as_object().unwrap().is_empty()&&ui.button(tr(en,"Reset model","Réinitialiser le modèle")).on_hover_text(tr(en,"Remove this model’s overrides and variants and return to shared settings.","Retirez les réglages individuels et les variantes pour reprendre les paramètres communs.")).clicked(){o=json!({})}
                });
            });
            if o.as_object().unwrap().is_empty(){
                if current.is_object(){changes.push((file.to_owned(),V::Null));}
            }else if current!=&o{changes.push((file.to_owned(),o));}
        }
    });
    for (file, v) in changes {
        if v.is_null() {
            remove(&mut draft["modelOverrides"], &file)
        } else {
            if !draft["modelOverrides"].is_object() {
                draft["modelOverrides"] = json!({});
            }
            draft["modelOverrides"][file] = v;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> V {
        json!({"models":["a.basalt","b.basalt"],"modelOverrides":{"a.basalt":{"alias":"main","settings":{"max-context":262144,"kv":"nvfp4","vision":0,"temperature":0.2,"drafter":"auto"}}}})
    }
    #[test]
    fn isolated_model_and_derived_entry() {
        let mut s = sample();
        validate(&s).unwrap();
        s["modelOverrides"]["a.basalt"]["variants"] = json!([{"alias":"variant","adapters":[{"file":"v.gguf","mode":"add","decode-only":true}],"settings":{"temperature":0.5}}]);
        let mut config = json!({"models":[{"model":"a.basalt","alias":"a","kv":"int8","drafter":"mtp"},{"model":"b.basalt","alias":"b","kv":"int8"}]});
        let untouched = config["models"][1].clone();
        apply(&s, &mut config);
        let rows = &config["models"];
        assert_eq!(rows[0]["alias"], "main");
        assert_eq!(rows[0]["kv"], "nvfp4");
        assert_eq!(rows[0]["vision"], 0);
        assert!(rows[0].get("drafter").is_none());
        assert_eq!(rows[1], untouched);
        assert_eq!(rows[2]["base"], "main");
        assert_eq!(rows[2]["temperature"], 0.5);
        assert_eq!(rows[2]["adapter"][0]["decode-only"], true);
        assert!(rows[2].get("model").is_none());
    }
    #[test]
    fn individual_settings_keep_global_cache_and_gpu_types() {
        for kv in KV_FORMATS {
            let mut s = sample();
            s["kv"] = json!(kv);
            s["vision"] = json!("1");
            let cache = default_setting("kv", &s);
            let vision = default_setting("vision", &s);
            assert_eq!(vision, 1);
            assert_eq!(cache, *kv);
            assert!(kv_options(extended_kv("a.basalt"), &cache).contains(kv));
            s["modelOverrides"]["a.basalt"]["settings"] = json!({"kv":cache,"vision":vision});
            validate(&s).unwrap();
        }
        for mode in ["dynamic", "cpu", "off"] {
            assert_eq!(default_setting("vision", &json!({"vision":mode})), mode);
        }
    }

    #[test]
    fn rejects_unsafe_and_duplicate_settings() {
        for k in [
            "host",
            "engine-bin",
            "vision-exe",
            "api-key",
            "debug",
            "adapter",
            "alias",
            "base",
        ] {
            let mut s = sample();
            s["modelOverrides"]["a.basalt"]["settings"][k] = json!("example");
            assert!(validate(&s).is_err(), "{k}");
        }
        let mut s = sample();
        s["modelOverrides"]["a.basalt"]["alias"] = json!("b");
        assert!(validate(&s).is_err());
        assert!(!allowed("kv", true));
        assert!(allowed("temperature", true));
    }
    #[test]
    fn editing_does_not_change_existing_or_empty_config() {
        for mut d in [sample(), json!({"models":["a.basalt"],"modelOverrides":{}})] {
            let initial = d.clone();
            let ctx = egui::Context::default();
            crate::desktop::theme(&ctx);
            for en in [true, false] {
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show(ui, &mut d, en, "alias", false);
                    });
                });
                assert_eq!(d, initial);
            }
        }
    }
}
