//! Byte-exact edits of one cell in the SpreadsheetML workbooks of the game.
//! Ported from TowerHeart `formats/text/spreadsheet.cpp` (MIT), `rewriteCell`.
//! It is a reader for the game's one layout, not a general XML parser.

use anyhow::{Result, bail};

use super::text_tables::escape_cell_text;

const DECLARATION: &[u8] = b"<?xml version=\"1.0\"?>\r\n";

/// The one table of a workbook; a cell left out is empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

impl Sheet {
    /// Text of the cell at that position, empty past the end of either axis.
    pub fn cell(&self, row: usize, column: usize) -> &str {
        self.rows
            .get(row)
            .and_then(|cells| cells.get(column))
            .map(String::as_str)
            .unwrap_or("")
    }
}

/// Reads the one table of a workbook (TowerHeart `parseSheet`).
pub fn parse_sheet(xml: &str) -> Result<Sheet> {
    let (_, values) = read_layout(xml.as_bytes())?;
    let name = worksheet_name(xml).unwrap_or_default();
    Ok(Sheet { name, rows: values })
}

fn worksheet_name(xml: &str) -> Option<String> {
    let needle = b"ss:Name=\"";
    let bytes = xml.as_bytes();
    let at = find_bytes(bytes, needle, 0)? + needle.len();
    let close = bytes[at..].iter().position(|byte| *byte == b'"')?;
    text_of(&bytes[at..at + close]).ok()
}

