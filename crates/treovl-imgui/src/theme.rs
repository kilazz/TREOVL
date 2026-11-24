//! Theme for the ImGui frontend, tuned to a Blender-like dark workspace.
//!
//! Blender's own UI engine is not used: only the visual language (square
//! panels, compact spacing, neutral greys, blue selection and amber accents)
//! is reproduced with Dear ImGui style colors.
use dear_imgui_rs::{Context, FontId, StbTrueTypeFontData, StyleColor};

/// Semantic accents used by `text_colored` and custom widgets.
pub mod accent {
    pub const GOLD: [f32; 4] = [
        0xe6 as f32 / 255.0,
        0x8a as f32 / 255.0,
        0x2e as f32 / 255.0,
        1.0,
    ];
    pub const GREEN: [f32; 4] = [
        0x5f as f32 / 255.0,
        0x9e as f32 / 255.0,
        0x57 as f32 / 255.0,
        1.0,
    ];
    pub const RED: [f32; 4] = [
        0xd9 as f32 / 255.0,
        0x42 as f32 / 255.0,
        0x42 as f32 / 255.0,
        1.0,
    ];
    #[allow(dead_code)]
    pub const MINT: [f32; 4] = [
        0x6b as f32 / 255.0,
        0xb7 as f32 / 255.0,
        0xa4 as f32 / 255.0,
        1.0,
    ];
}

#[inline]
fn c(hex: u32) -> [f32; 4] {
    let r = ((hex >> 16) & 0xff) as f32 / 255.0;
    let g = ((hex >> 8) & 0xff) as f32 / 255.0;
    let b = (hex & 0xff) as f32 / 255.0;
    [r, g, b, 1.0]
}

/// Embedded fonts (SIL Open Font License), no system installation needed.
pub struct Fonts {
    /// Regular UI face (also ImGui's default font via atlas order).
    #[allow(dead_code)]
    pub ui_regular: Option<FontId>,
    pub ui_bold: Option<FontId>,
    pub mono: Option<FontId>,
}

const INTER_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-VariableFont.ttf");
const SOURCE_CODE_PRO_TTF: &[u8] = include_bytes!("../assets/fonts/SourceCodePro-Medium.ttf");

/// Load fonts at startup. The first font added becomes ImGui's default.
pub fn load_fonts(imgui: &Context) -> Fonts {
    use dear_imgui_rs::FontSource;
    let load = |bytes: &'static [u8], size: f32| -> Option<FontId> {
        let data = StbTrueTypeFontData::from_slice(bytes).ok()?;
        Some(
            imgui
                .font_atlas()
                .add_font(&[FontSource::stb_truetype_with_size(data, size)]),
        )
    };
    let ui_regular = load(INTER_TTF, 13.0);
    // Inter variable has no separate bold file; a slightly larger instance is
    // used for headers via `bold_text`.
    let ui_bold = load(INTER_TTF, 14.0);
    Fonts {
        ui_regular,
        ui_bold,
        mono: load(SOURCE_CODE_PRO_TTF, 12.0),
    }
}

/// Apply a Blender-like palette and compact spacing.
pub fn apply(imgui: &mut Context) {
    let s = imgui.style_mut();

    // Surfaces — Blender' neutral greys.
    s.set_color(StyleColor::WindowBg, c(0x303030));
    s.set_color(StyleColor::ChildBg, c(0x383838));
    s.set_color(StyleColor::PopupBg, c(0x2b2b2b));
    s.set_color(StyleColor::MenuBarBg, c(0x303030));
    s.set_color(StyleColor::Border, c(0x1a1a1a));
    s.set_color(StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]);

    // Titles
    s.set_color(StyleColor::TitleBg, c(0x303030));
    s.set_color(StyleColor::TitleBgActive, c(0x383838));
    s.set_color(StyleColor::TitleBgCollapsed, c(0x303030));

    // Inputs / frames
    s.set_color(StyleColor::FrameBg, c(0x1d1d1d));
    s.set_color(StyleColor::FrameBgHovered, c(0x292929));
    s.set_color(StyleColor::FrameBgActive, c(0x333333));

    // Buttons — Blender's neutral grey with blue active state.
    s.set_color(StyleColor::Button, c(0x4a4a4a));
    s.set_color(StyleColor::ButtonHovered, c(0x5c5c5c));
    s.set_color(StyleColor::ButtonActive, c(0x4772b3));

    // Selection / headers — Blender blue.
    s.set_color(StyleColor::Header, c(0x4772b3));
    s.set_color(StyleColor::HeaderHovered, c(0x5a8fd4));
    s.set_color(StyleColor::HeaderActive, c(0x4772b3));

    // Docking tabs
    s.set_color(StyleColor::Tab, c(0x383838));
    s.set_color(StyleColor::TabHovered, c(0x4772b3));
    s.set_color(StyleColor::TabSelected, c(0x2b2b2b));
    s.set_color(StyleColor::TabSelectedOverline, c(0x4772b3));
    s.set_color(StyleColor::TabDimmed, c(0x242424));
    s.set_color(StyleColor::TabDimmedSelected, c(0x33425c));

    s.set_color(StyleColor::DockingPreview, c(0x4772b3));
    s.set_color(StyleColor::DockingEmptyBg, c(0x202020));

    // Text
    s.set_color(StyleColor::Text, c(0xe6e6e6));
    s.set_color(StyleColor::TextDisabled, c(0x909090));
    s.set_color(StyleColor::TextSelectedBg, c(0x4772b3));

    // Checkmarks / sliders / scrollbars
    s.set_color(StyleColor::CheckMark, c(0xe6a33e));
    s.set_color(StyleColor::SliderGrab, c(0x4772b3));
    s.set_color(StyleColor::SliderGrabActive, c(0x5a8fd4));
    s.set_color(StyleColor::ScrollbarBg, c(0x242424));
    s.set_color(StyleColor::ScrollbarGrab, c(0x505050));
    s.set_color(StyleColor::ScrollbarGrabHovered, c(0x626262));
    s.set_color(StyleColor::ScrollbarGrabActive, c(0x4772b3));

    // Separators and tables
    s.set_color(StyleColor::Separator, c(0x242424));
    s.set_color(StyleColor::SeparatorHovered, c(0x4772b3));
    s.set_color(StyleColor::SeparatorActive, c(0x5a8fd4));
    s.set_color(StyleColor::TableHeaderBg, c(0x383838));
    s.set_color(StyleColor::TableBorderStrong, c(0x242424));
    s.set_color(StyleColor::TableBorderLight, c(0x2e2e2e));
    s.set_color(StyleColor::TableRowBg, c(0x303030));
    s.set_color(StyleColor::TableRowBgAlt, c(0x343434));

    s.set_color(StyleColor::NavCursor, c(0xe6a33e));
    s.set_color(StyleColor::NavWindowingHighlight, c(0x4772b3));
    s.set_color(StyleColor::NavWindowingDimBg, [0.0, 0.0, 0.0, 0.6]);
    s.set_color(StyleColor::ModalWindowDimBg, [0.0, 0.0, 0.0, 0.7]);

    // Blender panels are square and dense.
    s.set_window_rounding(0.0);
    s.set_frame_rounding(0.0);
    s.set_child_rounding(0.0);
    s.set_popup_rounding(0.0);
    s.set_tab_rounding(0.0);
    s.set_scrollbar_rounding(0.0);
    s.set_grab_rounding(0.0);
    s.set_window_padding([4.0, 4.0]);
    s.set_frame_padding([4.0, 2.0]);
    s.set_item_spacing([6.0, 3.0]);
}
