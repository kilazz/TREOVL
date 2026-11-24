//! Slint-era theme ported to Dear ImGui, with small readability refinements.
//!
//! Color values come from the original `ui/app.slint` palette. Only contrast
//! and spacing were tuned — the visual identity is unchanged.
use dear_imgui_rs::{Context, FontId, StbTrueTypeFontData, StyleColor};

/// Semantic accents from the Slint theme, as straight RGBA for `text_colored`.
pub mod accent {
    pub const GOLD: [f32; 4] = [
        0xf0 as f32 / 255.0,
        0xb1 as f32 / 255.0,
        0x32 as f32 / 255.0,
        1.0,
    ];
    pub const GREEN: [f32; 4] = [
        0x4c as f32 / 255.0,
        0xaf as f32 / 255.0,
        0x50 as f32 / 255.0,
        1.0,
    ];
    pub const RED: [f32; 4] = [
        0xff as f32 / 255.0,
        0x55 as f32 / 255.0,
        0x55 as f32 / 255.0,
        1.0,
    ];
    #[allow(dead_code)]
    pub const MINT: [f32; 4] = [
        0x63 as f32 / 255.0,
        0xd2 as f32 / 255.0,
        0x97 as f32 / 255.0,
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

/// Fonts used by the UI, embedded via `include_bytes!` (OFL licensed).
pub struct Fonts {
    pub ui_bold: Option<FontId>,
    pub mono: Option<FontId>,
}

const INTER_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-VariableFont.ttf");
const SOURCE_CODE_PRO_TTF: &[u8] = include_bytes!("../assets/fonts/SourceCodePro-Medium.ttf");

/// Load fonts at startup. The first font added becomes ImGui's default.
pub fn load_fonts(imgui: &Context) -> Fonts {
    use dear_imgui_rs::{FontConfig, FontSource};
    let load = |bytes: &'static [u8], size: f32| -> Option<FontId> {
        let data = StbTrueTypeFontData::from_slice(bytes).ok()?;
        // Slightly denser coverage makes the thin Inter strokes antialias more
        // cleanly at 12-14 px without changing glyph advance or layout.
        // OversampleH/V stay automatic (ImGui picks 2x for small glyphs).
        let config = FontConfig::new().rasterizer_multiply(1.08);
        Some(
            imgui
                .font_atlas()
                .add_font(&[FontSource::stb_truetype_with_size(data, size).with_config(config)]),
        )
    };
    let ui_bold = load(INTER_TTF, 14.0);
    Fonts {
        ui_bold,
        mono: load(SOURCE_CODE_PRO_TTF, 12.0),
    }
}

/// Apply the Slint palette with slightly improved contrast/density.
pub fn apply(imgui: &mut Context) {
    let s = imgui.style_mut();

    // Surfaces — original near-black shell with lighter panels.
    s.set_color(StyleColor::WindowBg, c(0x141414));
    s.set_color(StyleColor::ChildBg, c(0x1b1c1f)); // was #18191b — +1 step
    s.set_color(StyleColor::PopupBg, c(0x202227));
    s.set_color(StyleColor::MenuBarBg, c(0x141414));
    s.set_color(StyleColor::Border, c(0x40434a)); // was #353535 — clearer edges
    s.set_color(StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]);

    // Titles
    s.set_color(StyleColor::TitleBg, c(0x141414));
    s.set_color(StyleColor::TitleBgActive, c(0x1b1c1f));
    s.set_color(StyleColor::TitleBgCollapsed, c(0x141414));

    // Inputs / frames
    s.set_color(StyleColor::FrameBg, c(0x1e2024));
    s.set_color(StyleColor::FrameBgHovered, c(0x31343b));
    s.set_color(StyleColor::FrameBgActive, c(0x46506a)); // clearer focus state

    // Buttons — blue primary from the Slint toolbox.
    s.set_color(StyleColor::Button, c(0x3e6a90));
    s.set_color(StyleColor::ButtonHovered, c(0x6aa8e0)); // was #58a6ff — calmer
    s.set_color(StyleColor::ButtonActive, c(0x3e6a90));

    // Headers / selectable rows
    s.set_color(StyleColor::Header, c(0x3e6a90));
    s.set_color(StyleColor::HeaderHovered, c(0x6aa8e0));
    s.set_color(StyleColor::HeaderActive, c(0x3e6a90));

    // Tabs (docking)
    s.set_color(StyleColor::Tab, c(0x202124));
    s.set_color(StyleColor::TabHovered, c(0x3e6a90));
    s.set_color(StyleColor::TabSelected, c(0x2b2d31));
    s.set_color(StyleColor::TabSelectedOverline, c(0x3e6a90));
    s.set_color(StyleColor::TabDimmed, c(0x18191b));
    s.set_color(StyleColor::TabDimmedSelected, c(0x2c3e50));

    s.set_color(StyleColor::DockingPreview, c(0x3e6a90));
    s.set_color(StyleColor::DockingEmptyBg, c(0x111214));

    // Text — soft white instead of pure #fff, muted text slightly brighter.
    s.set_color(StyleColor::Text, c(0xf0f0f0));
    s.set_color(StyleColor::TextDisabled, c(0xa0a6b0));
    s.set_color(StyleColor::TextSelectedBg, c(0x3e6a90));

    // Checkmarks / sliders / scrollbars (gold accent)
    s.set_color(StyleColor::CheckMark, c(0xf0b132));
    s.set_color(StyleColor::SliderGrab, c(0x3e6a90));
    s.set_color(StyleColor::SliderGrabActive, c(0x6aa8e0));
    s.set_color(StyleColor::ScrollbarBg, c(0x1f2023));
    s.set_color(StyleColor::ScrollbarGrab, c(0x5a5d66));
    s.set_color(StyleColor::ScrollbarGrabHovered, c(0x3e6a90));
    s.set_color(StyleColor::ScrollbarGrabActive, c(0x6aa8e0));

    // Separators and tables
    s.set_color(StyleColor::Separator, c(0x45484f));
    s.set_color(StyleColor::SeparatorHovered, c(0x3e6a90));
    s.set_color(StyleColor::SeparatorActive, c(0x6aa8e0));
    s.set_color(StyleColor::TableHeaderBg, c(0x242932));
    s.set_color(StyleColor::TableBorderStrong, c(0x45484f));
    s.set_color(StyleColor::TableBorderLight, c(0x3a3d44));
    s.set_color(StyleColor::TableRowBg, c(0x1b1c1f));
    s.set_color(StyleColor::TableRowBgAlt, c(0x151619));

    s.set_color(StyleColor::NavCursor, c(0xf0b132));
    s.set_color(StyleColor::NavWindowingHighlight, c(0x6aa8e0));
    s.set_color(StyleColor::NavWindowingDimBg, [0.0, 0.0, 0.0, 0.6]);
    s.set_color(StyleColor::ModalWindowDimBg, [0.0, 0.0, 0.0, 0.7]);

    // Centered window titles — borrowed from the ImThemes snippet; a harmless
    // cosmetic tweak that matches the original Slint screenshots.
    s.set_window_title_align([0.5, 0.5]);

    // Same rounded language as the Slint panels, slightly crisper.
    s.set_window_rounding(5.0);
    s.set_frame_rounding(3.0);
    s.set_child_rounding(3.0);
    s.set_popup_rounding(3.0);
    s.set_tab_rounding(4.0);
    s.set_scrollbar_rounding(3.0);
    s.set_grab_rounding(3.0);
    s.set_window_padding([6.0, 6.0]);
    s.set_frame_padding([6.0, 3.0]);
    s.set_item_spacing([7.0, 4.0]);
}
