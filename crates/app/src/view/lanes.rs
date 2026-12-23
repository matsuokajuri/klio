//! 时间轴：每类问题各占一行，最下面一行是装过和卸载过什么。共用一条横轴，先后关系一眼可见。

use gpui::{
    AnyElement, Bounds, Context, CursorStyle, DispatchPhase, FontWeight, MouseButton,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, Window, canvas,
    deferred, div, fill, pattern_slash, point, prelude::*, px, size,
};
use klio_core::lang;

use super::flow::{Flow as _, hint, line, prose};
use super::{icon, lane_icon, pressable, text_button};
use crate::app::{Drag, Klio};
use crate::data::{self, Lane, Mark, View, channel_of};
use crate::motion::{MOVE, QUICK, fade_in};
use crate::theme::{self, Palette};

/// 标记的宽度，以及两个标记至少相隔多远才分开画。
const MARK_W: f32 = 4.;
const MARK_GAP: f32 = 6.;
/// 标记很细，点在它两侧这么远之内都算点中。
const REACH: f32 = 14.;
const TIP_W: f32 = 260.;

/// 全部泳道一共多高。
fn lanes_h() -> Pixels {
    theme::LANE_H * Lane::COUNT as f32
}

/// 时间轴的宽度。
pub fn chart_width(window: &Window) -> Pixels {
    window.viewport_size().width - theme::lane_label_w() - theme::GUTTER * 2.
}

impl Klio {
    /// 把时间轴内的位置换成泳道。
    fn lane_at(&self, y: Pixels) -> Option<Lane> {
        (y >= px(0.))
            .then(|| Lane::all().nth((y / theme::LANE_H) as usize))
            .flatten()
    }

    /// 离这个位置最近的标记。
    fn mark_at(&self, at: Point<Pixels>) -> Option<(Lane, Mark)> {
        let lane = self.lane_at(at.y)?;
        let (x, width) = (f32::from(at.x), f32::from(self.chart.get().size.width));
        let data = self.data.as_ref()?;
        let seen = self.motion.seen;
        let marks = data::marks(data, &self.matched, lane, seen, width, MARK_GAP);
        let away = |mark: &Mark| (mark.x - x).abs();
        let nearest = marks
            .into_iter()
            .min_by(|a, b| away(a).total_cmp(&away(b)))?;
        (away(&nearest) <= REACH).then_some((lane, nearest))
    }

    fn fraction_at(&self, x: Pixels) -> f32 {
        let width = self.chart.get().size.width.max(px(1.));
        (x / width).clamp(0., 1.)
    }

    fn drag_to(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.drag.is_none() {
            return;
        }
        // 在窗口外松开时收不到松开的消息，回来时按钮已经不在按下状态。
        if event.pressed_button != Some(MouseButton::Left) {
            self.finish_drag(cx);
            return;
        }
        let x = event.position.x - self.chart.get().left();
        if let Some(drag) = &mut self.drag {
            drag.now = x;
            cx.notify();
        }
    }

