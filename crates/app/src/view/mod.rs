//! 窗口骨架和各处共用的小部件。

mod autopsy;
mod flow;
mod lanes;
mod list;
mod reader;
mod settings;

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Context, Div, ElementId, ExternalPaths,
    Focusable as _, FontWeight, Hsla, SharedString, Stateful, Svg, SvgSize, Window,
    WindowControlArea, canvas, div, img, prelude::*, px, size, svg,
};
use gpui_component::input::Input;
use gpui_component::resizable::{h_resizable, resizable_panel};
use jiff::Timestamp;
use klio_core::{Kind, Level, Origin, lang};

use crate::app::*;
use crate::data::{Lane, Range};
use crate::motion::{QUICK, Thumb, ease};
use crate::theme::{self, Palette};

use flow::{Flow as _, hint, line, mirrored, prose, rtl};
pub use lanes::chart_width;

const LOGO: &[u8] = include_bytes!("../../assets/klio.svg");
const LOGO_SIZE: f32 = 24.;

pub fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Stop => "zap",
        Kind::Crash => "bug",
        Kind::Hang => "hourglass",
        Kind::Service => "cog",
        Kind::Hardware => "hard-drive",
        Kind::Update => "package",
    }
}

fn lane_icon(lane: Lane) -> &'static str {
    match lane {
        Lane::Kind(kind) => kind_icon(kind),
        Lane::Changes => "puzzle",
    }
}

fn level_icon(level: Level) -> &'static str {
    match level {
        Level::Critical => "octagon-alert",
        Level::Error => "circle-x",
        Level::Warning => "triangle-alert",
        Level::Info => "info",
    }
}

/// `Microsoft-Windows-Kernel-Power` 这类长名称去掉公共前缀，窄列里才看得到重点。
fn short_provider(name: &str) -> &str {
    name.strip_prefix("Microsoft-Windows-").unwrap_or(name)
}

/// 同色淡底的图标方块，放在阅读区标题前。
fn tile(name: &str, color: Hsla, p: &Palette) -> Div {
    div()
        .row()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(40.))
        .rounded(theme::R_CONTROL)
        .bg(p.tint(color))
        .child(icon(name, 22., color))
}

/// 次数标记，例如“×5”。只有一次时不显示。
fn count_badge(count: usize, color: Hsla, p: &Palette) -> Option<Div> {
    (count > 1).then(|| {
        div()
            .flex_none()
            .px(px(7.))
            .rounded_full()
            .bg(p.tint(color))
            .text_size(theme::FS_CAPTION)
            .text_color(color)
            .font_weight(FontWeight::SEMIBOLD)
            .child(format!("×{count}"))
    })
}

/// 能点的东西都从这里来，这样悬停、按下和键盘焦点的样子处处一致。
fn pressable(id: impl Into<ElementId>, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .row()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(theme::R_CONTROL)
        .border_1()
        .border_color(gpui::transparent_black())
        .tab_index(0)
        .hover(move |s| s.bg(p.wash))
        .active(move |s| s.bg(p.wash_strong))
        .focus_visible(move |s| s.border_color(p.text))
}

fn text_button(
    id: impl Into<ElementId>,
    name: &str,
    label: &'static str,
    p: Palette,
) -> Stateful<Div> {
    let mark = icon(name, 14., p.text_muted);
    let pointed = matches!(name, "arrow-left" | "undo-2");
    pressable(id, p)
        .h(px(28.))
        .px(px(10.))
        .gap(px(6.))
        .border_color(p.line_strong)
        .bg(p.control)
        .text_size(theme::FS_CAPTION)
        .text_color(p.text)
        .child(if pointed { mirrored(mark) } else { mark })
        .child(line(label))
}

/// 列表为空或出错时居中显示的说明。
fn empty_state(
    name: &str,
    title: impl Into<SharedString>,
    note: impl Into<SharedString>,
    p: &Palette,
) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(24.))
        .text_center()
        .child(icon(name, 32., p.text_subtle))
        .child(
            div()
                .text_size(px(15.))
                .text_color(p.text_muted)
                .child(line(title)),
        )
        .child(
            div()
                .text_size(theme::FS_CAPTION)
                .text_color(p.text_subtle)
                .child(prose(note)),
        )
        .into_any_element()
}

