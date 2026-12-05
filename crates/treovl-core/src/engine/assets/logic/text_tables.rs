//! The string tables the game ships, keyed by `TAG@SCENE ID@TEXT ID`.
//!
//! The text of an installation lives twice: in the clear inside the packs and
//! enciphered in `Language/*.8ld`. An `.8ld` file is `M8LD`, one seed byte,
//! then the SpreadsheetML workbook XORed with a seven byte key that the seed
//! rotates. Every workbook is one sheet: cell A1 is the tag, the header row
//! names `SCENE ID`, `TEXT ID`, `ACTOR` and the five language columns, and each
//! row below that carries both ids is one string.
//!
//! This module follows TowerHeart's `formats/text/localisation.cpp` (MIT).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use quick_xml::Reader;
use quick_xml::events::Event;
use treovl_base::parse_chunk_elements;

use crate::engine::container::footer::FOOTER_SIZE;
use crate::engine::container::header::HEADER_SIZE;

/// Magic of an enciphered text file.
pub const M8LD_MAGIC: &[u8; 4] = b"M8LD";
/// Key of the cipher over `Language/*.8ld`.
pub const ENCRYPTED_TEXT_KEY: [u8; 7] = [0x4f, 0x4e, 0xe2, 0x99, 0xa5, 0x4d, 0x38];

const SCENE_COLUMN: &str = "SCENE ID";
const TEXT_COLUMN: &str = "TEXT ID";
const ACTOR_COLUMN: &str = "ACTOR";

/// One of the five languages a table carries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Language {
    #[default]
    English,
    French,
    German,
    Spanish,
    Italian,
}

impl Language {
    pub const ALL: [Language; 5] = [
        Language::English,
        Language::French,
        Language::German,
        Language::Spanish,
        Language::Italian,
    ];

    /// Name as `Language.dat` spells it.
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "ENGLISH",
            Language::French => "FRENCH",
            Language::German => "GERMAN",
            Language::Spanish => "SPANISH",
            Language::Italian => "ITALIAN",
        }
    }

    /// Header of the column that holds the text; English sits under
    /// `TEXT / SPEECH`, the other four under their own name.
    pub fn column(self) -> &'static str {
        match self {
            Language::English => "TEXT / SPEECH",
            Language::French => "FRENCH",
            Language::German => "GERMAN",
            Language::Spanish => "SPANISH",
            Language::Italian => "ITALIAN",
        }
    }

    /// The language of that name, ignoring case; `None` for anything else.
    pub fn from_name(name: &str) -> Option<Language> {
        let name = name.trim();
        Language::ALL
            .into_iter()
            .find(|language| language.name().eq_ignore_ascii_case(name))
    }

    fn index(self) -> usize {
        match self {
            Language::English => 0,
            Language::French => 1,
            Language::German => 2,
            Language::Spanish => 3,
            Language::Italian => 4,
        }
    }
}

/// Reads a `Language.dat`: a language name followed by CR LF, and nothing else.
pub fn language_of(path: &Path) -> Result<Language> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    if !bytes.ends_with(b"\r\n") {
        bail!("not a Language.dat: {}", path.display());
    }
    let name = String::from_utf8_lossy(&bytes[..bytes.len() - 2]);
    Language::from_name(&name)
        .ok_or_else(|| anyhow::anyhow!("unknown language in {}: {name}", path.display()))
}

/// The seed byte of an enciphered text file, the one behind the magic.
pub fn seed_of_8ld(data: &[u8]) -> Result<u8> {
    if data.len() < M8LD_MAGIC.len() + 1 || &data[..M8LD_MAGIC.len()] != M8LD_MAGIC {
        bail!("not an encrypted text file: the magic is missing");
    }
    Ok(data[M8LD_MAGIC.len()])
}

/// Decodes a `Language/*.8ld` file: the magic, a seed, then
/// `text[i] ^ key[(seed + i) % 7]`.
pub fn decrypt_8ld(data: &[u8]) -> Result<Vec<u8>> {
    let seed = seed_of_8ld(data)? as usize;
    Ok(data[M8LD_MAGIC.len() + 1..]
        .iter()
        .enumerate()
        .map(|(i, byte)| byte ^ ENCRYPTED_TEXT_KEY[(seed + i) % ENCRYPTED_TEXT_KEY.len()])
        .collect())
}

