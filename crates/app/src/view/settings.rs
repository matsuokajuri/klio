//! 设置页。盖住顶栏以下的全部内容，按 Esc 回到原来的地方。

use gpui::{AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};
use gpui_component::scroll::ScrollableElement as _;
use jiff::Timestamp;
use klio_core::{Channel, Origin, lang};

use super::flow::{Flow as _, hint, line, prose};
use super::{icon, pressable, segment, segmented, text_button};
use crate::app::{Klio, SettingsPage};
use crate::data::Range;
use crate::mcp;
use crate::motion::{SWAP, fade_in};
use crate::settings::{Look, Settings};
use crate::theme::{self, Palette};

const MB: u64 = 1 << 20;
/// 建议的日志上限。再大的话，打开时要等的时间会明显变长。
const ROOMY: u64 = 64 * MB;
const HOME: &str = env!("CARGO_PKG_REPOSITORY");

/// 一组设置，标题在框外，各行之间用细线隔开。
fn group(title: &'static str, rows: Vec<AnyElement>, p: &Palette) -> Div {
    let rows = rows.into_iter().enumerate().map(|(n, row)| {
        div()
            .px(px(16.))
            .py(px(12.))
            .when(n > 0, |d| d.border_t_1().border_color(p.line))
            .child(row)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .text_size(theme::FS_BODY)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text_muted)
                .child(line(title)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(theme::R_SURFACE)
                .border_1()
                .border_color(p.line)
                .bg(p.layer)
                .children(rows),
        )
}

/// 左边是名称和说明，右边是控件。
fn row(
    label: impl Into<SharedString>,
    about: impl Into<SharedString>,
    control: impl IntoElement,
    p: &Palette,
) -> AnyElement {
    div()
        .row()
        .items_center()
        .gap(px(24.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(prose(label))
                .child(note(about, p)),
        )
        .child(control)
        .into_any_element()
}

fn note(text: impl Into<SharedString>, p: &Palette) -> Div {
    prose(text)
        .text_size(theme::FS_CAPTION)
        .line_height(px(18.))
        .text_color(p.text_muted)
}

/// 等宽字的一块，给用户看清要复制的是什么。
fn code(text: &str, p: &Palette) -> Div {
    div()
        .px(px(12.))
        .py(px(10.))
        .rounded(theme::R_CONTROL)
        .bg(p.inset)
        .font(theme::mono())
        .text_left()
        .text_size(theme::FS_CAPTION)
        .line_height(px(18.))
        .children(text.lines().map(|line| div().child(line.to_owned())))
}

/// 给支持 MCP 的程序用的配置。
fn agent_config(exe: &str) -> String {
    let (exe, flag) = (serde_json::json!(exe), serde_json::json!(mcp::FLAG));
    format!(
        "{{\n  \"mcpServers\": {{\n    \"klio\": {{ \"command\": {exe}, \"args\": [{flag}] }}\n  }}\n}}"
    )
}

fn agent_command(exe: &str) -> String {
    format!(
        "claude mcp add --scope user klio -- \"{exe}\" {}",
        mcp::FLAG
    )
}

fn enlarge(channel: Channel) -> String {
    format!("wevtutil sl {} /ms:{ROOMY}", channel.name())
}

impl Klio {
    /// 打开设置时顶栏只剩返回，免得改动看不见的东西。
    pub(super) fn settings_title(&self, cx: &Context<Self>) -> Stateful<Div> {
        let p = Palette::get(cx);
        text_button("settings-back", "arrow-left", t!("返回"), p)
            .on_click(cx.listener(|this, _, _, cx| this.close_settings(cx)))
    }

    /// 一排互斥的选项，选中后立即生效。
    fn options<T: Copy + PartialEq + 'static, const N: usize>(
        &self,
        slot: usize,
        page: &SettingsPage,
        all: [(T, &'static str); N],
        now: T,
        set: fn(&mut Settings, T),
        cx: &Context<Self>,
    ) -> Div {
        let p = Palette::get(cx);
        let on = all.iter().position(|(value, _)| *value == now);
        let parts = all.into_iter().enumerate().map(|(n, (value, label))| {
            segment(("option", slot * 10 + n), value == now, p)
                .child(line(label))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.change_settings(|s| set(s, value), window, cx)
                }))
        });
        segmented(&page.thumbs[slot], on, parts, p)
    }

    pub(super) fn settings_page(
        &self,
        page: &SettingsPage,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let groups = div()
            .w_full()
            .max_w(px(760.))
            .flex()
            .flex_col()
            .gap(px(26.))
            .child(
                div()
                    .font(theme::display())
                    .text_size(theme::FS_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(line(t!("设置"))),
            )
            .child(self.general_settings(page, cx))
            .child(self.agent_settings(page, cx))
            .child(self.capacity_settings(page, cx))
            .child(self.about(page, cx));
        fade_in(
            "settings",
            SWAP,
            div()
                .size_full()
                .relative()
                .child(
                    div()
                        .id("settings-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&page.scroll)
                        .child(
                            div()
                                .row()
                                .justify_center()
                                .px(px(24.))
                                .pt(px(12.))
                                .pb(px(32.))
                                .child(groups),
                        ),
                )
                .vertical_scrollbar(&page.scroll),
        )
    }

    fn general_settings(&self, page: &SettingsPage, cx: &Context<Self>) -> Div {
        let p = Palette::get(cx);
        let now = Settings::get(cx);
        let looks = Look::ALL.map(|look| (look, look.label()));
        let motions = [(true, t!("跟随系统")), (false, t!("关闭"))];
        let ranges = Range::ALL.map(|range| (range, range.label()));
        let rows = vec![
            self.languages(cx),
            row(
                t!("深浅色"),
                t!("跟着 Windows 变，或固定为一种"),
                self.options(0, page, looks, now.look, |s, v| s.look = v, cx),
                &p,
            ),
            row(
                t!("动画"),
                t!("跟随系统时，由 Windows 的“动画效果”开关决定"),
                self.options(1, page, motions, now.motion, |s, v| s.motion = v, cx),
                &p,
            ),
            row(
                t!("打开时先看"),
                t!("下次打开本机日志时的时间范围。打开文件时总是先看全部"),
                self.options(2, page, ranges, now.range, |s, v| s.range = v, cx),
                &p,
            ),
        ];
        group(t!("界面"), rows, &p)
    }

    /// 每种语言都用它自己写的名字，看不懂现在的界面也能找到。
    fn languages(&self, cx: &Context<Self>) -> AnyElement {
        let p = Palette::get(cx);
        let now = Settings::get(cx).language.as_deref();
        let system = (None, t!("跟随系统"));
        let all = lang::ALL.iter().map(|l| (Some(l.tag), l.name));
        let chips = std::iter::once(system).chain(all).map(|(tag, name)| {
            let on = tag == now;
            pressable(("language", tag.map_or(0, |t| t.as_ptr() as usize)), p)
                .h(px(28.))
                .px(px(10.))
                .border_color(if on { p.accent } else { p.line })
                .text_size(theme::FS_CAPTION)
                .text_color(if on { p.text } else { p.text_muted })
                .when(on, |d| d.bg(p.accent_wash))
                .child(line(name))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let tag = tag.map(str::to_owned);
                    this.change_settings(|s| s.language = tag, window, cx)
                }))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(prose(t!("语言")).child(note(
                t!("跟随系统时，用 Windows 的显示语言。系统写下的原文不受这里影响"),
                &p,
            )))
            .child(div().row().flex_wrap().gap(px(6.)).children(chips))
            .into_any_element()
    }

    fn agent_settings(&self, page: &SettingsPage, cx: &Context<Self>) -> Div {
        let p = Palette::get(cx);
        let on = Settings::get(cx).agent;
        let choices = [(true, t!("允许")), (false, t!("不允许"))];
        let mut rows = vec![row(
            t!("让 Agent 读取诊断和日志"),
            t!("只读，通过 MCP 协议。日志内容会交给那个程序，它若使用云端模型，内容也会发到云端"),
            self.options(3, page, choices, on, |s, v| s.agent = v, cx),
            &p,
        )];
        if let Some(exe) = page.exe.clone().filter(|_| on) {
            let (config, command) = (agent_config(&exe), agent_command(&exe));
            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(note(
                        t!("把下面的配置加进支持 MCP 的程序，由它在需要时启动 Klio。挪动 klio.exe 之后要重新配置"),
                        &p,
                    ))
                    .child(code(&config, &p))
                    .child(
                        div()
                            .row()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(
                                self.copy_button("agent-config", t!("复制配置"), p).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.copy("agent-config", config.clone(), cx)
                                    }),
                                ),
                            )
                            .child(
                                self.copy_button("agent-command", t!("复制 Claude Code 的添加命令"), p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy("agent-command", command.clone(), cx)
                                    })),
                            ),
                    )
                    .into_any_element(),
            );
        }
        group("Agent", rows, &p)
    }

    /// 能查到多久以前，取决于日志能占多大。
    fn capacity_settings(&self, page: &SettingsPage, cx: &Context<Self>) -> Div {
        let p = Palette::get(cx);
        let mut rows = Vec::new();
        let mut small = Vec::new();
        for (channel, capacity) in &page.capacity {
            let text = match capacity {
                Err(err) => tf!("读不到容量：{err}", err),
                Ok(capacity) => {
                    if capacity.limit < ROOMY {
                        small.push(enlarge(*channel));
                    }
                    // 文件大小按块增长，写满时可能比上限略多或略少。
                    let full = capacity.used + MB >= capacity.limit;
                    let limit = capacity.limit.div_ceil(MB);
                    let mut text = if full {
                        tf!("上限 {limit} MB，已写满，每来一条新的就丢掉最早的。", limit)
                    } else {
                        let used = capacity.used.div_ceil(MB);
                        tf!("上限 {limit} MB，用了 {used} MB。", limit, used)
                    };
                    if let Some(oldest) = self.oldest(*channel) {
                        let days = Timestamp::now().duration_since(oldest).as_hours() / 24;
                        let since = self.clock(oldest, "%Y-%m-%d");
                        text.push('\n');
                        text.push_str(&tf!("现在最早到 {since}，{days} 天前。", since, days));
                    }
                    text
                }
            };
            let name = tf!("{log}日志", log = channel.label());
            rows.push(row(name, text, div(), &p));
        }
        if !small.is_empty() {
            let text = small.join("\n");
            let shown = code(&text, &p);
            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(note(
                        tf!(
                            "想查到更久以前，可以把上限调到 {limit} MB：用管理员身份打开终端，运行下面的命令。Klio 不会替你改系统设置",
                            limit = ROOMY / MB
                        ),
                        &p,
                    ))
                    .child(shown)
                    .child(
                        div().row().child(
                            self.copy_button("enlarge", t!("复制命令"), p)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy("enlarge", text.clone(), cx)
                                })),
                        ),
                    )
                    .into_any_element(),
            );
        }
        group(t!("日志能留多久"), rows, &p)
    }

    fn oldest(&self, channel: Channel) -> Option<Timestamp> {
        let data = self.data.as_ref().filter(|d| d.origin == Origin::Local)?;
        let mut known = data.oldest.iter();
        known.find(|(c, _)| *c == channel).map(|(_, time)| *time)
    }

    fn about(&self, page: &SettingsPage, cx: &Context<Self>) -> Div {
        let p = Palette::get(cx);
        let home = text_button("home", "external-link", t!("项目主页"), p)
            .on_click(cx.listener(|_, _, _, cx| cx.open_url(HOME)));
        let line = row(
            format!("Klio {}", env!("CARGO_PKG_VERSION")),
            t!("只读取日志，不修改任何记录，也不联网。MIT 许可证"),
            home,
            &p,
        );
        let crashes = page.crashes.as_deref().map(|text| self.crashes(text, cx));
        group(
            t!("关于"),
            std::iter::once(line).chain(crashes).collect(),
            &p,
        )
    }

    /// Klio 自己出过错时才有这一行。内容先给用户看清，再由用户决定发不发。
    fn crashes(&self, text: &str, cx: &Context<Self>) -> AnyElement {
        let p = Palette::get(cx);
        let copied = text.to_owned();
        let copy = self
            .copy_button("crashes", t!("复制出错记录"), p)
            .on_click(cx.listener(move |this, _, _, cx| this.copy("crashes", copied.clone(), cx)));
        let forget = text_button("forget-crashes", "trash", t!("删除出错记录"), p)
            .on_click(cx.listener(|this, _, _, cx| this.forget_crashes(cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(prose(t!("Klio 出过错")).child(note(
                t!("下面的记录只存在这台电脑上，反馈问题时可以附上。里面可能带有日志里的文字，发出前请先看一遍"),
                &p,
            )))
            .child(code(text, &p))
            .child(div().row().flex_wrap().gap(px(6.)).child(copy).child(forget))
            .into_any_element()
    }

    /// 顶栏右侧的齿轮。
    pub(super) fn settings_button(&self, cx: &Context<Self>) -> Stateful<Div> {
        let p = Palette::get(cx);
        pressable("settings", p)
            .size(px(32.))
            .child(icon("settings", 16., p.text_muted))
            .tooltip(|window, cx| hint(t!("设置（Ctrl+,）")).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_config_escapes_the_path() {
        let exe = r"D:\工具\Klio 1\klio.exe";
        let config: serde_json::Value = serde_json::from_str(&agent_config(exe)).unwrap();
        assert_eq!(config["mcpServers"]["klio"]["command"], exe);
        assert_eq!(config["mcpServers"]["klio"]["args"][0], "--mcp");
        assert!(agent_command(exe).ends_with(r#"-- "D:\工具\Klio 1\klio.exe" --mcp"#));
    }
}
