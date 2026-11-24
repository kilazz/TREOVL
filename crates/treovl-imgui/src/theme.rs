//! Hybrid theme: the project's Slint-era structure and density combined with
//! the "Comfortable Dark Cyan" accents from ImThemes.
//!
//! Rounding is deliberately kept small (4-6 px) instead of the 11-20 px of the
//! original ImThemes snippet: dense inspectors and outliners stay readable.
//! Docking-branch color names follow dear-imgui-rs 0.23:
//!   TabActive -> TabSelected, NavHighlight -> NavCursor.
//! Fonts are the embedded Inter / Source Code Pro (OFL), unchanged.
use dear_imgui_rs::{Context, Direction, FontId, StbTrueTypeFontData, StyleColor};

/// Semantic accents for `text_colored`. Names are legacy, colors follow the
/// hybrid palette: primary cyan, secondary lime, blue selection.
pub mod accent {
    /// Primary cyan — used for labels, badges, modified markers.
    pub const GOLD: [f32; 4] = [0.03, 0.86, 0.79, 1.0];
    /// Secondary lime — positive/status text.
    pub const GREEN: [f32; 4] = [0.60, 0.94, 0.15, 1.0];
    /// Error red.
    pub const RED: [f32; 4] = [1.0, 0.33, 0.36, 1.0];
    /// Periwinkle — secondary info (e.g. loaded HDRI).
    pub const MINT: [f32; 4] = [0.56, 0.59, 1.0, 1.0];
}

#[inline]
fn c(hex: u32) -> [f32; 4] {
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        1.0,
    ]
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
    use dear_imgui_rs::FontSource;
    let load = |bytes: &'static [u8], size: f32| -> Option<FontId> {
        let data = StbTrueTypeFontData::from_slice(bytes).ok()?;
        Some(
            imgui
                .font_atlas()
                .add_font(&[FontSource::stb_truetype_with_size(data, size)]),
        )
    };
    Fonts {
        ui_bold: load(INTER_TTF, 14.0),
        mono: load(SOURCE_CODE_PRO_TTF, 12.0),
    }
}