/// What `rewriteCell` changed.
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
        CellChange::Emptied => "emptied",
        CellChange::Removed => "removed",
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CellPosition {
    /// Row in the order written, 0 for the first.
    pub row: usize,
    /// Column counted from 0, as `ss:Index` counts from 1.
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CellRewrite {
    /// The whole workbook with the cell changed.
    pub xml: String,
    pub change: CellChange,
    /// What the cell read before, as the sheet reads it.
    pub old_text: String,
}

#[derive(Debug, Clone)]
struct Tag {
    name: String,
    attributes: String,
    closing: bool,
    self_closing: bool,
    begin: usize,
    end: usize,
}

fn scan_tag(xml: &[u8], pos: &mut usize) -> Result<Option<Tag>> {
    while *pos < xml.len() {
        let Some(relative) = xml[*pos..].iter().position(|byte| *byte == b'<') else {
            *pos = xml.len();
            return Ok(None);
        };
        let open = *pos + relative;
        if xml[open..].starts_with(b"<!--") {
            let Some(close) = find_bytes(xml, b"-->", open + 4) else {
                bail!("a workbook comment is not terminated");
            };
            *pos = close + 3;
            continue;
        }
        let mut i = open + 1;
        let mut quoted = false;
        while i < xml.len() && (quoted || xml[i] != b'>') {
            if xml[i] == b'"' {
                quoted = !quoted;
            }
            i += 1;
        }
        if i >= xml.len() {
            bail!("a tag of the workbook is not terminated");
        }
        let body = &xml[open + 1..i];
        *pos = i + 1;
        if body
            .first()
            .is_some_and(|byte| *byte == b'?' || *byte == b'!')
        {
            continue; // declaration, comment or doctype
        }
        let mut body = body;
        let closing = body.first() == Some(&b'/');
        if closing {
            body = &body[1..];
        }
        let self_closing = body.last() == Some(&b'/');
        if self_closing {
            body = &body[..body.len() - 1];
        }
        let space = body.iter().position(|byte| byte.is_ascii_whitespace());
        let (name, attributes) = match space {
            Some(at) => (&body[..at], &body[at..]),
            None => (body, &body[..0]),
        };
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        return Ok(Some(Tag {
            name: text(name),
            attributes: text(attributes),
            closing,
            self_closing,
            begin: open,
            end: i + 1,
        }));
    }
    Ok(None)
}

fn find_bytes(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if start > haystack.len() || needle.is_empty() {
        return None;
    }
    haystack[start..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| start + at)
}

fn attribute(attributes: &str, name: &str) -> Option<String> {
    let bytes = attributes.as_bytes();
    let needle = name.as_bytes();
    let mut from = 0usize;
    while let Some(relative) = find_bytes(bytes, needle, from) {
        let after = relative + needle.len();
        let boundary = relative == 0 || bytes[relative - 1].is_ascii_whitespace();
        if boundary && bytes.get(after) == Some(&b'=') && bytes.get(after + 1) == Some(&b'"') {
            let value_start = after + 2;
            if let Some(close) = bytes[value_start..].iter().position(|byte| *byte == b'"') {
                return Some(
                    String::from_utf8_lossy(&bytes[value_start..value_start + close]).into_owned(),
                );
            }
        }
        from = relative + 1;
    }
    None
}

fn decimal_attribute(attributes: &str, name: &str) -> Result<Option<usize>> {
    let Some(text) = attribute(attributes, name) else {
        return Ok(None);
    };
    if text.is_empty() {
        bail!("a {name} index is not a number");
    }
    let mut value = 0usize;
    for byte in text.bytes() {
        if !byte.is_ascii_digit() || value > (usize::MAX - 9) / 10 {
            bail!("a {name} index is not a number");
        }
        value = value * 10 + (byte - b'0') as usize;
    }
    Ok(Some(value))
}

fn index_attribute(attributes: &str, next: usize, what: &str) -> Result<Option<usize>> {
    let Some(index) = decimal_attribute(attributes, "ss:Index")? else {
        return Ok(None);
    };
    if index == 0 || index - 1 < next {
        bail!("a {what} index runs backwards");
    }
    Ok(Some(index - 1))
}

fn append_utf8(out: &mut String, code: u32) -> Result<()> {
    if code != 0 && code <= 0x10FFFF && !(0xD800..=0xDFFF).contains(&code) {
        out.push(char::from_u32(code).ok_or_else(|| anyhow::anyhow!("invalid XML character"))?);
    }
    Ok(())
}

fn decode_entity(raw: &[u8], start: usize, out: &mut String) -> Result<Option<usize>> {
    let Some(semicolon_rel) = raw[start + 1..].iter().position(|byte| *byte == b';') else {
        return Ok(None);
    };
    let semicolon = start + 1 + semicolon_rel;
    if semicolon == start + 1 {
        return Ok(None);
    }
    let name = String::from_utf8_lossy(&raw[start + 1..semicolon]);
    let end = semicolon + 1;
    match name.as_ref() {
        "amp" => out.push('&'),
        "lt" => out.push('<'),
        "gt" => out.push('>'),
        "quot" => out.push('"'),
        "apos" => out.push('\''),
        other if other.starts_with('#') => {
            let hex =
                other.as_bytes().get(1) == Some(&b'x') || other.as_bytes().get(1) == Some(&b'X');
            let digits = if hex { &other[2..] } else { &other[1..] };
            if digits.is_empty() {
                return Ok(None);
            }
            let mut code = 0u32;
            for byte in digits.bytes() {
                let digit = if byte.is_ascii_digit() {
                    (byte - b'0') as u32
                } else if (b'a'..=b'f').contains(&byte) {
                    (byte - b'a' + 10) as u32
                } else if (b'A'..=b'F').contains(&byte) {
                    (byte - b'A' + 10) as u32
                } else {
                    return Ok(None);
                };
                let base = if hex { 16 } else { 10 };
                if digit >= base || code > 0x10FFFF {
                    return Ok(None);
                }
                code = code * base + digit;
            }
            append_utf8(out, code)?;
        }
        _ => return Ok(None),
    }
    Ok(Some(end))
}

/// Text of a Data element: markup dropped, entities decoded.
fn text_of(raw: &[u8]) -> Result<String> {
    let mut out = String::new();
    let mut i = 0usize;
    while i < raw.len() {
        match raw[i] {
            b'<' => {
                let close = raw[i..].iter().position(|byte| *byte == b'>');
                i = match close {
                    Some(at) => i + at + 1,
                    None => raw.len(),
                };
            }
            b'&' => match decode_entity(raw, i, &mut out)? {
                Some(end) => i = end,
                None => {
                    out.push('&');
                    i += 1;
                }
            },
            byte => {
                out.push(byte as char);
                i += 1;
            }
        }
    }
    Ok(out)
}

fn is_data_tag(name: &str) -> bool {
    name == "Data" || name == "ss:Data"
}

#[derive(Debug, Clone, Default)]
struct CellPlace {
    column: usize,
    begin: usize,
    open_end: usize,
    close_begin: usize,
    end: usize,
    attributes: String,
    self_closing: bool,
    has_index: bool,
    has_formula: bool,
    has_other: bool,
    data_begin: Option<usize>,
    data_open_end: usize,
    data_close_begin: usize,
    data_end: usize,
    data_self_closing: bool,
    data_type: String,
    formatted: bool,
}

#[derive(Debug, Clone, Default)]
struct RowPlace {
    open_end: usize,
    self_closing: bool,
    cells: Vec<CellPlace>,
}

fn line_start_of(xml: &[u8], pos: usize) -> usize {
    let mut i = pos;
    while i > 0 && (xml[i - 1] == b' ' || xml[i - 1] == b'\t') {
        i -= 1;
    }
    if i == 0 || xml[i - 1] != b'\n' {
        return pos;
    }
    i -= 1;
    if i > 0 && xml[i - 1] == b'\r' {
        i -= 1;
    }
    i
}

fn only_index(attributes: &str) -> bool {
    let mut rest = attributes.to_string();
    if let Some(at) = rest.find("ss:Index=\"") {
        let value_at = at + 10;
        if let Some(close) = rest[value_at..].find('"') {
            rest.replace_range(at..value_at + close + 1, "");
        }
    }
    rest.bytes().all(|byte| byte.is_ascii_whitespace())
}

fn blank(text: &[u8]) -> bool {
    text.iter().all(|byte| byte.is_ascii_whitespace())
}

fn check_cell_text(text: &str) -> Result<()> {
    for byte in text.bytes() {
        if byte < 0x20 && byte != b'\n' && byte != b'\t' {
            if byte == b'\r' {
                bail!(
                    "the text holds a carriage return; a line break in a cell is a line feed alone"
                );
            }
            bail!("the text holds the control character {byte}");
        }
    }
    Ok(())
}

/// Layout + values of the one table of a workbook, with byte positions of
/// rows and cells.
fn read_layout(xml: &[u8]) -> Result<(Vec<RowPlace>, Vec<Vec<String>>)> {
    let mut xml = xml;
    while xml.last() == Some(&0) {
        xml = &xml[..xml.len() - 1];
    }
    if !xml.starts_with(DECLARATION) {
        bail!("not a workbook of the game: it does not open on the XML declaration");
    }
    let (mut rows, mut values) = (Vec::new(), Vec::new());
    let (mut row_place, mut row_values) = (RowPlace::default(), Vec::new());
    let mut cell = CellPlace::default();
    let mut value = String::new();
    let mut pos = 0usize;
    let mut have_value = false;
    let mut data_start: Option<usize> = None;
    let mut column = 0usize;
    let mut comment_depth = 0u32;
    let mut tables = 0usize;
    let mut root = true;
    let mut in_table = false;
    let mut in_row = false;
    let mut in_cell = false;

    while let Some(tag) = scan_tag(xml, &mut pos)? {
        if root {
            if tag.name != "Workbook" {
                bail!(
                    "not a workbook of the game: the root element is {}",
                    tag.name
                );
            }
            root = false;
            continue;
        }
        if let Some(start) = data_start {
            if tag.closing && is_data_tag(&tag.name) {
                value = text_of(&xml[start..tag.begin])?;
                have_value = true;
                cell.data_close_begin = tag.begin;
                cell.data_end = tag.end;
                data_start = None;
            } else {
                cell.formatted = true;
            }
            continue;
        }
        if tag.name == "Comment" {
            if tag.closing {
                comment_depth = comment_depth.saturating_sub(1);
            } else if !tag.self_closing {
                comment_depth += 1;
            }
            cell.has_other |= in_cell;
            continue;
        }
        let in_value = in_cell && comment_depth == 0;
        if in_value && !have_value && !tag.closing && is_data_tag(&tag.name) {
            let data_type = attribute(&tag.attributes, "ss:Type")
                .ok_or_else(|| anyhow::anyhow!("cell data of an unexpected type: none"))?;
            if !matches!(data_type.as_str(), "String" | "Number" | "Boolean") {
                bail!("cell data of an unexpected type: {data_type}");
            }
            cell.data_begin = Some(tag.begin);
            cell.data_open_end = tag.end;
            cell.data_type = data_type;
            cell.formatted = tag.attributes.contains("html40");
            if tag.self_closing {
                have_value = true;
                cell.data_self_closing = true;
                cell.data_close_begin = tag.end;
                cell.data_end = tag.end;
            } else {
                data_start = Some(tag.end);
            }
            continue;
        }
        if in_value && tag.name != "Cell" {
            cell.has_other = true;
        }
        // Layout tags.
        if tag.name == "Table" {
            if tag.closing {
                in_table = false;
            } else {
                tables += 1;
                if tables > 1 {
                    bail!("the workbook holds more than one table");
                }
                in_table = !tag.self_closing;
            }
            continue;
        }
        if !in_table {
            continue;
        }
        if tag.name == "Row" {
            if tag.closing {
                if !in_row {
                    bail!("a row ends where none began");
                }
                values.push(std::mem::take(&mut row_values));
                rows.push(std::mem::take(&mut row_place));
                in_row = false;
            } else {
                if in_row {
                    bail!("a row begins inside a row");
                }
                index_attribute(&tag.attributes, rows.len(), "row")?;
                column = 0;
                row_place = RowPlace {
                    open_end: tag.end,
                    self_closing: tag.self_closing,
                    cells: Vec::new(),
                };
                if tag.self_closing {
                    values.push(Vec::new());
                    rows.push(std::mem::take(&mut row_place));
                } else {
                    in_row = true;
                }
            }
            continue;
        }
        if tag.name == "Cell" && in_row {
            if tag.closing {
                if !in_cell {
                    bail!("a cell ends where none began");
                }
                cell.close_begin = tag.begin;
                cell.end = tag.end;
                row_values.resize(column, String::new());
                row_values.push(std::mem::take(&mut value));
                row_place.cells.push(std::mem::take(&mut cell));
                cell = CellPlace::default();
                column += 1;
                value.clear();
                have_value = false;
                in_cell = false;
            } else {
                if in_cell {
                    bail!("a cell begins inside a cell");
                }
                let index = index_attribute(&tag.attributes, column, "cell")?;
                column = index.unwrap_or(column);
                cell = CellPlace {
                    column,
                    begin: tag.begin,
                    open_end: tag.end,
                    attributes: tag.attributes.clone(),
                    self_closing: tag.self_closing,
                    has_index: index.is_some(),
                    has_formula: attribute(&tag.attributes, "ss:Formula").is_some(),
                    ..Default::default()
                };
                if tag.self_closing {
                    cell.close_begin = tag.end;
                    cell.end = tag.end;
                    row_values.resize(column, String::new());
                    row_values.push(String::new());
                    row_place.cells.push(std::mem::take(&mut cell));
                    cell = CellPlace::default();
                    column += 1;
                } else {
                    in_cell = true;
                    have_value = false;
                    value.clear();
                }
            }
        }
    }
    if in_table || in_row || in_cell || data_start.is_some() || comment_depth != 0 {
        bail!("the workbook ends inside an element");
    }
    if tables == 0 {
        bail!("the workbook holds no table");
    }
    Ok((rows, values))
}

#[derive(Debug, Clone)]
struct CellSplice {
    from: usize,
    to: usize,
    with: String,
    change: CellChange,
}

struct CellContext<'a> {
    xml: &'a [u8],
    row: &'a RowPlace,
    cell: Option<&'a CellPlace>,
    previous: Option<&'a CellPlace>,
    next: Option<&'a CellPlace>,
    column: usize,
    escaped: String,
    data: String,
}

