//! Conversion toolbox (tabs + action buttons).
use super::*;
use dear_imgui_rs::Ui;

pub(crate) fn draw_toolbox(
    ui: &Ui,
    active_toolbox_tab: &mut usize,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    catalog: &i18n::Catalog,
) {
    ui.text(catalog.tr("ui.imgui.toolbox"));
    ui.same_line();
    const TABS: [(&str, u32); 5] = [
        ("Localization", 0x3e6a90),
        ("Lighting & Env", 0xd28e1b),
        ("3D & Maps", 0x23a55a),
        ("Collision & Fonts", 0x5865f2),
        ("Textures & Audio", 0xb57a16),
    ];
    const TAB_ICONS: [&str; 5] = [
        icons::LOCALIZATION,
        icons::LIGHTING,
        icons::MAPS_3D,
        icons::COLLISION,
        icons::TEXTURES,
    ];
    for (i, (label, col)) in TABS.iter().enumerate() {
        if i > 0 {
            ui.same_line();
        }
        let active = *active_toolbox_tab == i;
        let color = if active {
            [
                ((col >> 16) & 0xff) as f32 / 255.0,
                ((col >> 8) & 0xff) as f32 / 255.0,
                (col & 0xff) as f32 / 255.0,
                1.0,
            ]
        } else {
            [
                0x20 as f32 / 255.0,
                0x21 as f32 / 255.0,
                0x24 as f32 / 255.0,
                1.0,
            ]
        };
        if accent_button(ui, &format!("{} {}", TAB_ICONS[i], label), color) {
            *active_toolbox_tab = i;
        }
    }
    ui.separator();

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
    for (i, (label, col)) in ACTIONS[*active_toolbox_tab].iter().enumerate() {
        if label.is_empty() {
            continue;
        }
        if i > 0 {
            ui.same_line();
        }
        let c = [
            ((col >> 16) & 0xff) as f32 / 255.0,
            ((col >> 8) & 0xff) as f32 / 255.0,
            (col & 0xff) as f32 / 255.0,
            1.0,
        ];
        if accent_button(ui, label, c) {
            actions.borrow_mut().push(GuiAction::Convert {
                tab: *active_toolbox_tab,
                idx: i,
            });
        }
    }
}
