wit_bindgen::generate!({ path: "wit", world: "panel-plugin" });

use craft::plugin::types::{FieldFailure, PluginError};
use craft::plugin::user_storage;
use craft::plugin::ui::{
    Column, Declarations, DockZone, Field, FieldKind, FormSpec, Layout, Node, PanelSpec, SelectionMode, TableSpec, Widget,
};
use exports::craft::plugin::entry::Guest as EntryGuest;
use exports::craft::plugin::ui_provider::Guest as UiGuest;
use serde_json::{Value, json};

struct Plugin;

impl EntryGuest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        match entry.as_str() {
            "liste" | "afficher" => {
                show_rows("", false)?;
                liste()
            }
            "filtrer" => {
                let query = query_from(&params);
                show_rows(&query, true)?;
                Ok(json!({"recherche": query}).to_string())
            }
            "choisir" => choisir(&params),
            "ouvrir" => ouvrir(&params),
            _ => Err(invalid("entry", format!("entrée inconnue : {entry}"))),
        }
    }
}

impl UiGuest for Plugin {
    fn describe() -> Declarations {
        Declarations {
            ui_version: 1,
            panels: vec![PanelSpec {
                id: "plugiciels".into(),
                title: "Plugiciels".into(),
                zones: vec![DockZone::Left],
                layout: layout(),
            }],
            workspaces: vec![],
        }
    }

