//! Window layouts from `Interface.prp` (item 39, records of class 35,0,113,0).
//!
//! A layout is a tree of controls in a 1920x1080 design space. The field ids
//! and record classes follow the format notes imported from TowerHeart (MIT).

use anyhow::{Result, bail};

use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;

/// One control of a window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiControl {
    pub kind: String,
    pub name: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    // placement (alignment) fields, §interface
    pub align_width: i32,
    pub align_height: i32,
    pub top_offset: i32,
    pub bottom_offset: i32,
    pub left_offset: i32,
    pub right_offset: i32,
    pub top_percent: i32,
    pub bottom_percent: i32,
    pub left_percent: i32,
    pub right_percent: i32,
    pub width_percent: i32,
    pub height_percent: i32,
    // misc
    pub visible: bool,
    pub depth_order: i32,
    pub transparent: i32,
    pub serial: i32,
    pub tab_order: i32,
    pub platforms: i32,
    /// The field of the parent this control sits in (20, 61, 68, or 0 for a root).
    pub parent_field: u32,
    /// Place in the list it sits in, 0 for the first record.
    pub place: usize,
    /// Walk from the window record, assigned by `assign_walks`.
    pub walk: String,
    /// Reference fields `(field id, reference)` in file order.
    pub references: Vec<(u32, UiReference)>,
    pub children: Vec<UiControl>,
}

impl UiControl {
    /// The reference stored in field `id`, if any.
    pub fn reference(&self, id: u32) -> Option<&UiReference> {
        self.references
            .iter()
            .find(|(field, _)| *field == id)
            .map(|(_, r)| r)
    }

    /// Whether the game draws the picture this field names: the field is
    /// `drawn` and the reference carries both chunk and name.
    pub fn draws_picture(&self, id: u32) -> bool {
        picture_standing(&self.kind, id) == "drawn"
            && self
                .reference(id)
                .is_some_and(|r| r.has_chunk && r.has_name)
    }

    /// `yes`, `not known`, or `no` — TowerHeart `pictureDrawnWord`.
    pub fn picture_drawn_word(&self, id: u32) -> &'static str {
        if self.draws_picture(id) {
            "yes"
        } else if picture_standing(&self.kind, id) == "not known" && self.reference(id).is_some() {
            "not known"
        } else {
            "no"
        }
    }

    /// Detailed reason a picture field is or is not drawn, TowerHeart
    /// `ui::pictureDrawnText`.
    pub fn picture_drawn_text(&self, id: u32) -> String {
        let Some(reference) = self.reference(id) else {
            return "no picture".into();
        };
        let _ = reference;
        match picture_standing(&self.kind, id) {
            "drawn" => {
                if self.draws_picture(id) {
                    let role = if self.kind == "Image" {
                        "the picture"
                    } else if id == 50 {
                        "the frame"
                    } else {
                        "the ground"
                    };
                    format!("drawn: {role}")
                } else {
                    "not drawn: a name alone, the game draws a reference with its chunk".into()
                }
            }
            "not drawn" => {
                if self.kind == "Button" && (id == 64 || id == 65) {
                    "not drawn: the highlighted state, which the game shows by the colour of the text".into()
                } else {
                    format!(
                        "not drawn: the game draws {}",
                        drawn_instead(&self.kind, id)
                    )
                }
            }
            "not known" => {
                let role = if self.kind == "Button" && (id == 77 || id == 78) {
                    "the selected state"
                } else if matches!(
                    self.kind.as_str(),
                    "TabControl" | "Gauge" | "VScrollBar" | "HScrollBar"
                ) {
                    "a piece of a control the view does not lay out"
                } else {
                    "never seen in a frame of the game"
                };
                format!("not known: {role}")
            }
            _ => "no picture field".into(),
        }
    }

    pub fn count(&self) -> usize {
        1 + self.children.iter().map(UiControl::count).sum::<usize>()
    }
    pub fn depth(&self) -> usize {
        1 + self
            .children
            .iter()
            .map(UiControl::depth)
            .max()
            .unwrap_or(0)
    }

    /// Place this control inside a parent of size (parent_w, parent_h) per the
    /// alignment rule of the interface format (§interface). Returns
    /// (x, y, width, height) relative to the parent.
    pub fn place(&self, parent_w: i32, parent_h: i32) -> (i32, i32, i32, i32) {
        let (x, w) = place_axis(
            self.align_width,
            self.left,
            self.width,
            self.left_percent,
            self.left_offset,
            self.right_percent,
            self.right_offset,
            self.width_percent,
            parent_w,
        );
        let (y, h) = place_axis(
            self.align_height,
            self.top,
            self.height,
            self.top_percent,
            self.top_offset,
            self.bottom_percent,
            self.bottom_offset,
            self.height_percent,
            parent_h,
        );
        (x, y, w, h)
    }
}