fn inserted_cell(at: &CellContext<'_>) -> CellSplice {
    let indexed = at.column != at.previous.map_or(0, |cell| cell.column + 1);
    let mut inserted = String::new();
    if let Some(sibling) = at.next.or(at.previous) {
        let start = line_start_of(at.xml, sibling.begin);
        inserted.push_str(&String::from_utf8_lossy(&at.xml[start..sibling.begin]));
    }
    inserted.push_str("<Cell");
    if indexed {
        inserted.push_str(&format!(" ss:Index=\"{}\"", at.column + 1));
    }
    inserted.push('>');
    inserted.push_str(&at.data);
    inserted.push_str("</Cell>");
    let place = at.previous.map_or(at.row.open_end, |cell| cell.end);
    CellSplice {
        from: place,
        to: place,
        with: inserted,
        change: CellChange::Inserted,
    }
}

fn written_cell(at: &CellContext<'_>) -> CellSplice {
    let cell = at.cell.expect("checked by caller");
    if cell.self_closing {
        let with = format!("<Cell{}>{}</Cell>", cell.attributes, at.data);
        CellSplice {
            from: cell.begin,
            to: cell.end,
            with,
            change: CellChange::Written,
        }
    } else {
        CellSplice {
            from: cell.open_end,
            to: cell.open_end,
            with: at.data.clone(),
            change: CellChange::Written,
        }
    }
}

