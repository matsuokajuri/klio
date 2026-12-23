//! 右侧阅读区：解释选中的问题，并列出它前后的原始记录。

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, Div, FontWeight, SharedString, Stateful,
    Transformation, div, percentage, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement as _;
use klio_core::{Event, Incident, Kind, Level, Source, lang, remark, span};

use super::flow::{Flow as _, line, mirrored, prose, rtl};
use super::{icon, kind_icon, level_icon, pressable, short_provider, text_button, tile};
use crate::app::{Current, Klio, Mode};
use crate::data::{Nearby, Range, changes_title, channel_of, source_of};
use crate::motion::{MOVE, SWAP, ease};
use crate::theme::{self, Palette};

pub(super) fn section(title: &'static str, p: &Palette) -> Div {
    div().flex().flex_col().gap(px(6.)).child(
        div()
            .text_size(theme::FS_CAPTION)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text_muted)
            .child(line(title)),
    )
}

pub(super) fn bullets(items: &[String], p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .children(items.iter().map(|item| {
            div()
                .row()
                .gap(px(8.))
                .child(
                    div()
                        .mt(px(9.))
                        .size(px(4.))
                        .flex_none()
                        .rounded_full()
                        .bg(p.text_subtle),
                )
                .child(prose(item.clone()).flex_1().min_w_0())
        }))
}