#[allow(clippy::too_many_arguments)]
fn place_axis(
    mode: i32,
    pixel_pos: i32,
    pixel_size: i32,
    near_percent: i32,
    near_offset: i32,
    far_percent: i32,
    far_offset: i32,
    size_percent: i32,
    parent: i32,
) -> (i32, i32) {
    let size = if size_percent > 0 && size_percent != pixel_size {
        // where a size percent is present and differs, prefer pixel field (unknown)
        pixel_size
    } else {
        pixel_size
    };
    let size = if size == 0 { pixel_size } else { size };
    match mode {
        1 => {
            let start = (parent as f64 * near_percent as f64 / 100.0 + near_offset as f64 + 0.001)
                .floor() as i32;
            (start, size)
        }
        2 => {
            let far = (parent as f64 * far_percent as f64 / 100.0 + far_offset as f64 + 0.001)
                .floor() as i32;
            let start = parent - far - size;
            (start, size)
        }
        3 => {
            let start = (parent as f64 * near_percent as f64 / 100.0 + near_offset as f64 + 0.001)
                .floor() as i32;
            let far = (parent as f64 * far_percent as f64 / 100.0 + far_offset as f64 + 0.001)
                .floor() as i32;
            let s = far - start;
            (start, if s > 0 { s } else { size })
        }
        4 => {
            let start = (parent - size) / 2;
            (start, size)
        }
        _ => (pixel_pos, size),
    }
}

/// The axis a control is placed along. TowerHeart `ui::Axis`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Across,
    Down,
}

/// How a control follows its parent along one axis. TowerHeart
/// `ui::AlignMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignMode {
    Pixels,
    Near,
    Far,
    Both,
    Centre,
}

pub fn align_mode(control: &UiControl, axis: Axis) -> AlignMode {
    let mode = match axis {
        Axis::Across => control.align_width,
        Axis::Down => control.align_height,
    };
    match mode {
        1 => AlignMode::Near,
        2 => AlignMode::Far,
        3 => AlignMode::Both,
        4 => AlignMode::Centre,
        _ => AlignMode::Pixels,
    }
}

/// Field ids of one axis. TowerHeart `ui::AxisFields`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxisFields {
    pub mode: u32,
    pub start: u32,
    pub size: u32,
    pub near_offset: u32,
    pub far_offset: u32,
    pub near_percent: u32,
    pub far_percent: u32,
    pub size_percent: u32,
}

pub fn axis_fields(axis: Axis) -> AxisFields {
    match axis {
        Axis::Across => AxisFields {
            mode: 140,
            start: 23,
            size: 25,
            near_offset: 144,
            far_offset: 145,
            near_percent: 148,
            far_percent: 149,
            size_percent: 150,
        },
        Axis::Down => AxisFields {
            mode: 141,
            start: 24,
            size: 26,
            near_offset: 142,
            far_offset: 143,
            near_percent: 146,
            far_percent: 147,
            size_percent: 151,
        },
    }
}

