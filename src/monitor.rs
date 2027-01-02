//! Native telemetry views. Reads snapshots from the launcher, never polls the server.
use egui::{self, Align2, Color32 as C, FontId, Rect, RichText, Sense, Ui, pos2, vec2};
use serde_json::Value as V;
use std::time::{SystemTime, UNIX_EPOCH};

const DIM: C = C::from_gray(178);
const INK: C = C::from_gray(243);
const LINE: C = C::from_gray(54);
const OK: C = C::from_rgb(136, 209, 159);
const BLUE: C = C::from_rgb(140, 184, 235);
const WARN: C = C::from_rgb(238, 193, 121);

fn rows(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(v: &V) -> &str {
    v.as_str().unwrap_or("—")
}
fn tr(en: bool) -> impl Fn(&'static str, &'static str) -> &'static str {
    move |a, b| if en { a } else { b }
}
fn format_number(value: Option<f64>, places: usize, en: bool) -> String {
    let Some(value) = value else {
        return "—".into();
    };
    let raw = format!("{value:.places$}");
    let (whole, frac) = raw.split_once('.').unwrap_or((&raw, ""));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i != 0 && (whole.len() - i) % 3 == 0 {
            out.push(if en { ',' } else { ' ' });
        }
        out.push(c);
    }
    let frac = frac.trim_end_matches('0');
    if !frac.is_empty() {
        out.push(if en { '.' } else { ',' });
        out.push_str(frac);
    }
    out
}
fn number(v: &V, p: usize, en: bool) -> String {
    format_number(v.as_f64(), p, en)
}
fn n(v: &V, en: bool) -> String {
    number(v, 0, en)
}
fn gb(v: &V, en: bool) -> String {
    format_number(v.as_f64().map(|m| m / 1024.), 1, en)
}
struct Memory {
    used: Option<f64>,
    free: Option<f64>,
    total: Option<f64>,
}
impl Memory {
    fn read(v: &V) -> Self {
        let total = v["totalMiB"].as_f64().filter(|n| *n > 0.);
        let valid = |n: &f64| *n >= 0. && total.is_none_or(|t| *n <= t);
        let used = v["usedMiB"].as_f64().filter(valid);
        let free = v["freeMiB"].as_f64().filter(valid);
        Self {
            used: used.or_else(|| Some(total? - free?)),
            free: free.or_else(|| Some(total? - used?)),
            total,
        }
    }
    fn fraction(&self) -> Option<f64> {
        Some(self.used? / self.total?)
    }
    fn gib(mib: Option<f64>, en: bool) -> String {
        format_number(mib.map(|m| m / 1024.), 1, en)
    }
    fn remaining(&self, en: bool) -> String {
        format!(
            "{} {}",
            Self::gib(self.free, en),
            tr(en)("GiB free", "Gio libres")
        )
    }
    fn summary(&self, name: &str, en: bool) -> String {
        format!(
            "{name} {} {} · {}",
            Self::gib(self.used, en),
            tr(en)("GiB used", "Gio utilisés"),
            self.remaining(en)
        )
    }
    fn stat(&self, title: &'static str, en: bool) -> Stat<'static> {
        let unit = tr(en)("GiB", "Gio");
        let suffix = if self.total.is_some() {
            format!("/ {} {unit}", Self::gib(self.total, en))
        } else {
            unit.to_owned()
        };
        Stat::new(title, Self::gib(self.used, en), suffix).live(
            self.remaining(en),
            if self.free.is_some_and(|f| f < 2048.) {
                WARN
            } else {
                INK
            },
            self.fraction(),
        )
    }
}
fn pct(value: Option<f64>, en: bool) -> String {
    if value.is_some() {
        format!("{} %", format_number(value, 1, en))
    } else {
        "—".into()
    }
}
fn ratio(v: &V, d: &V) -> Option<f64> {
    Some(v.as_f64()? / d.as_f64().filter(|x| *x > 0.)?)
}
fn age(v: &V) -> String {
    let t = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64)
        .saturating_sub(v.as_u64().unwrap_or_default())
        / 1000;
    match t {
        0..60 => format!("{t} s"),
        60..3600 => format!("{} min", t / 60),
        _ => format!("{} h", t / 3600),
    }
}
fn timestamp(v: &V, en: bool) -> Option<String> {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    };
    let ticks = v
        .as_u64()?
        .checked_mul(10_000)?
        .checked_add(116444736000000000)?;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    // The null time zone requests the current Windows time zone.
    unsafe {
        if FileTimeToSystemTime(&file, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0
        {
            return None;
        }
    }
    Some(if en {
        format!(
            "{}/{}/{}, {}:{:02}:{:02} {}",
            local.wMonth,
            local.wDay,
            local.wYear,
            (local.wHour + 11) % 12 + 1,
            local.wMinute,
            local.wSecond,
            if local.wHour >= 12 { "PM" } else { "AM" }
        )
    } else {
        format!(
            "{:02}/{:02}/{} {:02}:{:02}:{:02}",
            local.wDay, local.wMonth, local.wYear, local.wHour, local.wMinute, local.wSecond
        )
    })
}
fn panel(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(C::from_gray(34))
        .corner_radius(9)
        .stroke((1., LINE))
        .inner_margin(egui::Margin::symmetric(13, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.;
            add(ui);
        });
}
fn line(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover())
        .0
}
fn bold(ui: &Ui, size: f32) -> FontId {
    let mut id = egui::TextStyle::Button.resolve(ui.style());
    id.size = size;
    id
}
fn caption(ui: &Ui, r: Rect, name: &str, right: &str) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(name.to_uppercase(), bold(ui, 10.5), DIM);
    job.sections[0].format.extra_letter_spacing = 1.;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(r.left(), r.center().y - galley.size().y / 2.),
        galley,
        DIM,
    );
    ui.painter().text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        right,
        FontId::proportional(11.5),
        DIM,
    );
}
fn meter(ui: &Ui, rect: Rect, f: f64, color: C) {
    ui.painter().rect_filled(rect, 2., C::from_gray(64));
    if f > 0. {
        let mut fill = rect;
        fill.set_width(rect.width() * f.min(1.) as f32);
        ui.painter().rect_filled(fill, 2., color);
    }
}