/// 一组互斥选项。`on` 是当前项的序号，它的底色由 `thumb` 画，换选时滑过去。
fn segmented(
    thumb: &Thumb,
    on: Option<usize>,
    parts: impl IntoIterator<Item = Stateful<Div>>,
    p: Palette,
) -> Div {
    let (place, paint) = (thumb.clone(), thumb.clone());
    let under = canvas(
        |_, _, _| (),
        move |_, _, window, cx| paint.paint(on, p, window, cx),
    );
    div()
        // 第一个是底色自己。
        .on_children_prepainted(move |bounds, _, _| place.place(&bounds[1..]))
        .child(under.absolute().size_full())
        .children(parts)
        .relative()
        .row()
        .flex_none()
        .p(px(2.))
        .gap(px(2.))
        .rounded(theme::R_CONTROL)
        .border_1()
        .border_color(p.line)
        .bg(p.control)
}

fn segment(id: impl Into<ElementId>, on: bool, p: Palette) -> Stateful<Div> {
    pressable(id, p)
        .h(px(26.))
        .px(px(10.))
        .gap(px(6.))
        .rounded(px(6.))
        .text_size(theme::FS_CAPTION)
        .text_color(if on { p.text } else { p.text_muted })
        .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
}

impl Klio {
    fn clock(&self, time: Timestamp, format: &str) -> String {
        lang::clock(&time.to_zoned(self.tz.clone()), format)
    }

    /// 按屏幕的实际像素画标志，缩放比例改变时重画。交给 gpui 去缩放会发虚。
    fn fit_logo(&mut self, window: &Window, cx: &App) {
        let pixels = (LOGO_SIZE * window.scale_factor()).round() as i32;
        if self.logo.as_ref().is_some_and(|(size, _)| *size == pixels) {
            return;
        }
        let renderer = cx.svg_renderer();
        let size = SvgSize::ExactSize(size(pixels.into(), pixels.into()));
        let logo = renderer
            .parse_svg(LOGO)
            .and_then(|svg| renderer.render_parsed(&svg, size));
        self.logo = Some((pixels, logo.expect("标志是随程序编译进来的，必定能画")));
    }