/// Where the game puts a control along one axis of a parent. TowerHeart
/// `ui::placeAlong`, `(start, size)`.
pub fn place_along(control: &UiControl, axis: Axis, parent: i32) -> (i32, i32) {
    let f = axis_fields(axis);
    let mode = match axis {
        Axis::Across => control.align_width,
        Axis::Down => control.align_height,
    };
    let pixel_pos = match axis {
        Axis::Across => control.left,
        Axis::Down => control.top,
    };
    let pixel_size = match axis {
        Axis::Across => control.width,
        Axis::Down => control.height,
    };
    let near_offset = match axis {
        Axis::Across => control.left_offset,
        Axis::Down => control.top_offset,
    };
    let far_offset = match axis {
        Axis::Across => control.right_offset,
        Axis::Down => control.bottom_offset,
    };
    let near_percent = match axis {
        Axis::Across => control.left_percent,
        Axis::Down => control.top_percent,
    };
    let far_percent = match axis {
        Axis::Across => control.right_percent,
        Axis::Down => control.bottom_percent,
    };
    let size_percent = match axis {
        Axis::Across => control.width_percent,
        Axis::Down => control.height_percent,
    };
    let _ = (
        f,
        near_offset,
        far_offset,
        near_percent,
        far_percent,
        size_percent,
    );
    place_axis(
        mode,
        pixel_pos,
        pixel_size,
        near_percent,
        near_offset,
        far_percent,
        far_offset,
        size_percent,
        parent,
    )
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiLayout {
    pub name: String,
    pub roots: Vec<UiControl>,
}

impl UiLayout {
    pub fn control_count(&self) -> usize {
        self.roots.iter().map(UiControl::count).sum()
    }
    pub fn depth(&self) -> usize {
        self.roots.iter().map(UiControl::depth).max().unwrap_or(0)
    }
}

const CONTAINER_MAGIC: &[u8; 3] = b"\x01\x01\x00";

/// Parse either a typed record (`flag` + table) or a magic-prefixed list.
fn elements(data: &[u8]) -> Result<Vec<(u32, Vec<u8>)>> {
    if data.starts_with(CONTAINER_MAGIC) {
        Ok(parse_chunk_elements(data)?.1)
    } else {
        Ok(parse_typed_container(data)?.1)
    }
}

fn field(fields: &[(u32, Vec<u8>)], id: u32) -> Option<&[u8]> {
    fields
        .iter()
        .find(|(found, _)| *found == id)
        .map(|(_, data)| data.as_slice())
}

fn number(fields: &[(u32, Vec<u8>)], id: u32) -> i32 {
    field(fields, id)
        .and_then(|data| data.get(..4))
        .and_then(|bytes| bytes.try_into().ok())
        .map(i32::from_le_bytes)
        .unwrap_or(0)
}

/// A reference block of a control: `{20 -> chunk, 21 -> name}` (a picture,
/// model or animation record of a pack), `{21 -> name}` (a named picture), or
/// `{20 -> text}` (the text of a label/button). TowerHeart `ui::Reference`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UiReference {
    pub chunk: String,
    pub name: String,
    pub has_chunk: bool,
    pub has_name: bool,
}

/// Parse a control reference from a field payload. Refuses anything but ids
/// 20/21 of printable text, matching TowerHeart `readReference`.
pub fn parse_reference(payload: &[u8]) -> Result<UiReference> {
    let (_, entries) = parse_chunk_elements(payload)?;
    if entries.is_empty() || entries.len() > 2 {
        bail!("a reference holds no more than two fields");
    }
    let mut out = UiReference::default();
    for (id, data) in entries {
        let text = read_length_prefixed_string(&data)
            .ok_or_else(|| anyhow::anyhow!("reference field {id} is not text"))?;
        match id {
            20 if !out.has_chunk => {
                out.chunk = text;
                out.has_chunk = true;
            }
            21 if !out.has_name => {
                out.name = text;
                out.has_name = true;
            }
            other => bail!("duplicate or unknown reference field {other}"),
        }
    }
    Ok(out)
}

/// Whether control text is a key of the string tables (`TAG@SCENE@ID`) rather
/// than a literal. TowerHeart `ui::isTextKey`: at least two `@`.
pub fn is_text_key(text: &str) -> bool {
    text.bytes().filter(|byte| *byte == b'@').count() >= 2
}

/// Kind of a stored control field, read by its wire shape. TowerHeart
/// `ui::Field::Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiFieldKind {
    Number,
    Byte,
    Vec3,
    Text,
    Reference,
    Children,
    List,
    Raw,
}

pub fn field_kind_name(kind: UiFieldKind) -> &'static str {
    match kind {
        UiFieldKind::Number => "number",
        UiFieldKind::Byte => "byte",
        UiFieldKind::Vec3 => "vec3",
        UiFieldKind::Text => "text",
        UiFieldKind::Reference => "reference",
        UiFieldKind::Children => "children",
        UiFieldKind::List => "list",
        UiFieldKind::Raw => "raw",
    }
}

