//! Localization workbook parser.
//!
//! Unpacked projects keep the original development spreadsheets as Excel 2003
//! XML under `edit/xml/*Language*.xml`. Every row maps one `TEXT ID` to the
//! English line and its FR/DE/ES/IT translations. The game consumes the same
//! ids through the `Language` typed container, so this parser gives the editor
//! a readable, searchable table without touching the binary assets.

use std::collections::BTreeMap;

use anyhow::Result;
use quick_xml::Reader;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};

/// One localized line from a workbook row.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LocalizationEntry {
    /// Stable key used by scripts, quests and voice cues.
    pub text_id: String,
    /// Scene / group id from the workbook.
    pub scene_id: String,
    pub english: String,
    pub french: String,
    pub german: String,
    pub spanish: String,
    pub italian: String,
    /// Workbook the row came from.
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Scene,
    TextId,
    English,
    French,
    German,
    Spanish,
    Italian,
}

fn attribute<'a>(event: &'a quick_xml::events::BytesStart<'a>, key: &[u8]) -> Option<String> {
    event
        .attributes()
        .flatten()
        .find(|attr| {
            let name = attr.key.as_ref();
            name == key || name.rsplit(|b| *b == b':').next() == Some(key)
        })
        .map(|attr| {
            attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .unwrap_or_default()
                .into_owned()
        })
}

fn parse_index(value: Option<String>, previous: usize) -> usize {
    value
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(previous + 1)
}

/// Parse one Excel 2003 XML workbook into localization rows.
///
/// Column positions are read from the header row, so workbooks that add extra
/// notes or translation columns still resolve the five shipped languages.
pub fn parse_localization_workbook(xml: &str, source: &str) -> Result<Vec<LocalizationEntry>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();

    let mut columns: BTreeMap<usize, Column> = BTreeMap::new();
    let mut cells: BTreeMap<usize, String> = BTreeMap::new();
    let mut cell_index = 0usize;
    let mut in_data = false;
    let mut data = String::new();
    let mut entries = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref event)) => match event.name().as_ref() {
                b"Row" => {
                    cells.clear();
                    cell_index = 0;
                }
                b"Cell" => cell_index = parse_index(attribute(event, b"Index"), cell_index),
                b"Data" => {
                    in_data = true;
                    data.clear();
                }
                _ => {}
            },
            Ok(Event::Text(text)) => {
                if in_data {
                    let raw = String::from_utf8_lossy(text.as_ref());
                    match quick_xml::escape::unescape(&raw) {
                        Ok(decoded) => data.push_str(&decoded),
                        Err(_) => data.push_str(&raw),
                    }
                }
            }
            Ok(Event::End(ref event)) => match event.name().as_ref() {
                b"Data" => {
                    if in_data {
                        cells.insert(cell_index, data.trim().to_string());
                        in_data = false;
                    }
                }
                b"Row" => {
                    if columns.is_empty() {
                        for (index, cell) in &cells {
                            let column = match cell.as_str() {
                                "SCENE ID" => Some(Column::Scene),
                                "TEXT ID" => Some(Column::TextId),
                                "TEXT / SPEECH" => Some(Column::English),
                                "FRENCH" => Some(Column::French),
                                "GERMAN" => Some(Column::German),
                                "SPANISH" => Some(Column::Spanish),
                                "ITALIAN" => Some(Column::Italian),
                                _ => None,
                            };
                            if let Some(column) = column {
                                columns.insert(*index, column);
                            }
                        }
                        continue;
                    }
                    let get = |wanted: Column| -> String {
                        columns
                            .iter()
                            .find(|(_, column)| **column == wanted)
                            .and_then(|(index, _)| cells.get(index))
                            .cloned()
                            .unwrap_or_default()
                    };
                    let text_id = get(Column::TextId);
                    if text_id.is_empty() || text_id == "TEXT ID" {
                        continue;
                    }
                    entries.push(LocalizationEntry {
                        text_id,
                        scene_id: get(Column::Scene),
                        english: get(Column::English),
                        french: get(Column::French),
                        german: get(Column::German),
                        spanish: get(Column::Spanish),
                        italian: get(Column::Italian),
                        source: source.to_string(),
                    });
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(e.into()),
            _ => {}
        }
        buf.clear();
    }

    Ok(entries)
}

/// Serialize a workbook (or a merged set of rows) to JSON.
pub fn export_localization_to_json(entries: &[LocalizationEntry]) -> Result<String> {
    Ok(serde_json::to_string_pretty(entries)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_workbooks_parse_real_rows() {
        let path = std::path::Path::new(
            "E:/Games/SteamLibrary/steamapps/common/Overlord/Resources/zzzzzzzz/game/System_refactored/edit/xml/d__overlordtest_language_resources_system.xml.xml",
        );
        let Ok(xml) = std::fs::read_to_string(path) else {
            return;
        };
        let entries =
            parse_localization_workbook(&xml, "system.xml").expect("parse shipped workbook");
        assert!(entries.len() > 100, "only {} rows", entries.len());
        for entry in entries.iter().take(5) {
            println!(
                "{} | {} | {} | {} | {} | {}",
                entry.text_id,
                entry.english,
                entry.french,
                entry.german,
                entry.spanish,
                entry.italian
            );
        }
    }

    #[test]
    fn parses_header_columns_and_translations() {
        let xml = r#"<?xml version="1.0"?>
<Workbook xmlns:ss="urn:schemas-microsoft-com:office:spreadsheet">
 <Table>
  <Row><Cell><Data ss:Type="String">SCENE ID</Data></Cell><Cell><Data ss:Type="String">TEXT ID</Data></Cell><Cell ss:Index="6"><Data ss:Type="String">TEXT / SPEECH</Data></Cell><Cell ss:Index="9"><Data ss:Type="String">FRENCH</Data></Cell><Cell><Data ss:Type="String">GERMAN</Data></Cell><Cell><Data ss:Type="String">SPANISH</Data></Cell><Cell><Data ss:Type="String">ITALIAN</Data></Cell></Row>
  <Row><Cell><Data ss:Type="String">AREA</Data></Cell><Cell><Data ss:Type="String">GREETING</Data></Cell><Cell ss:Index="6"><Data ss:Type="String">Hello</Data></Cell><Cell ss:Index="9"><Data ss:Type="String">Bonjour</Data></Cell><Cell><Data ss:Type="String">Hallo</Data></Cell><Cell><Data ss:Type="String">Hola</Data></Cell><Cell><Data ss:Type="String">Ciao</Data></Cell></Row>
 </Table>
</Workbook>"#;
        let entries = parse_localization_workbook(xml, "test.xml").expect("parse workbook");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].text_id, "GREETING");
        assert_eq!(entries[0].scene_id, "AREA");
        assert_eq!(entries[0].english, "Hello");
        assert_eq!(entries[0].french, "Bonjour");
        assert_eq!(entries[0].german, "Hallo");
        assert_eq!(entries[0].spanish, "Hola");
        assert_eq!(entries[0].italian, "Ciao");
    }
}