    /// 顶栏从左到右是：看哪份日志、找什么、看哪段时间。它们决定下面的一切。
    fn top_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::get(cx);
        let drag = || div().h_full().window_control_area(WindowControlArea::Drag);
        let tools = if self.settings.is_some() {
            vec![
                self.settings_title(cx).into_any_element(),
                drag().flex_1().into_any_element(),
            ]
        } else {
            vec![
                self.origin_switch(cx).into_any_element(),
                drag().w(px(12.)).into_any_element(),
                self.search_box(window, cx).into_any_element(),
                drag().flex_1().min_w(px(12.)).into_any_element(),
                self.range_switch(cx).into_any_element(),
                drag().w(px(8.)).into_any_element(),
                self.settings_button(cx).into_any_element(),
                drag().w(px(8.)).into_any_element(),
            ]
        };
        div()
            .h(theme::TOP_BAR_H)
            .flex_none()
            .w_full()
            .row()
            .items_center()
            .child(
                drag()
                    .ps(theme::GUTTER)
                    .pe(px(12.))
                    .row()
                    .items_center()
                    .child(
                        div()
                            .size(px(LOGO_SIZE))
                            .children(self.logo.clone().map(|(_, logo)| img(logo).size_full())),
                    ),
            )
            .children(tools)
            .child(self.window_button("min", "\u{E921}", WindowControlArea::Min, p))
            .child(self.window_button(
                "max",
                if window.is_maximized() {
                    "\u{E923}"
                } else {
                    "\u{E922}"
                },
                WindowControlArea::Max,
                p,
            ))
            .child(self.window_button("close", "\u{E8BB}", WindowControlArea::Close, p))
    }

    fn origin_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::get(cx);
        let file = match self.origin() {
            Some(Origin::File(path)) => Some(path.clone()),
            _ => None,
        };
        let local = self.origin() == Some(&Origin::Local);
        let opened = file.is_some();
        let name = file.as_ref().map(|path| {
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned()
        });
        let tip = match &file {
            Some(path) => format!("{}\n{}", path.display(), t!("点一下打开别的文件（Ctrl+O）")),
            None => t!("打开导出的 .evtx 日志或 .dmp 蓝屏转储（Ctrl+O），也可以直接拖进来").into(),
        };
        let on = match (local, opened) {
            (true, _) => Some(0),
            (_, true) => Some(1),
            _ => None,
        };
        let parts = [
            segment("origin-local", local, p)
                .child(icon(
                    "monitor",
                    14.,
                    if local { p.accent } else { p.text_subtle },
                ))
                .child(line(t!("本机")))
                .tooltip(|window, cx| {
                    hint(t!("这台电脑的日志，有新记录时自动更新")).build(window, cx)
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !local {
                        this.open(Origin::Local, window, cx);
                    }
                })),
            segment("origin-file", opened, p)
                .child(icon(
                    "folder-open",
                    14.,
                    if opened { p.accent } else { p.text_subtle },
                ))
                .child(
                    div()
                        .max_w(px(150.))
                        .truncate()
                        .child(line(name.unwrap_or_else(|| t!("打开文件").into()))),
                )
                .tooltip(move |window, cx| hint(tip.clone()).build(window, cx))
                .on_click(cx.listener(|this, _, window, cx| this.choose_file(window, cx))),
        ];
        segmented(&self.origin_thumb, on, parts, p)
    }

    fn search_box(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::get(cx);
        let search = self.search.read(cx);
        let focused = search.focus_handle(cx).is_focused(window);
        let empty = search.value().is_empty();
        let hint = t!("搜索程序、来源、事件 ID、错误代码");
        // 窄窗口里把位置让给说明文字。
        let roomy = window.viewport_size().width >= px(1100.);
        div()
            .w(px(420.))
            .min_w(px(180.))
            .h(px(32.))
            .row()
            .items_center()
            .ps(px(10.))
            .pe(px(6.))
            .gap(px(6.))
            .rounded(theme::R_CONTROL)
            .border_1()
            .border_color(if focused { p.accent } else { p.line })
            .bg(p.control)
            .child(icon("search", 15., p.text_subtle))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .relative()
                    // 输入框自带的说明放不下时会被生硬切断，所以自己写。
                    .when(empty, |d| {
                        d.child(
                            div()
                                .absolute()
                                .inset_0()
                                .px(px(10.))
                                .row()
                                .items_center()
                                .text_size(theme::FS_BODY)
                                .text_color(p.text_subtle)
                                .child(div().min_w_0().truncate().child(line(hint))),
                        )
                    })
                    .child(
                        Input::new(&self.search)
                            .appearance(false)
                            .cleanable(true)
                            .aria_label(hint)
                            .text_size(theme::FS_BODY),
                    ),
            )
            .when(!focused && empty && roomy, |d| {
                d.child(
                    div()
                        .flex_none()
                        .px(px(5.))
                        .rounded(theme::R_SMALL)
                        .border_1()
                        .border_color(p.line)
                        .text_size(px(11.))
                        .text_color(p.text_subtle)
                        .child("Ctrl+F"),
                )
            })
    }

    fn range_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::get(cx);
        let on = Range::ALL.iter().position(|&r| self.preset == Some(r));
        let parts = Range::ALL.map(|range| {
            segment(range.label(), self.preset == Some(range), p)
                .child(line(range.label()))
                .on_click(cx.listener(move |this, _, _, cx| this.set_range(range, cx)))
        });
        segmented(&self.range_thumb, on, parts, p)
    }

    /// 点击由系统处理，因此最大化按钮能弹出贴靠布局。
    fn window_button(
        &self,
        id: &'static str,
        glyph: &'static str,
        area: WindowControlArea,
        p: Palette,
    ) -> impl IntoElement {
        let close = area == WindowControlArea::Close;
        div()
            .id(id)
            .window_control_area(area)
            .w(px(46.))
            .h_full()
            .row()
            .flex_none()
            .items_center()
            .justify_center()
            .font(theme::window_icons())
            .text_size(px(10.))
            .hover(move |s| {
                if close {
                    s.bg(gpui::rgb(0xC42B1C)).text_color(gpui::white())
                } else {
                    s.bg(p.wash_strong)
                }
            })
            .child(glyph)
    }

    /// 出错时横在列表上方，说清发生了什么，可以关掉。
    fn notice(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let p = Palette::get(cx);
        let text = self.notice.clone()?;
        Some(
            div()
                .mx(theme::GUTTER)
                .mb(px(8.))
                .px(px(12.))
                .py(px(6.))
                .row()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .rounded(theme::R_CONTROL)
                .bg(p.tint(p.danger))
                .text_size(theme::FS_BODY)
                .child(icon("triangle-alert", 15., p.danger))
                .child(prose(text).flex_1().min_w_0())
                .child(
                    pressable("notice-close", p)
                        .size(px(24.))
                        .child(icon("x", 14., p.text_muted))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.notice = None;
                            cx.notify();
                        })),
                )
                .with_animation("notice", Animation::new(QUICK).with_easing(ease), |d, t| {
                    d.opacity(t).relative().top(px(-8. * (1. - t)))
                }),
        )
    }

    /// 已经有内容时再读取别的日志，用一条来回走的细线表示正在进行。
    fn busy_line(&self, p: Palette) -> Option<impl IntoElement + use<>> {
        (self.loading.is_some() && self.data.is_some()).then(|| {
            let animation = Animation::new(Duration::from_millis(1100)).repeat();
            div()
                .absolute()
                .top(theme::TOP_BAR_H - px(2.))
                .left_0()
                .w_full()
                .h(px(2.))
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .h_full()
                        .w(gpui::relative(0.3))
                        .bg(p.accent)
                        .with_animation("busy", animation, |d, t| {
                            d.left(gpui::relative(t * 1.3 - 0.3))
                        }),
                )
        })
    }
}

