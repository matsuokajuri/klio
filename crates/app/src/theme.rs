//! 界面用到的全部颜色和尺寸。其他文件只按用途取用，不写具体数值。

use gpui::{
    App, Font, FontFallbacks, Global, Hsla, Pixels, SharedString, Window, font, px, rgb, rgba,
};
use gpui_base::LayoutDirection;
use klio_core::{Kind, Level, lang};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::core::BOOL;

use crate::data::Lane;
use crate::settings::{Look, Settings};

pub const TOP_BAR_H: Pixels = px(48.);
/// 时间轴里每一类问题的行高，以及下方刻度的高度。
pub const LANE_H: Pixels = px(23.);
pub const AXIS_H: Pixels = px(24.);
pub const DAY_H: Pixels = px(34.);
pub const ISSUE_H: Pixels = px(48.);
pub const RECORD_H: Pixels = px(46.);
/// 左侧列表的初始、最小和最大宽度。
pub const LIST_W: [Pixels; 3] = [px(384.), px(360.), px(640.)];
/// 正文再宽就不好读了。
pub const PROSE_W: Pixels = px(620.);
/// 窗口边缘到内容的距离。
pub const GUTTER: Pixels = px(16.);

pub const R_SMALL: Pixels = px(4.);
pub const R_CONTROL: Pixels = px(8.);
pub const R_SURFACE: Pixels = px(10.);

pub const FS_CAPTION: Pixels = px(12.);
pub const FS_BODY: Pixels = px(13.);
pub const FS_ROW: Pixels = px(14.);
pub const FS_TITLE: Pixels = px(20.);

const SANS: &str = "Segoe UI Variable Text";
const DISPLAY: &str = "Segoe UI Variable Display";
const MONO: &str = "Cascadia Mono";
/// 窗口按钮的图标字体。Windows 10 没有 Fluent 版，会用后面的 MDL2。
const WINDOW_ICONS: &str = "Segoe Fluent Icons";

fn with_fallbacks(family: &'static str, fallbacks: &[&str]) -> Font {
    Font {
        // 必须指明用哪种字体：在日文等系统上，默认回退会让汉字混用几种字形。
        fallbacks: Some(FontFallbacks::from_fonts(
            fallbacks.iter().map(|s| s.to_string()).collect(),
        )),
        ..font(family)
    }
}

/// 组件库自带的文字和左右方向也跟着当前语言。它自己只看系统语言，所以每次都要说明。
pub fn follow_language(cx: &mut App) {
    gpui_component::set_locale(lang::current().tag);
    let direction = if lang::current().rtl {
        LayoutDirection::Rtl
    } else {
        LayoutDirection::Ltr
    };
    direction.set_global(cx);
}

/// 一个字占一格的语言，标签和时间都短得多。
fn compact() -> bool {
    matches!(lang::current().tag, "zh-CN" | "zh-TW" | "ja" | "ko")
}

/// 时间轴行首的宽度。
pub fn lane_label_w() -> Pixels {
    let short = matches!(lang::current().tag, "zh-CN" | "zh-TW");
    px(if short { 176. } else { 236. })
}

/// 依据一栏里标签的宽度，更长的折行。
pub fn fact_label_w() -> Pixels {
    px(if compact() { 84. } else { 124. })
}

/// 精确到秒的时间占多宽。
pub fn moment_w() -> Pixels {
    px(if compact() { 106. } else { 122. })
}

/// 总览排名里“次数”和“最近一次”两栏的宽度。
pub fn rank_w() -> [Pixels; 2] {
    if compact() {
        [px(48.), px(130.)]
    } else {
        [px(72.), px(164.)]
    }
}

/// 当前语言的文字用哪种字体。Segoe UI 自己有拉丁、西里尔和阿拉伯字母。
fn script() -> &'static str {
    match lang::current().tag {
        "zh-TW" => "Microsoft JhengHei UI",
        "ja" => "Yu Gothic UI",
        "ko" => "Malgun Gothic",
        "th" => "Leelawadee UI",
        "hi" | "bn" => "Nirmala UI",
        _ => "Microsoft YaHei UI",
    }
}

pub fn sans() -> Font {
    with_fallbacks(
        SANS,
        &["Segoe UI", script(), "Microsoft YaHei UI", "Yu Gothic UI"],
    )
}

pub fn display() -> Font {
    with_fallbacks(DISPLAY, &["Segoe UI", script(), "Microsoft YaHei UI"])
}

pub fn mono() -> Font {
    with_fallbacks(MONO, &["Consolas", script(), "Microsoft YaHei UI"])
}

pub fn window_icons() -> Font {
    with_fallbacks(WINDOW_ICONS, &["Segoe MDL2 Assets"])
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// 没有云母材质时的窗口底色。
    pub frame: Hsla,
    /// 卡片底色，叠在窗口底色上。
    pub layer: Hsla,
    /// 卡片里再高一层的块，例如原文框。
    pub inset: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_subtle: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub control: Hsla,
    pub wash: Hsla,
    pub wash_strong: Hsla,
    pub overlay: Hsla,
    pub accent: Hsla,
    pub accent_wash: Hsla,
    pub danger: Hsla,
    /// 时间轴上相邻的两类要让色觉异常的人也分得开，改动后需重新校验。
    kinds: [Hsla; Kind::COUNT],
    levels: [Hsla; 4],
}

impl Global for Palette {}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn hexa(value: u32) -> Hsla {
    rgba(value).into()
}