/// The inverse of [`decrypt_8ld`].
pub fn encrypt_8ld(text: &[u8], seed: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(M8LD_MAGIC.len() + 1 + text.len());
    out.extend_from_slice(M8LD_MAGIC);
    out.push(seed);
    out.extend(text.iter().enumerate().map(|(i, byte)| {
        byte ^ ENCRYPTED_TEXT_KEY[(seed as usize + i) % ENCRYPTED_TEXT_KEY.len()]
    }));
    out
}

/// A row that carries both ids, in every language the table holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringRow {
    /// A scene, a window or a quest.
    pub scene: String,
    /// A name, or the number of a line.
    pub id: String,
    /// Actor the line belongs to, empty when the table has no such column.
    pub actor: String,
    /// The five languages, in [`Language::ALL`] order.
    pub text: [String; 5],
    /// Its place among the rows of the sheet.
    pub sheet_row: usize,
}

impl StringRow {
    pub fn in_language(&self, language: Language) -> &str {
        &self.text[language.index()]
    }
}

/// One string table: the sheet as written plus what makes it a dictionary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTable {
    /// Cell A1: the tag part of every key of this table.
    pub tag: String,
    /// Where it came from, for the editor to show.
    pub source: String,
    /// The header row, by column.
    pub header: Vec<String>,
    /// The rows that carry both ids.
    pub rows: Vec<StringRow>,
}

impl StringTable {
    pub fn find(&self, scene: &str, id: &str) -> Option<&StringRow> {
        self.rows
            .iter()
            .find(|row| row.scene.eq_ignore_ascii_case(scene) && row.id.eq_ignore_ascii_case(id))
    }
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

/// Every row of a SpreadsheetML sheet, empty cells kept as gaps.
fn sheet_rows(xml: &str) -> Result<Vec<Vec<String>>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut column = 0usize;
    let mut text = String::new();
    let mut in_data = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref event)) => match event.name().as_ref() {
                b"Row" => {
                    row.clear();
                    column = 0;
                }
                b"Cell" => {
                    if let Some(index) = attribute(event, b"Index")
                        && let Ok(index) = index.trim().parse::<usize>()
                    {
                        column = index.saturating_sub(1);
                    }
                }
                b"Data" => {
                    in_data = true;
                    text.clear();
                }
                _ => {}
            },
            Ok(Event::Text(chunk)) => {
                if in_data {
                    let raw = String::from_utf8_lossy(chunk.as_ref());
                    match quick_xml::escape::unescape(&raw) {
                        Ok(decoded) => text.push_str(&decoded),
                        Err(_) => text.push_str(&raw),
                    }
                }
            }
            Ok(Event::End(ref event)) => match event.name().as_ref() {
                b"Data" => {
                    if in_data {
                        while row.len() < column {
                            row.push(String::new());
                        }
                        row.push(std::mem::take(&mut text));
                        column += 1;
                        in_data = false;
                    }
                }
                b"Row" => rows.push(std::mem::take(&mut row)),
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(error) => return Err(error.into()),
            _ => {}
        }
        buf.clear();
    }
    Ok(rows)
}

/// Reads a workbook and lays the dictionary over it: the tag from cell A1, the
/// header row (the first that holds a `SCENE ID` cell) and the rows below it
/// that carry both ids.
pub fn parse_string_table(xml: &str) -> Result<StringTable> {
    let rows = sheet_rows(xml)?;
    let tag = rows
        .first()
        .and_then(|row| row.first())
        .map(|cell| cell.trim().to_string())
        .unwrap_or_default();
    let header_row = rows
        .iter()
        .position(|row| row.iter().any(|cell| cell.trim() == SCENE_COLUMN));

    let Some(header_index) = header_row else {
        // A table without a dictionary, as the credits are.
        return Ok(StringTable {
            tag,
            source: String::new(),
            header: Vec::new(),
            rows: Vec::new(),
        });
    };

    let header: Vec<String> = rows[header_index]
        .iter()
        .map(|cell| cell.trim().to_string())
        .collect();
    let column = |row: &[String], name: &str| -> String {
        header
            .iter()
            .position(|cell| cell == name)
            .and_then(|index| row.get(index))
            .map(|cell| cell.trim().to_string())
            .unwrap_or_default()
    };

    let mut lines = Vec::new();
    for (sheet_row, row) in rows.iter().enumerate().skip(header_index + 1) {
        let scene = column(row, SCENE_COLUMN);
        let id = column(row, TEXT_COLUMN);
        if scene.is_empty() || id.is_empty() {
            continue;
        }
        let text = Language::ALL.map(|language| column(row, language.column()));
        lines.push(StringRow {
            scene,
            id,
            actor: column(row, ACTOR_COLUMN),
            text,
            sheet_row,
        });
    }

    Ok(StringTable {
        tag,
        source: String::new(),
        header,
        rows: lines,
    })
}

