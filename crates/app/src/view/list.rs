//! 左侧列表：诊断出的问题，或全部原始记录。

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, Div, ElementId, FontWeight, SharedString,
    Stateful, div, prelude::*, px, uniform_list,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::v_virtual_list;
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan as _};
use klio_core::{Group, Level, lang};

use super::flow::{Flow as _, hint, line};
use super::{
    count_badge, empty_state, icon, kind_icon, level_icon, pressable, segment, segmented,
    short_provider,
};
use crate::app::{Klio, Mode, Row};
use crate::data::source_of;
use crate::motion::{GLOW, SWAP, fade_in};
use crate::theme::{self, Palette};

/// 刚写入的记录在底下亮一会儿再淡去。亮度由调用方按时间算好，这里只负责按时重画。
fn glow(alpha: f32, p: Palette) -> impl IntoElement {
    div()
        .absolute()
        .size_full()
        .left_0()
        .bg(p.accent_wash)
        .with_animation(
            "glow",
            Animation::new(GLOW).with_max_fps(30.),
            move |d, _| d.opacity(alpha),
        )
}

/// 两种列表共用的行：悬停、选中的样子一致。`on` 是选中条伸长了多少，None 表示没有选中。
fn row(id: impl Into<ElementId>, on: Option<f32>, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .w_full()
        .ps(theme::GUTTER)
        .pe(px(14.))
        .row()
        .items_center()
        .gap(px(12.))
        .cursor_pointer()
        // 选中的行不再变色，否则刚点中时鼠标还在上面，看不出已经选中。
        .when(on.is_none(), |d| {
            d.hover(move |s| s.bg(p.wash))
                .active(move |s| s.bg(p.wash_strong))
        })
        .when_some(on, |d, on| {
            let short = px(10. + 12. * (1. - on));
            d.bg(p.accent_wash).child(
                div()
                    .absolute()
                    .inset_s(px(0.))
                    .top(short)
                    .bottom(short)
                    .w(px(3.))
                    .rounded_full()
                    .bg(p.accent),
            )
        })
}

/// 行内的两行文字：上面是标题和时间，下面是说明。
fn two_lines(title: impl IntoElement, time: String, note: String, p: Palette) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .row()
                .items_center()
                .gap(px(8.))
                .line_height(px(20.))
                .child(title)
                .child(div().flex_1())
                .child(
                    div()
                        .flex_none()
                        .text_size(theme::FS_CAPTION)
                        .text_color(p.text_subtle)
                        .child(time),
                ),
        )
        .child(
            div()
                .truncate()
                .line_height(px(17.))
                .text_size(theme::FS_CAPTION)
                .text_color(p.text_subtle)
                .child(line(note)),
        )
}