pub(super) fn facts(items: impl Iterator<Item = (&'static str, String)>, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .text_size(theme::FS_BODY)
        .children(items.map(|(label, value)| {
            div()
                .row()
                .gap(px(12.))
                .child(
                    prose(label)
                        .w(theme::fact_label_w())
                        .flex_none()
                        .text_color(p.text_subtle),
                )
                .child(prose(value).flex_1().min_w_0())
        }))
}

/// 标题区：图标、标题、副标题，右侧放操作。
pub(super) fn heading(
    tile: Div,
    title: String,
    note: String,
    actions: Vec<AnyElement>,
    p: &Palette,
) -> Div {
    div()
        .row()
        .items_center()
        .gap(px(12.))
        .child(tile)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font(theme::display())
                        .text_size(theme::FS_TITLE)
                        .line_height(px(27.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(prose(title)),
                )
                .child(
                    div()
                        .text_size(theme::FS_CAPTION)
                        .text_color(p.text_muted)
                        .child(prose(note)),
                ),
        )
        .child(div().row().flex_none().gap(px(6.)).children(actions))
}

impl Klio {
    pub(super) fn reader(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.current() {
            Some(Current::Incident(incident)) => self.incident_page(incident, cx),
            Some(Current::Record(event)) => self.record_page(event, cx),
            Some(Current::Dump(opened)) => self.dump_page(opened, cx),
            None => self.overview(cx),
        };
        div()
            .size_full()
            .relative()
            .child(
                div()
                    .id("reader")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.reader_scroll)
                    .child(
                        div()
                            .px(px(24.))
                            .py(px(20.))
                            .flex()
                            .flex_col()
                            .gap(px(22.))
                            .children(content)
                            .with_animation(
                                ("page", self.motion.page),
                                Animation::new(MOVE).with_easing(ease),
                                |d, t| {
                                    d.opacity(SWAP + (1. - SWAP) * t)
                                        .relative()
                                        .top(px(8. * (1. - t)))
                                },
                            ),
                    ),
            )
            .vertical_scrollbar(&self.reader_scroll)
    }

    pub(super) fn copy_button(
        &self,
        id: &'static str,
        normal: &'static str,
        p: Palette,
    ) -> Stateful<Div> {
        let done = self.copied == Some(id);
        let (name, label) = if done {
            ("check", t!("已复制"))
        } else {
            ("copy", normal)
        };
        text_button(id, name, label, p)
    }

    fn incident_page(&self, incident: &Incident, cx: &Context<Self>) -> Vec<AnyElement> {
        let p = Palette::get(cx);
        let time = self.clock(incident.time, "%Y-%m-%d %H:%M:%S");
        let copy = self
            .copy_button("report", t!("复制诊断"), p)
            .on_click(cx.listener(|this, _, _, cx| this.copy_current(cx)));
        let mut story = div()
            .flex_1()
            .flex_basis(px(340.))
            .min_w(px(280.))
            .max_w(theme::PROSE_W)
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(section(t!("发生了什么"), &p).child(prose(incident.what.clone())))
            .children(self.dump_section(incident, cx));
        // 从转储里得出的建议更具体，排在前面。
        let mut advice = incident.advice.clone();
        if let Some(autopsy) = self.autopsy(incident) {
            advice.splice(0..0, autopsy.verdict.advice.iter().cloned());
        }
        for (title, items) in [
            (t!("可能的原因"), &incident.causes),
            (t!("可以这样做"), &advice),
        ] {
            if !items.is_empty() {
                story = story.child(section(title, &p).child(bullets(items, &p)));
            }
        }
        let evidence = facts(incident.facts.iter().cloned(), &p);
        vec![
            heading(
                tile(kind_icon(incident.kind), p.kind(incident.kind), &p),
                incident.title.clone(),
                format!("{} · {time}", incident.kind.label()),
                vec![copy.into_any_element()],
                &p,
            )
            .into_any_element(),
            div()
                .row()
                .flex_wrap()
                .gap(px(32.))
                .child(story)
                .child(
                    div()
                        .flex_1()
                        .flex_basis(px(280.))
                        .min_w(px(260.))
                        .flex()
                        .flex_col()
                        .gap(px(18.))
                        .when(!incident.facts.is_empty(), |d| {
                            d.child(section(t!("日志里的依据"), &p).child(evidence))
                        })
                        .children(self.dump_evidence(incident, &p))
                        .children(self.changes(incident, &p))
                        .children(self.occurrences(incident, cx)),
                )
                .into_any_element(),
            self.nearby(cx).into_any_element(),
        ]
    }

    /// 出事前几天装过什么。
    fn changes(&self, incident: &Incident, p: &Palette) -> Option<Div> {
        if incident.changes.is_empty() {
            return None;
        }
        let clock = |time| self.clock(time, "%-m-%d %H:%M");
        let rows = incident.changes.iter().map(|change| {
            div()
                .row()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(84.))
                        .flex_none()
                        .text_color(p.text_subtle)
                        .child(clock(change.time)),
                )
                .child(prose(change.text.clone()).flex_1().min_w_0())
        });
        let first = incident.first.map(|time| {
            let first = tf!("日志里最早一次是 {time}。", time = clock(time));
            prose(first).text_size(theme::FS_BODY)
        });
        Some(
            section(changes_title(incident), p)
                .children(first)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .text_size(theme::FS_BODY)
                        .children(rows),
                )
                .child(
                    prose(t!("只是时间上接近，不代表就是原因。"))
                        .text_size(theme::FS_CAPTION)
                        .text_color(p.text_subtle),
                ),
        )
    }

    /// 所选时间内同一对象的每一次，点一下就换到那一次。
    fn occurrences(&self, current: &Incident, cx: &Context<Self>) -> Option<Div> {
        const SHOWN: usize = 12;
        let p = Palette::get(cx);
        let data = self.data.as_ref()?;
        let same = data.incidents.iter().enumerate().filter(|(_, i)| {
            i.kind == current.kind
                && self.view.contains(i.time)
                && i.subject.eq_ignore_ascii_case(&current.subject)
        });
        let same: Vec<_> = same.collect();
        if same.len() < 2 {
            return None;
        }
        // 次数很多时，显示当前这一次附近的，而不是总停在最近几次。
        let here = same
            .iter()
            .position(|(_, i)| i.sources == current.sources)
            .unwrap_or(0);
        let first = here
            .saturating_sub(SHOWN / 2)
            .min(same.len().saturating_sub(SHOWN));
        let chips = same.iter().enumerate().skip(first).take(SHOWN);
        let chips = chips.map(|(n, &(index, incident))| {
            let on = n == here;
            pressable(("occurrence", index), p)
                .h(px(24.))
                .px(px(8.))
                .rounded(px(6.))
                .border_color(if on { p.accent } else { p.line })
                .text_size(theme::FS_CAPTION)
                .text_color(if on { p.text } else { p.text_muted })
                .when(on, |d| d.bg(p.accent_wash))
                .child(self.clock(incident.time, "%-m-%d %H:%M"))
                .on_click(cx.listener(move |this, _, _, cx| this.pick_incident(index, cx)))
        });
        let rest = same.len().saturating_sub(SHOWN);
        Some(
            section(t!("同样的问题"), &p)
                .child(
                    prose(tf!(
                        "{period}一共出现 {count} 次",
                        period = self.period(),
                        count = same.len()
                    ))
                    .text_size(theme::FS_BODY),
                )
                .child(
                    div()
                        .row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .children(chips)
                        .when(rest > 0, |d| {
                            d.child(
                                div()
                                    .text_size(theme::FS_CAPTION)
                                    .text_color(p.text_subtle)
                                    .child(line(tf!("另有 {rest} 次", rest))),
                            )
                        }),
                ),
        )
    }

    fn record_page(&self, event: &Event, cx: &Context<Self>) -> Vec<AnyElement> {
        let p = Palette::get(cx);
        let color = p.level(event.level);
        let note = tf!(
            "{level} · 事件 ID {id} · {time} · {log}日志第 {record} 条",
            level = event.level.label(),
            id = event.id,
            time = self.clock(event.time, "%Y-%m-%d %H:%M:%S%.3f"),
            log = event.channel.label(),
            record = event.record
        );
        let mut out = vec![
            heading(
                tile(level_icon(event.level), color, &p),
                short_provider(&event.provider).to_owned(),
                note,
                Vec::new(),
                &p,
            )
            .into_any_element(),
        ];
        let linked = self.linked.get(&source_of(event)).copied();
        if let Some((index, incident)) = linked.and_then(|n| Some((n, self.incident(n)?))) {
            let color = p.kind(incident.kind);
            out.push(
                pressable("linked", p)
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .gap(px(10.))
                    .border_color(p.line)
                    .bg(p.inset)
                    .child(icon(kind_icon(incident.kind), 17., color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(theme::FS_BODY)
                            .child(line(lang::pair(incident.kind.label(), &incident.title))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::FS_CAPTION)
                            .text_color(p.text_subtle)
                            .child(line(t!("看诊断"))),
                    )
                    .child(mirrored(icon("chevron-right", 16., p.text_subtle)))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_incident(index, cx)))
                    .into_any_element(),
            );
        }
        let all = self.data.as_ref().map_or(&[][..], |d| &d.events);
        let change = self.data.as_ref().and_then(|d| d.change(source_of(event)));
        if let Some(change) = change {
            out.push(
                section(t!("这条记录的意思"), &p)
                    .w_full()
                    .max_w(theme::PROSE_W)
                    .at_start()
                    .child(prose(change.text.clone()))
                    .into_any_element(),
            );
        } else if let Some(remark) = remark(all, event) {
            let title = if remark.ignorable {
                t!("通常可以忽略")
            } else {
                t!("这条记录的意思")
            };
            out.push(
                section(title, &p)
                    .w_full()
                    .max_w(theme::PROSE_W)
                    .at_start()
                    .child(prose(remark.text))
                    .into_any_element(),
            );
        }
        out.push(self.nearby(cx).into_any_element());
        out
    }

    /// 选中内容前后的原始记录，从早到晚。点开就地看原文，不用离开这一页。
    fn nearby(&self, cx: &Context<Self>) -> Div {
        let p = Palette::get(cx);
        let last = self.near.len().saturating_sub(1);
        let own: &[Source] = match self.current() {
            Some(Current::Incident(incident)) => &incident.sources,
            _ => self.picked.as_slice(),
        };
        let mark = match self.current() {
            Some(Current::Incident(incident)) => p.kind(incident.kind),
            _ => p.accent,
        };
        let rows = self.near.iter().enumerate().map(|(n, item)| match item {
            Nearby::Record(index) => {
                let Some(event) = self.data.as_ref().and_then(|d| d.events.get(*index)) else {
                    return div().into_any_element();
                };
                let mine = own.contains(&source_of(event));
                self.nearby_row(n, event, mine.then_some(mark), cx)
                    .into_any_element()
            }
            Nearby::Gap(gap) => div()
                .h(px(32.))
                .row()
                .items_center()
                .gap(px(12.))
                .text_size(theme::FS_CAPTION)
                .text_color(p.text_muted)
                .child(div().w(px(24.)).h(px(1.)).bg(p.line_strong))
                .child(line(tf!("这 {span}里没有任何记录", span = span(*gap))))
                .child(div().flex_1().h(px(1.)).bg(p.line_strong))
                .into_any_element(),
            Nearby::Folded { count: total, open } => {
                let open = *open;
                let count = lang::count(*total);
                let text = match n {
                    0 => tf!("更早还有 {count} 条", count),
                    n if n == last => tf!("之后还有 {count} 条", count),
                    _ => tf!("中间还有 {count} 条", count),
                };
                pressable(("unfold", n), p)
                    .h(px(28.))
                    .w_full()
                    .px(px(6.))
                    .gap(px(8.))
                    .justify_first()
                    .text_size(theme::FS_CAPTION)
                    .text_color(p.text_subtle)
                    .child(icon("unfold-vertical", 14., p.text_subtle))
                    .child(line(text))
                    .on_click(cx.listener(move |this, _, _, cx| this.unfold(open, cx)))
                    .into_any_element()
            }
        });
        section(t!("前后记录"), &p).child(div().flex().flex_col().children(rows))
    }

    fn nearby_row(
        &self,
        n: usize,
        event: &Event,
        mark: Option<gpui::Hsla>,
        cx: &Context<Self>,
    ) -> Div {
        let p = Palette::get(cx);
        let source = source_of(event);
        let (share, height) = match self.motion.reveal(source) {
            Some((share, height)) => (share, Some(height)),
            None if self.expanded.contains(&source) => (1., None),
            None => (0., None),
        };
        let mine = mark.is_some();
        // 收起时指向行尾，展开时指向下方。
        let turn = if rtl() {
            0.5 - share * 0.25
        } else {
            share * 0.25
        };
        let color = p.level(event.level);
        let cell = |width| div().w(width).flex_none().truncate();
        let line = pressable(("nearby", n), p)
            .relative()
            .h(px(30.))
            .w_full()
            .px(px(6.))
            .gap(px(8.))
            .justify_first()
            .rounded(theme::R_SMALL)
            .text_size(theme::FS_BODY)
            .text_color(if mine { p.text } else { p.text_muted })
            .when_some(mark, |d, mark| {
                d.bg(p.tint(mark)).font_weight(FontWeight::MEDIUM)
            })
            .child(
                icon("chevron-right", 14., p.text_subtle)
                    .with_transformation(Transformation::rotate(percentage(turn))),
            )
            .child(cell(theme::moment_w()).child(self.clock(event.time, "%-m-%d %H:%M:%S")))
            .child(icon(
                level_icon(event.level),
                14.,
                if event.level == Level::Info {
                    p.text_subtle
                } else {
                    color
                },
            ))
            .child(cell(px(168.)).child(SharedString::from(
                short_provider(&event.provider).to_owned(),
            )))
            .child(
                cell(px(46.))
                    .text_color(p.text_subtle)
                    .child(event.id.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(p.text_subtle)
                    .font_weight(FontWeight::NORMAL)
                    .child(SharedString::from(event.brief())),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_record(source, cx)));
        let raw = (share > 0.).then(|| {
            // 量出内容的高度，展开途中只露出一部分。
            let whole = div().flex().flex_col().child(self.raw(n, source, cx));
            match height {
                Some(height) => div()
                    .h(height.get() * share)
                    .overflow_hidden()
                    .opacity(share)
                    .on_children_prepainted(move |bounds, _, _| height.set(bounds[0].size.height))
                    .child(whole),
                None => whole,
            }
        });
        div()
            .opacity(self.motion.unfolded(source))
            .child(line)
            .children(raw)
    }

    /// 系统写下的原文，语言取决于 Windows 的显示语言。
    fn raw(&self, n: usize, source: Source, cx: &Context<Self>) -> Div {
        let p = Palette::get(cx);
        let boxed = |text: String, color| {
            div()
                .ms(px(28.))
                .mt(px(4.))
                .mb(px(10.))
                .p(px(12.))
                .rounded(theme::R_CONTROL)
                .bg(p.inset)
                .text_size(theme::FS_BODY)
                .line_height(px(20.))
                .text_color(color)
                .child(prose(text))
        };
        let raw = match self.raws.get(&source) {
            None | Some(None) => return boxed(t!("正在读取…").into(), p.text_subtle),
            Some(Some(Err(err))) => return boxed(err.clone(), p.danger),
            Some(Some(Ok(raw))) => raw,
        };
        let message = raw.message.clone().filter(|m| !m.is_empty());
        let shown = message.clone().unwrap_or_else(|| {
            t!("写下这条记录的程序没有提供说明文字，可能没有安装在这台电脑上。可以复制 XML 查看全部字段。")
                .into()
        });
        let xml = raw.xml.clone();
        let button = |id: &'static str, name: &str, label: &'static str| {
            text_button((id, n), name, label, p)
        };
        boxed(shown, p.text).child(
            div()
                .mt(px(10.))
                .row()
                .flex_wrap()
                .gap(px(6.))
                .children(message.map(|text| {
                    button("copy-text", "copy", t!("复制原文")).on_click(
                        cx.listener(move |this, _, _, cx| this.copy("text", text.clone(), cx)),
                    )
                }))
                .child(
                    button("copy-xml", "copy", t!("复制 XML")).on_click(
                        cx.listener(move |this, _, _, cx| this.copy("xml", xml.clone(), cx)),
                    ),
                )
                .when(
                    self.mode == Mode::Issues || self.picked != Some(source),
                    |d| {
                        d.child(
                            button("reveal", "locate-fixed", t!("在全部记录中定位")).on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.reveal(source, window, cx)
                                }),
                            ),
                        )
                    },
                )
                .when(matches!(self.copied, Some("text" | "xml")), |d| {
                    d.child(
                        div()
                            .row()
                            .items_center()
                            .gap(px(4.))
                            .text_size(theme::FS_CAPTION)
                            .text_color(p.text_muted)
                            .child(icon("check", 14., p.text_muted))
                            .child(line(t!("已复制"))),
                    )
                }),
        )
    }

    /// 所选时间的说法，放在句首。
    fn period(&self) -> String {
        match self.preset {
            Some(Range::All) => t!("全部日志里").into(),
            Some(Range::Day) => t!("最近 24 小时里").into(),
            Some(Range::Week) => t!("最近 7 天里").into(),
            Some(Range::Month) => t!("最近 30 天里").into(),
            None => {
                let day = |time| self.clock(time, "%-m-%d");
                let (from, to) = (self.view.from, self.view.to);
                let until = if day(from) == day(to) {
                    "%H:%M"
                } else {
                    "%-m-%d %H:%M"
                };
                let (from, to) = (self.clock(from, "%-m-%d %H:%M"), self.clock(to, until));
                tf!("{from} 到 {to} 之间", from, to)
            }
        }
    }

    /// 什么都没选中时：这段时间总的情况，以及先看哪些。
    fn overview(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        const SHOWN: usize = 10;
        let p = Palette::get(cx);
        let total: usize = self.ranking.iter().map(|r| r.count).sum();
        let period = self.period();
        let title = match (total, self.kind) {
            (0, None) => tf!("{period}没有发现问题", period),
            (0, Some(kind)) => tf!("{period}没有{kind}", period, kind = kind.label()),
            (_, None) => tf!("{period}有 {total} 个问题", period, total),
            (_, Some(kind)) => tf!(
                "{period}有 {total} 次{kind}",
                period,
                total,
                kind = kind.label()
            ),
        };
        let mut out = vec![
            div()
                .font(theme::display())
                .text_size(theme::FS_TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .child(prose(title))
                .into_any_element(),
        ];
        // 日志没有覆盖到的时段不能算“没有问题”，要说出来。
        let kinds = || {
            Kind::ALL
                .into_iter()
                .filter(|k| self.kind.is_none_or(|o| o == *k))
        };
        let mut short: Vec<(&str, String)> = Vec::new();
        for kind in kinds() {
            let log = channel_of(kind).label();
            if short.iter().any(|(l, _)| *l == log) {
                continue;
            }
            match self.data.as_ref().and_then(|d| d.coverage(kind)) {
                Some(start) if start > self.view.from && self.preset != Some(Range::Day) => {
                    let since = self.clock(start, "%Y-%m-%d");
                    short.push((
                        log,
                        tf!("{log}日志最早只到 {since}，更早的情况查不到。", log, since),
                    ));
                }
                None => {
                    let hidden: Vec<_> = kinds()
                        .filter(|&k| channel_of(k) == channel_of(kind))
                        .map(Kind::label)
                        .collect();
                    let hidden = lang::list(&hidden);
                    short.push((
                        log,
                        tf!("这里没有{log}日志，所以看不到{hidden}。", log, hidden),
                    ));
                }
                _ => {}
            }
        }
        if !short.is_empty() {
            out.push(
                div()
                    .mt(px(-14.))
                    .text_color(p.text_muted)
                    .children(short.into_iter().map(|(_, text)| prose(text)))
                    .into_any_element(),
            );
        }
        if !self.ranking.is_empty() {
            let max = self.ranking[0].count as f32;
            let title = if max > 1. {
                t!("出现最多")
            } else {
                t!("各出现一次")
            };
            let [times, latest] = theme::rank_w();
            let rows = self
                .ranking
                .iter()
                .take(SHOWN)
                .enumerate()
                .map(|(n, rank)| {
                    let color = p.kind(rank.kind);
                    let newest = self.incident(rank.newest).map(|i| i.time);
                    let share = rank.count as f32 / max;
                    let picked = rank.clone();
                    pressable(("rank", n), p)
                        .h(px(34.))
                        .w_full()
                        .px(px(8.))
                        .gap(px(12.))
                        .justify_first()
                        .child(icon(kind_icon(rank.kind), 16., color))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(200.))
                                .truncate()
                                .child(line(rank.subject.clone())),
                        )
                        .child(div().row().w(px(120.)).min_w(px(32.)).when(max > 1., |d| {
                            d.child(
                                div()
                                    .h(px(6.))
                                    .min_w(px(3.))
                                    .rounded(px(3.))
                                    .bg(color)
                                    .with_animation(
                                        ("rank-bar", n),
                                        Animation::new(MOVE * 2).with_easing(ease),
                                        move |d, t| d.w(gpui::relative(t * share)),
                                    ),
                            )
                        }))
                        .child(
                            div()
                                .w(times)
                                .flex_none()
                                .child(line(tf!("{count} 次", count = rank.count))),
                        )
                        .child(
                            div()
                                .w(latest)
                                .flex_none()
                                .text_size(theme::FS_CAPTION)
                                .text_color(p.text_subtle)
                                .children(newest.map(|t| {
                                    line(tf!("最近 {time}", time = self.clock(t, "%-m-%d %H:%M")))
                                })),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.focus_subject(&picked, window, cx)
                        }))
                });
            let rest = self.ranking.len().saturating_sub(SHOWN);
            out.push(
                section(title, &p)
                    .w_full()
                    .max_w(px(760.))
                    .at_start()
                    .child(div().mx(px(-8.)).flex().flex_col().children(rows))
                    .when(rest > 0, |d| {
                        d.child(
                            div()
                                .text_size(theme::FS_CAPTION)
                                .text_color(p.text_subtle)
                                .child(prose(tf!("另有 {rest} 个出现较少，见左侧列表", rest))),
                        )
                    })
                    .into_any_element(),
            );
        }
        out
    }
}