/// Apply the hybrid theme.
pub fn apply(imgui: &mut Context) {
    let s = imgui.style_mut();

    // --- Geometry: our spacing, gently rounded ---
    s.set_alpha(1.0);
    s.set_disabled_alpha(1.0);
    s.set_window_padding([6.0, 6.0]);
    s.set_window_rounding(6.0);
    s.set_window_border_size(0.0);
    s.set_window_min_size([20.0, 20.0]);
    s.set_window_title_align([0.5, 0.5]);
    s.set_window_menu_button_position(Direction::None);
    s.set_child_rounding(4.0);
    s.set_child_border_size(1.0);
    s.set_popup_rounding(5.0);
    s.set_popup_border_size(1.0);
    s.set_frame_padding([6.0, 3.0]);
    s.set_frame_rounding(4.0);
    s.set_frame_border_size(0.0);
    s.set_item_spacing([7.0, 4.0]);
    s.set_item_inner_spacing([6.0, 2.0]);
    s.set_cell_padding([9.0, 6.0]);
    s.set_indent_spacing(16.0);
    s.set_columns_min_spacing(8.7);
    s.set_scrollbar_size(11.0);
    s.set_scrollbar_rounding(4.0);
    s.set_grab_min_size(8.0);
    s.set_grab_rounding(4.0);
    s.set_tab_rounding(4.0);
    s.set_tab_border_size(0.0);
    s.set_tab_close_button_min_width_selected(0.0);
    s.set_tab_close_button_min_width_unselected(0.0);
    s.set_color_button_position(Direction::Right);
    s.set_button_text_align([0.5, 0.5]);
    s.set_selectable_text_align([0.0, 0.0]);

    // --- Surfaces: ImThemes dark cyan, with our clearer borders ---
    s.set_color(StyleColor::WindowBg, c(0x14161a));
    s.set_color(StyleColor::ChildBg, c(0x1b1d22));
    s.set_color(StyleColor::PopupBg, c(0x202227));
    s.set_color(StyleColor::Border, c(0x404652));
    s.set_color(StyleColor::BorderShadow, c(0x101216));
    s.set_color(StyleColor::TitleBg, c(0x14161a));
    s.set_color(StyleColor::TitleBgActive, c(0x1b1d22));
    s.set_color(StyleColor::TitleBgCollapsed, c(0x14161a));
    s.set_color(StyleColor::MenuBarBg, c(0x181a1f));

    // Inputs: our focus state, cyan-tinted.
    s.set_color(StyleColor::FrameBg, c(0x1e2024));
    s.set_color(StyleColor::FrameBgHovered, c(0x282b31));
    s.set_color(StyleColor::FrameBgActive, c(0x2d4e58));

    // Buttons: dark teal base, cyan hover, our blue for pressed.
    s.set_color(StyleColor::Button, c(0x25424a));
    s.set_color(StyleColor::ButtonHovered, c(0x2d6a70));
    s.set_color(StyleColor::ButtonActive, c(0x3e6a90));

    // Selection / headers: blue-teal hybrid.
    s.set_color(StyleColor::Header, c(0x2a4f5c));
    s.set_color(StyleColor::HeaderHovered, c(0x2e7280));
    s.set_color(StyleColor::HeaderActive, c(0x08d9bf));

    // Tabs (docking branch).
    s.set_color(StyleColor::Tab, c(0x202227));
    s.set_color(StyleColor::TabHovered, c(0x2d6a70));
    s.set_color(StyleColor::TabSelected, c(0x2a4f5c));
    s.set_color(StyleColor::TabSelectedOverline, c(0x08d9bf));
    s.set_color(StyleColor::TabDimmed, c(0x181a1e));
    s.set_color(StyleColor::TabDimmedSelected, c(0x2c4054));
    s.set_color(StyleColor::TabDimmedSelectedOverline, c(0x08d9bf));
    s.set_color(StyleColor::DockingPreview, c(0x08d9bf));
    s.set_color(StyleColor::DockingEmptyBg, c(0x101216));

    // Text.
    s.set_color(StyleColor::Text, c(0xe8ecf2));
    s.set_color(StyleColor::TextDisabled, c(0x9da7bd));
    s.set_color(StyleColor::TextSelectedBg, c(0x2d6a70));

    // Checkmarks / sliders / scrollbars — cyan + lime accents.
    s.set_color(StyleColor::CheckMark, c(0x08f2d7));
    s.set_color(StyleColor::SliderGrab, c(0x08f2d7));
    s.set_color(StyleColor::SliderGrabActive, c(0x99f608));
    s.set_color(StyleColor::ScrollbarBg, c(0x101216));
    s.set_color(StyleColor::ScrollbarGrab, c(0x2a3038));
    s.set_color(StyleColor::ScrollbarGrabHovered, c(0x2d6a70));
    s.set_color(StyleColor::ScrollbarGrabActive, c(0x08f2d7));

    // Separators and tables.
    s.set_color(StyleColor::Separator, c(0x404652));
    s.set_color(StyleColor::SeparatorHovered, c(0x2e7280));
    s.set_color(StyleColor::SeparatorActive, c(0x08d9bf));
    s.set_color(StyleColor::TableHeaderBg, c(0x22262d));
    s.set_color(StyleColor::TableBorderStrong, c(0x404652));
    s.set_color(StyleColor::TableBorderLight, c(0x30353e));
    s.set_color(StyleColor::TableRowBg, c(0x1b1d22));
    s.set_color(StyleColor::TableRowBgAlt, c(0x16181c));

    s.set_color(StyleColor::ResizeGrip, c(0x30353e));
    s.set_color(StyleColor::ResizeGripHovered, c(0x08f2d7));
    s.set_color(StyleColor::ResizeGripActive, c(0xe8ecf2));
    s.set_color(StyleColor::PlotLines, c(0x8599b3));
    s.set_color(StyleColor::PlotLinesHovered, c(0x64fafa));
    s.set_color(StyleColor::PlotHistogram, c(0x08f2d7));
    s.set_color(StyleColor::PlotHistogramHovered, c(0x99f608));
    s.set_color(StyleColor::DragDropTarget, c(0x7f83ff));
    s.set_color(StyleColor::NavCursor, c(0x08f2d7));
    s.set_color(StyleColor::NavWindowingHighlight, c(0x7f83ff));
    s.set_color(StyleColor::NavWindowingDimBg, [0.08, 0.09, 0.12, 0.6]);
    s.set_color(StyleColor::ModalWindowDimBg, [0.05, 0.06, 0.08, 0.7]);
}
