//! "Comfortable Dark Cyan" ImGui theme (by SouthCraftX / ImThemes),
//! translated from the Nim `setupIgStyle()` snippet into dear-imgui-rs 0.23.
//!
//! Docking-branch renames applied:
//!   TabActive  -> TabSelected (+ TabSelectedOverline)
//!   TabUnfocused -> TabDimmed, TabUnfocusedActive -> TabDimmedSelected
//!   NavHighlight -> NavCursor
//!   TabMinWidthForCloseButton = 0 -> both tab close-button min widths = 0
//! Fonts stay the same (embedded Inter / Source Code Pro, OFL).
use dear_imgui_rs::{Context, Direction, FontId, StbTrueTypeFontData, StyleColor};

/// Semantic accents for `text_colored`. The legacy names are kept because
/// call sites use them; the colors now follow the cyan theme.
pub mod accent {
    pub const GOLD: [f32; 4] = [0.03137255, 0.9490196, 0.84313726, 1.0]; // #08F2D7
    pub const GREEN: [f32; 4] = [0.6, 0.9647059, 0.03137255, 1.0]; // #99F608
    pub const RED: [f32; 4] = [1.0, 0.35, 0.35, 1.0];
    pub const MINT: [f32; 4] = [0.49803922, 0.5137255, 1.0, 1.0]; // #7F83FF
}