/// Classify a control field by shape (TowerHeart `readSimple` + vec3/list
/// cases): four bytes number, one byte, twelve bytes vec3, printable text,
/// a 20/21 reference, a wrapped record list for children, another list.
pub fn field_kind(payload: &[u8], id: u32) -> UiFieldKind {
    match payload.len() {
        4 => UiFieldKind::Number,
        1 => UiFieldKind::Byte,
        12 => UiFieldKind::Vec3,
        _ => {
            if let Some(text) = read_length_prefixed_string(payload)
                && !text.is_empty()
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_graphic() || byte == b' ')
            {
                return UiFieldKind::Text;
            }
            if parse_reference(payload).is_ok() {
                return UiFieldKind::Reference;
            }
            if parse_chunk_elements(payload).is_ok() {
                return if matches!(id, 20 | 61 | 68) {
                    UiFieldKind::Children
                } else {
                    UiFieldKind::List
                };
            }
            UiFieldKind::Raw
        }
    }
}

/// What a control field's reference points at, from TowerHeart
/// `ui::referenceKind`: picture, font, text, model, animation, effect, unknown.
pub fn reference_kind(kind: &str, field_id: u32) -> &'static str {
    let picture = |ids: &[u32]| {
        if ids.contains(&field_id) {
            "picture"
        } else {
            "unknown"
        }
    };
    match kind {
        "Panel" => picture(&[50, 51, 54, 55]),
        "Label" => match field_id {
            50 => "font",
            54 => "text",
            _ => "unknown",
        },
        "Button" => match field_id {
            60 => "font",
            167 => "text",
            _ => picture(&[50, 51, 54, 55, 57, 64, 65, 77, 78, 168, 169]),
        },
        "ListBox" | "Memo" => match field_id {
            60 => "font",
            _ => picture(&[50, 51, 54, 55, 67]),
        },
        "VScrollBar" | "HScrollBar" => picture(&[50, 53, 55, 56, 61]),
        "Edit" => match field_id {
            60 => "font",
            _ => picture(&[50, 51, 54, 55]),
        },
        "Gauge" => picture(&[65, 66, 67]),
        "Image" => picture(&[50]),
        "Effect" => {
            if field_id == 83 {
                "effect"
            } else {
                "unknown"
            }
        }
        "Model" => match field_id {
            50 => "animation",
            51 => "model",
            _ => "unknown",
        },
        "TabControl" => match field_id {
            54 => "font",
            _ => picture(&[50, 51, 52, 60]),
        },
        _ => "unknown",
    }
}

/// Whether the game draws a picture field of a control class:
/// `drawn` (frame/ground/picture), `not drawn`, `not known`, `none`.
/// TowerHeart `ui::pictureStanding`.
pub fn picture_standing(kind: &str, field_id: u32) -> &'static str {
    if reference_kind(kind, field_id) != "picture" {
        return "none";
    }
    if kind == "Image" {
        return "drawn";
    }
    let framed = matches!(kind, "Panel" | "Button" | "ListBox" | "Memo" | "Edit");
    if framed && (field_id == 50 || field_id == 51) {
        return "drawn";
    }
    if drawn_instead(kind, field_id) != 0
        || (kind == "Button" && (field_id == 64 || field_id == 65))
    {
        "not drawn"
    } else {
        "not known"
    }
}

/// The field the game draws in place of 54/55 of a framed control.
/// TowerHeart `ui::drawnInstead`.
pub fn drawn_instead(kind: &str, field_id: u32) -> u32 {
    if !matches!(kind, "Panel" | "Button" | "ListBox" | "Memo" | "Edit") {
        return 0;
    }
    match field_id {
        54 => 50,
        55 => 51,
        _ => 0,
    }
}

fn kind_name(type_id: u32) -> &'static str {
    match type_id & 0xFF {
        4 => "Panel",
        8 => "Label",
        10 => "Button",
        21 => "ListBox",
        23 => "VScrollBar",
        25 => "Edit",
        26 => "Gauge",
        29 => "Memo",
        30 => "Image",
        34 => "Effect",
        38 => "Model",
        42 => "TabControl",
        43 => "HScrollBar",
        _ => "Unknown",
    }
}