impl Render for Klio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.animate(window, cx);
        self.fit_logo(window, cx);
        let p = Palette::get(cx);
        let body = match (&self.data, &self.loading) {
            _ if self.settings.is_some() => div()
                .size_full()
                .children(self.settings.as_ref().map(|s| self.settings_page(s, cx)))
                .into_any_element(),
            (None, None) => empty_state(
                "file-search",
                t!("还没有打开日志"),
                t!("按 Ctrl+O 打开文件，或点左上角的“本机”"),
                &p,
            ),
            (None, Some(_)) => {
                let breath = gpui::pulsating_between(0.45, 1.);
                let animation = Animation::new(Duration::from_millis(1400)).repeat();
                div()
                    .size_full()
                    .child(empty_state(
                        "chart-gantt",
                        t!("正在读取日志…"),
                        t!("通常不到一秒"),
                        &p,
                    ))
                    .with_animation("loading", animation.with_easing(breath), |d, t| {
                        d.opacity(t)
                    })
                    .into_any_element()
            }
            (Some(_), _) => {
                let list = resizable_panel()
                    .size(theme::LIST_W[0])
                    .size_range(theme::LIST_W[1]..theme::LIST_W[2])
                    .fixed()
                    .child(self.list(cx));
                let reader = div()
                    .size_full()
                    .border_t_1()
                    .border_color(p.line)
                    .bg(p.layer)
                    .child(self.reader(cx));
                // 分栏按位置记住宽度，两个方向各记各的。
                if rtl() {
                    let reader = reader.rounded_tr(theme::R_SURFACE).border_r_1();
                    h_resizable("main-rtl")
                        .child(resizable_panel().child(reader))
                        .child(list)
                        .into_any_element()
                } else {
                    let reader = reader.rounded_tl(theme::R_SURFACE).border_l_1();
                    h_resizable("main")
                        .child(list)
                        .child(resizable_panel().child(reader))
                        .into_any_element()
                }
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .font(theme::sans())
            .text_size(theme::FS_ROW)
            .text_color(p.text)
            .when(rtl(), |d| d.text_right())
            .when(!crate::has_mica(), |d| d.bg(p.frame))
            .key_context("Klio")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.close_settings(cx);
                this.search.update(cx, |input, cx| input.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &ShowIssues, _, cx| this.set_mode(Mode::Issues, cx)))
            .on_action(cx.listener(|this, _: &ShowRecords, _, cx| this.set_mode(Mode::Records, cx)))
            .on_action(cx.listener(|this, _: &OpenFile, window, cx| this.choose_file(window, cx)))
            .on_action(cx.listener(|this, _: &Reload, window, cx| this.reload(window, cx)))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy_current(cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| this.open_settings(cx)))
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(p.accent_wash))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let Some(path) = paths.paths().first() {
                    this.open_path(path, window, cx);
                }
            }))
            .child(self.top_bar(window, cx))
            .when(self.data.is_some() && self.settings.is_none(), |d| {
                d.child(self.lanes(cx))
            })
            .children(self.notice(cx))
            .child(div().flex_1().min_h_0().child(body))
            .children(self.busy_line(p))
    }
}