struct Stat<'a> {
    title: &'a str,
    value: String,
    unit: String,
    detail: String,
    ink: C,
    bar: Option<f64>,
}
impl<'a> Stat<'a> {
    fn new(title: &'a str, value: String, unit: impl Into<String>) -> Self {
        Self {
            title,
            value,
            unit: unit.into(),
            detail: String::new(),
            ink: INK,
            bar: None,
        }
    }
    fn live(mut self, detail: impl Into<String>, ink: C, bar: Option<f64>) -> Self {
        self.detail = detail.into();
        self.ink = ink;
        self.bar = bar;
        self
    }
}
fn stats(ui: &mut Ui, stats: &[Stat<'_>], history: bool) {
    let compact = ui.available_width() < if history { 735. } else { 565. };
    let cols = if compact {
        stats.len() / 2
    } else {
        stats.len()
    };
    let height = if history { 39. } else { 70. };
    for (row, group) in stats.chunks(cols).enumerate() {
        if row > 0 {
            ui.add_space(10.);
        }
        let r = line(ui, height);
        let width = r.width() / cols as f32;
        for (i, s) in group.iter().enumerate() {
            let mut x = r.left() + width * i as f32;
            let right = x + width;
            if i > 0 {
                ui.painter().vline(x, r.y_range(), (1., C::from_gray(61)));
                x += if compact { 8. } else { 13. };
            }
            let y = r.top();
            let p = ui
                .painter()
                .with_clip_rect(Rect::from_min_max(pos2(x, y), pos2(right, r.bottom())));
            let small = FontId::proportional(11.5);
            p.text(
                pos2(x, y + 8.),
                Align2::LEFT_CENTER,
                s.title,
                small.clone(),
                DIM,
            );
            let area = p.text(
                pos2(x, y + 28.),
                Align2::LEFT_CENTER,
                &s.value,
                bold(ui, if history { 16. } else { 17. }),
                s.ink,
            );
            p.text(
                pos2(area.right() + 4., y + 30.),
                Align2::LEFT_CENTER,
                &s.unit,
                FontId::proportional(11.),
                DIM,
            );
            if let Some(q) = s.bar {
                meter(
                    ui,
                    Rect::from_min_size(
                        pos2(x, y + 45.),
                        vec2(right - x - if i + 1 == cols { 0. } else { 12. }, 4.),
                    ),
                    q,
                    if s.ink == INK { BLUE } else { s.ink },
                );
            }
            if !history {
                p.text(pos2(x, y + 62.), Align2::LEFT_CENTER, &s.detail, small, DIM);
            }
        }
    }
}

#[derive(Clone, Default)]
struct Trace {
    start: Option<u64>,
    last_sample: f64,
    points: Vec<f32>,
}
fn reading(s: &V) -> bool {
    s["live"]["state"] == "reading"
        || (s["live"]["state"].is_null()
            && rows(&s["slots"]).iter().any(|slot| {
                slot["processing"] == true && slot["generated"].as_f64().unwrap_or_default() == 0.
            }))
}
fn rate(s: &V) -> &V {
    let l = &s["live"];
    if reading(s) {
        &l["prefillTokPerSec"]
    } else {
        &l["tokPerSec"]
    }
}
#[test]
fn live_reading_is_distinct_from_generation() {
    let mut s =
        serde_json::json!({"live":{"state":"reading","prefillTokPerSec":2400,"tokPerSec":null}});
    assert_eq!(rate(&s), 2400);
    s["live"]["state"] = serde_json::json!("generating");
    s["live"]["tokPerSec"] = serde_json::json!(42);
    assert_eq!(rate(&s), 42);
}
fn chart(ui: &mut Ui, area: Rect, s: &V, en: bool) {
    let t = tr(en);
    let time = ui.input(|i| i.time);
    let start = s["startedAt"].as_u64();
    let points = ui.data_mut(|d| {
        let trace = d.get_temp_mut_or_default::<Trace>(egui::Id::new(("throughput", reading(s))));
        if trace.start != start {
            trace.start = start;
            trace.points.clear();
        }
        if trace.points.is_empty() || time - trace.last_sample >= 2. {
            trace.last_sample = time;
            if trace.points.len() == 60 {
                trace.points.remove(0);
            }
            trace
                .points
                .push(rate(s).as_f64().unwrap_or_default().clamp(0., 1e9) as f32);
        }
        trace.points.clone()
    });
    let peak = points.iter().copied().fold(0., f32::max);
    let rect = Rect::from_min_size(pos2(area.right() - 95., area.top() + 3.), vec2(82., 16.));
    let response = ui.interact(rect, ui.id().with("trace"), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        egui::Stroke::new(1., C::from_gray(69)),
    );
    let line = points
        .iter()
        .enumerate()
        .map(|(i, v)| {
            egui::pos2(
                rect.right() - (points.len() - 1 - i) as f32 * rect.width() / 59.,
                rect.bottom() - v / peak.max(1.) * rect.height(),
            )
        })
        .collect::<Vec<_>>();
    if let Some(point) = line.last() {
        ui.painter().circle_filled(*point, 1., OK);
    }
    if line.len() > 1 {
        ui.painter()
            .add(egui::Shape::line(line, egui::Stroke::new(1.2, OK)));
    }
    response.on_hover_text(format!(
        "{} · {} {peak:.1} tok/s",
        if reading(s) {
            t("Recent prefill", "Lecture récente")
        } else {
            t("Recent generation", "Génération récente")
        },
        t("peak", "pic")
    ));
}

fn performance(ui: &mut Ui, s: &V, en: bool) {
    let t = tr(en);
    let e = &s["engine"];
    let live = &s["live"];
    let a = if s["totals"].is_object() {
        &s["totals"]
    } else {
        &s["runTotals"]
    };
    let ram = &s["ram"];
    let gpu = &s["gpu"];
    let unit = t("GiB", "Gio");
    let accepted = a["draftAcceptance"]
        .as_f64()
        .map(|x| x * 100.)
        .or_else(|| s["recent"][0]["acceptance"].as_f64());
    let active = rate(s).as_f64().is_some_and(|v| v > 0.);
    let progress = if reading(s) {
        rows(&s["slots"])
            .iter()
            .filter(|v| v["processing"] == true)
            .find_map(|v| ratio(&v["prefillDone"], &v["promptTokens"]))
            .map(|p| p.clamp(0., 1.))
    } else {
        None
    };
    let phase = if reading(s) {
        let name = t("Reading", "Lecture");
        progress.map_or_else(
            || name.to_owned(),
            |p| format!("{name} · {:.0} %", p * 100.),
        )
    } else if active || live["state"] == "generating" {
        t("Generation", "Génération").to_owned()
    } else if live["queued"].as_f64().is_some_and(|v| v > 0.) {
        format!("{} {}", n(&live["queued"], en), t("queued", "en attente"))
    } else if live["state"] == "loading" || s["state"] == "loading" {
        t("Loading", "Chargement").to_owned()
    } else if live["state"].is_null() && live["phase"].is_null() {
        t("No live data", "Mesures indisponibles").to_owned()
    } else {
        live["phase"]
            .as_str()
            .unwrap_or(t("Idle", "Au repos"))
            .to_owned()
    };
    let cached = if a["cachedTokens"].is_null() {
        t("Model input", "Entrée du modèle").into()
    } else {
        format!("{} {}", n(&a["cachedTokens"], en), t("cached", "en cache"))
    };
    panel(ui, |ui| {
        let r = line(ui, 22.);
        caption(ui, r, t("Performance", "Performances"), "");
        chart(ui, r, s, en);
        ui.add_space(7.);
        stats(
            ui,
            &[
                Stat::new(
                    t("Current speed", "Débit instantané"),
                    if active {
                        number(rate(s), if reading(s) { 0 } else { 1 }, en)
                    } else {
                        "—".into()
                    },
                    "tok/s",
                )
                .live(phase, OK, progress),
                Stat::new(
                    t("Mean generation", "Génération moyenne"),
                    number(&a["avgGenTokPerSec"], 1, en),
                    "tok/s",
                )
                .live(
                    format!(
                        "{} {}",
                        n(&a["genTokens"], en),
                        t("tokens generated", "tokens produits")
                    ),
                    INK,
                    None,
                ),
                Stat::new(
                    t("Mean prefill", "Lecture moyenne"),
                    n(&a["avgPromptTokPerSec"], en),
                    "tok/s",
                )
                .live(cached, INK, None),
                Stat::new(
                    t("Draft acceptance", "Brouillons retenus"),
                    pct(accepted, en),
                    "",
                )
                .live(
                    format!(
                        "{} · {} tokens",
                        text(&s["drafter"]).to_uppercase(),
                        n(
                            if e["spec"].is_null() {
                                &s["spec"]
                            } else {
                                &e["spec"]
                            },
                            en
                        )
                    ),
                    INK,
                    accepted.map(|a| a / 100.),
                ),
            ],
            false,
        );
        let sep = line(ui, 17.);
        ui.painter()
            .hline(sep.x_range(), sep.center().y, (1., LINE));
        let r = line(ui, 16.);
        let cache = format!(
            "{} · {} {unit}",
            t("Expert cache", "Cache experts"),
            gb(&e["expertCacheMiB"], en)
        );
        let usage = if gpu["utilPct"].is_null() {
            cache
        } else {
            format!(
                "{cache}    {} {}",
                t("GPU utilization", "GPU actif à"),
                pct(gpu["utilPct"].as_f64(), en)
            )
        };
        caption(ui, r, t("Memory and experts", "Mémoire et experts"), &usage);
        ui.add_space(7.);
        let budget = if let Some(cut) = s["residentCut"]["usedGib"].as_f64() {
            format!(
                "{} {} {unit}",
                t("Budget reduced to", "Budget réduit à"),
                format_number(Some(cut), 2, en)
            )
        } else if let Some(v) = s["residentBudgetGib"].as_f64().filter(|v| *v > 0.) {
            format!("Budget · {} {unit}", format_number(Some(v), 1, en))
        } else {
            t("Automatic budget", "Budget automatique").into()
        };
        stats(
            ui,
            &[
                Memory::read(gpu).stat(t("VRAM used", "VRAM utilisée"), en),
                Stat::new(
                    t("Experts in RAM", "Experts en RAM"),
                    gb(&e["ramExpertsMiB"], en),
                    unit,
                )
                .live(budget, INK, ratio(&e["ramExpertsMiB"], &ram["totalMiB"])),
                Stat::new(
                    t("Experts on SSD", "Experts sur SSD"),
                    n(&e["spilledExperts"], en),
                    format!("/ {}", n(&e["totalExperts"], en)),
                )
                .live(
                    t("Read on demand", "Lecture à la demande"),
                    if e["spilledExperts"].as_f64().is_some_and(|v| v > 0.) {
                        WARN
                    } else {
                        INK
                    },
                    ratio(&e["spilledExperts"], &e["totalExperts"]),
                ),
                Memory::read(ram).stat(t("RAM used", "RAM utilisée"), en),
            ],
            false,
        );
    });
}

fn table_row(ui: &mut Ui, values: [String; 8], color: C) {
    let r = line(ui, 27.5);
    if color == OK {
        ui.painter().rect_filled(r, 0., C::from_rgb(35, 53, 42));
    }
    if color != DIM {
        ui.painter().hline(r.x_range(), r.top(), (1., LINE));
    }
    let widths = [0., 0.237, 0.347, 0.456, 0.556, 0.715, 0.868, 0.995];
    for (i, s) in values.iter().enumerate() {
        let x = r.left() + widths[i] * r.width();
        let align = if i == 0 {
            Align2::LEFT_CENTER
        } else {
            Align2::RIGHT_CENTER
        };
        ui.painter().text(
            pos2(x, r.center().y),
            align,
            s,
            FontId::proportional(12.),
            color,
        );
    }
}
fn requests(ui: &mut Ui, s: &V, en: bool) {
    let t = tr(en);
    let slots = rows(&s["slots"]);
    let recent = rows(&s["recent"]);
    let count = s["totals"]["requests"]
        .as_u64()
        .or_else(|| s["runTotals"]["requests"].as_u64())
        .unwrap_or_default();
    panel(ui, |ui| {
        let title = line(ui, 18.);
        ui.painter().text(
            title.left_center(),
            Align2::LEFT_CENTER,
            format!("{} · {count}", t("Requests", "Requêtes")),
            bold(ui, 13.),
            INK,
        );
        for (i, x) in slots.iter().enumerate() {
            let phase = if x["processing"] != true {
                t("idle", "libre")
            } else if x["generated"].as_f64().unwrap_or_default() > 0. {
                t("generating", "génération")
            } else {
                t("prefill", "lecture")
            };
            let r = if i == 0 { title } else { line(ui, 18.) };
            ui.painter().text(
                r.right_center(),
                Align2::RIGHT_CENTER,
                format!(
                    "Slot {} · {phase} · {} {} / {}",
                    n(&x["id"], en),
                    t("Context", "Contexte"),
                    n(&x["ctxUsed"], en),
                    n(&x["nCtx"], en)
                ),
                FontId::proportional(11.5),
                DIM,
            );
            ui.add_space(7.);
            let bar = line(ui, 4.);
            meter(
                ui,
                bar,
                ratio(&x["ctxUsed"], &x["nCtx"]).unwrap_or(0.),
                BLUE,
            );
        }
        ui.add_space(5.);
        if recent.is_empty() && !slots.iter().any(|x| x["processing"] == true) {
            let r = line(ui, 50.);
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                t(
                    "Waiting for the first request",
                    "En attente de la première requête",
                ),
                FontId::proportional(13.),
                DIM,
            );
            return;
        }
        egui::ScrollArea::horizontal()
            .id_salt("request-scroll")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_width(ui.available_width().max(620.));
                table_row(
                    ui,
                    [
                        t("Age", "Âge"),
                        t("Input", "Entrée"),
                        "Cache",
                        t("Output", "Sortie"),
                        "Tok/s",
                        t("First token", "1er token"),
                        t("Accepted", "Acceptés"),
                        "Experts",
                    ]
                    .map(str::to_owned),
                    DIM,
                );
                for x in slots.iter().filter(|x| x["processing"] == true) {
                    let output = if x["generated"].as_f64().unwrap_or_default() > 0. {
                        n(&x["generated"], en)
                    } else {
                        pct(
                            ratio(&x["prefillDone"], &x["promptTokens"]).map(|v| 100. * v),
                            en,
                        )
                    };
                    table_row(
                        ui,
                        [
                            t("Live", "En cours").into(),
                            n(&x["promptTokens"], en),
                            n(&x["reused"], en),
                            output,
                            number(&x["tokPerSec"], 1, en),
                            "—".into(),
                            x["draftLen"]
                                .as_f64()
                                .map(|v| {
                                    format!(
                                        "{}/{}",
                                        format_number(Some(v), 1, en),
                                        t("step", "pas")
                                    )
                                })
                                .unwrap_or_else(|| "—".into()),
                            pct(x["hit"]["vram"].as_f64().map(|v| v * 100.), en),
                        ],
                        OK,
                    );
                }
                for (i, x) in recent.iter().take(5).enumerate() {
                    let when = if !x["at"].is_null() {
                        age(&x["at"])
                    } else if i == 0 {
                        t("Latest", "Dernière").into()
                    } else {
                        format!("−{i}")
                    };
                    table_row(
                        ui,
                        [
                            when,
                            n(&x["promptTokens"], en),
                            n(&x["cached"], en),
                            n(&x["output"], en),
                            number(&x["tokPerSec"], 1, en),
                            x["ttft"]
                                .as_f64()
                                .map(|v| format!("{} s", format_number(Some(v), 2, en)))
                                .unwrap_or_else(|| "—".into()),
                            pct(x["acceptance"].as_f64(), en),
                            pct(x["hit"].as_f64(), en),
                        ],
                        INK,
                    );
                }
            });
    });
}