/// One step of a control walk: `#"Name"` normally, `#@place` when the name is
/// empty, shared by siblings, or holds both quote kinds. TowerHeart
/// `ui::recordStep`.
pub fn record_step(name: &str, place: usize, name_shared: bool) -> String {
    let double = name.contains('"');
    let single = name.contains('\'');
    if name_shared || name.is_empty() || (double && single) {
        return format!("#@{place}");
    }
    let quote = if double { '\'' } else { '"' };
    format!("#{quote}{name}{quote}")
}

/// Assign walks to `controls` and everything under them. `prefix` is the walk
/// of the list they share (`1/30` for roots); `parent_field` selects which
/// children belong to this list. TowerHeart `ui::assignWalks`.
pub fn assign_walks(controls: &mut [UiControl], prefix: &str, parent_field: u32) {
    let mut names = std::collections::HashMap::<String, usize>::new();
    for control in controls.iter().filter(|c| c.parent_field == parent_field) {
        *names.entry(control.name.clone()).or_default() += 1;
    }
    for control in controls
        .iter_mut()
        .filter(|c| c.parent_field == parent_field)
    {
        let shared = names.get(&control.name).copied().unwrap_or(0) > 1;
        control.walk = format!(
            "{}/{}",
            prefix,
            record_step(&control.name, control.place, shared)
        );
        for field in [20u32, 61, 68] {
            let prefix = format!("{}/{field}", control.walk);
            assign_walks(&mut control.children, &prefix, field);
        }
    }
}

/// How two copies of one window differ. TowerHeart `ui::LayoutDifference`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayoutDifference {
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub moved: usize,
    pub reordered: usize,
}

impl LayoutDifference {
    pub fn differing(&self) -> usize {
        self.added + self.removed + self.changed
    }
}

fn key_controls<'a>(
    controls: &'a [UiControl],
    prefix: &str,
    out: &mut std::collections::HashMap<String, &'a UiControl>,
) {
    let mut seen = std::collections::HashMap::<String, usize>::new();
    for control in controls {
        let step = format!("{}:{}", control.parent_field, control.name);
        let turn = seen.entry(step.clone()).or_default();
        let key = if *turn == 0 {
            format!("{prefix}/{step}")
        } else {
            format!("{prefix}/{step}#{turn}")
        };
        *turn += 1;
        out.insert(key.clone(), control);
        key_controls(&control.children, &key, out);
    }
}

fn own_fields_eq(a: &UiControl, b: &UiControl) -> bool {
    a.kind == b.kind
        && a.name == b.name
        && a.left == b.left
        && a.top == b.top
        && a.width == b.width
        && a.height == b.height
        && a.align_width == b.align_width
        && a.align_height == b.align_height
        && a.top_offset == b.top_offset
        && a.bottom_offset == b.bottom_offset
        && a.left_offset == b.left_offset
        && a.right_offset == b.right_offset
        && a.top_percent == b.top_percent
        && a.bottom_percent == b.bottom_percent
        && a.left_percent == b.left_percent
        && a.right_percent == b.right_percent
        && a.width_percent == b.width_percent
        && a.height_percent == b.height_percent
        && a.visible == b.visible
        && a.depth_order == b.depth_order
        && a.transparent == b.transparent
        && a.serial == b.serial
        && a.tab_order == b.tab_order
        && a.platforms == b.platforms
        && a.references == b.references
}

/// Compare two copies of a window by their control keys. Same-key controls
/// with different own fields are `changed`; geometry changes are also `moved`.
/// A different `place` is `reordered`.
pub fn compare_layouts(first: &UiLayout, second: &UiLayout) -> LayoutDifference {
    let mut a = std::collections::HashMap::new();
    let mut b = std::collections::HashMap::new();
    key_controls(&first.roots, "", &mut a);
    key_controls(&second.roots, "", &mut b);
    let mut out = LayoutDifference::default();
    for (key, left) in &a {
        let Some(right) = b.get(key) else {
            out.removed += 1;
            continue;
        };
        if left.place != right.place {
            out.reordered += 1;
        }
        if !own_fields_eq(left, right) {
            out.changed += 1;
            if left.left != right.left
                || left.top != right.top
                || left.width != right.width
                || left.height != right.height
            {
                out.moved += 1;
            }
        }
    }
    for key in b.keys() {
        if !a.contains_key(key) {
            out.added += 1;
        }
    }
    out
}

