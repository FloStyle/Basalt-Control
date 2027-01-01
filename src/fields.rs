//! Native settings editor. Only validated values are copied to the launch draft.
use egui::{self, RichText, TextEdit, Ui};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::LazyLock};

pub(crate) const KV_FORMATS: &[&str] =
    &["int8", "k8v5", "k8v4", "nvfp4", "fp16", "fp8", "zha", "f32"];

pub(crate) fn extended_kv(file: &str) -> bool {
    let file = file.to_ascii_lowercase();
    !["qwen4-", "qwen3.8-", "qwen3.6-"]
        .iter()
        .any(|prefix| file.starts_with(*prefix))
}

pub(crate) fn kv_options(extended: bool, current: &Value) -> &'static [&'static str] {
    if extended || matches!(current.as_str(), Some("fp8" | "zha" | "f32")) {
        KV_FORMATS
    } else {
        &KV_FORMATS[..5]
    }
}

struct Setting {
    key: &'static str,
    title: [&'static str; 2],
    help: [&'static str; 2],
}

const SETTINGS: &[Setting] = &[
    Setting {
        key: "maxContext",
        title: ["Context window", "Fenêtre de contexte"],
        help: [
            "Maximum tokens for the conversation and reply. Longer contexts use more memory as they fill. Check the model’s native limit before using 512 K.",
            "Nombre maximal de tokens pour la conversation et sa réponse. La mémoire utilisée augmente avec le texte lu. Vérifiez la limite native du modèle avant de choisir 512 K.",
        ],
    },
    Setting {
        key: "kv",
        title: ["Cache format", "Format du cache"],
        help: [
            "Supported formats vary by model. NVFP4 saves memory, while INT8 preserves more precision. K8V4 is incompatible with the control vector.",
            "Les formats de cache KV dépendent du modèle. NVFP4 réduit la mémoire utilisée. INT8 conserve plus de précision. K8V4 est incompatible avec le vecteur de contrôle.",
        ],
    },
    Setting {
        key: "drafter",
        title: ["Qwen4 drafter", "Prédicteur Qwen4"],
        help: [
            "This global setting only affects Qwen4-35B-A3B. MTP uses its own prediction module. DFlash2 uses a separate drafter in the bundle. The main model verifies proposals. Profiles were tested with MTP.",
            "Ce réglage global ne concerne que Qwen4-35B-A3B. MTP utilise le module du modèle. DFlash2 utilise un prédicteur distinct inclus dans le bundle. Le modèle principal vérifie les propositions. Nos profils ont été testés avec MTP.",
        ],
    },
    Setting {
        key: "spec",
        title: ["Draft tokens", "Jetons proposés"],
        help: [
            "Maximum tokens proposed per step. Use 0 to disable drafting. Qwen4 profiles use 8. The supported window depends on the model and drafter, and larger windows can use more memory.",
            "Nombre maximal de jetons proposés par étape. 0 désactive la spéculation. Les profils Qwen4 utilisent 8. La limite dépend du modèle et du prédicteur. Une fenêtre plus grande peut utiliser plus de mémoire.",
        ],
    },
    Setting {
        key: "residentBudgetGib",
        title: ["RAM budget · GiB", "Budget RAM · Gio"],
        help: [
            "Expert RAM limit in GiB. Profiles suggest 8 GiB. Reduce if other apps need RAM. Zero lets Basalt choose.",
            "Limite de RAM consacrée aux experts, en Gio. Les profils proposent 8 Gio. Réduisez cette valeur si vos autres applications manquent de mémoire. 0 laisse Basalt choisir.",
        ],
    },
    Setting {
        key: "vision",
        title: ["Vision", "Vision"],
        help: [
            "Dynamic processes images on demand. Turn off for text only to save memory.",
            "Dynamique permet de traiter des images à la demande. Désactivez la vision si vous utilisez seulement du texte et souhaitez réduire la consommation mémoire.",
        ],
    },
    Setting {
        key: "installDir",
        title: ["Basalt-Ada folder", "Dossier Basalt-Ada"],
        help: [
            "Installation folder containing bin and models. Click Scan after changing it to find bundles.",
            "Dossier de l’installation contenant bin et models. Après une modification, cliquez sur Lister pour rechercher les bundles disponibles.",
        ],
    },
    Setting {
        key: "port",
        title: ["Local port", "Port local"],
        help: [
            "Local API and web UI port. Update your clients after changing it. The launcher defaults to 8082.",
            "Port local de l’API et de l’interface web. Après un changement, adaptez l’URL dans vos clients. Port par défaut du lanceur : 8082.",
        ],
    },
    Setting {
        key: "apiKeyFile",
        title: ["API key file", "Fichier de clé API"],
        help: [
            "Absolute path to the local API key file. Leave blank for no key. Never paste the secret here.",
            "Chemin absolu vers un fichier contenant la clé d’accès locale. Laissez vide si vous n’utilisez pas de clé. Ne collez jamais le secret dans ce champ.",
        ],
    },
    Setting {
        key: "residentExperts",
        title: ["Resident experts", "Experts résidents"],
        help: [
            "Keep frequently used experts in RAM to reduce SSD reads. Enable to use the RAM budget.",
            "Garde les experts fréquemment utilisés en mémoire vive pour limiter les lectures SSD. Activez cette option pour utiliser le budget RAM.",
        ],
    },
    Setting {
        key: "checkpointPoolMib",
        title: ["Checkpoints · MiB", "Points de reprise · Mio"],
        help: [
            "RAM for conversation checkpoints. Larger pools reduce recomputation but leave less memory for experts. Zero selects automatically.",
            "RAM réservée aux points de reprise des conversations. Un pool plus grand évite certains recalculs mais laisse moins de mémoire aux experts. 0 laisse Basalt choisir.",
        ],
    },
    Setting {
        key: "conversationCacheMib",
        title: ["Conversation cache · MiB", "Cache des conversations · Mio"],
        help: [
            "Disk cache for resuming sessions. May store conversation data locally. 16,384 MiB equals 16 GiB. Zero disables it.",
            "Limite du cache des conversations sur disque en Mio. Il accélère la reprise d’une session et peut conserver des données de conversation sur le PC. 16 384 Mio valent 16 Gio. 0 le désactive.",
        ],
    },
    Setting {
        key: "vramReserveMib",
        title: ["VRAM reserve · MiB", "Réserve VRAM · Mio"],
        help: [
            "GPU memory to keep free. Profiles suggest 400 MiB. Increase for graphics applications. Zero restores the engine default.",
            "Marge laissée libre sur la carte graphique. Les profils proposent 400 Mio. Augmentez la réserve si des applications graphiques manquent de mémoire. 0 rétablit le choix du moteur.",
        ],
    },
    Setting {
        key: "useControlVector",
        title: ["Qwen4 control vector", "Vecteur de contrôle Qwen4"],
        help: [
            "Applies a projection vector to layers 1–39 of Qwen4-35B-A3B only. For other models, configure a compatible vector in Adapters.",
            "Applique le vecteur en projection aux couches 1 à 39 de Qwen4-35B-A3B uniquement. Pour un autre modèle, choisissez un vecteur compatible dans Adaptateurs.",
        ],
    },
    Setting {
        key: "controlVectorFile",
        title: ["Qwen4 vector file", "Fichier du vecteur Qwen4"],
        help: [
            "Full path to the projection vector GGUF, separate from the .basalt model.",
            "Chemin complet du vecteur GGUF utilisé en mode projection. Ce fichier est distinct du modèle .basalt.",
        ],
    },
];
fn choice_help(key: &str, en: bool) -> &'static str {
    match key {
        "nvfp4" => tr(
            en,
            "Saves memory for experts and speeds up long prompts.",
            "Ce cache compact libère de la mémoire pour les experts et accélère la lecture des grands documents.",
        ),
        "int8" => tr(
            en,
            "8-bit cache for precision. Leaves less memory for experts with long contexts.",
            "Cache 8 bits pour privilégier la précision. Il laisse moins de mémoire aux experts sur un contexte long.",
        ),
        "k8v5" => tr(
            en,
            "Experimental 8-bit keys and 5-bit values. Requires one GPU and cannot be combined with kv-resident.",
            "Clés sur 8 bits et valeurs sur 5 bits. Format expérimental sur un seul GPU, incompatible avec kv-resident.",
        ),
        "k8v4" => tr(
            en,
            "8-bit keys and 4-bit values. Disable the incompatible NHT vector in Advanced first.",
            "Clés sur 8 bits et valeurs sur 4 bits. Incompatible avec le vecteur NHT. Désactivez-le dans Avancé avant utilisation.",
        ),
        "fp16" => tr(
            en,
            "High precision and high memory use. Reduce context and check GPU capacity.",
            "Cache haute précision, très gourmand en mémoire. Réduisez le contexte et vérifiez la capacité de la carte.",
        ),
        "fp8" => tr(
            en,
            "Compressed KV cache for compatible models such as DeepSeek. Requires an engine built for that model. Unsupported by Qwen4 and Flash-Next.",
            "Cache KV compressé pour les modèles compatibles comme DeepSeek. Nécessite un moteur compilé pour le modèle. Incompatible avec Qwen4 et Flash-Next.",
        ),
        "zha" => tr(
            en,
            "Experimental hierarchical attention for compatible Inkling 2 Mini and Muse Glimmer builds. Requires one GPU, one slot and zero draft tokens. Uses host RAM.",
            "Attention hiérarchique expérimentale pour les moteurs compatibles Inkling 2 Mini et Muse Glimmer. Exige un seul GPU, un seul slot et zéro jeton proposé. Utilise la RAM.",
        ),
        "f32" => tr(
            en,
            "Full precision for the sparse latent cache on Hy4-flash. Requires an engine built for Hy4-flash and more memory than FP16.",
            "Pleine précision du cache latent clairsemé de Hy4-flash. Exige un moteur compilé pour Hy4-flash et plus de mémoire que FP16.",
        ),
        "gpu" => tr(
            en,
            "Run a separate vision process on the selected GPU. This uses some of its expert cache. Requires a vision projector.",
            "Exécute un processus de vision sur le GPU choisi. Il utilise une partie du cache des experts. Nécessite un projecteur de vision.",
        ),
        "cpu" => tr(
            en,
            "Processes images on the CPU. Slower, with lower GPU memory use.",
            "Traite les images sur le processeur. Plus lent, mais limite la mémoire vidéo utilisée par la vision.",
        ),
        "dynamic" => tr(
            en,
            "Recommended for text and images. Requires a vision projector in the model.",
            "Recommandé pour accepter du texte et des images. Le modèle doit contenir le projecteur de vision.",
        ),
        "off" => tr(
            en,
            "Text only. Image analysis is disabled.",
            "Texte uniquement. Le modèle ne pourra pas analyser de photos.",
        ),
        "mtp" => tr(
            en,
            "Recommended for the tested profiles. The model verifies tokens proposed by the MTP module.",
            "Recommandé pour les profils testés. Le prédicteur MTP du bundle propose des tokens que le modèle vérifie.",
        ),
        "auto" => tr(
            en,
            "Let Basalt choose a drafter from the model file.",
            "Laisse Basalt choisir le prédicteur disponible dans le fichier. Le choix peut varier selon le modèle.",
        ),
        "dflash2" => tr(
            en,
            "Use DFlash2 block prediction if included in the bundle.",
            "Utilise le module de prédiction par blocs DFlash2 s’il est inclus dans le bundle.",
        ),
        "dmtp" => tr(
            en,
            "Hybrid DMTP prediction. Requires a DMTP section, absent from both tested bundles.",
            "Utilise le prédicteur hybride DMTP. Nécessite un bundle contenant la section DMTP, absente des deux bundles testés.",
        ),
        _ => "",
    }
}
fn tr<'a>(en: bool, a: &'a str, b: &'a str) -> &'a str {
    if en { a } else { b }
}
fn plain(s: &str) -> String {
    s.to_lowercase()
        .replace(['é', 'è', 'ê', 'ë'], "e")
        .replace(['à', 'â'], "a")
        .replace(['î', 'ï'], "i")
        .replace(['û', 'ù'], "u")
        .replace('ô', "o")
        .replace('ç', "c")
}
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    }
}
fn parse(s: &str, kind: &str) -> Option<Value> {
    let x = s.trim();
    if x.is_empty() {
        return Some(Value::Null);
    }
    match kind {
        "string" => Some(json!(s)),
        "integer" => x
            .parse::<i64>()
            .ok()
            .map(Value::from)
            .or_else(|| x.parse::<u64>().ok().map(Value::from)),
        "number" => x
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(Value::from),
        "json" => serde_json::from_str::<Value>(x)
            .ok()
            .filter(|v| v.is_number() || v.is_boolean()),
        _ => None,
    }
}
fn range(key: &str, n: f64) -> bool {
    match key {
        "spec" => (0.0..=16.0).contains(&n),
        "maxContext" => (4096.0..=1048576.0).contains(&n),
        "residentBudgetGib" => (0.0..=256.0).contains(&n),
        "checkpointPoolMib" => n == 0.0 || (256.0..=32768.0).contains(&n),
        "conversationCacheMib" => (0.0..=262144.0).contains(&n),
        "vramReserveMib" => n == 0.0 || (256.0..=8192.0).contains(&n),
        "port" => (1024.0..=65535.0).contains(&n),
        _ => false,
    }
}
static RULES: LazyLock<Vec<Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("catalog.json")).unwrap());
static HELP: LazyLock<[Value; 2]> = LazyLock::new(|| {
    [
        serde_json::from_str(include_str!("english.json")).unwrap(),
        serde_json::from_str(include_str!("aide.json")).unwrap(),
    ]
});

