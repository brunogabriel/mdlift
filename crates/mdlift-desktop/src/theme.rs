use std::borrow::Cow;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, px, rgb};

// A restrained subset of Tokyo Night Moon: https://github.com/folke/tokyonight.nvim.
pub const BACKGROUND: u32 = 0x222436;
pub const PANEL: u32 = 0x1e2030;
pub const CANVAS: u32 = 0x191b29;
pub const HIGHLIGHT: u32 = 0x2f334d;
pub const CARD_BORDER: u32 = 0x292c42;
pub const FOREGROUND: u32 = 0xc8d3f5;
pub const MUTED: u32 = 0x828bb8;
pub const BLUE: u32 = 0x82aaff;
pub const SUCCESS: u32 = 0x9ece6a;
pub const ERROR: u32 = 0xff757f;
pub const ROW_HEIGHT: f32 = 36.;

fn color(value: u32) -> Hsla {
    rgb(value).into()
}

pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/mona/MonaSans-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/mona/MonaSans-Medium.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/mona/MonaSans-SemiBold.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/mona/MonaSans-Bold.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/mona/MonaSans-Italic.ttf").as_slice()),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/mona/MonaSans-SemiBoldItalic.ttf").as_slice(),
            ),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/mona/MonaSans-BoldItalic.ttf").as_slice(),
            ),
        ])
        .expect("failed to load bundled Mona Sans fonts");
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = "Mona Sans".into();
        theme.font_size = px(16.);
        theme.mono_font_size = px(15.);
        theme.radius = px(6.);
        theme.radius_lg = px(10.);
        theme.window_radius = px(10.);
        theme.background = color(BACKGROUND);
        theme.foreground = color(FOREGROUND);
        theme.border = color(HIGHLIGHT);
        theme.input = color(HIGHLIGHT);
        theme.muted = color(PANEL);
        theme.muted_foreground = color(MUTED);
        theme.accent = color(HIGHLIGHT);
        theme.accent_foreground = color(FOREGROUND);
        theme.button = color(BACKGROUND);
        theme.button_foreground = color(FOREGROUND);
        theme.button_hover = color(HIGHLIGHT);
        theme.button_active = color(HIGHLIGHT);
        theme.primary = color(BLUE);
        theme.primary_foreground = color(PANEL);
        theme.primary_hover = color(0x9abaff);
        theme.primary_active = color(0x7197e6);
        theme.button_primary = theme.primary;
        theme.button_primary_foreground = theme.primary_foreground;
        theme.button_primary_hover = theme.primary_hover;
        theme.button_primary_active = theme.primary_active;
        theme.secondary = color(PANEL);
        theme.secondary_foreground = color(FOREGROUND);
        theme.secondary_hover = color(HIGHLIGHT);
        theme.secondary_active = color(HIGHLIGHT);
        theme.colors.list = color(PANEL);
        theme.list_head = color(PANEL);
        theme.list_hover = color(BACKGROUND);
        theme.list_active = color(HIGHLIGHT);
        theme.list_active_border = color(HIGHLIGHT);
        theme.list_even = color(PANEL);
        theme.sidebar = color(PANEL);
        theme.sidebar_foreground = color(FOREGROUND);
        theme.sidebar_border = color(HIGHLIGHT);
        theme.selection = color(0x3b4261);
        theme.ring = color(BLUE);
        theme.caret = color(BLUE);
        theme.link = color(BLUE);
        theme.link_hover = color(0x9abaff);
        theme.link_active = color(BLUE);
        theme.popover = color(PANEL);
        theme.popover_foreground = color(FOREGROUND);
        theme.table = color(BACKGROUND);
        theme.table_head = color(PANEL);
        theme.table_head_foreground = color(FOREGROUND);
        theme.table_hover = color(HIGHLIGHT);
        theme.scrollbar = theme.transparent;
        theme.scrollbar_thumb = color(HIGHLIGHT);
        theme.scrollbar_thumb_hover = color(MUTED);
        theme.progress_bar = color(BLUE);
        theme.danger = color(ERROR);
        theme.danger_foreground = color(PANEL);
    });
    Theme::set_scrollbar_mode(gpui_kit::component::scroll::ScrollbarMode::Scrolling, cx);
}