/// Full walk of a control, prefixed by the layout walk and optionally ending
/// in a field id. TowerHeart `ui::layoutWalk`.
pub fn layout_walk(layout_walk: &str, control: &UiControl, field: Option<u32>) -> String {
    let mut out = if layout_walk.is_empty() {
        control.walk.clone()
    } else {
        format!("{layout_walk}/{}", control.walk)
    };
    if let Some(field) = field {
        out.push_str(&format!("/{field}"));
    }
    out
}

/// Parse one control record and everything nested in it.
pub fn parse_control(bytes: &[u8]) -> Result<UiControl> {
    let (type_id, fields) = parse_typed_container(bytes)?;
    let has_visible = field(&fields, 27).is_some();
    let mut control = UiControl {
        kind: kind_name(type_id).to_string(),
        name: field(&fields, 22)
            .and_then(read_length_prefixed_string)
            .unwrap_or_default(),
        left: number(&fields, 23),
        top: number(&fields, 24),
        width: number(&fields, 25),
        height: number(&fields, 26),
        align_width: number(&fields, 140),
        align_height: number(&fields, 141),
        top_offset: number(&fields, 142),
        bottom_offset: number(&fields, 143),
        left_offset: number(&fields, 144),
        right_offset: number(&fields, 145),
        top_percent: number(&fields, 146),
        bottom_percent: number(&fields, 147),
        left_percent: number(&fields, 148),
        right_percent: number(&fields, 149),
        width_percent: number(&fields, 150),
        height_percent: number(&fields, 151),
        visible: if has_visible {
            number(&fields, 27) != 0
        } else {
            true
        },
        depth_order: number(&fields, 28),
        transparent: number(&fields, 31),
        serial: number(&fields, 33),
        tab_order: number(&fields, 153),
        platforms: number(&fields, 154),
        parent_field: 0,
        place: 0,
        walk: String::new(),
        references: Vec::new(),
        children: Vec::new(),
    };
    for (id, payload) in &fields {
        if let Ok(reference) = parse_reference(payload) {
            control.references.push((*id, reference));
        }
    }
    for child_field in [20u32, 61, 68] {
        let Some(payload) = field(&fields, child_field) else {
            continue;
        };
        let Ok(entries) = elements(payload) else {
            continue;
        };
        for (place, (_, data)) in entries.into_iter().enumerate() {
            if let Ok(mut child) = parse_control(&data) {
                child.parent_field = child_field;
                child.place = place;
                control.children.push(child);
            }
        }
    }
    Ok(control)
}