// Categories affect presentation only. Values always retain their original config scope.
const CATEGORIES: [&str; 6] = [
    "model",
    "engine",
    "server",
    "experts",
    "diagnostics",
    "network",
];
const ADAPTERS: usize = CATEGORIES.len() + 2;
fn category_tips(en: bool) -> [&'static str; 4] {
    [
        tr(
            en,
            "Expert placement, RAM, VRAM and SSD access.",
            "Placement des experts et accès à la RAM, à la VRAM et au SSD.",
        ),
        tr(
            en,
            "Optional profiling and logs. Debug traces may contain requests and responses.",
            "Profilage et journaux facultatifs. Les traces peuvent contenir les requêtes et réponses.",
        ),
        tr(
            en,
            "Access rules and API options. Separate list entries with a semicolon.",
            "Règles d’accès et options de l’API. Séparez les entrées par un point-virgule.",
        ),
        tr(
            en,
            "Per-model aliases, adapters and overrides. Check compatibility with your model.",
            "Alias, adaptateurs et réglages par modèle. Vérifiez la compatibilité avec votre modèle.",
        ),
    ]
}
fn category(rule: &Value) -> &str {
    rule["category"]
        .as_str()
        .unwrap_or_else(|| rule["scope"].as_str().unwrap_or_default())
}

