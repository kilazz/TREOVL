//! Conversion tools: every category is visible at once in one dock panel.
use super::*;
use dear_imgui_rs::Ui;

const TABS: [&str; 5] = [
    "Localization",
    "Lighting & Env",
    "3D & Maps",
    "Collision & Fonts",
    "Textures & Audio",
];

const TAB_ICONS: [&str; 5] = [
    icons::LOCALIZATION,
    icons::LIGHTING,
    icons::MAPS_3D,
    icons::COLLISION,
    icons::TEXTURES,
];

const ACTIONS: [&[(&str, u32)]; 5] = [
    &[
        ("8LD -> XML", 0xd28e1b),
        ("8LD -> XML (Batch)", 0xd28e1b),
        ("XML -> 8LD", 0x23a55a),
        ("XML -> 8LD (Batch)", 0x23a55a),
        ("VPK -> JSON", 0x3e6a90),
        ("JSON -> VPK", 0x1c8849),
        ("", 0),
        ("", 0),
    ],
    &[
        ("DTA -> JSON", 0xd28e1b),
        ("JSON -> DTA", 0x23a55a),
        ("ENV -> JSON", 0x3e6a90),
        ("JSON -> ENV", 0x1c8849),
        ("Load HDRI...", 0x9b59b6),
        ("", 0),
        ("", 0),
        ("", 0),
    ],
    &[
        ("Unpack (PRP / OMP)...", 0x3e6a90),
        ("Pack Project", 0x23a55a),
        ("Pack Map (.omp)", 0xd28e1b),
        ("Mesh -> GLB", 0x5865f2),
        ("Mesh -> OBJ", 0x5865f2),
        ("Inject 3D", 0x9b59b6),
        ("Terrain 3D", 0x7f8c8d),
        ("Load Level...", 0x9b59b6),
        ("Scan Library...", 0x9b59b6),
    ],
    &[
        ("Collision -> 3D GLB", 0xd28e1b),
        ("Inject GLB into Collision", 0x23a55a),
        ("Font CLB -> JSON", 0x3e6a90),
        ("JSON -> Font CLB", 0x1c8849),
        ("", 0),
        ("", 0),
        ("", 0),
        ("", 0),
    ],
    &[
        ("Texture -> DDS/TGA", 0xd28e1b),
        ("Inject DDS into Texture", 0x23a55a),
        ("Audio -> WAV", 0x3e6a90),
        ("Inject WAV into Audio", 0x1c8849),
        ("", 0),
        ("", 0),
        ("", 0),
        ("", 0),
    ],
];

fn tool_button(ui: &Ui, label: &str, color: [f32; 4]) -> bool {
    let _c = ui.push_style_color(dear_imgui_rs::StyleColor::Button, color);
    let _h = ui.push_style_color(
        dear_imgui_rs::StyleColor::ButtonHovered,
        [
            (color[0] + 0.15).min(1.0),
            (color[1] + 0.15).min(1.0),
            (color[2] + 0.15).min(1.0),
            1.0,
        ],
    );
    let _a = ui.push_style_color(dear_imgui_rs::StyleColor::ButtonActive, color);
    ui.button_with_size(label, [152.0, 22.0])
}

pub(crate) fn draw_toolbox(
    ui: &Ui,
    _active_toolbox_tab: &mut usize,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    _catalog: &i18n::Catalog,
) {
    // Fixed label column: every button row starts at the same X.
    let label_width = TABS
        .iter()
        .enumerate()
        .map(|(i, name)| ui.calc_text_size(format!("{} {}", TAB_ICONS[i], name))[0])
        .fold(0.0f32, f32::max);

    for (tab_index, name) in TABS.iter().enumerate() {
        let row = ui.cursor_pos();
        ui.text_colored(
            theme::accent::GOLD,
            format!("{} {}", TAB_ICONS[tab_index], name),
        );
        ui.same_line();
        ui.set_cursor_pos_x(row[0] + label_width + 10.0);
        for (index, (label, color)) in ACTIONS[tab_index].iter().enumerate() {
            if label.is_empty() {
                continue;
            }
            ui.same_line();
            let c = [
                ((color >> 16) & 0xff) as f32 / 255.0,
                ((color >> 8) & 0xff) as f32 / 255.0,
                (color & 0xff) as f32 / 255.0,
                1.0,
            ];
            if tool_button(ui, label, c) {
                actions.borrow_mut().push(GuiAction::Convert {
                    tab: tab_index,
                    idx: index,
                });
            }
        }
        ui.new_line();
        ui.separator();
    }
}
