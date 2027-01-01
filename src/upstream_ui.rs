//! Native raw configuration editor. Parsing is shared with save and launch.
use crate::desktop::{tile, title};
use egui::{Align, Color32, Id, Layout, RichText, ScrollArea, TextEdit, Ui};
use serde_json::Value;
use std::{collections::BTreeMap, sync::LazyLock};

fn tr(en: bool, english: &'static str, french: &'static str) -> &'static str {
    if en { english } else { french }
}

struct Entry {
    key: String,
    labels: [String; 4],
    search: String,
}
impl Entry {
    fn localized(&self, en: bool) -> (&str, &str) {
        let start = if en { 0 } else { 2 };
        (&self.labels[start], &self.labels[start + 1])
    }
}
fn normalize(input: &str) -> String {
    input
        .to_lowercase()
        .replace(['é', 'è', 'ê', 'ë'], "e")
        .replace(['à', 'â'], "a")
        .replace(['î', 'ï'], "i")
        .replace(['û', 'ù'], "u")
        .replace('ô', "o")
        .replace('ç', "c")
        .replace('_', "-")
}

static REFERENCE: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let catalog: Vec<Value> = serde_json::from_str(include_str!("catalog.json")).expect("catalog");
    let english: Value = serde_json::from_str(include_str!("english.json")).expect("English help");
    let french: Value = serde_json::from_str(include_str!("aide.json")).expect("French help");
    let mut keys = BTreeMap::<String, [String; 4]>::new();
    for field in catalog {
        let k = field["key"].as_str().expect("setting name");
        let tip = field["help"].as_str().unwrap_or(k);
        // The guided editor uses semicolon-delimited strings. Raw JSON requires arrays.
        let (en_tip, fr_tip) = match k {
            "allowed-host" => (
                "JSON array of additional HTTP Host names. Avoid wildcards that disable host checking.",
                "Tableau JSON de noms HTTP Host supplémentaires. Évitez les jokers qui désactivent la vérification.",
            ),
            "cors-origin" => (
                "JSON array of trusted web origins allowed to call the API. Include the scheme and any port.",
                "Tableau JSON des origines web autorisées à appeler l’API. Incluez le protocole et le port éventuel.",
            ),
            "image-dir" => (
                "JSON array of absolute paths to folders remote clients can read. Keep private documents outside them.",
                "Tableau JSON des chemins absolus des dossiers accessibles à distance. Gardez les documents privés ailleurs.",
            ),
            "image-url-host" => (
                "JSON array of trusted host names with optional ports for remote HTTP or HTTPS media requests.",
                "Tableau JSON des noms d’hôtes de confiance et ports éventuels pour les médias distants HTTP ou HTTPS.",
            ),
            _ => (
                english[k][1].as_str().unwrap_or(tip),
                french[k][1].as_str().unwrap_or(tip),
            ),
        };
        keys.insert(
            k.into(),
            [
                english[k][0].as_str().unwrap_or(k).into(),
                en_tip.into(),
                french[k][0].as_str().unwrap_or(k).into(),
                fr_tip.into(),
            ],
        );
    }
    let upstream: BTreeMap<String, [String; 4]> =
        serde_json::from_str(include_str!("upstream.json")).expect("upstream help");
    keys.extend(upstream);
    keys.into_iter()
        .map(|(key, labels)| {
            let search = normalize(&format!("{} {}", key, labels.join(" ")));
            Entry {
                key,
                labels,
                search,
            }
        })
        .collect()
});

// TextEdit positions count characters. Convert only on hover, accounting for Unicode paths.
fn hovered_key(text: &str, cursor: usize) -> Option<&str> {
    let offset = text.char_indices().nth(cursor)?.0;
    let valid = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let start = text[..offset].trim_end_matches(valid).len();
    let end = text.len() - text[offset..].trim_start_matches(valid).len();
    if start == end
        || !text[..start].ends_with('"')
        || !text[end..].strip_prefix('"')?.trim_start().starts_with(':')
    {
        return None;
    }
    Some(&text[start..end])
}