#[derive(Default)]
pub struct Fields {
    query: String,
    scope: usize,
    custom: bool,
    initial: HashMap<&'static str, Value>,
    // Keep incomplete text (e.g. "0.") intact while the user is typing.
    buffers: HashMap<String, (String, bool)>,
}
use crate::desktop::{bold, tabs, tile, title};
use egui::{Align, Color32 as Color, Layout, Rect, Response, Sense, Stroke, UiBuilder, vec2};

fn tooltip(r: &Response, text: &str) {
    if !egui::Tooltip::should_show_tooltip(r) || r.ctx.input(|i| i.key_down(egui::Key::Escape)) {
        return;
    }
    let mut popup = egui::Tooltip::for_widget(r).width(360.).gap(8.);
    popup.popup = popup.popup.frame(
        egui::Frame::popup(&r.ctx.style())
            .fill(Color::from_gray(244))
            .stroke(Stroke::new(1., Color::WHITE))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(14, 11)),
    );
    popup.show(|ui| {
        ui.set_max_width(330.);
        ui.label(RichText::new(text).size(13.).color(Color::from_gray(23)));
    });
}
fn label(ui: &mut Ui, name: &str, tip: &str, sub: Option<&str>, accent: bool, invalid: bool) {
    let size = ui.available_size();
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(ui.available_rect_before_wrap())
            .layout(Layout::top_down(Align::Min)),
    );
    child.spacing_mut().item_spacing = vec2(6., 0.);
    let gap = (size.y - if sub.is_some() { 31. } else { 17. }) * 0.5;
    child.add_space(gap.max(0.));
    child.spacing_mut().interact_size.y = 17.;
    child.horizontal(|ui| {
        if accent {
            ui.colored_label(Color::from_rgb(143, 191, 242), "•");
        }
        let mut text = RichText::new(name).size(13.);
        if invalid {
            text = text.color(ui.visuals().error_fg_color)
        }
        ui.set_max_width((ui.available_width() - 21.).max(40.));
        let resp = ui.add(egui::Label::new(text).truncate());
        tooltip(&resp, tip);
        let (r, response) = ui.allocate_exact_size(vec2(15., 15.), Sense::click());
        let bright = response.hovered() || response.has_focus();
        let col = if bright {
            Color::WHITE
        } else {
            Color::from_gray(187)
        };
        ui.painter().circle_stroke(
            r.center(),
            7.,
            Stroke::new(1., if bright { col } else { Color::from_gray(98) }),
        );
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            "?",
            egui::FontId::proportional(10.),
            col,
        );
        tooltip(&response, tip);
    });
    if let Some(sub) = sub {
        let text = RichText::new(sub).size(11.);
        let resp = child.add(
            egui::Label::new(if accent {
                text.color(Color::from_rgb(143, 191, 242))
            } else {
                text.monospace().color(Color::from_gray(166))
            })
            .truncate(),
        );
        tooltip(&resp, tip);
    }
}