impl Klio {
    pub(super) fn list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::get(cx);
        let issues: usize = match self.kind {
            Some(kind) => self.counts[kind as usize],
            None => self.counts.iter().sum(),
        };
        let records = self.listed.as_ref().map_or(0, |l| l.rows.len());
        let tab = |mode: Mode,
                   id: &'static str,
                   label: &'static str,
                   total: usize,
                   cx: &mut Context<Self>| {
            let on = self.mode == mode;
            segment(id, on, p)
                .child(line(label))
                .child(
                    div()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.text_subtle)
                        .child(lang::count(total)),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.set_mode(mode, cx)))
        };
        let tabs = [
            tab(Mode::Issues, "tab-issues", t!("问题"), issues, cx),
            tab(Mode::Records, "tab-records", t!("全部记录"), records, cx),
        ];
        let levels = Level::ALL.map(|level| {
            let on = self.levels[level as usize];
            let color = if on { p.level(level) } else { p.text_subtle };
            pressable(level.label(), p)
                .size(px(26.))
                .rounded(px(6.))
                .when(on, |d| d.bg(p.wash_strong))
                .child(icon(level_icon(level), 14., color))
                .tooltip(move |window, cx| {
                    let level = level.label();
                    let text = if on {
                        tf!("隐藏“{level}”级别的记录", level)
                    } else {
                        tf!("显示“{level}”级别的记录", level)
                    };
                    hint(text).build(window, cx)
                })
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_level(level, cx)))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(42.))
                    .flex_none()
                    .px(px(12.))
                    .row()
                    .items_center()
                    .gap(px(3.))
                    .child(segmented(
                        &self.mode_thumb,
                        Some(self.mode as usize),
                        tabs,
                        p,
                    ))
                    .child(div().flex_1())
                    .when(self.mode == Mode::Records, |d| d.children(levels)),
            )
            .child(fade_in(
                ("list", self.mode as usize),
                SWAP,
                div().flex_1().min_h_0().child(match self.mode {
                    Mode::Issues => self.issues(cx),
                    Mode::Records => self.records(cx),
                }),
            ))
    }

    fn filtering(&self, cx: &Context<Self>) -> bool {
        !self.search.read(cx).value().is_empty()
    }

    fn issues(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::get(cx);
        if self.rows.is_empty() {
            return if self.filtering(cx) || self.kind.is_some() {
                empty_state(
                    "search-x",
                    t!("没有符合条件的问题"),
                    t!("按 Esc 取消搜索和筛选"),
                    &p,
                )
            } else {
                empty_state(
                    "circle-check",
                    t!("这段时间没有发现问题"),
                    t!("可以在右上角选择更长的时间"),
                    &p,
                )
            };
        }
        let picked = self.picked_row();
        div()
            .size_full()
            .relative()
            .child(
                v_virtual_list(
                    cx.entity(),
                    "issues",
                    self.row_sizes.clone(),
                    move |this, range, _, cx| {
                        range
                            .map(|n| match this.rows.get(n) {
                                Some(Row::Day { date, total }) => {
                                    this.day_row(*date, *total, cx).into_any_element()
                                }
                                Some(Row::Group(group)) => this
                                    .issue_row(n, group, picked == Some(n), cx)
                                    .into_any_element(),
                                None => div().into_any_element(),
                            })
                            .collect()
                    },
                )
                .track_scroll(&self.issues_scroll),
            )
            .vertical_scrollbar(&self.issues_scroll)
            .into_any_element()
    }

    fn day_row(&self, date: Date, total: usize, cx: &Context<Self>) -> Div {
        let p = Palette::get(cx);
        div()
            .h(theme::DAY_H)
            .w_full()
            .ps(theme::GUTTER)
            .pe(px(14.))
            .pb(px(5.))
            .row()
            .items_end()
            .justify_between()
            .text_size(theme::FS_CAPTION)
            .text_color(p.text_muted)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(line(self.day_label(date))),
            )
            .child(
                div()
                    .text_color(p.text_subtle)
                    .child(line(tf!("{total} 次", total))),
            )
    }

    fn day_label(&self, date: Date) -> String {
        let today = Timestamp::now().to_zoned(self.tz.clone()).date();
        let picture = if date.year() == today.year() {
            tc!("日期", "M' 月 'd' 日 'ddd")
        } else {
            tc!("日期", "yyyy' 年 'M' 月 'd' 日 'ddd")
        };
        let day = lang::date(date, picture);
        if date == today {
            format!("{} · {day}", t!("今天"))
        } else if today.checked_sub(1.day()).is_ok_and(|y| y == date) {
            format!("{} · {day}", t!("昨天"))
        } else {
            day
        }
    }

    fn issue_row(&self, n: usize, group: &Group, on: bool, cx: &Context<Self>) -> Stateful<Div> {
        let p = Palette::get(cx);
        let index = group.members[0];
        let Some(incident) = self.incident(index) else {
            return div().id(n);
        };
        let color = p.kind(group.kind);
        let title = div()
            .row()
            .min_w_0()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(line(incident.title.clone())),
            )
            .children(count_badge(group.members.len(), color, &p));
        let time = self.clock(incident.time, "%H:%M");
        let fresh = incident.sources.iter().find_map(|&s| self.glow(s, cx));
        row(n, on.then(|| self.motion.pick.get()), p)
            .h(theme::ISSUE_H)
            .children(fresh.map(|alpha| glow(alpha, p)))
            .child(icon(kind_icon(group.kind), 17., color))
            .child(two_lines(title, time, incident.note.clone(), p))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.pick_incident(index, cx);
            }))
    }

    fn records(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::get(cx);
        let total = self.listed.as_ref().map_or(0, |l| l.rows.len());
        if total == 0 {
            return empty_state(
                "search-x",
                t!("没有符合条件的记录"),
                t!("换个搜索词，或放宽级别和时间"),
                &p,
            );
        }
        div()
            .size_full()
            .relative()
            .child(
                uniform_list(
                    "records",
                    total,
                    cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                        range.map(|n| this.record_row(n, cx)).collect::<Vec<_>>()
                    }),
                )
                .size_full()
                .track_scroll(&self.records_scroll),
            )
            .vertical_scrollbar(&self.records_scroll)
            .into_any_element()
    }

    fn record_row(&self, position: usize, cx: &Context<Self>) -> Stateful<Div> {
        let p = Palette::get(cx);
        let Some(event) = self.record_at(position) else {
            return div().id(position).h(theme::RECORD_H);
        };
        let source = source_of(event);
        let loud = event.level <= Level::Error;
        let title = div()
            .row()
            .min_w_0()
            .gap(px(8.))
            .text_size(theme::FS_BODY)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(loud, |d| d.font_weight(FontWeight::MEDIUM))
                    .child(SharedString::from(
                        short_provider(&event.provider).to_owned(),
                    )),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(p.text_subtle)
                    .child(event.id.to_string()),
            );
        let time = self.clock(event.time, "%-m-%d %H:%M:%S");
        let on = self.picked == Some(source);
        // 说得清是装了什么的，就不必看一串参数。
        let change = self.data.as_ref().and_then(|d| d.change(source));
        let note = change.map_or_else(|| event.brief(), |c| c.text.clone());
        row(position, on.then(|| self.motion.pick.get()), p)
            .h(theme::RECORD_H)
            .children(self.glow(source, cx).map(|alpha| glow(alpha, p)))
            .child(icon(level_icon(event.level), 15., p.level(event.level)))
            .child(two_lines(title, time, note, p))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.pick(Some(source), cx);
            }))
    }
}