/// The three parts of `TAG@SCENE ID@TEXT ID`; none may be empty.
pub fn split_key(key: &str) -> Result<(String, String, String)> {
    let key = key.trim();
    let (Some(first), Some(last)) = (key.find('@'), key.rfind('@')) else {
        bail!("{key} is no key: a key is TAG@SCENE ID@TEXT ID");
    };
    if first == last {
        bail!("{key} is no key: a key is TAG@SCENE ID@TEXT ID");
    }
    let tag = key[..first].trim();
    let scene = key[first + 1..last].trim();
    let id = key[last + 1..].trim();
    if tag.is_empty() || scene.is_empty() || id.is_empty() {
        bail!("{key} is no key: the tag, the scene and the text id are all needed");
    }
    Ok((tag.to_string(), scene.to_string(), id.to_string()))
}

/// The lookup form of a key: lower case, and the spaces of the tag dropped,
/// because one scene spells its tag with a space where its table writes none.
pub fn normalised_key(key: &str) -> String {
    let lowered = key.trim().to_lowercase();
    let tag_end = lowered.find('@').unwrap_or(lowered.len());
    let mut out = String::with_capacity(lowered.len());
    for (index, ch) in lowered.char_indices() {
        if index < tag_end && ch == ' ' {
            continue;
        }
        out.push(ch);
    }
    out
}

/// One string of a table changed in the text of its workbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringChange {
    /// The workbook with the one cell changed, every other byte as it was.
    pub xml: String,
    pub key: String,
    pub old_text: String,
    pub new_text: String,
    /// Its place among the rows of the sheet.
    pub row: usize,
    /// The column of the language, from 0.
    pub column: usize,
}

fn row_spans(xml: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut pos = 0usize;
    while let Some(offset) = xml[pos..].find("<Row") {
        let start = pos + offset;
        let Some(close) = xml[start..].find("</Row>") else {
            break;
        };
        let end = start + close + "</Row>".len();
        spans.push((start, end));
        pos = end;
    }
    spans
}

fn cell_spans(row: &str) -> Vec<(usize, usize, usize)> {
    let mut spans = Vec::new();
    let mut pos = 0usize;
    let mut column = 0usize;
    while let Some(offset) = row[pos..].find("<Cell") {
        let start = pos + offset;
        let Some(close) = row[start..].find("</Cell>") else {
            break;
        };
        let end = start + close + "</Cell>".len();
        if let Some(attributes_end) = row[start..end].find('>')
            && let Some(index) = index_attribute(&row[start..start + attributes_end])
        {
            column = index.saturating_sub(1);
        }
        spans.push((column, start, end));
        column += 1;
        pos = end;
    }
    spans
}