fn choice(
    ui: &mut Ui,
    caption: &str,
    selected: bool,
    width: f32,
    context: bool,
    tip: &str,
) -> bool {
    let color = if selected {
        255
    } else if context {
        235
    } else {
        212
    };
    let bg = if selected { 71 } else { 48 };
    let border = if selected {
        130
    } else if context {
        70
    } else {
        48
    };
    let response = ui.add_sized(
        [width, if context { 26. } else { 28. }],
        egui::Button::new(bold(caption).size(12.).color(Color::from_gray(color)))
            .wrap_mode(egui::TextWrapMode::Truncate)
            .fill(Color::from_gray(bg))
            .stroke(Stroke::new(1., Color::from_gray(border)))
            .corner_radius(5),
    );
    if response.hovered() {
        ui.painter()
            .rect_filled(response.rect, 5, Color::from_white_alpha(16));
    }
    tooltip(&response, tip);
    response.clicked()
}
fn line(ui: &Ui, r: Rect) {
    ui.painter().hline(
        r.x_range(),
        r.bottom() - 0.5,
        Stroke::new(1., Color::from_gray(45)),
    );
}
fn editor(s: &mut String, width: f32, height: f32) -> TextEdit<'_> {
    TextEdit::singleline(s)
        .margin(egui::Margin::symmetric(8, 2))
        .desired_width((width - 16.).max(10.))
        .min_size(vec2(width, height))
        .vertical_align(Align::Center)
}