    fn finish_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        cx.notify();
        if (drag.now - drag.start.x).abs() < px(4.) {
            if let Some((lane, mark)) = self.mark_at(drag.start) {
                self.pick_mark(lane, mark.members[0], cx);
            }
            return;
        }
        let (a, b) = (self.fraction_at(drag.start.x), self.fraction_at(drag.now));
        let seen = self.motion.seen;
        let view = View::new(seen.at(a.min(b)), seen.at(a.max(b)));
        self.glide(MOVE, true, cx);
        self.set_view(view, cx);
    }

    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(20.));
        let limits = self.limits();
        let sideways = delta.x.abs() > delta.y.abs();
        let view = if sideways || event.modifiers.shift {
            let amount = if sideways { delta.x } else { delta.y };
            let width = self.chart.get().size.width.max(px(1.));
            self.view.pan(-(amount * 2. / width), limits)
        } else {
            let x = event.position.x - self.chart.get().left();
            let factor = (-(delta.y / px(240.))).exp();
            self.view.zoom(self.fraction_at(x), factor, limits)
        };
        // 滚轮一格一格地跳，需要补上中间的过程；触摸板本来就连续，要跟手。
        match event.delta {
            ScrollDelta::Lines(_) => self.glide(QUICK, false, cx),
            ScrollDelta::Pixels(_) => self.stop_glide(),
        }
        self.set_view(view, cx);
    }

    pub(super) fn lanes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::get(cx);
        let seen = self.motion.seen;
        // 缩放途中，移到外面的刻度不画。
        let ticks = self.motion.ticks.iter().map(|t| (seen.fraction(t.time), t));
        let ticks: Vec<_> = ticks.filter(|(x, _)| (0. ..=1.).contains(x)).collect();
        let lines = ticks.iter().map(|(x, tick)| (*x, tick.alpha)).collect();
        let labels = ticks.iter().map(|(x, tick)| {
            div()
                .absolute()
                .bottom_0()
                .left(gpui::relative(*x))
                .opacity(tick.alpha)
                .ml(px(-48.))
                .w(px(96.))
                .h(theme::AXIS_H)
                .row()
                .items_center()
                .justify_center()
                .child(tick.label.clone())
        });
        div()
            .flex_none()
            .px(theme::GUTTER)
            .pt(px(6.))
            .pb(px(8.))
            .row()
            .child(
                div()
                    .w(theme::lane_label_w())
                    .flex_none()
                    .pe(px(8.))
                    .children(Lane::all().map(|lane| self.lane_label(lane, cx)))
                    .child(self.zoom_hint(cx)),
            )
            .child(
                div()
                    .id("chart")
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(lanes_h() + theme::AXIS_H)
                    .text_size(theme::FS_CAPTION)
                    .text_color(p.text_subtle)
                    .cursor(CursorStyle::Crosshair)
                    .child(self.plot(lines, cx))
                    .children(labels)
                    .children(self.readout(p))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            window.focus(&this.focus, cx);
                            let start = event.position - this.chart.get().origin;
                            this.drag = Some(Drag {
                                start,
                                now: start.x,
                            });
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                        this.hover = Some(event.position - this.chart.get().origin);
                        cx.notify();
                    }))
                    .on_hover(cx.listener(|this, inside: &bool, _, cx| {
                        if !inside {
                            this.hover = None;
                            cx.notify();
                        }
                    }))
                    .on_scroll(cx.listener(|this, event, _, cx| this.wheel(event, cx))),
            )
    }

    /// 行首兼作图例和筛选按钮。
    fn lane_label(&self, lane: Lane, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::get(cx);
        let total = match lane {
            Lane::Kind(kind) => self.counts[kind as usize],
            Lane::Changes => self.altered,
        };
        let on = self.only() == Some(lane);
        let quiet = total == 0;
        pressable(lane.label(), p)
            .h(theme::LANE_H)
            .w_full()
            .px(px(6.))
            .gap(px(8.))
            .justify_first()
            .rounded(theme::R_SMALL)
            .text_size(theme::FS_BODY)
            .text_color(if quiet { p.text_subtle } else { p.text })
            .when(on, |d| {
                d.bg(p.wash_strong).font_weight(FontWeight::SEMIBOLD)
            })
            .child(icon(lane_icon(lane), 14., p.lane(lane)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(line(lane.label())),
            )
            .child(lang::count(total))
            .tooltip(move |window, cx| {
                let text = match lane {
                    Lane::Kind(_) if on => t!("点一下恢复显示全部类别"),
                    Lane::Kind(_) => t!("点一下只看这一类"),
                    Lane::Changes if on => t!("点一下恢复显示全部记录"),
                    Lane::Changes => t!("点一下列出装过和卸载过什么"),
                };
                // 名称太长时行首显示不全，在这里补上。
                hint(format!("{}\n{text}", lane.label())).build(window, cx)
            })
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_lane(lane, cx)))
    }

    fn zoom_hint(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::get(cx);
        let row = div().h(theme::AXIS_H).row().items_center();
        if self.preset.is_some() {
            return row
                .px(px(7.))
                .text_size(theme::FS_CAPTION)
                .text_color(p.text_subtle)
                .child(div().truncate().child(line(t!("拖选或滚轮可放大"))))
                .into_any_element();
        }
        row.child(
            text_button("leave-zoom", "undo-2", t!("退出放大"), p)
                .h(px(22.))
                .on_click(cx.listener(|this, _, _, cx| this.leave_zoom(cx))),
        )
        .into_any_element()
    }

    /// `ticks` 是刻度线的位置（0 到 1）和不透明度。
    fn plot(&self, ticks: Vec<(f32, f32)>, cx: &Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::get(cx);
        let klio = cx.entity();
        let (chart, view, target) = (self.chart.clone(), self.motion.seen, self.view);
        let (data, matched) = (self.data.clone(), self.matched.clone());
        let (drag, hover) = (self.drag, self.hover);
        let picked = self.picked.and_then(|s| self.linked.get(&s).copied());
        let changed = self.picked.filter(|_| picked.is_none());
        let motion = &self.motion;
        let dims = motion.dims.map(|d| d.get());
        let (intro, pick) = (motion.intro.get(), motion.pick.get());
        let (frame, line_from) = (motion.frame, motion.line_from);
        canvas(
            move |bounds, _, _| chart.set(bounds),
            move |bounds, _, window, _| {
                // 拖选时鼠标可能移到时间轴甚至窗口外面，所以直接监听整个窗口。
                window.on_mouse_event({
                    let klio = klio.clone();
                    move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            klio.update(cx, |klio, cx| klio.drag_to(event, cx));
                        }
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        klio.update(cx, |klio, cx| klio.finish_drag(cx));
                    }
                });
                let Some(data) = data else { return };
                let (left, width) = (bounds.left(), bounds.size.width);
                let lanes_h = lanes_h();
                let x = |time| left + width * view.fraction(time).clamp(0., 1.);
                let hairline =
                    |x: Pixels| Bounds::new(point(x, bounds.top()), size(px(1.), lanes_h));
                // 对齐到屏幕像素，停下来以后边缘才清晰。
                let scale = window.scale_factor();
                let snap = |x: Pixels| px((f32::from(x) * scale).round() / scale);
                // 打开日志时从左到右依次长出来。
                let grown = |x: Pixels| {
                    let share = (x - left) / width.max(px(1.));
                    (intro * 1.6 - share * 0.6).clamp(0., 1.)
                };
                for (at, alpha) in ticks {
                    let line = hairline(snap(left + width * at));
                    window.paint_quad(fill(line, p.line.opacity(alpha)));
                }
                let mut line = None;
                // 选中的改动，以及选中的问题之前的那些改动。
                let changed = changed.and_then(|s| data.changed.get(&s).copied());
                let before = picked.map_or(&[][..], |n| &data.incidents[n].changes);
                let before = before.iter().map(|c| c.source).collect::<Vec<_>>();
                for lane in Lane::all() {
                    let top = bounds.top() + theme::LANE_H * lane.row() as f32;
                    let middle = top + theme::LANE_H / 2.;
                    // 日志够不到的时段画上斜纹，免得被当成“没有出过问题”。
                    let start = match lane {
                        Lane::Kind(kind) => data.coverage(kind),
                        Lane::Changes => data.changes_since(),
                    };
                    let start = start.map_or(bounds.right(), x);
                    if start - left > px(1.) {
                        let blank = Bounds::new(
                            point(left, top + px(1.)),
                            size(start - left, theme::LANE_H - px(1.)),
                        );
                        window.paint_quad(fill(blank, pattern_slash(p.line_strong, 1., 5.)));
                    }
                    let floor = Bounds::new(
                        point(left, top + theme::LANE_H - px(1.)),
                        size(width, px(1.)),
                    );
                    window.paint_quad(fill(floor, p.line));

                    let color = p.lane(lane).opacity(dims[lane.row()]);
                    // 停机期间画成横条，一直连到重新开机。
                    for &n in &matched.incidents {
                        let incident = &data.incidents[n];
                        let mine = Lane::Kind(incident.kind) == lane;
                        let Some(until) = incident.until.filter(|_| mine) else {
                            continue;
                        };
                        if incident.time < view.to && until > view.from {
                            let from = x(incident.time);
                            let bar = Bounds::new(
                                point(from, middle - px(3.)),
                                size((x(until) - from) * grown(from), px(6.)),
                            );
                            window.paint_quad(fill(bar, color.opacity(0.35)));
                        }
                    }
                    let w = f32::from(width);
                    for mark in data::marks(&data, &matched, lane, view, w, MARK_GAP) {
                        let (on, near) = match lane {
                            Lane::Kind(_) => (picked, false),
                            Lane::Changes => {
                                let mut sources = mark.members.iter();
                                let near = |&n: &usize| before.contains(&data.changes[n].source);
                                (changed, sources.any(near))
                            }
                        };
                        let on = on.is_some_and(|n| mark.members.contains(&n));
                        let color = if near { p.text } else { color };
                        let center = snap(left + px(mark.x));
                        let mut height = (8. + 2. * mark.members.len() as f32).min(18.);
                        let mut thick = MARK_W;
                        if on {
                            height += (20. - height) * pick;
                            thick += 2. * pick;
                            line = Some(center);
                        }
                        let size = size(px(thick), px(height * grown(center)));
                        let corner = point(center - size.width / 2., middle - size.height / 2.);
                        let bar = fill(Bounds::new(corner, size), color);
                        window.paint_quad(bar.corner_radii(px(2.)));
                    }
                }
                if let Some(to) = line {
                    // 换选时从上一个问题的位置移过来，看得出是往前还是往后。
                    let from = line_from.map(x);
                    let at = from.map_or(to, |from| from + (to - from) * pick);
                    let alpha = if from.is_some() { 1. } else { pick };
                    let color = p.text_muted.opacity(alpha);
                    window.paint_quad(fill(hairline(snap(at - px(0.5))), color));
                }
                if frame > 0. {
                    let (a, b) = (x(target.from), x(target.to));
                    let area = Bounds::new(point(a, bounds.top()), size(b - a, lanes_h));
                    window.paint_quad(fill(area, p.accent_wash.opacity(frame)));
                    let edge = p.accent.opacity(frame);
                    window.paint_quad(fill(hairline(a), edge));
                    window.paint_quad(fill(hairline(b - px(1.)), edge));
                }
                match (drag, hover) {
                    (Some(drag), _) => {
                        let clamp = |x: Pixels| left + x.clamp(px(0.), width);
                        let (a, b) = (clamp(drag.start.x), clamp(drag.now));
                        let area = Bounds::new(
                            point(a.min(b), bounds.top()),
                            size((a - b).abs(), lanes_h),
                        );
                        window.paint_quad(fill(area, p.accent_wash));
                        window.paint_quad(fill(hairline(a), p.accent));
                        window.paint_quad(fill(hairline(b), p.accent));
                    }
                    (None, Some(at)) if at.x >= px(0.) && at.x <= width => {
                        window.paint_quad(fill(hairline(left + at.x), p.line_strong));
                    }
                    _ => {}
                }
            },
        )
        .absolute()
        .size_full()
    }

    /// 鼠标所在处的时刻，以及那里发生了什么。
    fn readout(&self, p: Palette) -> Vec<AnyElement> {
        let width = self.chart.get().size.width;
        let Some(at) = self
            .hover
            .filter(|at| at.x >= px(0.) && at.x <= width && width > px(0.))
        else {
            return Vec::new();
        };
        let short = self.motion.seen.span().as_mins() < 10;
        let format = if short {
            "%-m-%d %H:%M:%S"
        } else {
            "%-m-%d %H:%M"
        };
        let pill = |x: Pixels, text: String| {
            div()
                .absolute()
                .bottom(px(2.))
                .left((x - px(48.)).clamp(px(0.), (width - px(96.)).max(px(0.))))
                .w(px(96.))
                .h(px(20.))
                .row()
                .items_center()
                .justify_center()
                .rounded(theme::R_SMALL)
                .bg(p.overlay)
                .border_1()
                .border_color(p.line_strong)
                .text_color(p.text)
                .child(text)
                .into_any_element()
        };
        let time_at = |x: Pixels| self.clock(self.motion.seen.at(self.fraction_at(x)), format);
        if let Some(drag) = self.drag {
            // 两端都标出来，松手前就知道会选中哪一段。
            let mut ends = [drag.start.x, drag.now.clamp(px(0.), width)];
            ends.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            if ends[1] - ends[0] < px(100.) {
                ends[1] = (ends[0] + px(100.)).min(width);
            }
            let real = [drag.start.x.min(drag.now), drag.start.x.max(drag.now)];
            return vec![
                pill(ends[0], time_at(real[0])),
                pill(ends[1], time_at(real[1])),
            ];
        }
        let tip = self.tip(at, p);
        let mut out = Vec::new();
        // 提示里已经写明了时间，不必再重复，也免得被它盖住。
        if tip.is_none() {
            out.push(pill(at.x, time_at(at.x)));
        }
        if let Some(tip) = tip {
            let left = (at.x + px(12.)).min(width - px(TIP_W)).max(px(0.));
            let boxed = div()
                .absolute()
                // 放在时间轴下方，不挡住其他几行。
                .top(lanes_h() + px(4.))
                .left(left)
                .w(px(TIP_W))
                .p(px(10.))
                .rounded(theme::R_CONTROL)
                .bg(p.overlay)
                .border_1()
                .border_color(p.line_strong)
                .shadow_md()
                .text_color(p.text)
                .child(tip);
            // 在标记之间移动时编号不变，所以只有刚出现时淡入一次。
            out.push(deferred(fade_in("tip", 0., boxed)).into_any_element());
        }
        out
    }

    fn tip(&self, at: Point<Pixels>, p: Palette) -> Option<gpui::Div> {
        const SHOWN: usize = 6;
        let data = self.data.as_ref()?;
        let Some((lane, mark)) = self.mark_at(at) else {
            let time = self.motion.seen.at(self.fraction_at(at.x));
            let since = |start| self.clock(start, "%Y-%m-%d %H:%M");
            let text = match self.lane_at(at.y)? {
                Lane::Kind(kind) => {
                    let log = channel_of(kind).label();
                    match data.coverage(kind) {
                        None => tf!("这个文件里没有{log}日志，无法判断有没有出过问题。", log),
                        Some(start) if time < start => tf!(
                            "{log}日志最早只到 {since}，更早的情况查不到。",
                            log,
                            since = since(start)
                        ),
                        Some(_) => return None,
                    }
                }
                Lane::Changes => match data.changes_since() {
                    None => t!("这个文件里没有记下装过什么的日志。").into(),
                    Some(start) if time < start => tf!(
                        "安装记录最早只到 {since}，更早的查不全。",
                        since = since(start)
                    ),
                    Some(_) => return None,
                },
            };
            return Some(prose(text).text_color(p.text_muted));
        };
        let total = mark.members.len();
        let lines = mark.members.iter().take(SHOWN).map(|&n| {
            let (time, text) = match lane {
                Lane::Kind(_) => {
                    let incident = &data.incidents[n];
                    let title = line(incident.title.clone());
                    (incident.time, div().truncate().child(title))
                }
                // 名称和版本都在后半段，截断了就看不出是什么。
                Lane::Changes => {
                    let change = &data.changes[n];
                    (change.time, prose(change.text.clone()))
                }
            };
            div()
                .row()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .text_color(p.text_subtle)
                        .child(self.clock(time, "%-m-%d %H:%M")),
                )
                .child(text.flex_1().min_w_0())
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .row()
                        .items_center()
                        .gap(px(6.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(icon(lane_icon(lane), 13., p.lane(lane)))
                        .child(line(tf!("{kind} {total} 次", kind = lane.label(), total))),
                )
                .children(lines)
                .when(total > SHOWN, |d| {
                    d.child(
                        prose(tf!("另有 {rest} 次，放大可逐个查看", rest = total - SHOWN))
                            .text_color(p.text_subtle),
                    )
                }),
        )
    }
}