fn disclosure(ui: &mut Ui, key: &str, title: &str, subtitle: &str, default: bool) -> bool {
    let id = ui.id().with((key, default));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(default);
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 19.), Sense::click());
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    let center = r.left_center() + vec2(4., 0.);
    let arrow = if open {
        [vec2(-4., -3.), vec2(4., -3.), vec2(0., 4.)]
    } else {
        [vec2(-3., -4.), vec2(4., 0.), vec2(-3., 4.)]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        arrow.map(|v| center + v).to_vec(),
        C::from_gray(216),
        egui::Stroke::NONE,
    ));
    ui.painter().text(
        r.left_center() + vec2(14., 0.),
        Align2::LEFT_CENTER,
        title,
        bold(ui, 13.),
        INK,
    );
    ui.painter().text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        subtitle,
        FontId::proportional(11.5),
        DIM,
    );
    open
}
fn logs(ui: &mut Ui, s: &V, en: bool, running: bool) {
    let t = tr(en);
    panel(ui, |ui| {
        if !disclosure(
            ui,
            "monitor-log",
            t("Server log", "Journal du serveur"),
            "",
            running,
        ) {
            return;
        }
        ui.add_space(6.);
        let id = ui
            .id()
            .with(("log-state", s["startedAt"].as_u64(), text(&s["logFile"])));
        type LogState = (usize, Option<std::sync::Arc<V>>);
        let (mut filter, mut paused) = ui.data(|d| d.get_temp::<LogState>(id)).unwrap_or_default();
        ui.spacing_mut().interact_size.y = 26.;
        ui.spacing_mut().button_padding = vec2(8., 4.);
        ui.horizontal(|ui| {
            ui.label(RichText::new(t("Log", "Journal")).size(11.5).color(DIM))
                .on_hover_text(text(&s["logFile"]));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                let label = if paused.is_some() {
                    t("Resume", "Reprendre")
                } else {
                    "Pause"
                };
                if ui.button(RichText::new(label).size(11.5)).clicked() {
                    paused = paused
                        .is_none()
                        .then(|| std::sync::Arc::new(s["log"].clone()));
                }
                for (i, name) in [
                    t("All", "Tout"),
                    t("Requests", "Requêtes"),
                    t("Warnings", "Alertes"),
                ]
                .iter()
                .enumerate()
                .rev()
                {
                    let selected = filter == i;
                    let content =
                        RichText::new(*name)
                            .size(11.5)
                            .color(if selected { OK } else { DIM });
                    let mut button = egui::Button::new(content).frame(false);
                    if selected {
                        button = button
                            .fill(C::from_rgb(48, 61, 52))
                            .stroke(egui::Stroke::NONE);
                    }
                    if ui.add(button).clicked() {
                        filter = i;
                        paused = None;
                    }
                }
            });
        });
        egui::Frame::new()
            .fill(C::from_gray(25))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(89.);
                ui.spacing_mut().item_spacing.y = 2.;
                egui::ScrollArea::vertical()
                    .id_salt(("log-lines", filter))
                    .max_height(164.)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let mut any = false;
                        for line in rows(paused.as_deref().unwrap_or(&s["log"]))
                            .iter()
                            .filter_map(V::as_str)
                        {
                            let key = line.to_ascii_lowercase();
                            let warning = ["warning", "error", "fail"]
                                .iter()
                                .any(|x| key.contains(*x));
                            let request = [" done ", "live ", "request"]
                                .iter()
                                .any(|x| key.contains(*x));
                            if (filter == 1 && !request) || (filter == 2 && !warning) {
                                continue;
                            }
                            any = true;
                            let label = RichText::new(line)
                                .monospace()
                                .size(11.5)
                                .color(if warning { WARN } else { C::from_gray(215) });
                            ui.add(egui::Label::new(label).wrap().selectable(true));
                        }
                        if !any {
                            ui.weak(t("No log entries", "Aucune ligne à afficher."));
                        }
                    });
            });
        ui.data_mut(|d| d.insert_temp(id, (filter, paused)));
    });
}