impl Fields {
    pub fn valid(&self) -> bool {
        self.buffers.values().all(|(_, ok)| *ok)
    }
    fn input(
        &mut self,
        ui: &mut Ui,
        key: &str,
        v: &mut Value,
        kind: &str,
        general: bool,
        width: f32,
        en: bool,
        help: &str,
    ) {
        let (mut raw, valid) = self.buffers.remove(key).unwrap_or_else(|| (text(v), true));
        let hint = if matches!(
            key,
            "allowed-host" | "cors-origin" | "image-dir" | "image-url-host"
        ) {
            tr(en, "Separate entries with ;", "Séparez les entrées par ;")
        } else if kind == "json" {
            tr(en, "Number, true or false", "Nombre, true ou false")
        } else if general {
            ""
        } else {
            tr(en, "Default", "Par défaut")
        };
        let mut field = editor(&mut raw, width, 28.).hint_text(hint).id_salt(key);
        if !valid {
            field = field.text_color(ui.visuals().error_fg_color)
        }
        let response = ui.add(field);
        tooltip(&response, help);
        if response.changed() || !valid || (response.has_focus() && raw != text(v)) {
            let parsed =
                parse(&raw, kind).filter(|x| !general || x.as_f64().is_some_and(|n| range(key, n)));
            let ok = parsed.is_some();
            if let Some(new) = parsed {
                if response.changed() {
                    *v = new
                }
            }
            if !ok || response.has_focus() {
                self.buffers.insert(key.into(), (raw, ok));
            }
        }
    }
    fn common(
        &mut self,
        ui: &mut Ui,
        d: &mut Value,
        setting: &Setting,
        en: bool,
        advanced: bool,
        last: bool,
    ) -> bool {
        let key = setting.key;
        let i = usize::from(!en);
        let tip = setting.help[i];
        let qwen = d["models"].as_array().into_iter().flatten().any(|m| {
            m.as_str()
                .unwrap_or("")
                .to_ascii_lowercase()
                .starts_with("qwen4-35b-a3b")
        });
        let other_family = key == "kv"
            && d["models"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .any(extended_kv);
        let enabled = match key {
            "residentBudgetGib" => d["residentExperts"] == true,
            "drafter" | "useControlVector" => qwen,
            "controlVectorFile" => qwen && d["useControlVector"] == true,
            _ => true,
        };
        let mut scan = false;
        let changed = self.initial[key] != d[key];
        let invalid = self.buffers.get(key).is_some_and(|b| !b.1);
        let w = ui.available_width();
        let (rect, _) =
            ui.allocate_exact_size(vec2(w, if last { 42.5 } else { 43.5 }), Sense::hover());
        if !last {
            line(ui, rect);
        }
        let width = if w < 610. { 145. } else { (0.34 * w).round() };
        let mut left = ui.new_child(
            UiBuilder::new()
                .id_salt(("name", key))
                .max_rect(Rect::from_min_size(rect.min, vec2(width, rect.height()))),
        );
        let prior = if changed {
            Some(format!(
                "{} · {}",
                tr(en, "Previous", "Avant"),
                text(&self.initial[key])
            ))
        } else {
            None
        };
        label(
            &mut left,
            setting.title[i],
            tip,
            prior.as_deref(),
            changed,
            invalid,
        );
        let mut row = ui.new_child(
            UiBuilder::new()
                .id_salt(("value", key))
                .max_rect(Rect::from_min_max(
                    rect.min + vec2(width + 8., 0.),
                    rect.max,
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        let ui = &mut row;
        ui.spacing_mut().item_spacing.x = 6.;
        ui.spacing_mut().button_padding = vec2(4., 3.);
        if !enabled {
            ui.disable()
        }
        let v = &mut d[key];
        match key {
            "kv" | "drafter" | "vision" => {
                let options: &[&str] = match key {
                    "kv" => kv_options(other_family, v),
                    "drafter" => &["auto", "mtp", "dflash2", "dmtp"],
                    _ => &["dynamic", "cpu", "gpu", "off"],
                };
                let mut gpu = (key == "vision")
                    .then(|| v.as_str()?.parse::<u16>().ok())
                    .flatten();
                let options: Vec<_> = options
                    .iter()
                    .copied()
                    .filter(|&opt| {
                        advanced
                            || !matches!(
                                opt,
                                "k8v4" | "fp16" | "dmtp" | "cpu" | "gpu" | "fp8" | "zha" | "f32"
                            )
                            || *v == opt
                            || (opt == "gpu" && gpu.is_some())
                    })
                    .collect();
                let mut n = options.len();
                for opt in options {
                    let caption = match opt {
                        "dynamic" => tr(en, "Dynamic", "Dynamique").to_owned(),
                        "off" => tr(en, "Off", "Désactivée").to_owned(),
                        "auto" => tr(en, "Automatic", "Automatique").to_owned(),
                        "dflash2" => "DFlash2".to_owned(),
                        _ => opt.to_uppercase(),
                    };
                    let reserve = if gpu.is_some() { 58. } else { 0. };
                    let width = ((ui.available_width() + 6. - reserve) / (n as f32) - 6.)
                        .round()
                        .max(28.);
                    let active = *v == opt || (opt == "gpu" && gpu.is_some());
                    if choice(ui, &caption, active, width, false, choice_help(opt, en)) && !active {
                        if opt == "gpu" {
                            *v = json!("0")
                        } else {
                            *v = json!(opt);
                            gpu = None
                        }
                    }
                    n -= 1;
                }
                if let Some(mut number) = gpu {
                    let r = ui.add_sized([52., 28.], egui::DragValue::new(&mut number).speed(0.1));
                    tooltip(
                        &r,
                        tr(
                            en,
                            "GPU number from nvidia-smi, starting at 0. Drag or click to type.",
                            "Numéro du GPU selon nvidia-smi, à partir de 0. Faites glisser ou cliquez pour saisir.",
                        ),
                    );
                    if r.changed() {
                        *v = json!(number.to_string())
                    }
                }
            }
            "residentExperts" | "useControlVector" => {
                let mut value = *v == true;
                let response = ui.checkbox(&mut value, "");
                tooltip(&response, tip);
                if response.changed() {
                    *v = json!(value)
                }
            }
            "installDir" | "apiKeyFile" | "controlVectorFile" => {
                let width =
                    (ui.available_width() - if key == "installDir" { 66. } else { 0. }).max(60.);
                let mut value = text(v);
                let response = ui.add(editor(&mut value, width, 28.).hint_text(match key {
                    "apiKeyFile" => tr(
                        en,
                        "Optional path, never the key itself",
                        "Chemin facultatif, jamais la clé elle-même",
                    ),
                    "controlVectorFile" => tr(
                        en,
                        "Absolute path to the GGUF file",
                        "Chemin absolu du fichier GGUF",
                    ),
                    _ => tr(en, "Contains bin and models", "Contient bin et models"),
                }));
                tooltip(&response, tip);
                if response.changed() {
                    *v = json!(value)
                }
                if key == "installDir" {
                    scan = ui
                        .button(tr(en, "Scan", "Lister"))
                        .on_hover_text(tr(
                            en,
                            "Find models in this folder",
                            "Rechercher les modèles dans ce dossier",
                        ))
                        .clicked()
                }
            }
            _ => {
                self.input(
                    ui,
                    key,
                    v,
                    if key == "residentBudgetGib" {
                        "number"
                    } else {
                        "integer"
                    },
                    true,
                    90.,
                    en,
                    tip,
                );
                if key == "maxContext" {
                    let width = (ui.available_width() / if advanced { 4. } else { 2. } - 5.)
                        .clamp(39., 57.);
                    for n in [100, 128, 256, 512] {
                        if !advanced && n < 256 {
                            continue;
                        }
                        let help = match n {
                            512 => tr(
                                en,
                                "512 K for large documents and long sessions.",
                                "512 K pour les documents volumineux et les longues sessions.",
                            ),
                            256 => tr(
                                en,
                                "256 K for coding and everyday tasks.",
                                "256 K pour le code et les tâches courantes.",
                            ),
                            _ => tr(
                                en,
                                "Shorter context to reduce memory use.",
                                "Contexte plus court pour limiter la mémoire nécessaire.",
                            ),
                        };
                        if choice(ui, &format!("{n} K"), *v == n * 1024, width, true, help) {
                            *v = json!(n * 1024);
                            self.buffers.remove(key);
                        }
                    }
                }
            }
        }
        if self.buffers.get(key).is_some_and(|b| !b.1) {
            ui.colored_label(ui.visuals().error_fg_color, "!")
                .on_hover_text(tr(
                    en,
                    "Enter a value within the allowed range.",
                    "Entrez une valeur dans la plage autorisée.",
                ));
        }
        scan
    }
    fn extra(
        &mut self,
        ui: &mut Ui,
        d: &mut Value,
        rule: &Value,
        key: &str,
        title: &str,
        help: &str,
        en: bool,
    ) {
        let scope = rule["scope"].as_str().unwrap();
        let kind = rule["type"].as_str().unwrap();
        let group = &mut d["extra"][scope];
        let mut value = group[key].clone();
        let original = value.clone();
        let overridden = !value.is_null() || self.buffers.contains_key(key);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, 47.), Sense::hover());
        line(ui, rect);
        let name_width = ((width - 43.) / 2.25 * 1.25).round();
        let mut left = ui.new_child(UiBuilder::new().id_salt(("label", key)).max_rect(
            Rect::from_min_size(rect.min, vec2(name_width, rect.height())),
        ));
        label(
            &mut left,
            title,
            help,
            Some(key),
            false,
            self.buffers.get(key).is_some_and(|b| !b.1),
        );
        let mut row = ui.new_child(
            UiBuilder::new()
                .id_salt(("extra", key))
                .max_rect(Rect::from_min_max(
                    rect.min + vec2(name_width + 8., 0.),
                    rect.max,
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        {
            let ui = &mut row;
            ui.spacing_mut().item_spacing.x = 8.;
            ui.spacing_mut().button_padding = vec2(2., 2.);
            ui.spacing_mut().interact_size = vec2(27., 26.);
            let w = ui.available_width() - 35.;
            if kind == "boolean" || rule["choices"].is_array() {
                let caption = |v: &Value| match v {
                    Value::Null => tr(en, "Default", "Par défaut").to_owned(),
                    Value::Bool(true) => tr(en, "Yes", "Oui").to_owned(),
                    Value::Bool(false) => tr(en, "No", "Non").to_owned(),
                    _ => text(v),
                };
                egui::ComboBox::from_id_salt(key)
                    .width(w)
                    .selected_text(caption(&value))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut value, Value::Null, caption(&Value::Null));
                        if kind == "boolean" {
                            for b in [true, false] {
                                ui.selectable_value(&mut value, json!(b), caption(&json!(b)));
                            }
                        } else if let Some(list) = rule["choices"].as_array() {
                            for option in list {
                                ui.selectable_value(&mut value, option.clone(), caption(option));
                            }
                        }
                    })
                    .response
                    .on_hover_text(help);
            } else {
                self.input(ui, key, &mut value, kind, false, w, en, help)
            }
            if ui
                .add_enabled(
                    overridden,
                    egui::Button::new(RichText::new("↺").size(17.)).min_size(vec2(27., 26.)),
                )
                .on_hover_text(tr(
                    en,
                    "Restore engine default",
                    "Rétablir la valeur par défaut",
                ))
                .clicked()
            {
                self.buffers.remove(key);
                value = Value::Null;
            }
        }
        if self.buffers.get(key).is_some_and(|b| !b.1) {
            ui.colored_label(
                ui.visuals().error_fg_color,
                match kind {
                    "json" => tr(
                        en,
                        "Enter a number, true or false.",
                        "Entrez un nombre, true ou false.",
                    ),
                    "integer" => tr(en, "Enter a whole number.", "Entrez un nombre entier."),
                    _ => tr(en, "Enter a number.", "Entrez un nombre."),
                },
            );
        }
        if value != original {
            if value.is_null() {
                if let Some(obj) = group.as_object_mut() {
                    obj.remove(key);
                }
            } else {
                group[key] = value
            }
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        draft: &mut Value,
        en: bool,
        advanced: &mut bool,
        focus_search: bool,
    ) -> (bool, bool) {
        if self.initial.is_empty() {
            for s in SETTINGS {
                self.initial.insert(s.key, draft[s.key].clone());
            }
        }
        let count = ["model", "engine", "server"]
            .iter()
            .filter_map(|&scope| draft["extra"][scope].as_object())
            .map(|g| g.len())
            .sum::<usize>();
        tile().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.;
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 36.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    title(ui, tr(en, "Launch settings", "Réglages de lancement"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        tabs(ui, en, advanced, count)
                    });
                },
            );
            ui.add_space(4.);
            for (index, setting) in SETTINGS[..6].iter().enumerate() {
                self.common(ui, draft, setting, en, *advanced, index == 5);
            }
        });
        if !*advanced {
            return (false, false);
        }
        let lang = usize::from(!en);
        let scopes = if en {
            [
                "All",
                "General",
                "Model",
                "Engine",
                "Server",
                "Experts",
                "Diagnostics",
                "Network",
                "Adapters",
            ]
        } else {
            [
                "Tout",
                "Général",
                "Modèle",
                "Moteur",
                "Serveur",
                "Experts",
                "Diagnostics",
                "Réseau",
                "Adaptateurs",
            ]
        };
        let mut adapter_count = 0;
        let mut general = Vec::new();
        let mut extras = Vec::new();
        let mut scan = false;
        let mut check = false;
        ui.add_space((10. - ui.spacing().item_spacing.y).max(0.));
        tile().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8., 8.);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 232.).max(90.);
                let search = ui.add(
                    editor(&mut self.query, w, 32.)
                        .id_salt("setting-search")
                        .hint_text(tr(
                            en,
                            "Search settings…  Ctrl+F",
                            "Rechercher un réglage…  Ctrl+F",
                        )),
                );
                if focus_search {
                    search.request_focus();
                    search.scroll_to_me(Some(Align::Min));
                }
                egui::ComboBox::from_id_salt("scope")
                    .width(120.)
                    .show_index(ui, &mut self.scope, scopes.len(), |i| scopes[i]);
                ui.checkbox(
                    &mut self.custom,
                    RichText::new(tr(en, "Customized", "Personnalisés")).size(12.),
                )
                .on_hover_text(tr(
                    en,
                    "Show changed settings and active overrides",
                    "Afficher les réglages modifiés et les options définies",
                ));
            });
            // Direct access to the four specialist groups. Click the active group to return to All.
            ui.horizontal(|ui| {
                let width = ((ui.available_width() - 24.) / 4.).floor();
                let tips = category_tips(en);
                for (offset, tip) in tips.into_iter().enumerate() {
                    let index = 5 + offset;
                    let active = self.scope == index;
                    if choice(ui, scopes[index], active, width, false, tip) {
                        self.scope = if active { 0 } else { index };
                    }
                }
            });
            let query = plain(self.query.trim());
            if self.scope == 0 || self.scope == ADAPTERS {
                adapter_count = crate::adapters::count(draft, &query, self.custom);
            }
            let matches = |key: &str, label: &str, help: &str| {
                query.is_empty() || plain(&format!("{key} {label} {help}")).contains(&query)
            };
            if matches!(self.scope, 0 | 1 | 5 | 7) {
                for (index, setting) in SETTINGS.iter().enumerate().skip(6) {
                    if self.scope == 5 && setting.key != "residentExperts" {
                        continue;
                    }
                    if self.scope == 7 && !matches!(setting.key, "port" | "apiKeyFile") {
                        continue;
                    }
                    let key = setting.key;
                    if self.custom
                        && self.initial[key] == draft[key]
                        && !self.buffers.contains_key(key)
                    {
                        continue;
                    }
                    if matches(key, setting.title[lang], setting.help[lang]) {
                        general.push(index)
                    }
                }
            }
            for (i, group) in CATEGORIES.into_iter().enumerate() {
                if self.scope != 0 && self.scope != i + 2 {
                    continue;
                }
                for rule in RULES.iter().filter(|r| category(r) == group) {
                    let scope = rule["scope"].as_str().unwrap();
                    let key = rule["key"].as_str().unwrap();
                    if self.custom
                        && draft["extra"][scope][key].is_null()
                        && !self.buffers.contains_key(key)
                    {
                        continue;
                    }
                    let entry = &HELP[lang][key];
                    let name = entry[0].as_str().unwrap_or(key);
                    let tip = entry[1]
                        .as_str()
                        .or_else(|| rule["help"].as_str())
                        .unwrap_or_default();
                    if matches(key, name, tip) {
                        extras.push((i, rule, key, name, tip));
                    }
                }
            }
            let count = general.len() + extras.len() + adapter_count;
            ui.spacing_mut().interact_size.y = 26.;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{count} {}{}",
                        tr(en, "setting", "réglage"),
                        if count == 1 { "" } else { "s" }
                    ))
                    .size(12.)
                    .color(Color::from_gray(183)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let caption = tr(en, "Check configuration", "Vérifier la configuration");
                    let response = ui.button(bold(caption).size(12.));
                    let tip = tr(
                        en,
                        "Check without saving or starting the server.",
                        "Vérifier sans enregistrer ni démarrer le serveur.",
                    );
                    tooltip(&response, tip);
                    check = response.clicked();
                });
            });
        });
        if general.is_empty() && extras.is_empty() && adapter_count == 0 {
            tile().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.weak(tr(en, "No matching settings", "Aucun réglage trouvé"));
                    if ui
                        .button(tr(en, "Clear filters", "Effacer les filtres"))
                        .clicked()
                    {
                        self.query.clear();
                        self.scope = 0;
                        self.custom = false
                    }
                });
            });
        }
        for (caption, indices) in [
            (tr(en, "Memory", "Mémoire"), &[9usize, 10, 11, 12][..]),
            (
                tr(en, "Control and server", "Pilotage et serveur"),
                &[13usize, 14, 6, 7, 8][..],
            ),
        ] {
            let visible: Vec<_> = indices
                .iter()
                .filter(|i| general.contains(i))
                .copied()
                .collect();
            if visible.is_empty() {
                continue;
            }
            ui.add_space((10. - ui.spacing().item_spacing.y).max(0.));
            tile().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.;
                title(ui, caption);
                ui.add_space(4.);
                for &index in &visible {
                    scan |= self.common(
                        ui,
                        draft,
                        &SETTINGS[index],
                        en,
                        true,
                        Some(&index) == visible.last(),
                    );
                }
            });
        }
        if adapter_count > 0 {
            let query = plain(self.query.trim());
            crate::adapters::show(ui, draft, en, &query, self.custom);
        }
        for i in 0..CATEGORIES.len() {
            if !extras.iter().any(|entry| entry.0 == i) {
                continue;
            }
            ui.add_space((10. - ui.spacing().item_spacing.y).max(0.));
            tile().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.;
                title(ui, scopes[i + 2]);
                if CATEGORIES[i]=="diagnostics"{
                    ui.weak(tr(
                        en,
                        "Debug logs may include requests and responses. Profiling can affect timing.",
                        "Les traces peuvent contenir les requêtes et réponses. Le profilage peut affecter les mesures.",
                    ));
                }
                ui.add_space(4.);
                for &(_, rule, key, name, tip) in extras.iter().filter(|entry| entry.0 == i) {
                    self.extra(ui, draft, rule, key, name, tip, en);
                }
            });
        }
        (scan, check)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_native_controls_and_help() {
        for rule in RULES.iter() {
            assert!(CATEGORIES.contains(&category(rule)), "{rule}");
            let key = rule["key"].as_str().unwrap();
            for language in HELP.iter() {
                assert!(
                    language[key][0].is_string() && language[key][1].is_string(),
                    "{key}"
                );
            }
            assert!(matches!(
                rule["type"].as_str(),
                Some("integer" | "number" | "json" | "boolean" | "string")
            ));
        }
    }
    #[test]
    fn native_editor_preserves_unedited_values() {
        let ctx = egui::Context::default();
        crate::desktop::theme(&ctx);
        let initial = crate::settings::defaults();
        let mut draft = initial.clone();
        let mut editor = Fields::default();
        for en in [true, false] {
            for advanced in [true, false] {
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(555.);
                        let mut mode = advanced;
                        assert_eq!(
                            editor.show(ui, &mut draft, en, &mut mode, advanced),
                            (false, false)
                        );
                    });
                });
                assert_eq!(draft, initial);
                assert!(editor.valid());
            }
        }
    }
    #[test]
    fn empty_adapter_filter_offers_recovery() {
        let ctx = egui::Context::default();
        crate::desktop::theme(&ctx);
        let mut draft = crate::settings::defaults();
        draft["models"] = json!(["model.basalt"]);
        for (en, label) in [(true, "Clear filters"), (false, "Effacer les filtres")] {
            let mut fields = Fields {
                scope: ADAPTERS,
                custom: true,
                ..Default::default()
            };
            let mut advanced = true;
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(600.);
                    fields.show(ui, &mut draft, en, &mut advanced, false);
                });
            });
            assert!(
                out.shapes
                    .iter()
                    .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == label))
            );
        }
    }

    #[test]
    fn specialist_filters_leave_overrides_untouched() {
        let ctx = egui::Context::default();
        crate::desktop::theme(&ctx);
        let initial = crate::settings::defaults();
        let mut draft = initial.clone();
        let mut mode = true;
        for scope in 5..=ADAPTERS {
            let mut fields = Fields {
                scope,
                ..Default::default()
            };
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(555.);
                    assert_eq!(
                        fields.show(ui, &mut draft, true, &mut mode, false),
                        (false, false)
                    );
                });
            });
            assert_eq!(initial, draft);
        }
    }

    #[test]
    fn editor_values() {
        assert_eq!(parse("0,25", "number"), Some(json!(0.25)));
        assert_eq!(parse("-8", "integer"), Some(json!(-8)));
        assert_eq!(parse("true", "json"), Some(json!(true)));
        assert_eq!(parse("", "number"), Some(Value::Null));
        assert_eq!(parse("1.2", "integer"), None);
        assert_eq!(parse("NaN", "number"), None);
        assert!(!range("port", 65536.));
        assert!(range("checkpointPoolMib", 0.));
        assert!(!range("checkpointPoolMib", 255.));
    }
}
