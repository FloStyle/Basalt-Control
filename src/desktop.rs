use super::settings::{QUICK_COUNT, matches_profile, profile};
use super::*;
use egui::{Button, Color32 as C, Context as Gui, RichText as T, Ui, vec2};
use std::{
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

const WHITE: C = C::from_gray(243);
const HINT: C = C::from_gray(178);
const GREEN: C = C::from_rgb(146, 219, 176);
const RED: C = C::from_rgb(255, 154, 144);
fn tr<'a>(en: bool, a: &'a str, b: &'a str) -> &'a str {
    if en { a } else { b }
}
pub fn tile() -> egui::Frame {
    egui::Frame::new()
        .fill(C::from_gray(34))
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(13, 10))
        .stroke((1., C::from_gray(54)))
}
fn semi() -> egui::FontFamily {
    egui::FontFamily::Name("Semibold".into())
}
pub fn bold(t: &str) -> T {
    T::new(t).family(semi()).size(13.).color(WHITE)
}
pub fn title(ui: &mut Ui, t: &str) {
    ui.label(bold(t));
}
fn tagline(ui: &mut Ui, t: &str) {
    ui.label(bold(t).size(11.).extra_letter_spacing(0.7).color(HINT));
}
fn small(t: &str) -> T {
    T::new(t).size(11.5).color(HINT)
}
fn gray(g: u8) -> C {
    C::from_gray(g)
}
fn primary(label: &str) -> Button<'_> {
    Button::new(bold(label))
        .fill(C::from_rgb(38, 114, 65))
        .stroke((1., C::from_rgb(64, 130, 83)))
}
pub fn tabs(ui: &mut Ui, en: bool, advanced: &mut bool, count: usize) {
    egui::Frame::new()
        .fill(gray(21))
        .corner_radius(8)
        .inner_margin(3)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                for (i, label) in [
                    (true, tr(en, "Advanced", "Avancé")),
                    (false, tr(en, "Basics", "Essentiel")),
                ] {
                    let mut name = label.to_owned();
                    if i && count > 0 {
                        name.push_str(&format!("  {count}"))
                    }
                    let selected = *advanced == i;
                    let mut button = Button::new(bold(&name).size(12.5).color(if selected {
                        WHITE
                    } else {
                        HINT
                    }))
                    .min_size(vec2(if en { 72. } else { 80. }, 30.))
                    .corner_radius(5);
                    if selected {
                        button = button.fill(gray(66)).stroke((1., gray(83)))
                    } else {
                        button = button.frame(false)
                    }
                    if ui.add(button).clicked() {
                        *advanced = i
                    }
                }
            });
        });
}
fn brand(x: usize, y: usize) -> u8 {
    if (3..10).contains(&x) && (12..26).contains(&y) {
        150
    } else if (12..20).contains(&x) && (3..29).contains(&y) {
        235
    } else if (22..29).contains(&x) && (8..26).contains(&y) {
        185
    } else {
        32
    }
}
pub fn icon() -> egui::IconData {
    let rgba = (0..1024)
        .flat_map(|i| {
            let v = brand(i % 32, i / 32);
            [v, v, v, 255]
        })
        .collect();
    egui::IconData {
        rgba,
        width: 32,
        height: 32,
    }
}
pub fn theme(ctx: &Gui) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = PathBuf::from(env::var_os("SystemRoot").unwrap_or_default()).join("Fonts");
    let plain = egui::FontFamily::Proportional;
    fonts
        .families
        .insert(semi(), fonts.families[&plain].clone());
    for (family, name) in [
        (plain, "segoeui.ttf"),
        (semi(), "seguisb.ttf"),
        (egui::FontFamily::Monospace, "consola.ttf"),
    ] {
        if let Ok(bytes) = fs::read(dir.join(name)) {
            fonts
                .font_data
                .insert(name.into(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&family)
                .unwrap()
                .insert(0, name.into());
        }
    }
    if let Ok(bytes) = fs::read(dir.join("seguisym.ttf")) {
        fonts
            .font_data
            .insert("symbols".into(), egui::FontData::from_owned(bytes).into());
        for family in [semi(), egui::FontFamily::Proportional] {
            fonts
                .families
                .get_mut(&family)
                .unwrap()
                .push("symbols".into());
        }
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    let v = &mut style.visuals;
    v.panel_fill = gray(24);
    v.window_fill = gray(34);
    v.extreme_bg_color = gray(25);
    v.faint_bg_color = gray(42);
    let w = &mut v.widgets;
    w.inactive.bg_fill = gray(48);
    w.inactive.weak_bg_fill = gray(48);
    w.inactive.bg_stroke = egui::Stroke::new(1., gray(73));
    w.inactive.fg_stroke.color = WHITE;
    w.noninteractive.fg_stroke.color = WHITE;
    w.noninteractive.bg_stroke.color = gray(54);
    v.selection.bg_fill = gray(71);
    v.selection.stroke = egui::Stroke::new(1., gray(132));
    w.hovered.weak_bg_fill = gray(65);
    w.inactive.corner_radius = 6.into();
    w.hovered.corner_radius = 6.into();
    w.active.corner_radius = 6.into();
    style.spacing.item_spacing = vec2(7., 7.);
    style.spacing.button_padding = vec2(9., 4.);
    style.spacing.interact_size.y = 28.;
    style.animation_time = 0.;
    style.visuals.text_cursor.blink = false;
    style.interaction.tooltip_delay = 0.28;
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(11.5));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::new(13., semi()));
    ctx.set_style(style)
}
fn clock(s: &Value) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let secs = now.saturating_sub(s["startedAt"].as_u64().unwrap_or(now)) / 1000;
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}
fn extra_count(v: &Value) -> usize {
    ["engine", "model", "server"]
        .iter()
        .filter_map(|k| v["extra"][k].as_object())
        .map(|o| o.len())
        .sum()
}
fn digits(v: &Value, en: bool) -> String {
    let Some(n) = v.as_u64() else {
        return v.to_string();
    };
    let t = n.to_string();
    let mut result = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            result.push(if en { ',' } else { ' ' })
        }
        result.push(c);
    }
    result
}
fn config(state: &Value) -> Value {
    let mut result = settings::defaults();
    for (k, v) in result.as_object_mut().unwrap() {
        if let Some(value) = state.get(k) {
            *v = value.clone();
        }
    }
    result.as_object_mut().unwrap().remove("presets");
    result
}
fn display(name: &str, en: bool) -> String {
    let mode = tr(en, "Text", "Texte");
    match name {
        "Basalt officiel 512K · NVFP4 xhigh" => {
            return format!("Qwen 4 35B · {mode} 512K · NVFP4 xhigh");
        }
        "Basalt officiel 256K · NVFP4 xhigh" => {
            return format!("Qwen 4 35B · {mode} 256K · NVFP4 xhigh");
        }
        "NemoChonk Nano 256K · E2 FP8" => return format!("NemoChonk Nano · {mode} 256K · E2 FP8"),
        _ => {}
    }
    if en {
        name.replacen("Basalt officiel", "Official Basalt", 1)
            .replacen("Perso ", "Custom ", 1)
    } else {
        name.into()
    }
}
fn vision_label(value: &Value, en: bool) -> String {
    match value.as_str() {
        Some("dynamic") => tr(en, "dynamic", "dynamique").into(),
        Some("cpu") => "CPU".into(),
        Some("gpu") => "GPU".into(),
        Some(n) if n.parse::<u16>().is_ok() => format!("GPU {n}"),
        _ if value.is_u64() => format!("GPU {value}"),
        _ => tr(en, "off", "désactivée").into(),
    }
}
fn effective_summary(ui: &mut Ui, s: &Value, en: bool) {
    let cfg = settings::config(s);
    ui.label(bold(tr(en, "Per-model overrides", "Réglages individuels")).size(12.));
    for m in rows(&cfg["models"]) {
        ui.label(small(string(m, "alias")));
        if m.get("model").is_none() {
            continue;
        }
        ui.label(small(&format!(
            "{} tokens · {} · {} · Vision {}",
            digits(&m["max-context"], en),
            string(m, "kv").to_uppercase(),
            m["drafter"].as_str().unwrap_or("auto").to_uppercase(),
            vision_label(&m["vision"], en)
        )));
    }
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
#[derive(PartialEq, Clone, Copy)]
enum Dialog {
    Close,
    Restore,
    RawStart,
    Guided,
    Import,
    Save,
    Delete,
    Stop,
}
type Reply = Receiver<Result<Value>>;
pub struct Launcher {
    pub exit_ready: bool,
    close_after_save: bool,
    owner: isize,
    en: bool,
    advanced: bool,
    find: bool,
    state: Value,
    draft: Value,
    fields: fields::Fields,
    scanning: Option<(String, Value)>,
    last_poll: Instant,
    poll: Option<Reply>,
    task: Option<(&'static str, Reply)>,
    dialog: Option<Dialog>,
    project_folder: Option<String>,
    name: String,
    notice: Option<(String, bool, Instant)>,
}
fn background(ctx: &Gui, f: impl FnOnce() -> Result<Value> + Send + 'static) -> Reply {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let _ = tx.send(f());
        ctx.request_repaint();
    });
    rx
}
fn result(rx: &Reply) -> Option<Result<Value>> {
    match rx.try_recv() {
        Ok(v) => Some(v),
        Err(mpsc::TryRecvError::Empty) => None,
        Err(_) => Some(Err(anyhow::anyhow!("Worker disconnected"))),
    }
}
impl Launcher {
    pub fn new(ctx: &Gui, owner: isize) -> Self {
        theme(ctx);
        Self {
            owner,
            exit_ready: false,
            close_after_save: false,
            en: english(),
            advanced: false,
            find: false,
            state: Value::Null,
            draft: Value::Null,
            fields: Default::default(),
            scanning: None,
            last_poll: Instant::now() - Duration::from_secs(30),
            poll: None,
            task: None,
            dialog: None,
            project_folder: None,
            name: String::new(),
            notice: None,
        }
    }
    pub fn request_close(&mut self) {
        if self.project_folder.take().is_some() {
            return;
        }
        if self.stopped() && self.dirty() {
            self.dialog = Some(Dialog::Close);
        } else {
            self.exit_ready = true;
        }
    }
    fn restore(&mut self) {
        self.draft = config(&self.state);
        self.fields = Default::default();
        self.scanning = None;
    }
    fn stopped(&self) -> bool {
        self.state["state"] == "stopped"
    }
    fn dirty(&self) -> bool {
        !self.fields.valid()
            || self
                .draft
                .as_object()
                .is_some_and(|o| o.iter().any(|(k, v)| self.state[k] != *v))
    }
    fn notify(&mut self, text: &str, err: bool) {
        self.notice = Some((text.to_owned(), err, Instant::now()));
    }
    fn receive(&mut self, data: Value) {
        if self.state.is_null() || (!self.dirty() && self.draft != config(&data)) {
            self.draft = config(&data);
            self.fields = Default::default();
            self.scanning = None;
        }
        self.state = data;
    }
    fn send(&mut self, ctx: &Gui, a: &'static str, b: Value) {
        if self.task.is_some() {
            return;
        }
        self.notice = None;
        self.poll = None;
        let owner = self.owner;
        let reply = background(ctx, move || {
            if a == "pick-project" {
                Ok(serde_json::to_value(crate::harness::pick_folder(owner)?)?)
            } else if a == "run" {
                handle("settings", &b, owner)?;
                handle("start", &json!({}), owner)
            } else {
                handle(a, &b, owner)
            }
        });
        self.task = Some((a, reply));
    }
    pub fn deadline(&self, focused: bool) -> Option<Instant> {
        if self.task.is_some() || self.poll.is_some() {
            return None;
        }
        let interval = match string(&self.state, "state") {
            "ready"
                if matches!(
                    string(&self.state["live"], "state"),
                    "reading" | "generating"
                ) =>
            {
                1000
            }
            "ready" | "loading" => 2000,
            _ if !focused && !self.state.is_null() => 15000,
            _ => 5000,
        };
        Some(self.last_poll + Duration::from_millis(interval))
    }
    pub fn poll(&mut self, ctx: &Gui, focused: bool) {
        if let Some((a, rx)) = &self.task {
            let a = *a;
            if let Some(res) = result(rx) {
                self.task = None;
                self.last_poll = Instant::now() - Duration::from_secs(30);
                let en = self.en;
                if a == "settings" && std::mem::take(&mut self.close_after_save) && res.is_ok() {
                    self.exit_ready = true;
                }
                match res {
                    Err(e) => self.notify(&localize::error(&format!("{e:#}"), en), true),
                    Ok(data) => {
                        let msg = match a {
                            "pick-project" => {
                                self.project_folder = data.as_str().map(str::to_owned);
                                ""
                            }
                            "harness" => tr(en, "Harness launched", "Harnais lancé"),
                            "import" => {
                                if let Some(raw) = data["raw"].as_str() {
                                    self.draft["upstreamJson"] = json!(raw);
                                    self.advanced = true;
                                    self.fields = Default::default();
                                }
                                ""
                            }
                            "language" => {
                                self.en = data["lang"] == "en";
                                ""
                            }
                            "scan" => {
                                let files = data["available"].clone();
                                let list = self.draft["models"].as_array_mut().unwrap();
                                list.retain(|f| rows(&files).contains(f));
                                if list.is_empty()
                                    && let Some(f) = rows(&files).first()
                                {
                                    list.push(f.clone())
                                }
                                let empty = rows(&files).is_empty();
                                self.scanning =
                                    Some((string(&self.draft, "installDir").into(), files));
                                if empty {
                                    tr(
                                        en,
                                        "No .basalt files found in models.",
                                        "Aucun fichier .basalt dans models.",
                                    )
                                } else {
                                    tr(en, "Model list updated", "Liste des modèles actualisée")
                                }
                            }
                            "settings" => {
                                self.draft = config(&data);
                                self.state["presets"] = data["presets"].clone();
                                for (k, v) in self.draft.as_object().unwrap() {
                                    self.state[k] = v.clone();
                                }
                                self.fields = Default::default();
                                tr(en, "Settings saved", "Réglages enregistrés")
                            }
                            "presets" => {
                                self.state["presets"] = data["presets"].clone();
                                tr(en, "Profiles updated", "Profils mis à jour")
                            }
                            "export" if data["cancelled"] != true => string(&data, "path"),
                            "check" => tr(en, "Valid configuration", "Configuration valide"),
                            "copy" => tr(en, "API URL copied", "URL de l’API copiée"),
                            "start" | "run" => tr(en, "Start requested", "Démarrage demandé"),
                            "stop" => tr(en, "Stop requested", "Arrêt demandé"),
                            "trace" => data["path"].as_str().unwrap_or(tr(
                                en,
                                "Trace saved",
                                "Trace enregistrée",
                            )),
                            "load" => tr(en, "Model loaded", "Modèle chargé"),
                            _ => "",
                        };
                        if !msg.is_empty() {
                            self.notify(msg, false)
                        }
                    }
                }
            }
        }
        if let Some(rx) = &self.poll
            && let Some(res) = result(rx)
        {
            self.poll = None;
            match res {
                Ok(v) => self.receive(v),
                Err(e) => self.notify(&localize::error(&format!("{e:#}"), self.en), true),
            }
        }
        if self.deadline(focused).is_some_and(|d| d <= Instant::now()) {
            self.last_poll = Instant::now();
            self.poll = Some(background(ctx, || handle("status", &json!({}), 0)));
        }
    }
    fn submit(&mut self, ctx: &Gui, action: &'static str) {
        if self.stopped() && upstream::active(&self.draft) && matches!(action, "run" | "start") {
            self.dialog = Some(Dialog::RawStart);
            return;
        }
        if self.stopped() && !upstream::active(&self.draft) && !self.fields.valid() {
            self.notify(
                tr(
                    self.en,
                    "Correct invalid fields first.",
                    "Corrigez les valeurs invalides.",
                ),
                true,
            );
            return;
        }
        let d = if self.stopped() {
            self.draft.clone()
        } else {
            json!({})
        };
        self.send(ctx, action, d)
    }
    fn harness_blocked(&self) -> Option<&'static str> {
        if self.dirty()
            && (!self.stopped()
                || !self.fields.valid()
                || !rows(&self.state["presets"])
                    .iter()
                    .take(QUICK_COUNT)
                    .any(|p| matches_profile(&self.draft, p)))
        {
            Some(tr(
                self.en,
                "Save your changes first.",
                "Enregistrez d’abord les modifications.",
            ))
        } else if upstream::active(&self.draft) || rows(&self.draft["models"]).len() != 1 {
            Some(tr(
                self.en,
                "Select a single Qwen4 or Nano quick profile.",
                "Sélectionnez un seul profil rapide Qwen4 ou Nano.",
            ))
        } else {
            None
        }
    }

    fn choose_harness(&mut self, ctx: &Gui) {
        let Some(folder) = self.project_folder.as_deref() else {
            return;
        };
        let en = self.en;
        let mut client = None;
        let mut cancel = false;
        let response = egui::Modal::new(egui::Id::new("choose-harness")).show(ctx, |ui| {
            ui.set_width(398.);
            title(ui, tr(en, "Choose a harness", "Choisir un harnais"));
            ui.add(egui::Label::new(small(folder)).truncate())
                .on_hover_text(folder);
            if let Some(reason) = self.harness_blocked() {
                ui.label(T::new(reason).color(RED));
            } else {
                let cfg = settings::config(&self.draft);
                let model = &cfg["models"][0];
                let summary = format!(
                    "{}  ·  {} tokens  ·  {}",
                    string(model, "alias"),
                    digits(&model["max-context"], en),
                    model["reasoning-effort"].as_str().unwrap_or("auto")
                );
                ui.add(egui::Label::new(bold(&summary)).truncate())
                    .on_hover_text(&summary);
                if self.dirty() {
                    ui.label(tr(
                        en,
                        "Choosing a client saves these settings and starts Basalt.",
                        "Choisir un client enregistre ces réglages et démarre Basalt.",
                    ));
                } else {
                    ui.label(tr(
                    en,
                    "Basalt Control starts the server if needed, then opens the selected client.",
                    "Basalt Control démarre le serveur si nécessaire, puis ouvre le client choisi.",
                ));
                }
                for (id, name, tip) in [
                    (
                        "dsh",
                        "DeepSeek Harness",
                        tr(
                            en,
                            "Open the project with the standard local agent.",
                            "Ouvrir le projet avec l’agent local standard.",
                        ),
                    ),
                    (
                        "claude",
                        "Claude Code",
                        tr(
                            en,
                            "Claude Code opens with the local model in acceptEdits mode. Project file edits are approved automatically. Some commands still require confirmation.",
                            "Claude Code utilise le modèle local en mode acceptEdits. Les modifications des fichiers du projet sont approuvées automatiquement. Certaines commandes demandent encore confirmation.",
                        ),
                    ),
                    (
                        "webui",
                        "Open WebUI",
                        tr(
                            en,
                            "Start Open Terminal and open a chat in this folder. Commands run under your account.",
                            "Lance Open Terminal et ouvre un chat dans ce dossier. Les commandes utilisent ton compte.",
                        ),
                    ),
                ] {
                    if ui
                        .add_sized([ui.available_width(), 32.], Button::new(name))
                        .on_hover_text(tip)
                        .clicked()
                    {
                        client = Some(id);
                    }
                }
                ui.label(small(tr(
                    en,
                    "Open WebUI + Terminal can run commands as you.",
                    "Open WebUI + Terminal peut exécuter des commandes avec ton compte.",
                )));
            }
            cancel = ui.button(tr(en, "Cancel", "Annuler")).clicked();
        });
        if cancel || response.should_close() {
            self.project_folder = None;
        } else if let Some(client) = client {
            let folder = self.project_folder.take();
            let draft = self.dirty().then(|| self.draft.clone());
            self.send(
                ctx,
                "harness",
                json!({"client":client, "folder":folder,"draft":draft}),
            );
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let en = self.en;
        let ctx = ui.ctx().clone();
        let stopped = self.stopped();
        let (bar, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 43.), egui::Sense::hover());
        let p = ui.painter().clone();
        let point = |x: f32, y: f32| bar.min + vec2(x, y);
        let compact = bar.width() < 1010.;
        let narrow = bar.width() < 1120.;
        let mut x = 0.;
        if !compact {
            for (pts, col) in [
                ([(2, 14), (12, 9), (12, 35), (2, 30)], 153),
                ([(15, 5), (25, 0), (25, 37), (15, 42)], 238),
                ([(28, 11), (38, 6), (38, 30), (28, 35)], 195),
            ] {
                p.add(egui::Shape::convex_polygon(
                    pts.iter()
                        .map(|(x, y)| point(*x as f32 * 0.75, 5. + *y as f32 * 0.76))
                        .collect(),
                    gray(col),
                    egui::Stroke::NONE,
                ));
            }
            x = 40.;
        }
        let left = egui::Align2::LEFT_CENTER;
        let logo = p.text(
            point(x, 12.),
            left,
            "Basalt",
            egui::FontId::new(18., semi()),
            WHITE,
        );
        p.text(
            point(x + logo.width() + 4., 12.),
            left,
            "Ada",
            egui::FontId::proportional(18.),
            HINT,
        );
        let url = p.text(
            point(x, 33.),
            left,
            string(&self.state, "apiEndpoint").to_owned(),
            egui::FontId::monospace(11.),
            gray(220),
        );
        x += url.width() + 10.;
        let (status, color) = match string(&self.state, "state") {
            "stopped" => (tr(en, "Stopped", "Arrêté"), HINT),
            "ready" => (tr(en, "Ready", "Prêt"), GREEN),
            _ => (tr(en, "Loading", "Chargement"), HINT),
        };
        let font = egui::FontId::proportional(12.);
        let width = p
            .layout_no_wrap(status.into(), font.clone(), color)
            .size()
            .x
            + 31.;
        p.rect_filled(
            egui::Rect::from_min_size(point(x, 11.), vec2(width, 21.)),
            12,
            if color == GREEN {
                C::from_rgb(35, 52, 43)
            } else {
                gray(51)
            },
        );
        p.circle_filled(point(x + 11., 21.5), 3.5, color);
        p.text(point(x + 21., 21.5), left, status, font, color);
        let mut right = bar.right();
        let mut next = |w: f32| {
            right -= w;
            let r =
                egui::Rect::from_min_size(egui::pos2(right, bar.center().y - 14.5), vec2(w, 29.));
            right -= if narrow { 5. } else { 7. };
            r
        };
        let external = self.state["externalMonitor"] == true;
        let power = if external {
            tr(en, "View", "Suivi")
        } else if stopped {
            tr(en, "Start", "Démarrer")
        } else {
            tr(en, "Stop", "Arrêter")
        };

        let r = next(if en { 72. } else { 89. });
        let b = if external {
            Button::new(" ").fill(gray(40))
        } else if stopped {
            primary(" ")
        } else {
            Button::new(" ").fill(C::from_rgb(147, 61, 57))
        };
        if ui.put(r, b).clicked() && !external {
            if stopped {
                self.submit(&ctx, if self.dirty() { "run" } else { "start" })
            } else {
                self.dialog = Some(Dialog::Stop)
            }
        }
        p.text(
            r.left_center() + vec2(25., 0.),
            left,
            power,
            egui::FontId::new(12.5, semi()),
            WHITE,
        );
        let pos = r.left_center() + vec2(11., 0.);
        if stopped {
            p.add(egui::Shape::convex_polygon(
                vec![pos + vec2(0., -5.), pos + vec2(10., 0.), pos + vec2(0., 5.)],
                WHITE,
                egui::Stroke::NONE,
            ));
        } else {
            p.rect_filled(
                egui::Rect::from_min_size(pos - vec2(0., 4.), vec2(8., 8.)),
                0,
                WHITE,
            );
        }
        let r = next(if en { 108. } else { 124. });
        let blocked = if external {
            Some(tr(
                en,
                "External server · read only",
                "Serveur externe · lecture seule",
            ))
        } else {
            self.harness_blocked()
        };
        let tip = blocked.unwrap_or_else(|| tr(en,
            "Choose a project folder, then a client. Basalt Control starts the local server if needed.",
            "Choisissez un dossier, puis un client. Basalt Control démarre le serveur local si nécessaire."));
        let button = ui.put(
            r,
            Button::new(" ").fill(if blocked.is_some() {
                gray(40)
            } else {
                gray(48)
            }),
        );
        if button.on_hover_text(tip).clicked() && blocked.is_none() {
            self.send(&ctx, "pick-project", Value::Null);
        }
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            tr(en, "Start harness", "Lancer un harnais"),
            egui::FontId::new(12.5, semi()),
            if blocked.is_some() { gray(131) } else { WHITE },
        );
        let r = next(if narrow {
            112.
        } else if en {
            209.
        } else {
            229.
        });
        let text = if narrow {
            tr(en, "Export", "Exporter")
        } else {
            tr(en, "Export configuration", "Exporter la configuration")
        };
        if ui
            .put(r, Button::new(" "))
            .on_hover_text("Ctrl+E")
            .clicked()
        {
            self.submit(&ctx, "export")
        }
        p.text(
            r.left_center() + vec2(33., 0.),
            left,
            text,
            egui::FontId::new(12., semi()),
            WHITE,
        );
        let q = r.left_center() + vec2(18., 0.);
        let stroke = egui::Stroke::new(1.3, gray(213));
        p.line_segment([q - vec2(0., 6.), q + vec2(0., 2.)], stroke);
        p.add(egui::Shape::line(
            vec![q - vec2(3.5, 1.5), q + vec2(0., 2.), q + vec2(3.5, -1.5)],
            stroke,
        ));
        p.add(egui::Shape::line(
            vec![
                q + vec2(-6., 2.),
                q + vec2(-6., 5.),
                q + vec2(6., 5.),
                q + vec2(6., 2.),
            ],
            stroke,
        ));
        if !narrow {
            p.text(
                r.right_center() - vec2(10., 0.),
                egui::Align2::RIGHT_CENTER,
                "Ctrl+E",
                egui::FontId::monospace(11.),
                gray(209),
            );
        }
        let stopped = stopped || self.state["webDisabled"] == true;
        let r = next(if en || compact { 84. } else { 116. });
        if ui
            .put(
                r,
                Button::new(" ").fill(if stopped { gray(40) } else { gray(48) }),
            )
            .clicked()
            && !stopped
        {
            self.send(&ctx, "open", json!({}))
        }
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            tr(en || compact, "Web UI ↗", "Interface web ↗"),
            egui::FontId::new(12.5, semi()),
            if stopped { gray(131) } else { WHITE },
        );
        let r = next(if compact {
            95.
        } else if en {
            134.
        } else {
            137.
        });
        if ui
            .put(r, Button::new(" "))
            .on_hover_text(tr(en, "Copy API URL", "Copier l’URL API"))
            .clicked()
        {
            self.send(&ctx, "copy", json!({}))
        }
        p.text(
            r.left_center() + vec2(32., 0.),
            left,
            if compact {
                tr(en, "Copy URL", "Copier URL")
            } else {
                tr(en, "Copy API URL", "Copier l’URL API")
            },
            egui::FontId::new(12.5, semi()),
            WHITE,
        );
        for offset in [0., 3.] {
            p.rect(
                egui::Rect::from_min_size(
                    r.left_center() + vec2(11. + offset, -6. + offset),
                    vec2(8., 9.),
                ),
                1,
                gray(48),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        let r = next(63.);
        p.rect(
            r.expand2(vec2(0., 1.)),
            8,
            gray(27),
            (1., gray(73)),
            egui::StrokeKind::Inside,
        );
        for (i, (lang, selected)) in [("FR", !en), ("EN", en)].into_iter().enumerate() {
            let rect =
                egui::Rect::from_min_size(r.min + vec2(3. + i as f32 * 29., 3.), vec2(28., 23.));
            let res = ui.interact(rect, ui.id().with(lang), egui::Sense::click());

            p.rect_filled(
                rect,
                5,
                if selected {
                    gray(80)
                } else if res.hovered() {
                    gray(60)
                } else {
                    gray(27)
                },
            );
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                lang,
                egui::FontId::new(11., semi()),
                if selected { WHITE } else { HINT },
            );
            if res.clicked() && !selected {
                self.send(&ctx, "language", json!({"lang":lang.to_lowercase()}))
            }
        }
    }
    fn sidebar(&mut self, ui: &mut Ui) {
        let en = self.en;
        let ps = rows(&self.state["presets"]);
        let files = if let Some((dir, files)) = &self.scanning
            && self.draft["installDir"] == *dir
        {
            rows(files)
        } else if self.state["installDir"] == self.draft["installDir"] {
            rows(&self.state["available"])
        } else {
            &[]
        };
        let active = ps.iter().position(|p| matches_profile(&self.draft, p));
        let mut choice = None;
        tile().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.;
            ui.spacing_mut().interact_size.y = 18.;
            ui.spacing_mut().item_spacing = vec2(6., 6.);
            title(ui, tr(en, "Quick profiles", "Profils rapides"));
            for (label, detail, buttons) in [
                ("Qwen 4 35B", "NVFP4 · xhigh", &[1usize, 0, 3][..]),
                ("NemoChonk Nano", "MXFP4 · low · KV FP8", &[2usize, 4][..]),
            ] {
                ui.horizontal(|ui| {
                    ui.label(bold(label).size(12.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(small(detail));
                    });
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().button_padding.x = 2.;
                    let w = (ui.available_width() + 6.) / buttons.len() as f32 - 6.;
                    for &idx in buttons {
                        if let Some(p) = ps.get(idx) {
                            let available = files.contains(&p["modelFile"]);
                            let tokens = p["maxContext"].as_u64().unwrap_or_default();
                            let mut ctx = if tokens % 1024 == 0 {
                                format!("{}K", tokens / 1024)
                            } else {
                                tokens.to_string()
                            };
                            let vision = p["vision"] != "off";
                            let mode = if vision {
                                "Vision"
                            } else {
                                tr(en, "Text", "Texte")
                            };
                            ctx = format!("{mode} {ctx}");
                            if idx == 2 && p["customized"] != true {
                                ctx.push_str(" · E2");
                            }
                            let effort = string(&p["extra"]["model"], "reasoning-effort");
                            let usage = if p["customized"] == true {
                                tr(en, "Custom profile", "Profil personnalisé")
                            } else if vision {
                                tr(
                                    en,
                                    "Text and images. The image encoder loads on demand.",
                                    "Texte et images. L’encodeur visuel se charge à la demande.",
                                )
                            } else if idx == 0 {
                                tr(
                                    en,
                                    "Long documents and conversations",
                                    "Documents longs et longues conversations",
                                )
                            } else if idx == 1 {
                                tr(
                                    en,
                                    "Everyday tasks and shorter documents",
                                    "Tâches courantes et documents courts",
                                )
                            } else {
                                tr(
                                    en,
                                    "E2 preset with document checkpoints",
                                    "Préréglage E2 avec points de reprise du document",
                                )
                            };
                            let tip = format!(
                                "{}{}\n{} · {} {}\n{} {} · KV {} · {} {}",
                                if available {
                                    ""
                                } else {
                                    tr(en, "Missing model\n", "Modèle absent\n")
                                },
                                string(p, "modelFile"),
                                usage,
                                tokens,
                                tr(en, "tokens", "jetons"),
                                tr(en, "Reasoning", "Raisonnement"),
                                if effort.is_empty() {
                                    tr(en, "default", "par défaut")
                                } else {
                                    effort
                                },
                                string(p, "kv").to_uppercase(),
                                p["residentBudgetGib"],
                                tr(en, "GiB for experts", "Gio pour les experts")
                            );
                            let mut button =
                                Button::new(bold(&ctx).size(12.)).min_size(vec2(w, 31.));
                            if active == Some(idx) {
                                button =
                                    Button::new(bold(&format!("✓ {ctx}")).size(12.).color(gray(24)))
                                        .min_size(vec2(w, 31.))
                                        .fill(gray(229))
                                        .stroke((1., WHITE))
                            }
                            if ui
                                .add_enabled(available, button)
                                .on_disabled_hover_text(&tip)
                                .on_hover_text(&tip)
                                .clicked()
                            {
                                choice = Some(idx)
                            }
                        }
                    }
                });
            }
            ui.add_space(3.);
            ui.spacing_mut().item_spacing.y = 9.;
            ui.spacing_mut().interact_size.y = 28.;
            if ps.len() > QUICK_COUNT {
                egui::ComboBox::from_id_salt("others")
                    .width(ui.available_width())
                    .selected_text(if let Some(i) = active.filter(|i| *i >= QUICK_COUNT) {
                        display(string(&ps[i], "name"), en)
                    } else {
                        format!(
                            "{} ({})",
                            tr(en, "Other profiles", "Autres profils"),
                            ps.len().saturating_sub(QUICK_COUNT)
                        )
                    })
                    .show_ui(ui, |ui| {
                        for (i, p) in ps.iter().enumerate().skip(QUICK_COUNT) {
                            let ok = p["modelFile"].is_null() || files.contains(&p["modelFile"]);
                            if ui
                                .add_enabled(
                                    ok,
                                    Button::selectable(
                                        active == Some(i),
                                        display(string(p, "name"), en),
                                    ),
                                )
                                .on_disabled_hover_text(format!(
                                    "{} · {}",
                                    tr(en, "Missing model", "Modèle absent"),
                                    string(p, "modelFile")
                                ))
                                .clicked()
                            {
                                choice = Some(i)
                            }
                        }
                    });
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 26.;
                if ui
                    .button(bold(tr(en, "Create profile…", "Créer un profil…")).size(11.5))
                    .clicked()
                {
                    self.name.clear();
                    self.dialog = Some(Dialog::Save);
                }
                if let Some(i) = active {
                    let p = &ps[i];
                    let built = p["builtin"] == true;
                    if (!built || p["customized"] == true)
                        && ui
                            .button(if built {
                                tr(en, "Reset", "Réinitialiser")
                            } else {
                                tr(en, "Delete", "Supprimer")
                            })
                            .clicked()
                    {
                        self.name = string(p, "name").into();
                        self.dialog = Some(Dialog::Delete);
                    }
                }
            });
        });
        if let Some(i) = choice {
            profile(&mut self.draft, &ps[i]);
            self.fields = Default::default();
        }
        tile().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let n = rows(&self.draft["models"]).len();
            let id = ui.make_persistent_id("model-list");
            let mut expanded = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(n == 0);
            ui.spacing_mut().interact_size.y = 19.;
            let row = ui.horizontal(|ui| {
                ui.label(bold(&format!(
                    "{}  {}",
                    if expanded { "▼" } else { "▶" },
                    tr(en, "Models", "Modèles")
                )));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(small(&format!(
                        "{n} {}",
                        if en {
                            "selected"
                        } else if n > 1 {
                            "sélectionnés"
                        } else {
                            "sélectionné"
                        }
                    )));
                });
            });
            if ui
                .interact(row.response.rect, id, egui::Sense::click())
                .clicked()
            {
                expanded = !expanded;
                ui.data_mut(|d| d.insert_temp(id, expanded));
            }
            if expanded {
                let mut all = files.to_vec();
                for item in rows(&self.draft["models"]) {
                    if !all.contains(item) {
                        all.push(item.clone())
                    }
                }
                if all.is_empty() {
                    ui.label(tr(
                        en,
                        "Set the Basalt folder in Advanced and click Scan.",
                        "Indiquez le dossier Basalt dans Avancé, puis cliquez sur Lister.",
                    ));
                }
                for f in all {
                    let mut on = rows(&self.draft["models"]).contains(&f);
                    let label = T::new(f.as_str().unwrap_or_default())
                        .color(if files.contains(&f) { WHITE } else { RED });
                    if ui.checkbox(&mut on, label).changed() {
                        if let Some(list) = self.draft["models"].as_array_mut() {
                            if on {
                                list.push(f)
                            } else {
                                list.retain(|v| *v != f)
                            }
                        }
                    }
                }
            }
        });
        if self.dirty() {
            tile().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 10.;
                let ctx = ui.ctx().clone();
                let saved = config(&self.state);
                let changes = self
                    .draft
                    .as_object()
                    .unwrap()
                    .iter()
                    .filter(|(k, v)| saved[*k] != **v)
                    .count()
                    .max(1);
                ui.label(small(&format!(
                    "{changes} {}",
                    match (en, changes) {
                        (true, 1) => "pending change",
                        (true, _) => "pending changes",
                        (false, 1) => "modification en attente",
                        _ => "modifications en attente",
                    }
                )));
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 7.) / 2.;
                    if ui
                        .add_sized([w, 29.], Button::new(tr(en, "Discard", "Annuler")))
                        .clicked()
                    {
                        self.draft = saved;
                        self.fields = Default::default();
                        self.scanning = None;
                    }
                    if ui
                        .add_sized([w, 29.], Button::new(tr(en, "Save", "Enregistrer")))
                        .clicked()
                    {
                        self.submit(&ctx, "settings")
                    }
                });
                if ui
                    .add_sized(
                        [ui.available_width(), 30.],
                        primary(tr(en, "Save and start", "Enregistrer et démarrer")),
                    )
                    .clicked()
                {
                    self.submit(&ctx, "run")
                }
            });
        }
        tile().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 9.;
            ui.set_min_height(140.);
            tagline(ui, tr(en, "NEXT LAUNCH", "PROCHAIN DÉMARRAGE"));
            let selected = rows(&self.state["presets"])
                .iter()
                .find(|p| matches_profile(&self.draft, p));
            title(
                ui,
                &selected
                    .map(|p| display(string(p, "name"), en))
                    .unwrap_or_else(|| tr(en, "Custom", "Personnalisé").into()),
            );
            for f in rows(&self.draft["models"]) {
                ui.add(
                    egui::Label::new(
                        T::new(f.as_str().unwrap_or_default())
                            .size(12.)
                            .color(gray(208)),
                    )
                    .wrap(),
                );
            }
            let ram = if self.draft["residentExperts"] != true {
                tr(en, "off", "désactivés").into()
            } else if self.draft["residentBudgetGib"].as_f64() == Some(0.) {
                "auto".into()
            } else {
                format!(
                    "{} {}",
                    self.draft["residentBudgetGib"],
                    tr(en, "GiB", "Gio")
                )
            };
            let vision = vision_label(&self.draft["vision"], en);
            let extra = extra_count(&self.draft);
            if settings::has_overrides(&self.draft) {
                if self.advanced {
                    effective_summary(ui, &self.draft, en);
                }
                ui.label(small(&format!(
                    "{} {}",
                    tr(en, "Experts in RAM", "Experts RAM"),
                    ram
                )));
            } else {
                ui.label(small(&format!(
                    "{} tokens · {} · {}\n{} {} · Vision {}",
                    digits(&self.draft["maxContext"], en),
                    string(&self.draft, "kv").to_uppercase(),
                    string(&self.draft, "drafter").to_uppercase(),
                    tr(en, "Experts in RAM", "Experts RAM"),
                    ram,
                    vision
                )));
            }
            if extra > 0 {
                ui.label(small(&format!(
                    "{extra} {}",
                    tr(en, "active advanced options", "options avancées actives")
                )));
            }
            ui.spacing_mut().interact_size.y = 17.;
            egui::CollapsingHeader::new(small(tr(en, "Launch command", "Commande de lancement")))
                .show(ui, |ui| {
                    ui.monospace(string(&self.state, "command"));
                });
        });
    }
    fn json_side(&mut self, ui: &mut Ui) {
        let en = self.en;
        let ctx = ui.ctx().clone();
        let raw = upstream::active(&self.draft);
        tile().show(ui,|ui|{
 ui.set_width(ui.available_width());
 title(ui,"Basalt JSON");
 if raw{
 for (key,label,hint) in [
 ("installDir",tr(en,"Basalt folder","Dossier Basalt"),tr(en,"Trusted installation containing bin/basalt.exe. Used for validation.","Installation fiable contenant bin/basalt.exe. Utilisée pour la validation.")),
 ("apiKeyFile",tr(en,"API key file","Fichier de clé API"),tr(en,"Optional local file path. Never paste the key here.","Chemin local facultatif. Ne collez jamais la clé ici."))]{
 ui.label(label).on_hover_text(hint);
 if let Some(Value::String(v))=self.draft.get_mut(key){ui.text_edit_singleline(v).on_hover_text(hint);}
 }
 for (act,label,hint) in [
 ("check",tr(en,"Check","Vérifier"),tr(en,"Run config check without inference.","Valider avec config check sans inférence.")),
 ("settings",tr(en,"Save","Enregistrer"),tr(en,"Use this JSON for future launches.","Utiliser ce JSON aux prochains démarrages.")),
 ("export",tr(en,"Export · Ctrl+E","Exporter · Ctrl+E"),tr(en,"Save a separate configuration file.","Enregistrer la configuration dans un autre fichier."))]{
 if ui.button(label).on_hover_text(hint).clicked(){self.submit(&ctx,act);}
 }
 if self.dirty(){ui.label(small(tr(en,"Unsaved changes","Modifications en attente")));if ui.button(tr(en,"Restore saved settings","Restaurer les réglages enregistrés")).clicked(){self.dialog=Some(Dialog::Restore);}}
 if ui.button(tr(en,"Guided settings","Réglages guidés")).on_hover_text(tr(en,"Restore the previous guided settings.","Revenir aux réglages guidés précédents.")).clicked(){self.dialog=Some(Dialog::Guided);}
 }else if ui.add_enabled(self.fields.valid(),Button::new(tr(en,"Edit as JSON","Modifier en JSON"))).on_hover_text(tr(en,"Copy guided settings into the full native editor.","Copier les réglages guidés dans l’éditeur complet.")).clicked(){
 match advanced::absolute_config(&self.draft){
 Ok(v)=>{self.draft["upstreamJson"]=json!(format!("{v:#}"));self.fields=Default::default();}
 Err(e)=>self.notify(&localize::error(&format!("{e:#}"),en),true)
 }
 }
 if ui.button(tr(en,"Import JSON","Importer un JSON")).on_hover_text(tr(en,"Open a trusted configuration without starting the server.","Ouvrir une configuration fiable sans démarrer le serveur.")).clicked(){if raw{self.dialog=Some(Dialog::Import)}else{self.send(&ctx,"import",json!({}));}}
 });
    }
    fn live_side(&mut self, ui: &mut Ui) {
        let en = self.en;
        let s = &self.state;
        if s["externalMonitor"] == true {
            tile().show(ui, |ui| {
                title(ui, tr(en, "External server", "Serveur externe"));
                ui.label(small(tr(
                    en,
                    "Read-only monitoring. Manage this server from the process that started it.",
                    "Suivi en lecture seule. Gérez le serveur depuis le programme qui l’a lancé.",
                )));
                ui.monospace(string(s, "apiEndpoint"));
            });
            return;
        }
        tile().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if upstream::active(s) {
                title(ui, "Basalt JSON");
                return;
            }
            tagline(ui, tr(en, "ACTIVE PROFILE", "PROFIL ACTIF"));
            title(
                ui,
                &s["activePreset"]
                    .as_str()
                    .map(|n| display(n, en))
                    .unwrap_or_else(|| tr(en, "Custom", "Personnalisé").into()),
            );
            ui.label(small(tr(
                en,
                "Stop the server to change its settings.",
                "Arrêtez le serveur pour modifier ses réglages.",
            )));
        });
        let load = monitor::models(ui, s, en);
        tile().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if upstream::active(s) {
                ui.monospace(string(s, "upstreamJson"));
                return;
            }
            title(ui, tr(en, "Launch settings", "Réglages de lancement"));
            ui.spacing_mut().item_spacing.y = 5.;
            ui.spacing_mut().interact_size.y = 16.;
            let individual = settings::has_overrides(s);
            if individual {
                effective_summary(ui, s, en);
            }
            for (key, label) in [
                ("maxContext", tr(en, "Context", "Contexte")),
                ("kv", tr(en, "KV cache", "Cache KV")),
                ("vision", "Vision"),
                ("spec", tr(en, "Draft tokens", "Brouillons")),
                ("drafter", tr(en, "Drafter", "Prédicteur")),
                ("useControlVector", tr(en, "Qwen4 vector", "Vecteur Qwen4")),
                (
                    "residentExperts",
                    tr(en, "Resident experts", "Experts résidents"),
                ),
                ("residentBudgetGib", tr(en, "RAM · GiB", "RAM · Gio")),
                (
                    "checkpointPoolMib",
                    tr(en, "Checkpoints · MiB", "Points de reprise · Mio"),
                ),
                (
                    "conversationCacheMib",
                    tr(en, "Conversations · MiB", "Conversations · Mio"),
                ),
                (
                    "vramReserveMib",
                    tr(en, "VRAM reserve · MiB", "Réserve VRAM · Mio"),
                ),
            ] {
                if individual
                    && matches!(
                        key,
                        "maxContext" | "kv" | "vision" | "drafter" | "spec" | "useControlVector"
                    )
                {
                    continue;
                }
                if key == "residentExperts" {
                    ui.separator();
                }
                let v = match key {
                    "maxContext" if !s["engine"]["context"].is_null() => &s["engine"]["context"],
                    "kv" if !s["engine"]["kv"].is_null() => &s["engine"]["kv"],
                    _ => &s[key],
                };
                let val = match v {
                    _ if key == "vision" => vision_label(v, en),
                    Value::Bool(true) => tr(en, "Yes", "Oui").into(),
                    Value::Bool(false) => tr(en, "No", "Non").into(),
                    Value::String(x) if x == "dynamic" => tr(en, "Dynamic", "Dynamique").into(),
                    Value::String(x) => x.clone(),
                    _ => digits(v, en),
                };
                ui.horizontal(|ui| {
                    ui.label(small(label));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(bold(&val).size(12.));
                    });
                });
            }
            ui.separator();
            ui.label(small(&format!(
                "{}\n{}",
                string(s, "installDir"),
                string(s, "command")
            )));
        });
        if s["traceEnabled"] == true {
            if ui
                .button(tr(en, "Save trace", "Enregistrer la trace"))
                .on_hover_text(tr(
                    en,
                    "Write the current trace ring to a JSON file on the server.",
                    "Enregistre le contenu du tampon de trace dans un fichier JSON sur le serveur.",
                ))
                .clicked()
            {
                self.send(ui.ctx(), "trace", json!({}));
            }
        }
        if let Some(model) = load {
            self.send(ui.ctx(), "load", json!({"model":model}))
        }
    }
    fn modal(&mut self, ctx: &Gui) {
        let Some(dialog) = self.dialog else { return };
        let en = self.en;
        let mut submit = false;
        let mut cancel = false;
        let mut discard = false;
        let response=egui::Modal::new(egui::Id::new("confirm")).show(ctx,|ui|{
 ui.set_width(350.);
 match dialog {
 Dialog::Close=>{title(ui,tr(en,"Save before closing?","Enregistrer avant de fermer ?"));ui.label(tr(en,"Unsaved changes will be lost.","Les modifications non enregistrées seront perdues."));}
 Dialog::Restore=>{title(ui,tr(en,"Restore saved settings?","Restaurer les réglages enregistrés ?"));ui.label(tr(en,"This discards the current draft.","Le brouillon actuel sera supprimé."));}
 Dialog::RawStart=>{title(ui,tr(en,"Start with this JSON?","Démarrer avec ce JSON ?"));ui.label(tr(en,"Only continue if you trust all paths, programs and network settings.","Vérifiez les chemins, les programmes et les accès réseau avant de continuer."));}
 Dialog::Guided=>{title(ui,tr(en,"Discard JSON edits?","Abandonner les modifications JSON ?"));ui.label(tr(en,"Guided settings will be restored. Export your JSON first to keep it.","Les réglages guidés seront restaurés. Exportez le JSON pour le conserver."));}
 Dialog::Import=>{title(ui,tr(en,"Replace this JSON?","Remplacer ce JSON ?"));ui.label(tr(en,"Opening a file replaces the current draft.","Ouvrir un fichier remplace le brouillon actuel."));}
 Dialog::Save=>{
 title(ui,tr(en,"Save profile","Enregistrer un profil"));
 ui.label(tr(en,"A matching name replaces that profile. Personal profiles keep the selected model.","Un nom identique remplace le profil. Les profils personnels conservent le modèle sélectionné."));
 ui.add(egui::TextEdit::singleline(&mut self.name).char_limit(40).desired_width(340.).hint_text(tr(en,"Profile name","Nom du profil")));
 },
 Dialog::Delete=>{title(ui,tr(en,"Remove saved profile settings?","Retirer les réglages du profil ?"));ui.label(display(&self.name,en));},
 Dialog::Stop=>{if self.state["placementAtRisk"]==true {ui.label(tr(en,"API-only mode prevents unloading. Recent expert placement changes may be lost.","En mode API seule, le déchargement est indisponible. Les derniers changements de placement peuvent être perdus."));}title(ui,tr(en,"Stop Basalt Ada?","Arrêter Basalt Ada ?"));ui.label(tr(en,"All active requests will be interrupted.","Les requêtes en cours seront interrompues."));}
 }
 ui.horizontal(|ui|{
 cancel=ui.button(tr(en,"Cancel","Annuler")).clicked();
 if dialog==Dialog::Close{
 discard=ui.add_enabled(self.task.is_none(),Button::new(tr(en,"Discard","Abandonner"))).clicked();
 submit=ui.add_enabled(self.task.is_none(),primary(tr(en,"Save","Enregistrer"))).clicked();
 }else{
 submit=ui.add_enabled(dialog!=Dialog::Save||(!self.name.trim().is_empty()&&self.fields.valid()),Button::new(tr(en,"Confirm","Confirmer"))).clicked();}
 });
 });
        if discard {
            self.exit_ready = true;
            return;
        }
        if cancel || response.should_close() {
            self.dialog = None;
            return;
        }
        if submit {
            self.dialog = None;
            if dialog == Dialog::Close {
                self.submit(ctx, "settings");
                self.close_after_save = matches!(self.task, Some(("settings", _)));
                return;
            }
            if dialog == Dialog::Restore {
                self.restore();
                return;
            }
            if dialog == Dialog::RawStart {
                self.send(
                    ctx,
                    if self.dirty() { "run" } else { "start" },
                    self.draft.clone(),
                );
                return;
            }
            if dialog == Dialog::Guided {
                self.draft["upstreamJson"] = json!("");
                self.fields = Default::default();
                return;
            }
            if dialog == Dialog::Import {
                self.send(ctx, "import", json!({}));
                return;
            }
            if dialog == Dialog::Stop {
                self.send(ctx, "stop", json!({}));
                return;
            }
            let mut body = self.draft.clone();
            body["action"] = json!(if dialog == Dialog::Save {
                "save"
            } else {
                "delete"
            });
            body["name"] = json!(self.name.trim());
            self.send(ctx, "presets", body);
        }
    }
    pub fn draw(&mut self, ctx: &Gui) {
        let en = self.en;
        let ready = self.task.is_none() && !self.state.is_null();
        if ready && self.dialog.is_none() && self.project_folder.is_none() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::E)) {
                self.submit(ctx, "export")
            }
            if self.stopped()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F))
            {
                self.advanced = true;
                self.find = true
            }
        }
        let width = ctx.screen_rect().width();
        let margin = (width * 0.0145).clamp(14., 22.).round() as i8;
        let margin = margin.max(14);
        egui::TopBottomPanel::top("bar")
            .show_separator_line(false)
            .exact_height(68.)
            .frame(
                egui::Frame::new()
                    .fill(gray(31))
                    .inner_margin(egui::Margin::symmetric(margin, 12)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                if !ready {
                    ui.disable()
                }
                self.header(ui);
            });
        if self.state.is_null() && self.notice.is_none() {
            return;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(gray(24))
                    .inner_margin(egui::Margin::symmetric(margin, 12)),
            )
            .show(ctx, |ui| {
                if !ready {
                    ui.disable()
                }
                let s = &self.state;
                let stopped = self.stopped();
                let label = if stopped {
                    tr(en, "Server settings", "Configuration du serveur")
                } else {
                    s["served"]
                        .as_array()
                        .and_then(|list| list.iter().find(|m| m["status"] == "loaded"))
                        .and_then(|m| m["id"].as_str())
                        .or_else(|| s["model"].as_str())
                        .or_else(|| s["models"][0].as_str())
                        .unwrap_or("Basalt Ada")
                };
                ui.spacing_mut().item_spacing.y = 10.;
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), if stopped { 19. } else { 22. }),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().interact_size.y = 18.;
                        ui.set_min_height(if stopped { 19. } else { 22. });
                        ui.add(
                            egui::Label::new(bold(label.trim_end_matches(".basalt"))).truncate(),
                        );
                        if let Some(v) = s["engine"]["version"].as_str() {
                            ui.label(small(v));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let summary = if matches!(self.task, Some(("harness", _))) {
                                tr(en, "Waiting for Basalt and launching the harness…", "Attente de Basalt et lancement du harnais…").to_owned()
                            } else if stopped {
                                format!(
                                    "{} · {}",
                                    tr(en, "Local server", "Serveur local"),
                                    string(s, "installDir")
                                )
                            } else {
                                format!(
                                    "{} · {} {}",
                                    clock(s),
                                    rows(&s["pids"]).len(),
                                    tr(en, "processes", "processus")
                                )
                            };
                            ui.add(egui::Label::new(small(&summary)).truncate());
                        });
                    },
                );
                let area = ui.available_rect_before_wrap();
                ui.spacing_mut().interact_size.y = 28.;
                let side = (area.width() * 0.26).clamp(276., 340.).round();
                let mut left = area;
                left.max.x -= side + 12.;
                let mut right = area;
                right.min.x = area.right() - side;
                let mut child = ui.new_child(egui::UiBuilder::new().id_salt("left").max_rect(left));
                egui::ScrollArea::vertical()
                    .id_salt(("main", stopped))
                    .auto_shrink([false, false])
                    .show(&mut child, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.;
                        if stopped && upstream::active(&self.draft) {
                            if std::mem::take(&mut self.find) {
                                ui.ctx().data_mut(|d| {
                                    d.insert_temp(egui::Id::new("upstream-find"), true)
                                });
                            }
                            upstream_ui::show(ui, &mut self.draft, en);
                        } else if stopped {
                            if !self.advanced && settings::has_overrides(&self.draft){
 tile().show(ui,|ui|{
 ui.set_width(ui.available_width());
 effective_summary(ui,&self.draft,en);
 ui.label(small(tr(en,"Individual values take priority over the global settings below. Edit them in Advanced → Adapters.","Ces valeurs priment sur les réglages globaux ci-dessous. Modifiez-les dans Avancé → Adaptateurs.")));
 });
 }
                            let (scan, check) = self.fields.show(
                                ui,
                                &mut self.draft,
                                en,
                                &mut self.advanced,
                                std::mem::take(&mut self.find),
                            );
                            if scan {
                                self.send(ctx, "scan", self.draft.clone())
                            }
                            if check {
                                self.submit(ctx, "check")
                            }
                            monitor::history(ui, &self.state, en);
                        } else {
                            monitor::show(ui, &self.state, en);
                        }
                    });
                let mut child =
                    ui.new_child(egui::UiBuilder::new().id_salt("right").max_rect(right));
                egui::ScrollArea::vertical()
                    .id_salt("side")
                    .auto_shrink([false, false])
                    .show(&mut child, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.;
                        if stopped && upstream::active(&self.draft) {
                            self.json_side(ui)
                        } else if stopped {
                            if self.advanced {
                                self.json_side(ui);
                            }
                            self.sidebar(ui)
                        } else {
                            self.live_side(ui)
                        }
                    });
            });
        if let Some((msg, err, time)) = &self.notice
            && time.elapsed() < Duration::from_secs(if *err { 20 } else { 6 })
        {
            ctx.request_repaint_after(
                Duration::from_secs(if *err { 20 } else { 6 }).saturating_sub(time.elapsed()),
            );
            let clicked = egui::Area::new(egui::Id::new("notice"))
                .anchor(egui::Align2::CENTER_BOTTOM, vec2(0., -18.))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    ui.set_max_width(580.);
                    tile()
                        .fill(if *err {
                            C::from_rgb(72, 38, 38)
                        } else {
                            C::from_rgb(35, 59, 51)
                        })
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(T::new(msg).color(if *err { RED } else { GREEN }))
                                    .wrap()
                                    .sense(egui::Sense::click()),
                            )
                            .clicked()
                        })
                        .inner
                })
                .inner;
            if clicked {
                self.notice = None
            }
        }
        self.modal(ctx);
        self.choose_harness(ctx);
    }
}
pub fn smoke() -> Result<()> {
    let ctx = Gui::default();
    let mut app = Launcher::new(&ctx, 0);
    app.receive(handle("status", &json!({}), 0)?);
    ensure!(app.stopped(), "Expected a stopped server");
    for advanced in [false, true] {
        app.advanced = advanced;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(1130., 765.),
                )),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        ensure!(
            !output.shapes.is_empty() && app.task.is_none(),
            "Native UI self-test failed"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn example(ctx: &Gui) -> Launcher {
        let mut s = settings::defaults();
        settings::apply_presets(&mut s);
        let p = s["presets"][0].clone();
        profile(&mut s, &p);
        s["state"] = json!("stopped");
        s["available"] = json!([p["modelFile"], s["presets"][2]["modelFile"]]);
        let mut app = Launcher::new(ctx, 0);
        app.en = false;
        app.receive(s);
        app
    }
    fn frame(ctx: &Gui, app: &mut Launcher, events: Vec<egui::Event>) {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(1280., 840.),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert!(!out.shapes.is_empty());
    }
    fn click(ctx: &Gui, app: &mut Launcher, x: f32, y: f32) {
        let pos = egui::pos2(x, y);
        frame(ctx, app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }],
            );
        }
    }
    #[test]
    fn harness_picker_is_passive_until_a_client_is_selected() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        assert!(app.harness_blocked().is_none());
        app.project_folder = Some(r"C:\Projects\Test 01".into());
        let saved = app.draft.clone();
        for en in [false, true] {
            app.en = en;
            frame(&ctx, &mut app, vec![]);
            assert!(app.task.is_none());
            assert_eq!(app.draft, saved);
        }
        app.request_close();
        assert!(app.project_folder.is_none() && !app.exit_ready);
        app.draft["maxContext"] = json!(262144);
        assert!(app.harness_blocked().is_none());
        app.draft["maxContext"] = json!(4096);
        assert!(app.harness_blocked().is_some());
        app.restore();
        app.state["state"] = json!("ready");
        assert!(app.harness_blocked().is_none());
        app.state["upstreamJson"] = json!("{}");
        app.restore();
        assert!(app.harness_blocked().is_some());
    }

    #[test]
    fn original_layout_profile_and_tabs() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        frame(&ctx, &mut app, vec![]);
        for (x, y, idx) in [
            (1190., 182., 3usize),
            (1170., 242., 4),
            (1010., 242., 2),
            (997., 182., 1),
        ] {
            click(&ctx, &mut app, x, y);
            assert!(
                matches_profile(&app.draft, &app.state["presets"][idx]),
                "button {idx}"
            );
        }
        assert_eq!(app.draft["maxContext"], 262144);
        assert!(app.dirty());
        click(&ctx, &mut app, 863., 136.);
        assert!(app.advanced);
        let d = app.draft.clone();
        app.en = true;
        app.receive(app.state.clone());
        frame(&ctx, &mut app, vec![]);
        assert_eq!(app.draft, d);
        assert!(app.task.is_none());
    }
    #[test]
    fn visible_monitor_polls_without_focus_and_preserves_drafts() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        app.draft["port"] = json!(9001);
        let mut state = app.state.clone();
        state["state"] = json!("ready");
        app.receive(state);
        assert_eq!(app.draft["port"], 9001);
        assert_eq!(
            app.deadline(false).unwrap() - app.last_poll,
            Duration::from_secs(2)
        );
        app.state["live"] = json!({"state":"reading"});
        assert_eq!(
            app.deadline(false).unwrap() - app.last_poll,
            Duration::from_secs(1)
        );
    }
    #[test]
    fn raw_editor_is_passive() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        app.draft["upstreamJson"] = json!(r#"{"models":[{"model":"other.basalt"}]}"#);
        let before = app.draft.clone();
        for en in [true, false] {
            app.en = en;
            app.find = true;
            frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.draft, before);
        app.submit(&ctx, "run");
        assert!(app.task.is_none() && app.dialog == Some(Dialog::RawStart));
    }
    #[test]
    fn pending_close_and_restore() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        app.draft["upstreamJson"] = json!("{}");
        app.request_close();
        assert!(!app.exit_ready && app.dialog == Some(Dialog::Close));
        app.restore();
        assert!(!app.dirty());
        app.request_close();
        assert!(app.exit_ready);
    }
    #[test]
    fn individual_profile_summary() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        let f = app.draft["models"][0].as_str().unwrap().to_owned();
        app.draft["modelOverrides"][&f] = json!({"settings":{"max-context":262144}});
        assert!(!matches_profile(&app.draft, &app.state["presets"][0]));
        assert_eq!(
            settings::config(&app.draft)["models"][0]["max-context"],
            262144
        );
        assert_eq!(vision_label(&json!("0"), false), "GPU 0");
        assert_eq!(vision_label(&json!(1), true), "GPU 1");
        frame(&ctx, &mut app, vec![]);
    }
    #[test]
    fn vision_and_text_switch_without_changing_user_profiles() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        let saved = app.state["presets"].clone();
        for index in [3, 1, 4, 2, 0] {
            profile(&mut app.draft, &saved[index]);
            let cfg = settings::config(&app.draft);
            assert_eq!(
                cfg["models"][0]["vision"],
                if index >= 3 { "dynamic" } else { "off" }
            );
            assert_eq!(
                cfg["models"][0]["max-context"],
                if index == 0 { 524288 } else { 262144 }
            );
            assert_eq!(
                rows(&saved)
                    .iter()
                    .position(|p| matches_profile(&app.draft, p)),
                Some(index)
            );
            assert!(app.harness_blocked().is_none());
        }
        assert_eq!(app.state["presets"], saved);
    }
    #[test]
    fn nano_profile_roundtrip() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        let file = "Mistral-5-Nano-Preview-MXFP4.basalt";
        let p = app.state["presets"][2].clone();
        assert_eq!(p["name"], "NemoChonk Nano 256K · E2 FP8");
        assert_eq!(p["builtin"], true);
        profile(&mut app.draft, &p);
        let base = settings::config(&app.draft);
        assert_eq!(
            base["models"],
            json!([{
                "model": format!("models/{file}"),
                "alias": "Mistral-5-Nano-Preview-MXFP4",
                "max-context": 262144,
                "kv": "fp8",
                "vision": "off",
                "fit-max-tokens": true,
                "spec": 1,
                "reasoning-effort": "low"
            }])
        );
        assert_eq!(base["server"]["totals-file"], "off");
        app.draft["modelOverrides"][file] = json!({"alias":"nano"});
        profile(&mut app.draft, &p);
        assert!(matches_profile(&app.draft, &p));
        settings::validate_options(&app.draft).unwrap();
        let c = settings::config(&app.draft);
        assert_eq!(
            c["engine"],
            json!({"conversation-cache-disk-mib":0,"resident-budget-gib":16,"vram-reserve-mib":384,"expert-cache":1120,"prompt-cache-root":128})
        );
        assert_eq!(c["models"][0]["alias"], "nano");
        assert_eq!(c["models"][0]["kv"], "fp8");
        assert!(c["models"][0].get("drafter").is_none());
        profile(&mut app.draft, &app.state["presets"][0]);
        assert_eq!(
            settings::config(&app.draft)["engine"]["resident-experts"],
            true
        );
    }
    #[test]
    fn profile_does_not_replace_local_paths() {
        let ctx = Gui::default();
        let mut app = example(&ctx);
        let before = app.draft.clone();
        profile(&mut app.draft, &app.state["presets"][2]);
        for key in ["installDir", "apiKeyFile", "controlVectorFile", "port"] {
            assert_eq!(before[key], app.draft[key]);
        }
        assert_eq!(app.draft["models"][0], app.state["presets"][2]["modelFile"]);
        assert!(matches_profile(&app.draft, &app.state["presets"][2]));
    }
}

#[cfg(test)]
#[path = "visual_tests.rs"]
mod visual_tests;