pub fn models(ui: &mut Ui, s: &V, en: bool) -> Option<String> {
    let t = tr(en);
    let mut load = None;
    let served = rows(&s["served"]);
    let items = if served.is_empty() {
        rows(&s["models"])
    } else {
        served
    };
    panel(ui, |ui| {
        let count = format!(
            "{} {}",
            items.len(),
            t(
                "configured",
                if items.len() > 1 {
                    "configurés"
                } else {
                    "configuré"
                }
            )
        );
        if !disclosure(ui, "monitor-models", t("Models", "Modèles"), &count, true) {
            return;
        }
        ui.add_space(10.);
        ui.spacing_mut().item_spacing.y = 5.;
        egui::ScrollArea::vertical()
            .id_salt("monitor-model-list")
            .max_height(180.)
            .show(ui, |ui| {
                for item in items {
                    let Some(name) = item["id"].as_str().or_else(|| {
                        item.as_str()
                            .map(|f| f.strip_suffix(".basalt").unwrap_or(f))
                    }) else {
                        continue;
                    };
                    let ready = s["state"] == "ready";
                    let status = item["status"].as_str();
                    let active = status == Some("loaded")
                        || (status.is_none() && ready && (items.len() == 1 || s["model"] == name));
                    let (fill, stroke) = if active {
                        (C::from_rgb(41, 46, 51), C::from_rgb(89, 114, 139))
                    } else {
                        (C::from_gray(27), LINE)
                    };
                    egui::Frame::new()
                        .fill(fill)
                        .stroke((1., stroke))
                        .inner_margin(8)
                        .corner_radius(6)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 2.;
                            ui.add(
                                egui::Label::new(RichText::new(name).size(12.).color(INK)).wrap(),
                            );
                            let label = if active {
                                t("Loaded", "Chargé")
                            } else if status == Some("loading") {
                                t("Loading…", "Chargement…")
                            } else if status == Some("failed") {
                                t("Failed", "Échec")
                            } else {
                                t("Available", "Disponible")
                            };
                            ui.label(RichText::new(label).size(11.5).color(if active {
                                OK
                            } else {
                                DIM
                            }));
                            if let Some(error) = item["error"].as_str().filter(|x| !x.is_empty()) {
                                ui.colored_label(WARN, error);
                            }
                            if s["webDisabled"] != true
                                && !served.is_empty()
                                && !active
                                && ready
                                && status != Some("loading")
                                && ui
                                    .button(RichText::new(t("Load", "Charger")).size(11.5))
                                    .clicked()
                            {
                                load = Some(name.to_owned());
                            }
                        });
                }
            });
    });
    load
}
pub fn show(ui: &mut Ui, s: &V, en: bool) -> Option<String> {
    let t = tr(en);
    let warnings = rows(&s["warnings"]);
    if let Some(last) = warnings.last() {
        let heading = format!(
            "{} {} · {}",
            warnings.len(),
            t("engine warnings", "alertes du moteur"),
            text(&last["text"]).chars().take(70).collect::<String>()
        );
        egui::CollapsingHeader::new(RichText::new(heading).color(WARN))
            .id_salt("engine-warnings")
            .show(ui, |ui| {
                for warning in warnings {
                    let mut msg = text(&warning["text"]).to_owned();
                    if let Some(count) = warning["count"].as_u64().filter(|n| *n > 1) {
                        msg.push_str(&format!(" × {count}"));
                    }
                    ui.label(msg);
                }
            });
    }
    performance(ui, s, en);
    requests(ui, s, en);

    if s["externalMonitor"] != true {
        logs(ui, s, en, true);
    }
    None
}