fn lookup(k: &str) -> Result<usize, usize> {
    let canonical = normalize(k.trim_start_matches('-'));
    REFERENCE.binary_search_by(|entry| entry.key.as_str().cmp(canonical.as_str()))
}
fn reference(ui: &mut Ui, en: bool) {
    let id = Id::new("upstream-query");
    let mut query = ui.data_mut(|d| d.get_temp::<String>(id).unwrap_or_default());
    let focus = ui.data_mut(|d| {
        d.remove_temp::<bool>(Id::new("upstream-find"))
            .unwrap_or_default()
    });
    tile().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            title(ui, tr(en, "Setting reference", "Référence des réglages"));
            let width = (ui.available_width() - 100.).max(90.);
            let search = ui
                .add(
                    TextEdit::singleline(&mut query)
                        .desired_width(width)
                        .hint_text(tr(
                            en,
                            "Search keys and help   Ctrl+F",
                            "Rechercher une clé ou une aide   Ctrl+F",
                        )),
                )
                .on_hover_text(tr(
                    en,
                    "Search in English or French.",
                    "Recherche en anglais ou en français.",
                ));
            if focus {
                search.request_focus();
                search.scroll_to_me(Some(Align::Min));
            }
            if ui
                .small_button("×")
                .on_hover_text(tr(en, "Clear search", "Effacer la recherche"))
                .clicked()
            {
                query.clear();
                search.request_focus();
            }
        });
        let needle = normalize(query.trim().trim_start_matches('-'));
        let results = REFERENCE
            .iter()
            .filter(|e| {
                needle
                    .split_whitespace()
                    .all(|word| e.search.contains(word))
            })
            .collect::<Vec<_>>();
        let count = results.len();
        if count == 0 {
            ui.weak(tr(en, "No matching keys.", "Aucune clé trouvée."));
            return;
        }
        ui.small(format!(
            "{count} / {}   ·   {}",
            REFERENCE.len(),
            tr(
                en,
                "Hover over a key for details.",
                "Survolez une clé pour afficher son aide."
            )
        ));
        ScrollArea::vertical()
            .id_salt("upstream-list")
            .max_height(190.)
            .auto_shrink([false, true])
            .show_rows(ui, 28., results.len(), |ui, range| {
                for &entry in &results[range] {
                    let (name, tip) = entry.localized(en);
                    ui.horizontal(|ui| {
                        let width = ui.available_width() * 0.43;
                        ui.allocate_ui_with_layout(
                            egui::vec2(width, 28.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_min_width(width);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(entry.key.as_str())
                                            .monospace()
                                            .color(Color32::from_rgb(180, 212, 246)),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(tip);
                            },
                        );
                        ui.add(egui::Label::new(name).truncate()).on_hover_text(tip);
                    });
                }
            });
    });
    ui.data_mut(|d| d.insert_temp(id, query));
}

fn paste(ui: &mut Ui, source: &mut String, en: bool) {
    let id = Id::new("upstream-paste");
    let mut armed = ui.data_mut(|d| d.get_temp::<bool>(id).unwrap_or_default());
    if armed {
        if ui
            .button(tr(en, "Cancel", "Annuler"))
            .on_hover_text(tr(en, "Keep current text.", "Conserver le texte actuel."))
            .clicked()
        {
            armed = false;
        }
        if ui
            .button(tr(en, "Replace from clipboard", "Remplacer depuis le presse-papiers"))
            .on_hover_text(tr(
                en,
                "Replaces all edits with clipboard JSON. Only paste a trusted configuration.",
                "Remplace toutes les modifications par le JSON du presse-papiers. Utilisez uniquement des sources fiables.",
            ))
            .clicked()
        {
            let pasted = arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok();
            let pasted = pasted.filter(|s| crate::upstream::parse(s).is_ok());
            let valid = pasted.is_some();
            if let Some(text) = pasted {
                *source = text;
            }
            ui.data_mut(|d| d.insert_temp(Id::new("upstream-paste-error"), !valid));
            armed = false;
        }
    } else if ui
        .button(tr(en, "Paste JSON", "Coller le JSON"))
        .on_hover_text(tr(
            en,
            "Import a complete JSON document. Use Ctrl+V inside the editor to paste a selection.",
            "Importez un document JSON complet. Utilisez Ctrl+V dans l’éditeur pour coller un extrait.",
        ))
        .clicked()
    {
        armed = true;
    }
    ui.data_mut(|d| d.insert_temp(id, armed));
}