/// Parse one window-layout record.
pub fn parse_layout(bytes: &[u8]) -> Result<UiLayout> {
    let (type_id, fields) = parse_typed_container(bytes)?;
    if type_id != 0x0071_0023 {
        bail!("not a layout record: 0x{type_id:08X}");
    }
    let Some(payload) = field(&fields, 1) else {
        bail!("layout record keeps no payload");
    };
    // Field 1 is a plain chunk list (optionally magic-prefixed), not a typed record.
    let payload_fields = parse_chunk_elements(payload)?.1;
    let Some(roots_payload) = field(&payload_fields, 30) else {
        bail!("layout payload keeps no root control list");
    };
    let roots_list = elements(roots_payload)?;
    let mut roots = Vec::new();
    for (place, (_, data)) in roots_list.into_iter().enumerate() {
        let mut root = parse_control(&data)?;
        root.place = place;
        roots.push(root);
    }
    assign_walks(&mut roots, "1/30", 0);
    Ok(UiLayout {
        name: field(&fields, 21)
            .and_then(read_length_prefixed_string)
            .unwrap_or_default(),
        roots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_non_layout_chunk() {
        assert!(parse_layout(&[0; 16]).is_err());
    }

    #[test]
    fn shipped_layout_is_parsed() {
        let path = std::env::var_os("TREOVL_TEST_UI_LAYOUT");
        let Some(path) = path else { return };
        let bytes = std::fs::read(std::path::Path::new(&path)).unwrap();
        let layout = parse_layout(&bytes).unwrap();
        assert!(!layout.name.is_empty());
        assert!(!layout.roots.is_empty());
        println!(
            "UI_LAYOUT {} roots={} controls={} depth={}",
            layout.name,
            layout.roots.len(),
            layout.control_count(),
            layout.depth()
        );
    }

    #[test]
    fn all_shipped_layouts_parse() {
        let root = treovl_base::data::test_game_root();
        let dir = root.join("Extract/Interface/data/0/39/21");
        if !dir.is_dir() {
            return;
        }
        let mut parsed = 0usize;
        let mut controls = 0usize;
        fn walk(dir: &std::path::Path, parsed: &mut usize, controls: &mut usize) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, parsed, controls);
                    continue;
                }
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                if bytes.get(..4) != Some(&[0x23, 0x00, 0x71, 0x00]) {
                    continue;
                }
                let layout = parse_layout(&bytes)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
                assert!(!layout.roots.is_empty(), "{} has no roots", path.display());
                *controls += layout.control_count();
                *parsed += 1;
            }
        }
        walk(&dir, &mut parsed, &mut controls);
        println!("UI_LAYOUTS parsed={parsed} controls={controls}");
        assert!(parsed > 10);
    }

    #[test]
    fn text_key_needs_two_at_signs() {
        assert!(is_text_key("TAG@SCENE@ID"));
        assert!(!is_text_key("TAG@SCENE"));
        assert!(!is_text_key("Continue"));
    }

    #[test]
    fn reference_kind_matches_towerheart() {
        assert_eq!(reference_kind("Label", 50), "font");
        assert_eq!(reference_kind("Label", 54), "text");
        assert_eq!(reference_kind("Button", 167), "text");
        assert_eq!(reference_kind("Button", 77), "picture");
        assert_eq!(reference_kind("Model", 50), "animation");
        assert_eq!(reference_kind("Model", 51), "model");
        assert_eq!(reference_kind("Effect", 83), "effect");
        assert_eq!(reference_kind("Image", 50), "picture");
        assert_eq!(reference_kind("Image", 51), "unknown");
    }

    #[test]
    fn picture_standing_matches_towerheart() {
        assert_eq!(picture_standing("Image", 50), "drawn");
        assert_eq!(picture_standing("Panel", 50), "drawn");
        assert_eq!(picture_standing("Panel", 54), "not drawn");
        assert_eq!(drawn_instead("Panel", 54), 50);
        assert_eq!(drawn_instead("Panel", 55), 51);
        assert_eq!(picture_standing("Button", 64), "not drawn");
        assert_eq!(picture_standing("Gauge", 65), "not known");
        assert_eq!(picture_standing("Label", 50), "none");
    }

    #[test]
    fn parses_control_reference() {
        use crate::engine::assets::build_chunk_from_elements;
        let payload = build_chunk_from_elements(
            true,
            &[
                (
                    20,
                    crate::engine::format::write_length_prefixed_string("IMG\\1"),
                ),
                (
                    21,
                    crate::engine::format::write_length_prefixed_string("Panel"),
                ),
            ],
        );
        let reference = parse_reference(&payload).unwrap();
        assert!(reference.has_chunk && reference.has_name);
        assert_eq!(reference.chunk, "IMG\\1");
        assert_eq!(reference.name, "Panel");
        let bad = build_chunk_from_elements(true, &[(22, b"\x01\0\0\0x".to_vec())]);
        assert!(parse_reference(&bad).is_err());
    }

    #[test]
    fn field_kind_follows_wire_shape() {
        use crate::engine::assets::build_chunk_from_elements;
        assert_eq!(field_kind(&1i32.to_le_bytes(), 23), UiFieldKind::Number);
        assert_eq!(field_kind(&[1], 27), UiFieldKind::Byte);
        assert_eq!(field_kind(&[0u8; 12], 140), UiFieldKind::Vec3);
        let text = crate::engine::format::write_length_prefixed_string("Continue here");
        assert_eq!(field_kind(&text, 20), UiFieldKind::Text);
        let reference = build_chunk_from_elements(
            true,
            &[(
                20,
                crate::engine::format::write_length_prefixed_string("IMG\\1"),
            )],
        );
        assert_eq!(field_kind(&reference, 50), UiFieldKind::Reference);
        assert_eq!(field_kind_name(UiFieldKind::Reference), "reference");
        assert_eq!(field_kind(&[0xFF, 0xFE, 0xFD], 999), UiFieldKind::Raw);
    }

    #[test]
    fn assign_walks_uses_name_or_place() {
        let make = |name: &str, field: u32, place: usize| UiControl {
            name: name.to_string(),
            parent_field: field,
            place,
            ..Default::default()
        };
        let mut roots = vec![
            make("AnnounceWin", 0, 0),
            make("AnnounceWin", 0, 1),
            make("Options\"Pnl", 0, 2),
        ];
        roots[0].children = vec![make("Child", 20, 0), make("Child", 61, 0)];
        assign_walks(&mut roots, "1/30", 0);
        assert_eq!(roots[0].walk, "1/30/#@0");
        assert_eq!(roots[1].walk, "1/30/#@1");
        assert_eq!(roots[2].walk, "1/30/#'Options\"Pnl'");
        assert_eq!(roots[0].children[0].walk, "1/30/#@0/20/#\"Child\"");
        assert_eq!(roots[0].children[1].walk, "1/30/#@0/61/#\"Child\"");
    }

    #[test]
    fn draws_picture_needs_chunk_and_name() {
        let full = UiReference {
            chunk: "IMG\\1".into(),
            name: "Frame".into(),
            has_chunk: true,
            has_name: true,
        };
        let named = UiReference {
            name: "Frame".into(),
            has_name: true,
            ..Default::default()
        };
        let panel = UiControl {
            kind: "Panel".into(),
            references: vec![(50, full.clone()), (51, named.clone()), (54, full.clone())],
            ..Default::default()
        };
        assert!(panel.draws_picture(50));
        assert!(!panel.draws_picture(51)); // name alone
        assert!(!panel.draws_picture(54)); // the game draws 50 instead
        assert_eq!(panel.picture_drawn_word(50), "yes");
        assert_eq!(panel.picture_drawn_word(54), "no");
        let gauge = UiControl {
            kind: "Gauge".into(),
            references: vec![(65, full)],
            ..Default::default()
        };
        assert_eq!(gauge.picture_drawn_word(65), "not known");
        assert_eq!(panel.picture_drawn_text(50), "drawn: the frame");
        assert_eq!(panel.picture_drawn_text(54), "not drawn: the game draws 50");
        assert_eq!(
            gauge.picture_drawn_text(65),
            "not known: a piece of a control the view does not lay out"
        );
        let empty = UiControl {
            kind: "Panel".into(),
            ..Default::default()
        };
        assert_eq!(empty.picture_drawn_text(50), "no picture");
        let walk = UiControl {
            walk: "1/30/#\"Root\"".into(),
            ..Default::default()
        };
        assert_eq!(
            layout_walk("39/21/#'Win'", &walk, Some(20)),
            "39/21/#'Win'/1/30/#\"Root\"/20"
        );
        assert_eq!(layout_walk("", &walk, None), "1/30/#\"Root\"");
    }

    #[test]
    fn compare_layouts_counts_changes() {
        let base = UiLayout {
            name: "Win".into(),
            roots: vec![UiControl {
                name: "A".into(),
                ..Default::default()
            }],
        };
        let edited = UiLayout {
            name: "Win".into(),
            roots: vec![
                UiControl {
                    name: "A".into(),
                    left: 10,
                    ..Default::default()
                },
                UiControl {
                    name: "B".into(),
                    ..Default::default()
                },
            ],
        };
        let diff = compare_layouts(&base, &edited);
        assert_eq!(diff.added, 1);
        assert_eq!(diff.removed, 0);
        assert_eq!(diff.changed, 1);
        assert_eq!(diff.moved, 1);
        assert_eq!(diff.differing(), 2);
    }

    #[test]
    fn axis_helpers_follow_towerheart() {
        let control = UiControl {
            align_width: 3,
            align_height: 4,
            left: 100,
            top: 20,
            width: 50,
            height: 30,
            left_percent: 10,
            right_percent: 20,
            ..Default::default()
        };
        assert_eq!(align_mode(&control, Axis::Across), AlignMode::Both);
        assert_eq!(align_mode(&control, Axis::Down), AlignMode::Centre);
        assert_eq!(axis_fields(Axis::Across).mode, 140);
        assert_eq!(axis_fields(Axis::Down).size, 26);
        assert_eq!(place_along(&control, Axis::Down, 100), (35, 30));
        let pixels = UiControl {
            left: 7,
            width: 9,
            ..Default::default()
        };
        assert_eq!(align_mode(&pixels, Axis::Across), AlignMode::Pixels);
        assert_eq!(place_along(&pixels, Axis::Across, 100), (7, 9));
    }
}