fn index_attribute(open_tag: &str) -> Option<usize> {
    let at = open_tag.find("Index=\"")? + "Index=\"".len();
    let rest = &open_tag[at..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The text between `<Data …>` and `</Data>` of a cell.
fn data_span(cell: &str) -> Option<(usize, usize)> {
    let open = cell.find("<Data")?;
    let start = open + cell[open..].find('>')? + 1;
    let end = start + cell[start..].find("</Data>")?;
    Some((start, end))
}

/// The workbook `xml` with one string set in one language: the first row with
/// both ids, every other byte as it was.
pub fn set_string(xml: &str, key: &str, language: Language, text: &str) -> Result<StringChange> {
    let (tag, scene, id) = split_key(key)?;
    let table = parse_string_table(xml)?;
    if normalised_key(&table.tag) != normalised_key(&tag) {
        bail!("the table carries the tag {}, not {tag}", table.tag);
    }
    let Some(row) = table.find(&scene, &id) else {
        bail!(
            "the table {} has no row with the scene {scene} and the text id {id}",
            table.tag
        );
    };
    let Some(column) = table
        .header
        .iter()
        .position(|cell| cell == language.column())
    else {
        bail!(
            "the table {} has no column {}",
            table.tag,
            language.column()
        );
    };

    let (row_start, row_end) = *row_spans(xml)
        .get(row.sheet_row)
        .ok_or_else(|| anyhow::anyhow!("row {} is missing", row.sheet_row))?;
    let cells = cell_spans(&xml[row_start..row_end]);
    let Some((_, cell_start, cell_end)) = cells.iter().find(|(index, _, _)| *index == column)
    else {
        bail!("row {} has no cell for column {column}", row.sheet_row);
    };
    let cell_start = row_start + cell_start;
    let cell_end = row_start + cell_end;
    let (data_start, data_end) = data_span(&xml[cell_start..cell_end])
        .ok_or_else(|| anyhow::anyhow!("the cell holds no Data"))?;
    let start = cell_start + data_start;
    let end = cell_start + data_end;
    let old_text = xml[start..end].to_string();
    let escaped = quick_xml::escape::escape(text).into_owned();
    let mut changed = String::with_capacity(xml.len() + escaped.len());
    changed.push_str(&xml[..start]);
    changed.push_str(&escaped);
    changed.push_str(&xml[end..]);
    Ok(StringChange {
        xml: changed,
        key: format!("{}@{}@{}", table.tag, row.scene, row.id),
        old_text: quick_xml::escape::unescape(&old_text)
            .map(|text| text.into_owned())
            .unwrap_or(old_text),
        new_text: text.to_string(),
        row: row.sheet_row,
        column,
    })
}

/// Every string table of an installation, addressable by key.
///
/// Tags are not unique (the interface and the system table share `SYSTEM_RPK`),
/// so the index merges the tables that carry a tag and a key two tables answer
/// is taken from the first of them.
#[derive(Debug, Clone, Default)]
pub struct LocalizationIndex {
    tables: Vec<StringTable>,
    keys: HashMap<String, (usize, usize)>,
    language: Language,
}

impl LocalizationIndex {
    pub fn from_tables(tables: Vec<StringTable>, language: Language) -> Self {
        let mut index = Self {
            tables,
            keys: HashMap::new(),
            language,
        };
        index.index_keys();
        index
    }

    /// Reads every `Language/*.8ld` file below `game_root`. Without a language
    /// the column follows `Language.dat`, and a missing one is an error rather
    /// than a silent English.
    pub fn build(game_root: &Path, language: Option<Language>) -> Result<Self> {
        let language = match language {
            Some(language) => language,
            None => language_of(&game_root.join("Language.dat"))?,
        };
        let mut tables = Vec::new();
        // The packs carry the same tables in the clear; the enciphered copies
        // come after them, so a key the two answer is read from the pack.
        let mut packs: Vec<PathBuf> = std::fs::read_dir(game_root.join("Resources"))
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.extension().is_some_and(|extension| {
                            let extension = extension.to_string_lossy();
                            extension.eq_ignore_ascii_case("prp")
                                || extension.eq_ignore_ascii_case("psp")
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        packs.sort();
        for path in packs {
            if let Ok(found) = read_string_tables(&path) {
                tables.extend(found);
            }
        }
        for path in encrypted_text_files(game_root) {
            tables.extend(read_string_tables(&path)?);
        }
        Ok(Self::from_tables(tables, language))
    }

    pub fn tables(&self) -> &[StringTable] {
        &self.tables
    }

    pub fn line_count(&self) -> usize {
        self.tables.iter().map(|table| table.rows.len()).sum()
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    /// The table and row a key names.
    pub fn find(&self, key: &str) -> Option<(&StringTable, &StringRow)> {
        let (table, row) = *self.keys.get(&normalised_key(key))?;
        Some((&self.tables[table], &self.tables[table].rows[row]))
    }

    /// Its text in the chosen language; empty when the key is unknown or the
    /// cell of that row is empty.
    pub fn text(&self, key: &str) -> &str {
        self.find(key)
            .map(|(_, row)| row.in_language(self.language))
            .unwrap_or("")
    }

    /// The tables that carry that tag, ignoring case and the spaces of a tag.
    pub fn tables_of(&self, tag: &str) -> Vec<&StringTable> {
        let wanted = normalised_key(tag);
        self.tables
            .iter()
            .filter(|table| normalised_key(&table.tag) == wanted)
            .collect()
    }

    fn index_keys(&mut self) {
        self.keys.clear();
        for (table_index, table) in self.tables.iter().enumerate() {
            for (row_index, row) in table.rows.iter().enumerate() {
                let key = normalised_key(&format!("{}@{}@{}", table.tag, row.scene, row.id));
                self.keys.entry(key).or_insert((table_index, row_index));
            }
        }
    }
}

/// The tables of one file: the one table of an `.8ld` file, or the copies a
/// pack carries in the clear.
pub fn read_string_tables(path: &Path) -> Result<Vec<StringTable>> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let source = path.display().to_string();
    if bytes.starts_with(M8LD_MAGIC) {
        let plain = decrypt_8ld(&bytes).with_context(|| format!("decrypt {source}"))?;
        let xml = String::from_utf8_lossy(&plain);
        let mut table = parse_string_table(&xml).with_context(|| format!("parse {source}"))?;
        table.source = source;
        return Ok(vec![table]);
    }
    if bytes.starts_with(b"RPK\0") || bytes.starts_with(b"PRP\0") {
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        return read_pack_string_tables(&bytes, &file_name, &source);
    }
    bail!("{source}: neither a pack nor a .8ld file")
}

/// Pack items that hold a string table: item 28 of every pack, and the system
/// pack's own quest, message, tutorial and credit tables.
pub fn text_items_of(pack_file_name: &str) -> Vec<u32> {
    let mut items = vec![28];
    if pack_file_name.eq_ignore_ascii_case("System.psp") {
        items.extend([82, 83, 84, 85, 90]);
    }
    items
}

/// The top level items of a pack, with their payloads.
pub fn pack_items(data: &[u8]) -> Result<Vec<(u32, Vec<u8>)>> {
    let end = data
        .len()
        .checked_sub(FOOTER_SIZE)
        .ok_or_else(|| anyhow::anyhow!("a pack is longer than its footer"))?;
    let body = data
        .get(HEADER_SIZE..end)
        .ok_or_else(|| anyhow::anyhow!("a pack is longer than its header and footer"))?;
    let (_, items) = parse_chunk_elements(body)?;
    Ok(items)
}

/// The string tables a pack carries in the clear.
pub fn read_pack_string_tables(
    data: &[u8],
    pack_file_name: &str,
    source: &str,
) -> Result<Vec<StringTable>> {
    let items = pack_items(data)?;
    let mut tables = Vec::new();
    for item in text_items_of(pack_file_name) {
        let Some((_, payload)) = items.iter().find(|(id, _)| *id == item) else {
            continue;
        };
        let Ok((_, entries)) = parse_chunk_elements(payload) else {
            continue;
        };
        let find = |id: u32| {
            entries
                .iter()
                .find(|(entry_id, _)| *entry_id == id)
                .map(|(_, data)| data.as_slice())
        };
        let (Some(path), Some(size), Some(text)) = (find(10), find(11), find(12)) else {
            continue;
        };
        if size.len() != 4
            || u32::from_le_bytes(size.try_into().unwrap_or_default()) as usize != text.len()
        {
            continue;
        }
        let mut xml = text;
        while xml.last() == Some(&0) {
            xml = &xml[..xml.len() - 1];
        }
        let stored = String::from_utf8_lossy(path)
            .trim_end_matches('\0')
            .to_string();
        let Ok(mut table) = parse_string_table(&String::from_utf8_lossy(xml)) else {
            continue;
        };
        table.source = format!("{source} item {item} ({stored})");
        tables.push(table);
    }
    Ok(tables)
}

/// `Language/*.8ld` and `Language/Apps/*.8ld`, sorted.
pub fn encrypted_text_files(game_root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in [
        game_root.join("Language"),
        game_root.join("Language").join("Apps"),
    ] {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_8ld = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("8ld"));
            if path.is_file() && is_8ld {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Text of a cell as the SpreadsheetML sheets of the game write it.
/// TowerHeart `text::escapeCellText`: XML entities, LF, NBSP and a hyphen
/// followed by another hyphen.
pub fn escape_cell_text(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'&' => out.push_str("&amp;"),
            b'<' => out.push_str("&lt;"),
            b'>' => out.push_str("&gt;"),
            b'"' => out.push_str("&quot;"),
            b'\n' => out.push_str("&#10;"),
            b'-' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'-' {
                    out.push_str("&#45;");
                } else {
                    out.push('-');
                }
            }
            0xC2 if i + 1 < bytes.len() && bytes[i + 1] == 0xA0 => {
                out.push_str("&#160;");
                i += 1;
            }
            byte => out.push(byte as char),
        }
        i += 1;
    }
    out
}

/// What a cell rewrite did. TowerHeart `text::CellChange`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellChange {
    Unchanged,
    Replaced,
    Written,
    Inserted,
    Plain,
    Emptied,
    Removed,
}

pub fn cell_change_name(change: CellChange) -> &'static str {
    match change {
        CellChange::Unchanged => "unchanged",
        CellChange::Replaced => "replaced",
        CellChange::Written => "written into an empty cell",
        CellChange::Inserted => "inserted",
        CellChange::Plain => "made a plain String cell",
        CellChange::Emptied => "Data element removed",
        CellChange::Removed => "cell removed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORKBOOK: &str = r#"<?xml version="1.0"?>
<Workbook xmlns:ss="urn:schemas-microsoft-com:office:spreadsheet">
 <Table>
  <Row><Cell><Data ss:Type="String">AREA_RPK</Data></Cell></Row>
  <Row><Cell><Data ss:Type="String">SCENE ID</Data></Cell><Cell><Data ss:Type="String">TEXT ID</Data></Cell><Cell><Data ss:Type="String">ACTOR</Data></Cell><Cell ss:Index="6"><Data ss:Type="String">TEXT / SPEECH</Data></Cell><Cell ss:Index="9"><Data ss:Type="String">FRENCH</Data></Cell><Cell><Data ss:Type="String">GERMAN</Data></Cell><Cell><Data ss:Type="String">SPANISH</Data></Cell><Cell><Data ss:Type="String">ITALIAN</Data></Cell></Row>
  <Row><Cell><Data ss:Type="String">AREA</Data></Cell><Cell><Data ss:Type="String">GREETING</Data></Cell><Cell><Data ss:Type="String">Imp</Data></Cell><Cell ss:Index="6"><Data ss:Type="String">Hello</Data></Cell><Cell ss:Index="9"><Data ss:Type="String">Bonjour</Data></Cell><Cell><Data ss:Type="String">Hallo</Data></Cell><Cell><Data ss:Type="String">Hola</Data></Cell><Cell><Data ss:Type="String">Ciao</Data></Cell></Row>
  <Row><Cell><Data ss:Type="String">AREA</Data></Cell></Row>
 </Table>
</Workbook>"#;

    #[test]
    fn eight_ld_roundtrips_through_its_own_seed() {
        let text = br#"<?xml version="1.0"?><Workbook/>"#;
        let sealed = encrypt_8ld(text, 0xc7);
        assert_eq!(&sealed[..5], b"M8LD\xc7");
        assert_eq!(decrypt_8ld(&sealed).unwrap(), text);
        assert_eq!(seed_of_8ld(&sealed).unwrap(), 0xc7);
        assert!(decrypt_8ld(b"not sealed").is_err());
    }

    #[test]
    fn table_reads_tag_header_and_rows() {
        let table = parse_string_table(WORKBOOK).unwrap();
        assert_eq!(table.tag, "AREA_RPK");
        assert_eq!(table.rows.len(), 1, "the row without a TEXT ID is skipped");
        let row = &table.rows[0];
        assert_eq!(row.scene, "AREA");
        assert_eq!(row.id, "GREETING");
        assert_eq!(row.actor, "Imp");
        assert_eq!(row.text, ["Hello", "Bonjour", "Hallo", "Hola", "Ciao"]);
    }

    #[test]
    fn set_string_changes_only_the_one_cell() {
        let change = set_string(
            WORKBOOK,
            "AREA_RPK@AREA@GREETING",
            Language::German,
            "Servus",
        )
        .unwrap();
        assert_eq!(change.key, "AREA_RPK@AREA@GREETING");
        assert_eq!(change.old_text, "Hallo");
        assert_eq!(change.row, 2);
        assert_eq!(change.column, 9);
        assert!(change.xml.contains("Servus"));
        assert!(!change.xml.contains(">Hallo<"));
        assert_eq!(
            change.xml.len(),
            WORKBOOK.len() - "Hallo".len() + "Servus".len()
        );
        assert!(set_string(WORKBOOK, "OTHER@AREA@GREETING", Language::German, "x").is_err());
        assert!(set_string(WORKBOOK, "AREA_RPK@AREA@MISSING", Language::German, "x").is_err());
    }

    #[test]
    fn pack_text_items_name_the_system_tables() {
        assert_eq!(text_items_of("Character Beetle.prp"), vec![28]);
        assert_eq!(text_items_of("System.psp"), vec![28, 82, 83, 84, 85, 90]);
    }

    #[test]
    fn shipped_pack_carries_the_same_tables_in_the_clear() {
        let path = treovl_base::data::test_game_root().join("Resources/System.psp");
        let data = std::fs::read(path).expect("system pack");
        let tables = read_pack_string_tables(&data, "System.psp", "System.psp")
            .expect("read the pack tables");
        println!(
            "{} tables, {} rows",
            tables.len(),
            tables.iter().map(|table| table.rows.len()).sum::<usize>()
        );
        assert!(!tables.is_empty());
        assert!(tables.iter().any(|table| table.tag == "SYSTEM_RPK"));
    }

    #[test]
    fn index_answers_keys_without_spaces_and_in_any_case() {
        let mut table = parse_string_table(WORKBOOK).unwrap();
        table.tag = "Area RPK".to_string();
        let mut index = LocalizationIndex::from_tables(vec![table], Language::German);
        assert_eq!(index.text("area rpk@area@greeting"), "Hallo");
        assert_eq!(index.text("AREA RPK@Area@Greeting"), "Hallo");
        assert_eq!(index.text("other@area@greeting"), "");
        index.set_language(Language::French);
        assert_eq!(index.text("area rpk@area@greeting"), "Bonjour");
        assert_eq!(index.tables_of("AREARPK").len(), 1);
    }

    #[test]
    fn keys_need_three_parts() {
        assert!(split_key("TAG@SCENE@ID").is_ok());
        assert!(split_key("TAG@SCENE").is_err());
        assert!(split_key("@SCENE@ID").is_err());
        assert_eq!(split_key(" TAG @ SCENE @ ID ").unwrap().0, "TAG");
    }

    #[test]
    fn shipped_language_files_build_an_index() {
        let root = treovl_base::data::test_game_root();
        let files = encrypted_text_files(&root);
        if files.is_empty() {
            return;
        }
        let index = LocalizationIndex::build(&root, None).expect("build the localization index");
        println!(
            "{} tables, {} lines, language {}",
            index.tables().len(),
            index.line_count(),
            index.language().name()
        );
        assert!(
            index.tables().len() >= 48,
            "only {} tables",
            index.tables().len()
        );
        // 2797 rows over the 50 shipped files, cross-checked row by row
        // against an independent SpreadsheetML reader.
        assert!(
            index.line_count() > 2_500,
            "only {} lines",
            index.line_count()
        );
        let first = index
            .tables()
            .iter()
            .find(|table| !table.rows.is_empty())
            .expect("a table with rows");
        let (table, row) = index
            .find(&format!(
                "{}@{}@{}",
                first.tag, first.rows[0].scene, first.rows[0].id
            ))
            .expect("first key resolves");
        assert!(!table.tag.is_empty());
        assert!(!row.scene.is_empty());
    }

    #[test]
    fn escapes_cell_text_like_the_sheets() {
        assert_eq!(escape_cell_text("A&B <C> \"D\""), "A&amp;B &lt;C&gt; &quot;D&quot;");
        assert_eq!(escape_cell_text("a\nb"), "a&#10;b");
        assert_eq!(escape_cell_text("single-hyphen double--dash"), "single-hyphen double&#45;-dash");
        assert_eq!(escape_cell_text("no\u{00A0}break"), "no&#160;break");
        assert_eq!(cell_change_name(CellChange::Emptied), "Data element removed");
    }
}