fn emptied_cell(at: &CellContext<'_>) -> CellSplice {
    let cell = at.cell.expect("checked by caller");
    let data_begin = cell.data_begin.expect("checked by caller");
    let alone = !cell.has_other
        && blank(&at.xml[cell.open_end..data_begin])
        && blank(&at.xml[cell.data_end..cell.close_begin]);
    if !alone {
        return CellSplice {
            from: data_begin,
            to: cell.data_end,
            with: String::new(),
            change: CellChange::Emptied,
        };
    }
    if only_index(&cell.attributes)
        && (at.next.is_none() || at.next.is_some_and(|next| next.has_index))
    {
        return CellSplice {
            from: line_start_of(at.xml, cell.begin),
            to: cell.end,
            with: String::new(),
            change: CellChange::Removed,
        };
    }
    CellSplice {
        from: cell.begin,
        to: cell.end,
        with: format!("<Cell{}/>", cell.attributes),
        change: CellChange::Emptied,
    }
}

fn replaced_data(at: &CellContext<'_>) -> CellSplice {
    let cell = at.cell.expect("checked by caller");
    let data_begin = cell.data_begin.expect("checked by caller");
    if !cell.formatted && cell.data_type == "String" && !cell.data_self_closing {
        CellSplice {
            from: cell.data_open_end,
            to: cell.data_close_begin,
            with: at.escaped.clone(),
            change: CellChange::Replaced,
        }
    } else {
        let change = if cell.formatted || cell.data_type != "String" {
            CellChange::Plain
        } else {
            CellChange::Replaced
        };
        CellSplice {
            from: data_begin,
            to: cell.data_end,
            with: at.data.clone(),
            change,
        }
    }
}