    fn on_event(_event: craft::plugin::ui::UiEvent) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_enter(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_exit(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }
}

fn layout() -> Layout {
    Layout {
        root: 0,
        nodes: vec![
            Node { widget: Widget::Group(vec![1, 2]) },
            Node {
                widget: Widget::Form(FormSpec {
                    bind: "/filtre".into(),
                    fields: vec![Field {
                        key: "q".into(),
                        label: "Rechercher".into(),
                        kind: FieldKind::Text,
                        choices: vec![],
                        on_change: Some("filtrer".into()),
                    }],
                }),
            },
            Node {
                widget: Widget::Table(TableSpec {
                    bind: "/liste".into(),
                    row_id: "id".into(),
                    columns: vec![Column {
                        key: "nom".into(),
                        label: "Plugiciel".into(),
                        unit: None,
                    }],
                    select: SelectionMode::Single,
                    on_select: Some("choisir".into()),
                    on_edit: None,
                }),
            },
        ],
    }
}

fn liste() -> Result<String, PluginError> {
    Ok(json!({
        "texte": "Le panneau Plugiciels est en bas à gauche. La recherche filtre la liste, un clic ouvre le plugiciel."
    })
    .to_string())
}

fn choisir(params: &str) -> Result<String, PluginError> {
    let parsed: Value = serde_json::from_str(params).unwrap_or_else(|_| json!({}));
    let row = parsed
        .get("row")
        .and_then(|v| v.as_str())
        .or_else(|| parsed.get("outil").and_then(|v| v.as_str()))
        .ok_or_else(|| invalid("row", "choisis un plugiciel dans la liste"))?;
    ouvrir_cible(row)
}

fn ouvrir(params: &str) -> Result<String, PluginError> {
    let parsed: Value = serde_json::from_str(params).map_err(|e| invalid("params", e))?;
    let cible = parsed.get("cible").and_then(|v| v.as_str()).ok_or_else(|| invalid("cible", "choisis un plugiciel"))?;
    ouvrir_cible(cible)
}

fn ouvrir_cible(cible: &str) -> Result<String, PluginError> {
    if cible.is_empty() {
        return Err(invalid("cible", "la liste n'est pas encore prête"));
    }
    if cible == "calculatrice/ouvrir" {
        return Ok(json!({
            "texte": "Pascaline est déjà en bas à gauche, dans cette colonne."
        })
        .to_string());
    }
    let (plugin, entry) = cible.split_once('/').ok_or_else(|| invalid("cible", "attendu plugin/entree"))?;
    if !ident(plugin) || !ident(entry) {
        return Err(invalid("cible", "attendu plugin/entree"));
    }
    demander(plugin, entry)
}

fn ident(value: &str) -> bool {
    !value.is_empty() && value.len() <= 64 && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Ask the desktop launcher to click this plugin the way the Plugins menu does.
/// A guest cannot open another plugin's dialog itself.
/// The launcher copies each ticket it takes into "lance"; a ticket left there unanswered means it is not running.
fn demander(plugin: &str, entry: &str) -> Result<String, PluginError> {
    let previous = recall("lancer")?;
    if let Some(previous) = previous.as_deref() {
        if recall("lance")?.as_deref() != Some(previous) {
            return Err(invalid(
                "lanceur",
                "le clic précédent n'a pas encore été pris par le lanceur des plugiciels. S'il ne se passe rien, le lanceur est arrêté : relance-le, ou passe par le menu Plugins.",
            ));
        }
    }
    let next = previous
        .as_deref()
        .and_then(|value| value.rsplit('/').next())
        .and_then(|ticket| ticket.parse::<u64>().ok())
        .unwrap_or(0)
        .saturating_add(1);
    let lancer = format!("{plugin}/{entry}/{next}");
    remember("lancer", &lancer)?;
    Ok(json!({"lancer": lancer}).to_string())
}

/// The desktop launcher writes this list from the plugins SolidCraft actually has.
/// A read entry, including the design.changed listener, can read it and must not call plugin.list.
fn catalogue() -> Result<Vec<(String, String)>, PluginError> {
    let Some(raw) = recall_raw("catalogue")? else {
        return Ok(Vec::new());
    };
    let parsed: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    let parsed = match parsed.as_str() {
        Some(text) => serde_json::from_str(text).unwrap_or(Value::Null),
        None => parsed,
    };
    let Some(items) = parsed.as_array() else {
        return Ok(Vec::new());
    };
    let mut rows = Vec::new();
    for item in items {
        let Some(id) = item.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(nom) = item.get("nom").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some((plugin, entry)) = id.split_once('/') else {
            continue;
        };
        if ident(plugin) && ident(entry) && !nom.is_empty() {
            rows.push((id.to_string(), nom.to_string()));
        }
    }
    Ok(rows)
}

fn show_rows(query: &str, clear: bool) -> Result<(), PluginError> {
    let mut cells = Vec::new();
    let mut row = 0u32;
    let listed = catalogue()?;
    if listed.is_empty() && query.trim().is_empty() {
        cells.push(cell("/liste/0/id", ""));
        cells.push(cell("/liste/0/nom", "Indexation des plugiciels…"));
    }
    for (id, nom) in &listed {
        let (plugin, entry) = id.split_once('/').unwrap_or(("", ""));
        let haystack = format!("{nom} {plugin} {entry}");
        if !query.trim().is_empty() && !fuzzy(query, &haystack) {
            continue;
        }
        cells.push(cell(&format!("/liste/{row}/id"), id));
        cells.push(cell(&format!("/liste/{row}/nom"), nom));
        row += 1;
    }
    if clear {
        cells.push(cell("/filtre/q", query));
        let _ = craft::plugin::ui::clear_data("plugiciels");
    }
    craft::plugin::ui::set_data("plugiciels", &cells)
}

fn fuzzy(query: &str, haystack: &str) -> bool {
    let mut available: Vec<char> = fold(haystack).chars().filter(|c| !c.is_whitespace()).collect();
    for letter in fold(query).chars().filter(|c| !c.is_whitespace()) {
        match available.iter().position(|c| *c == letter) {
            Some(index) => {
                available.remove(index);
            }
            None => return false,
        }
    }
    true
}

fn cell(path: &str, text: &str) -> craft::plugin::types::Datum {
    craft::plugin::types::Datum {
        path: path.into(),
        value: craft::plugin::types::Value::Text(text.into()),
    }
}

fn query_from(params: &str) -> String {
    let parsed: Value = serde_json::from_str(params).unwrap_or_else(|_| json!({}));
    parsed
        .pointer("/value/text")
        .and_then(|v| v.as_str())
        .or_else(|| parsed.get("value").and_then(|v| v.as_str()))
        .or_else(|| parsed.get("q").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string()
}

fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

fn remember(key: &str, value: &str) -> Result<(), PluginError> {
    match user_storage::set(key, &json!(value).to_string()) {
        Ok(()) => Ok(()),
        Err(PluginError::PermissionDenied(reason)) => Err(invalid(key, reason)),
        Err(PluginError::Unsupported(reason)) => Err(invalid(key, reason)),
        Err(other) => Err(other),
    }
}

fn recall(key: &str) -> Result<Option<String>, PluginError> {
    match recall_raw(key)? {
        Some(raw) => {
            let parsed: Value = serde_json::from_str(&raw).unwrap_or(Value::String(raw));
            Ok(parsed.as_str().map(str::to_string))
        }
        None => Ok(None),
    }
}

fn recall_raw(key: &str) -> Result<Option<String>, PluginError> {
    match user_storage::get(key) {
        Ok(value) => Ok(value),
        Err(PluginError::PermissionDenied(reason)) => Err(invalid(key, reason)),
        Err(PluginError::Unsupported(reason)) => Err(invalid(key, reason)),
        Err(other) => Err(other),
    }
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.to_string(),
    })
}

export!(Plugin);