#[inline]
fn rgba(r: f32, g: f32, b: f32) -> [f32; 4] {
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

/// Apply the Comfortable Dark Cyan style.
pub fn apply(imgui: &mut Context) {
    let s = imgui.style_mut();

    // --- Layout ---
    s.set_alpha(1.0);
    s.set_disabled_alpha(1.0);
    s.set_window_padding([20.0, 20.0]);
    s.set_window_rounding(11.5);
    s.set_window_border_size(0.0);
    s.set_window_min_size([20.0, 20.0]);
    s.set_window_title_align([0.5, 0.5]);
    s.set_window_menu_button_position(Direction::None);
    s.set_child_rounding(20.0);
    s.set_child_border_size(1.0);
    s.set_popup_rounding(17.4);
    s.set_popup_border_size(1.0);
    s.set_frame_padding([20.0, 3.4]);
    s.set_frame_rounding(11.9);
    s.set_frame_border_size(0.0);
    s.set_item_spacing([8.9, 13.4]);
    s.set_item_inner_spacing([7.1, 1.8]);
    s.set_cell_padding([12.1, 9.2]);
    s.set_indent_spacing(0.0);
    s.set_columns_min_spacing(8.7);
    s.set_scrollbar_size(11.6);
    s.set_scrollbar_rounding(15.9);
    s.set_grab_min_size(3.7);
    s.set_grab_rounding(20.0);
    s.set_tab_rounding(9.8);
    s.set_tab_border_size(0.0);
    s.set_tab_close_button_min_width_selected(0.0);
    s.set_tab_close_button_min_width_unselected(0.0);
    s.set_color_button_position(Direction::Right);
    s.set_button_text_align([0.5, 0.5]);
    s.set_selectable_text_align([0.0, 0.0]);

    // --- Colors ---
    s.set_color(StyleColor::Text, rgba(1.0, 1.0, 1.0));
    s.set_color(
        StyleColor::TextDisabled,
        rgba(0.27450982, 0.31764707, 0.4509804),
    );
    s.set_color(
        StyleColor::WindowBg,
        rgba(0.078431375, 0.08627451, 0.101960786),
    );
    s.set_color(
        StyleColor::ChildBg,
        rgba(0.09411765, 0.101960786, 0.11764706),
    );
    s.set_color(
        StyleColor::PopupBg,
        rgba(0.078431375, 0.08627451, 0.101960786),
    );
    s.set_color(
        StyleColor::Border,
        rgba(0.15686275, 0.16862746, 0.19215687),
    );
    s.set_color(
        StyleColor::BorderShadow,
        rgba(0.078431375, 0.08627451, 0.101960786),
    );
    s.set_color(
        StyleColor::FrameBg,
        rgba(0.11372549, 0.1254902, 0.15294118),
    );
    s.set_color(
        StyleColor::FrameBgHovered,
        rgba(0.15686275, 0.16862746, 0.19215687),
    );
    s.set_color(
        StyleColor::FrameBgActive,
        rgba(0.15686275, 0.16862746, 0.19215687),
    );
    s.set_color(
        StyleColor::TitleBg,
        rgba(0.047058824, 0.05490196, 0.07058824),
    );
    s.set_color(
        StyleColor::TitleBgActive,
        rgba(0.047058824, 0.05490196, 0.07058824),
    );
    s.set_color(
        StyleColor::TitleBgCollapsed,
        rgba(0.078431375, 0.08627451, 0.101960786),
    );
    s.set_color(
        StyleColor::MenuBarBg,
        rgba(0.09803922, 0.105882354, 0.12156863),
    );
    s.set_color(
        StyleColor::ScrollbarBg,
        rgba(0.047058824, 0.05490196, 0.07058824),
    );
    s.set_color(
        StyleColor::ScrollbarGrab,
        rgba(0.11764706, 0.13333334, 0.14901961),
    );
    s.set_color(
        StyleColor::ScrollbarGrabHovered,
        rgba(0.15686275, 0.16862746, 0.19215687),
    );
    s.set_color(
        StyleColor::ScrollbarGrabActive,
        rgba(0.11764706, 0.13333334, 0.14901961),
    );
    s.set_color(StyleColor::CheckMark, rgba(0.03137255, 0.9490196, 0.84313726));
    s.set_color(StyleColor::SliderGrab, rgba(0.03137255, 0.9490196, 0.84313726));
    s.set_color(
        StyleColor::SliderGrabActive,
        rgba(0.6, 0.9647059, 0.03137255),
    );
    s.set_color(
        StyleColor::Button,
        rgba(0.11764706, 0.13333334, 0.14901961),
    );
    s.set_color(
        StyleColor::ButtonHovered,
        rgba(0.18039216, 0.1882353, 0.19607843),
    );
    s.set_color(
        StyleColor::ButtonActive,
        rgba(0.15294118, 0.15294118, 0.15294118),
    );
    s.set_color(
        StyleColor::Header,
        rgba(0.14117648, 0.16470589, 0.20784314),
    );
    s.set_color(
        StyleColor::HeaderHovered,
        rgba(0.105882354, 0.105882354, 0.105882354),
    );
    s.set_color(
        StyleColor::HeaderActive,
        rgba(0.078431375, 0.08627451, 0.101960786),
    );
    s.set_color(
        StyleColor::Separator,
        rgba(0.12941177, 0.14901961, 0.19215687),
    );
    s.set_color(
        StyleColor::SeparatorHovered,
        rgba(0.15686275, 0.18431373, 0.2509804),
    );
    s.set_color(
        StyleColor::SeparatorActive,
        rgba(0.15686275, 0.18431373, 0.2509804),
    );
    s.set_color(
        StyleColor::ResizeGrip,
        rgba(0.14509805, 0.14509805, 0.14509805),
    );
    s.set_color(
        StyleColor::ResizeGripHovered,
        rgba(0.03137255, 0.9490196, 0.84313726),
    );
    s.set_color(StyleColor::ResizeGripActive, rgba(1.0, 1.0, 1.0));
    s.set_color(
        StyleColor::Tab,
        rgba(0.078431375, 0.08627451, 0.101960786),
    );
    s.set_color(
        StyleColor::TabHovered,
        rgba(0.11764706, 0.13333334, 0.14901961),
    );
    // Docking branch: TabActive -> TabSelected.
    s.set_color(
        StyleColor::TabSelected,
        rgba(0.11764706, 0.13333334, 0.14901961),
    );
    s.set_color(
        StyleColor::TabSelectedOverline,
        rgba(0.11764706, 0.13333334, 0.14901961),
    );
    s.set_color(
        StyleColor::TabDimmed,
        rgba(0.078431375, 0.08627451, 0.101960786),
    );
    s.set_color(
        StyleColor::TabDimmedSelected,
        rgba(0.1254902, 0.27450982, 0.57254905),
    );
    s.set_color(
        StyleColor::TabDimmedSelectedOverline,
        rgba(0.1254902, 0.27450982, 0.57254905),
    );
    s.set_color(
        StyleColor::DockingPreview,
        rgba(0.49803922, 0.5137255, 1.0),
    );
    s.set_color(
        StyleColor::DockingEmptyBg,
        rgba(0.078431375, 0.08627451, 0.101960786),
    );
    s.set_color(
        StyleColor::PlotLines,
        rgba(0.52156866, 0.6, 0.7019608),
    );
    s.set_color(
        StyleColor::PlotLinesHovered,
        rgba(0.039215688, 0.98039216, 0.98039216),
    );
    s.set_color(
        StyleColor::PlotHistogram,
        rgba(0.03137255, 0.9490196, 0.84313726),
    );
    s.set_color(
        StyleColor::PlotHistogramHovered,
        rgba(0.15686275, 0.18431373, 0.2509804),
    );
    s.set_color(
        StyleColor::TableHeaderBg,
        rgba(0.047058824, 0.05490196, 0.07058824),
    );
    s.set_color(
        StyleColor::TableBorderStrong,
        rgba(0.047058824, 0.05490196, 0.07058824),
    );
    s.set_color(StyleColor::TableBorderLight, rgba(0.0, 0.0, 0.0));
    s.set_color(
        StyleColor::TableRowBg,
        rgba(0.11764706, 0.13333334, 0.14901961),
    );
    s.set_color(
        StyleColor::TableRowBgAlt,
        rgba(0.09803922, 0.105882354, 0.12156863),
    );
    s.set_color(StyleColor::TextSelectedBg, rgba(0.9372549, 0.9372549, 0.9372549));
    s.set_color(
        StyleColor::DragDropTarget,
        rgba(0.49803922, 0.5137255, 1.0),
    );
    // NavHighlight -> NavCursor in current ImGui.
    s.set_color(
        StyleColor::NavCursor,
        rgba(0.26666668, 0.2901961, 1.0),
    );
    s.set_color(
        StyleColor::NavWindowingHighlight,
        rgba(0.49803922, 0.5137255, 1.0),
    );
    s.set_color(
        StyleColor::NavWindowingDimBg,
        [0.19607843, 0.1764706, 0.54509807, 0.5019608],
    );
    s.set_color(
        StyleColor::ModalWindowDimBg,
        [0.19607843, 0.1764706, 0.54509807, 0.5019608],
    );
}