/// Rewrite one cell of a workbook, keeping every other byte as it was.
pub fn rewrite_cell(xml: &str, position: CellPosition, text: &str) -> Result<CellRewrite> {
    check_cell_text(text)?;
    let bytes = xml.as_bytes();
    let (rows, values) = read_layout(bytes)?;
    let row = rows.get(position.row).ok_or_else(|| {
        anyhow::anyhow!(
            "the table has {} rows; there is no row {}",
            rows.len(),
            position.row
        )
    })?;
    if row.self_closing {
        bail!(
            "row {} is written as <Row/>, which holds no cell",
            position.row
        );
    }
    let old_text = values
        .get(position.row)
        .and_then(|cells| cells.get(position.column))
        .cloned()
        .unwrap_or_default();
    let mut cell = None;
    let mut previous = None;
    let mut next = None;
    for each in &row.cells {
        if each.column < position.column {
            previous = Some(each);
        } else if each.column == position.column {
            cell = Some(each);
        } else if next.is_none() {
            next = Some(each);
        }
    }
    let escaped = escape_cell_text(text);
    let data = format!("<Data ss:Type=\"String\">{escaped}</Data>");
    let at = CellContext {
        xml: bytes,
        row,
        cell,
        previous,
        next,
        column: position.column,
        escaped,
        data,
    };
    let splice = match cell {
        None => {
            if text.is_empty() {
                CellSplice {
                    from: 0,
                    to: 0,
                    with: String::new(),
                    change: CellChange::Unchanged,
                }
            } else {
                inserted_cell(&at)
            }
        }
        Some(cell) => {
            if cell.has_formula {
                bail!(
                    "the cell at row {}, column {} holds a formula, whose result the sheet would write again",
                    position.row,
                    position.column + 1
                );
            }
            if cell.data_begin.is_none() {
                if text.is_empty() {
                    CellSplice {
                        from: 0,
                        to: 0,
                        with: String::new(),
                        change: CellChange::Unchanged,
                    }
                } else {
                    written_cell(&at)
                }
            } else if text.is_empty() {
                emptied_cell(&at)
            } else {
                replaced_data(&at)
            }
        }
    };
    let mut out =
        String::with_capacity(bytes.len() - (splice.to - splice.from) + splice.with.len());
    out.push_str(&String::from_utf8_lossy(&bytes[..splice.from]));
    out.push_str(&splice.with);
    out.push_str(&String::from_utf8_lossy(&bytes[splice.to..]));
    Ok(CellRewrite {
        xml: out,
        change: splice.change,
        old_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WB: &str = concat!(
        "<?xml version=\"1.0\"?>\r\n",
        "<Workbook xmlns:ss=\"urn:schemas-microsoft-com:office:spreadsheet\">",
        "<Worksheet ss:Name=\"S\"><Table>",
        "<Row><Cell ss:Index=\"1\"><Data ss:Type=\"String\">Old</Data></Cell></Row>",
        "</Table></Worksheet></Workbook>"
    );

    #[test]
    fn replace_and_roundtrip_restore_original() {
        let rewritten = rewrite_cell(WB, CellPosition { row: 0, column: 0 }, "A&B").unwrap();
        assert_eq!(rewritten.change, CellChange::Replaced);
        assert_eq!(rewritten.old_text, "Old");
        assert!(
            rewritten
                .xml
                .contains("<Data ss:Type=\"String\">A&amp;B</Data>")
        );
        let back = rewrite_cell(&rewritten.xml, CellPosition { row: 0, column: 0 }, "Old").unwrap();
        assert_eq!(back.xml, WB);
    }

    #[test]
    fn inserts_missing_cell() {
        let inserted = rewrite_cell(WB, CellPosition { row: 0, column: 1 }, "x").unwrap();
        assert_eq!(inserted.change, CellChange::Inserted);
        assert!(
            inserted.xml.contains("<Cell")
                && inserted.xml.contains("<Data ss:Type=\"String\">x</Data>")
        );
    }

    #[test]
    fn refuses_formula_and_bad_text() {
        let formula = WB.replace(
            "<Cell ss:Index=\"1\">",
            "<Cell ss:Index=\"1\" ss:Formula=\"=1+1\">",
        );
        assert!(rewrite_cell(&formula, CellPosition { row: 0, column: 0 }, "x").is_err());
        assert!(rewrite_cell(WB, CellPosition { row: 0, column: 0 }, "a\rb").is_err());
    }

    #[test]
    fn parses_sheet() {
        let sheet = parse_sheet(WB).unwrap();
        assert_eq!(sheet.name, "S");
        assert_eq!(sheet.cell(0, 0), "Old");
        assert_eq!(sheet.cell(9, 9), "");
    }
}