pub fn history(ui: &mut Ui, s: &V, en: bool) {
    let t = tr(en);
    let totals = &s["runTotals"];
    let e = &s["lastRun"]["engine"];
    let unit = t("GiB", "Gio");
    panel(ui, |ui| {
        let date = timestamp(&s["lastRun"]["at"], en).unwrap_or_default();
        let ram = Memory::read(&s["ram"]).summary("RAM", en);
        let vram = Memory::read(&s["gpu"]).summary("VRAM", en);
        let memory = format!("{ram}     {vram}");
        let r = line(ui, 16.);
        let title = t("Last session", "Dernière session");
        let full = if date.is_empty() {
            memory.clone()
        } else {
            format!("{date}     {memory}")
        };
        let width = |ui: &Ui, msg: &str| {
            ui.painter()
                .layout_no_wrap(msg.to_owned(), FontId::proportional(11.5), DIM)
                .size()
                .x
        };
        if width(ui, &full) + 130. <= r.width() {
            caption(ui, r, title, &full);
        } else {
            caption(ui, r, title, &date);
            let lines = if width(ui, &memory) <= r.width() {
                vec![memory]
            } else {
                vec![ram, vram]
            };
            for value in lines {
                let row = line(ui, 16.);
                ui.painter().text(
                    row.right_center(),
                    Align2::RIGHT_CENTER,
                    value,
                    FontId::proportional(11.5),
                    DIM,
                );
            }
        }
        ui.add_space(7.);
        stats(
            ui,
            &[
                Stat::new(t("Requests", "Requêtes"), n(&totals["requests"], en), ""),
                Stat::new(
                    t("Generation", "Génération"),
                    number(&totals["avgGenTokPerSec"], 1, en),
                    "tok/s",
                ),
                Stat::new(
                    t("Prefill", "Lecture"),
                    n(&totals["avgPromptTokPerSec"], en),
                    "tok/s",
                ),
                Stat::new(
                    t("VRAM cache", "Cache VRAM"),
                    gb(&e["expertCacheMiB"], en),
                    unit,
                ),
                Stat::new(
                    t("Experts in RAM", "Experts RAM"),
                    gb(&e["ramExpertsMiB"], en),
                    unit,
                ),
                Stat::new(
                    t("Experts on SSD", "Experts SSD"),
                    n(&e["spilledExperts"], en),
                    "",
                ),
            ],
            true,
        );
    });
    logs(ui, s, en, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn memory_usage_uses_complement_and_never_guesses_missing_capacity() {
        let ram = Memory::read(&json!({"freeMiB":1024,"totalMiB":4096}));
        let gpu = Memory::read(&json!({"usedMiB":3072,"totalMiB":4096}));
        for m in [ram, gpu] {
            assert_eq!(m.fraction(), Some(0.75));
            assert_eq!(m.remaining(true), "1 GiB free");
            assert_eq!(m.stat("RAM utilisée", false).value, "3");
        }
        let incomplete = Memory::read(&json!({"usedMiB":1536}));
        assert_eq!(incomplete.fraction(), None);
        assert_eq!(incomplete.free, None);
        assert_eq!(incomplete.stat("VRAM utilisée", false).value, "1,5");
        assert!(
            Memory::read(&json!({"totalMiB":1,"freeMiB":2}))
                .used
                .is_none()
        );
    }

    #[test]
    fn native_views_render_without_server_or_load_side_effects() {
        let session = json!({
            "state":"ready","startedAt":1,"activePreset":"Basalt officiel 512K",
            "served":[{"id":"model","status":"loaded"},{"id":"other","status":"available"}],
            "live":{"tokPerSec":55.0},"totals":{"requests":1,"draftAcceptance":0.44},
            "slots":[{"id":0,"processing":true,"promptTokens":30,"prefillDone":15}],
            "recent":[{"output":99,"tokPerSec":42.0}],
            "gpu":{"usedMiB":1024,"totalMiB":2048},"ram":{"freeMiB":2000,"totalMiB":4096},
            "warnings":[{"text":"Example warning","count":2}],
            "log":["[server] example"],"lastRun":{"engine":{"expertCacheMiB":2048}}
        });
        for (en, width) in [(true, 1000.), (false, 450.)] {
            let context = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 1200.),
                )),
                ..Default::default()
            };
            let output = context.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert_eq!(show(ui, &session, en), None);
                    assert_eq!(models(ui, &session, en), None);
                    ui.push_id("loading", |ui| {
                        assert_eq!(show(ui, &json!({"state":"loading"}), en), None)
                    });
                    ui.push_id("history", |ui| history(ui, &session, en));
                });
            });
            assert!(!output.shapes.is_empty());
        }
    }
}