impl Palette {
    pub fn get(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    fn new(dark: bool) -> Self {
        let accent = system_accent(dark);
        if dark {
            Self {
                dark,
                frame: hex(0x1F2022),
                layer: hexa(0xFFFFFF0A),
                inset: hexa(0xFFFFFF0B),
                text: hex(0xF2F3F5),
                text_muted: hex(0xB1B5C0),
                text_subtle: hex(0x8D919E),
                line: hexa(0xFFFFFF14),
                line_strong: hexa(0xFFFFFF2B),
                control: hexa(0xFFFFFF0F),
                wash: hexa(0xFFFFFF0D),
                wash_strong: hexa(0xFFFFFF1A),
                overlay: hex(0x2C2D31),
                accent,
                accent_wash: accent.opacity(0.16),
                danger: hex(0xFF7A6B),
                kinds: [0xEB6263, 0x338CED, 0xD28E05, 0x9887EF, 0x00A888, 0xC04097].map(hex),
                levels: [0xFF7A6B, 0xFF9C7A, 0xF2B24C, 0x8D919E].map(hex),
            }
        } else {
            Self {
                dark,
                frame: hex(0xF3F3F4),
                layer: hexa(0xFFFFFFA6),
                inset: hexa(0x0000000A),
                text: hex(0x1B1C20),
                text_muted: hex(0x555965),
                text_subtle: hex(0x6C707C),
                line: hexa(0x00000014),
                line_strong: hexa(0x0000002E),
                control: hexa(0xFFFFFFB3),
                wash: hexa(0x0000000A),
                wash_strong: hexa(0x00000014),
                overlay: hex(0xFCFCFD),
                accent,
                accent_wash: accent.opacity(0.12),
                danger: hex(0xC0301F),
                kinds: [0xC0301F, 0x257DE0, 0xB87400, 0x6A4CE2, 0x00906F, 0xA8277F].map(hex),
                levels: [0xC0301F, 0xC24A1C, 0xA86400, 0x6C707C].map(hex),
            }
        }
    }

    pub fn kind(&self, kind: Kind) -> Hsla {
        self.kinds[kind as usize]
    }

    pub fn lane(&self, lane: Lane) -> Hsla {
        match lane {
            Lane::Kind(kind) => self.kind(kind),
            // 改动本身不是问题，用中性色。
            Lane::Changes => self.text_subtle,
        }
    }

    pub fn level(&self, level: Level) -> Hsla {
        self.levels[level as usize]
    }

    /// 图标方块等处的同色淡底。
    pub fn tint(&self, color: Hsla) -> Hsla {
        color.opacity(if self.dark { 0.18 } else { 0.13 })
    }
}

/// 读取系统强调色，按 WinUI 的做法在深色下用浅一档、浅色下用深一档。
fn system_accent(dark: bool) -> Hsla {
    let shade = if dark {
        UIColorType::AccentLight2
    } else {
        UIColorType::AccentDark1
    };
    UISettings::new()
        .and_then(|s| s.GetColorValue(shade))
        .map(|c| hex(u32::from_be_bytes([0, c.R, c.G, c.B])))
        .unwrap_or_else(|_| hex(if dark { 0x4CC2FF } else { 0x005FB8 }))
}

/// 系统设置“辅助功能 > 视觉效果 > 动画效果”和 Klio 的设置里，任何一处关掉就不加动画。
pub fn follow_motion_setting(cx: &mut App) {
    let on = UISettings::new().and_then(|s| s.AnimationsEnabled());
    let on = on.unwrap_or(true) && Settings::get(cx).motion;
    cx.set_reduce_motion(!on);
}

/// 用户指定的深浅色，None 表示跟随系统。
/// 开发时用 `KLIO_THEME=light` 或 `dark` 盖过它，不必改设置。
fn forced(cx: &App) -> Option<bool> {
    match std::env::var("KLIO_THEME").as_deref() {
        Ok("dark") => return Some(true),
        Ok("light") => return Some(false),
        _ => {}
    }
    match Settings::get(cx).look {
        Look::System => None,
        Look::Light => Some(false),
        Look::Dark => Some(true),
    }
}

/// 云母和窗口边框由系统来画，深浅要单独告诉它，否则和界面对不上。
pub fn tint_frame(window: &Window, cx: &App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let dark = BOOL::from(Palette::get(cx).dark);
    // SAFETY: 窗口在引用存在期间有效，传入的大小就是 dark 的大小。
    let done = unsafe {
        DwmSetWindowAttribute(
            HWND(handle.hwnd.get() as _),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            std::ptr::from_ref(&dark).cast(),
            size_of::<BOOL>() as u32,
        )
    };
    // 旧系统没有这个属性，那时窗口底色由 Klio 自己画。
    let _ = done;
}

/// 按系统的深浅色刷新调色板，并同步给组件库（输入框、滚动条、提示）。
pub fn apply(window: &mut Window, cx: &mut App) {
    use gpui::WindowAppearance::*;
    use gpui_component::{Theme, ThemeMode};

    let dark = match forced(cx) {
        Some(dark) => dark,
        None => matches!(window.appearance(), Dark | VibrantDark),
    };
    let palette = Palette::new(dark);
    cx.set_global(palette);
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    tint_frame(window, cx);
    Theme::change(mode, Some(window), cx);
    Theme::update(cx, |theme| {
        theme.font_family = SharedString::from(SANS);
        theme.font_size = FS_ROW;
        theme.mono_font_family = SharedString::from(MONO);
        theme.background = gpui::transparent_black();
        theme.foreground = palette.text;
        theme.muted_foreground = palette.text_subtle;
        theme.popover = palette.overlay;
        theme.popover_foreground = palette.text;
        theme.border = palette.line;
        theme.caret = palette.text;
        theme.ring = palette.accent;
        theme.selection = palette.accent.opacity(0.35);
        theme.scrollbar = gpui::transparent_black();
        theme.scrollbar_thumb = palette.line_strong;
        theme.scrollbar_thumb_hover = palette.text_subtle;
    });
}
