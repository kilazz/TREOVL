//! Conversion tools, organised as a normal tab bar with section headers.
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

const ACTIONS: [[(&str, u32); 8]; 5] = [
    [
        ("8LD -> XML", 0xd28e1b),
        ("8LD -> XML (Batch)", 0xd28e1b),
        ("XML -> 8LD", 0x23a55a),
        ("XML -> 8LD (Batch)", 0x23a55a),
        ("VPK -> JSON", 0x3e6a90),
        ("JSON -> VPK", 0x1c8849),
        ("", 0),
        ("", 0),
    ],
    [
        ("DTA -> JSON", 0xd28e1b),
        ("JSON -> DTA", 0x23a55a),
        ("ENV -> JSON", 0x3e6a90),
        ("JSON -> ENV", 0x1c8849),
        ("Load HDRI...", 0x9b59b6),
        ("", 0),
        ("", 0),
        ("", 0),
    ],
    [
        ("Unpack (PRP / OMP)...", 0x3e6a90),
        ("Pack Project", 0x23a55a),
        ("Pack Map (.omp)", 0xd28e1b),
        ("Mesh -> GLB", 0x5865f2),
        ("Mesh -> OBJ", 0x5865f2),
        ("Inject 3D", 0x9b59b6),
        ("Terrain 3D", 0x7f8c8d),
        ("Load Level...", 0x9b59b6),
    ],
    [
        ("Collision -> 3D GLB", 0xd28e1b),
        ("Inject GLB into Collision", 0x23a55a),
        ("Font CLB -> JSON", 0x3e6a90),
        ("JSON -> Font CLB", 0x1c8849),
        ("", 0),
        ("", 0),
        ("", 0),
        ("", 0),
    ],
    [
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

pub(crate) fn draw_toolbox(
    ui: &Ui,
    active_toolbox_tab: &mut usize,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    _catalog: &i18n::Catalog,
) {
    if let Some(tabs) = ui.tab_bar("##toolbox_tabs") {
        for (tab_index, name) in TABS.iter().enumerate() {
            if let Some(tab) = ui.tab_item(format!("{} {}", TAB_ICONS[tab_index], name)) {
                ui.text_colored(theme::accent::GOLD, *name);
                ui.separator();
                for (index, (label, color)) in ACTIONS[tab_index].iter().enumerate() {
                    if label.is_empty() {
                        continue;
                    }
                    let c = [
                        ((color >> 16) & 0xff) as f32 / 255.0,
                        ((color >> 8) & 0xff) as f32 / 255.0,
                        (color & 0xff) as f32 / 255.0,
                        1.0,
                    ];
                    if accent_button(ui, label, c) {
                        actions.borrow_mut().push(GuiAction::Convert {
                            tab: tab_index,
                            idx: index,
                        });
                    }
                    ui.same_line();
                }
                ui.new_line();
                ui.separator();
                tab.end();
            }
        }
        tabs.end();
    }
    // Keep selection valid after external changes to the tab list.
    *active_toolbox_tab = (*active_toolbox_tab).min(TABS.len() - 1);
}
