//! Slint-era theme ported to Dear ImGui.
//!
//! Color values are taken verbatim from the deleted `ui/app.slint`
//! (`git show 1a9a24b^:ui/app.slint`). Role mapping:
//!   - window/panel background ........ #2b2d31  (border #3f4248)
//!   - menu bar / title bar ........... #1f2023 / #202124
//!   - frame/input background ......... #1e2024
//!   - primary accent (blue) .......... #3e6a90  (hover #58a6ff)
//!   - gold accent .................... #f0b132  (hover #d28e1b)
//!   - green accent ................... #23a55a  (hover #57f287)
//!   - violet accent .................. #5865f2
//!   - text / muted text .............. #cfcfcf / #949ba4
//!   - selected row ................... #3e6a90
//!   - alternating row stripes ........ #18191b / #141517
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

/// Fonts used by the Slint-style UI.
/// The first font added to the atlas becomes ImGui's default — Segoe UI,
/// matching the sans-serif face used throughout the original Slint frontend.
/// Consolas is only pushed explicitly for the log and hex editor.
pub struct Fonts {
    pub ui_bold: Option<FontId>,
    pub mono: Option<FontId>,
}

/// Load fonts at startup. Call once, before the renderer builds the atlas.
pub fn load_fonts(imgui: &Context) -> Fonts {
    use dear_imgui_rs::{FontConfig, FontSource};
    // Slint's text engine rasterizes at high density with subpixel-style
    // smoothing. stb_truetype has no LCD mode, but oversampling 2x plus a
    // slightly higher rasterizer density gives a comparably crisp result.
    let load = |path: &str, size: f32| -> Option<FontId> {
        let bytes = std::fs::read(path).ok()?;
        let data = StbTrueTypeFontData::from_bytes(bytes).ok()?;
        let cfg = FontConfig::new()
            .size_pixels(size)
            .oversample_h(2)
            .oversample_v(2)
            .rasterizer_density(1.25);
        Some(
            imgui
                .font_atlas()
                .add_font(&[FontSource::stb_truetype(data).with_config(cfg)]),
        )
    };
    // Order matters: the first font is ImGui's default for all regular text.
    let ui_regular = load("C:\\Windows\\Fonts\\segoeui.ttf", 14.0);
    let _ = ui_regular;
    let ui_bold = load("C:\\Windows\\Fonts\\seguisb.ttf", 14.0);
    Fonts {
        ui_bold,
        mono: load("C:\\Windows\\Fonts\\consola.ttf", 12.0),
    }
}

/// Apply the Slint color palette to the ImGui context.
pub fn apply(imgui: &mut Context) {
    let s = imgui.style_mut();

    // Surfaces — matched to the Slint screenshot: near-black shell (#141414)
    // with slightly lighter panels (#18191b) and hairline borders (#353535).
    s.set_color(StyleColor::WindowBg, c(0x141414));
    s.set_color(StyleColor::ChildBg, c(0x18191b));
    s.set_color(StyleColor::PopupBg, c(0x1e2024));
    s.set_color(StyleColor::MenuBarBg, c(0x141414));
    s.set_color(StyleColor::Border, c(0x353535));
    s.set_color(StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]);

    // Titles
    s.set_color(StyleColor::TitleBg, c(0x141414));
    s.set_color(StyleColor::TitleBgActive, c(0x18191b));
    s.set_color(StyleColor::TitleBgCollapsed, c(0x141414));

    // Inputs / frames
    s.set_color(StyleColor::FrameBg, c(0x1e2024));
    s.set_color(StyleColor::FrameBgHovered, c(0x2e3035));
    s.set_color(StyleColor::FrameBgActive, c(0x3e4450));

    // Buttons (blue primary)
    s.set_color(StyleColor::Button, c(0x3e6a90));
    s.set_color(StyleColor::ButtonHovered, c(0x58a6ff));
    s.set_color(StyleColor::ButtonActive, c(0x3e6a90));

    // Headers / selectable rows (blue primary)
    s.set_color(StyleColor::Header, c(0x3e6a90));
    s.set_color(StyleColor::HeaderHovered, c(0x58a6ff));
    s.set_color(StyleColor::HeaderActive, c(0x3e6a90));

    // Tabs (docking)
    s.set_color(StyleColor::Tab, c(0x202124));
    s.set_color(StyleColor::TabHovered, c(0x3e6a90));
    s.set_color(StyleColor::TabSelected, c(0x2b2d31));
    s.set_color(StyleColor::TabSelectedOverline, c(0x3e6a90));
    s.set_color(StyleColor::TabDimmed, c(0x18191b));
    s.set_color(StyleColor::TabDimmedSelected, c(0x2c3e50));

    // Docking visuals
    s.set_color(StyleColor::DockingPreview, c(0x3e6a90));
    s.set_color(StyleColor::DockingEmptyBg, c(0x111214));

    // Text
    s.set_color(StyleColor::Text, c(0xcfcfcf));
    s.set_color(StyleColor::TextDisabled, c(0x949ba4));
    s.set_color(StyleColor::TextSelectedBg, c(0x3e6a90));

    // Checkmarks / sliders / scrollbars (gold accent)
    s.set_color(StyleColor::CheckMark, c(0xf0b132));
    s.set_color(StyleColor::SliderGrab, c(0x3e6a90));
    s.set_color(StyleColor::SliderGrabActive, c(0x58a6ff));
    s.set_color(StyleColor::ScrollbarBg, c(0x1f2023));
    s.set_color(StyleColor::ScrollbarGrab, c(0x4e5058));
    s.set_color(StyleColor::ScrollbarGrabHovered, c(0x3e6a90));
    s.set_color(StyleColor::ScrollbarGrabActive, c(0x58a6ff));

    // Separators and tables
    s.set_color(StyleColor::Separator, c(0x3f4248));
    s.set_color(StyleColor::SeparatorHovered, c(0x3e6a90));
    s.set_color(StyleColor::SeparatorActive, c(0x58a6ff));
    s.set_color(StyleColor::TableHeaderBg, c(0x242932));
    s.set_color(StyleColor::TableBorderStrong, c(0x3f4248));
    s.set_color(StyleColor::TableBorderLight, c(0x353535));
    s.set_color(StyleColor::TableRowBg, c(0x18191b));
    s.set_color(StyleColor::TableRowBgAlt, c(0x141517));

    // Navigation / modal
    s.set_color(StyleColor::NavCursor, c(0xf0b132));
    s.set_color(StyleColor::NavWindowingHighlight, c(0x58a6ff));
    s.set_color(StyleColor::NavWindowingDimBg, [0.0, 0.0, 0.0, 0.6]);
    s.set_color(StyleColor::ModalWindowDimBg, [0.0, 0.0, 0.0, 0.7]);

    // Rounded corners — Slint panels use 4-6px radii and pill-shaped tabs.
    s.set_window_rounding(6.0);
    s.set_frame_rounding(4.0);
    s.set_child_rounding(4.0);
    s.set_popup_rounding(4.0);
    s.set_tab_rounding(6.0);
    s.set_scrollbar_rounding(4.0);
    s.set_grab_rounding(4.0);
    s.set_window_padding([8.0, 8.0]);
    s.set_frame_padding([6.0, 4.0]);
    s.set_item_spacing([8.0, 5.0]);
}