pub fn show(ui: &mut Ui, draft: &mut Value, en: bool) {
    let Some(Value::String(source)) = draft.get_mut("upstreamJson") else {
        return;
    };
    tile().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui|{
            title(ui,tr(en,"Basalt JSON","JSON Basalt"));
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|paste(ui,source,en));
        });
        ui.colored_label(Color32::from_rgb(238,196,129),tr(en,
            "This JSON overrides guided settings. Only use trusted files. A configuration can run programs, access local paths or expose network services.",
            "Ce JSON remplace les réglages guidés. Utilisez uniquement des fichiers fiables. Une configuration peut exécuter des programmes, accéder à des fichiers ou exposer des services réseau."));
        ui.weak(tr(en,
            "Paths resolve from the Basalt folder. Support depends on the installed engine, model and platform. Check before starting.",
            "Les chemins sont relatifs au dossier Basalt. La compatibilité dépend du moteur installé, du modèle et de la plateforme. Vérifiez avant de démarrer."));
        ScrollArea::vertical().id_salt("upstream-editor").max_height(330.).auto_shrink([false,true]).show(ui,|ui|{
            let out=TextEdit::multiline(&mut *source).code_editor().id_salt("upstream-text")
                .desired_rows(13).desired_width(f32::INFINITY).cursor_at_end(false)
                .font(egui::FontId::monospace(13.)).show(ui);
            if out.response.changed(){
                // Keep raw mode active when Ctrl+A / Delete clears the entire document.
                if source.is_empty(){source.push(' ');}
                ui.data_mut(|d|{
                    d.insert_temp(Id::new("upstream-paste-error"),false);
                    d.insert_temp(Id::new("upstream-paste"),false)
                });
            }
            if let Some(pos)=out.response.hover_pos(){
                let index=out.galley.cursor_from_pos(pos-out.galley_pos).index;
                if let Some(k)=hovered_key(source,index)
                    && let Ok(i)=lookup(k){
                    let (name,tip)=REFERENCE[i].localized(en);
                    out.response.on_hover_text(format!("{name}\n{tip}"));
                }else{
                    out.response.on_hover_text(tr(en,
                        "Edit JSON directly. Hover over a key for help. Ctrl+F opens the reference.",
                        "Modifiez le JSON directement. Survolez une clé pour consulter son aide. Ctrl+F ouvre la référence."));
                }
            }
        });
        if ui.data_mut(|d|d.get_temp::<bool>(Id::new("upstream-paste-error")).unwrap_or_default()){
            ui.colored_label(ui.visuals().error_fg_color,tr(en,
                "Clipboard unavailable or invalid JSON object. The previous text is unchanged.",
                "Presse-papiers inaccessible ou objet JSON invalide. Le texte précédent est conservé."));
        }
        match crate::upstream::parse(source){
            Ok(v) if v.is_object()=>{ui.colored_label(Color32::from_rgb(146,219,176),tr(en,
                "JSON syntax OK   ·   Engine validation required",
                "Syntaxe JSON valide   ·   Validation par le moteur requise"));},
            Ok(_)=>{ui.colored_label(ui.visuals().error_fg_color,tr(en,
                "Expected a JSON object at the top level.","Le document doit être un objet JSON."));},
            Err(err)=>{
                let message=if let Some(e)=err.downcast_ref::<serde_json::Error>(){
                    if en{format!("Invalid JSON · {e}")}else{
                        format!("Erreur JSON · ligne {}, colonne {} · {}",e.line(),e.column(),if e.is_eof(){"Document incomplet"}else{"Vérifiez les guillemets, virgules et délimiteurs"})
                    }
                } else{crate::localize::error(&format!("{err:#}"),en)};
                ui.colored_label(ui.visuals().error_fg_color,message);
            }
        }
    });
    reference(ui, en);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_key_hit_test() {
        let text = r#"{"alias":"bêta","max-context" : 1024}"#;
        let pos = text.chars().position(|c| c == 'x').unwrap();
        assert_eq!(hovered_key(text, pos), Some("max-context"));
        assert_eq!(hovered_key(text, 10), None);
    }
    #[test]
    fn bilingual_help() {
        assert!(REFERENCE.len() >= 229);
        assert!(lookup("--max_context").is_ok());
        for entry in REFERENCE.iter() {
            assert!(
                entry.labels.iter().all(|v| !v.trim().is_empty()),
                "{}",
                entry.key
            );
        }
    }
}
