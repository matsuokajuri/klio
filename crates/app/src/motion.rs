//! 动画。操作的结果总是立即生效，这里只决定画面怎么从原来的样子变过去，所以从不让人等。
//!
//! 每一帧开头由 [`Klio::animate`] 算出这一帧的样子。全部停下以后不再请求新的帧。

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt as _, App, Bounds, Context, Corners, Div, ElementId, Pixels,
    ScrollStrategy, Window, fill, point, prelude::*, px, size,
};
use jiff::{SignedDuration, Timestamp};
use klio_core::Source;

use crate::app::{Klio, Row};
use crate::data::{self, Lane, Nearby, View, source_of};
use crate::theme::Palette;
use crate::view::chart_width;

/// 原地的变化：淡入、变色、展开。
pub const QUICK: Duration = Duration::from_millis(140);
/// 位置的变化：缩放、滑动、滚动。
pub const MOVE: Duration = Duration::from_millis(260);
/// 打开一份日志时，时间轴从左到右画出来。
const SWEEP: Duration = Duration::from_millis(650);
/// 新写入的记录亮多久。
pub const GLOW: Duration = Duration::from_millis(1800);
/// 连续切换得比这还快时不再逐次淡入，否则按住方向键会一直看不清内容。
const HURRY: Duration = Duration::from_millis(300);

/// 原地换成另一份内容时从这个不透明度开始。从 0 开始会有一瞬间全空，看上去是闪了一下。
pub const SWAP: f32 = 0.35;

/// 先快后慢：一开始就有反应，停下时不突兀。
pub fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

/// 从不透明度 `from` 开始淡入。编号不变就只淡入一次。
pub fn fade_in(id: impl Into<ElementId>, from: f32, element: Div) -> impl IntoElement {
    let animation = Animation::new(QUICK).with_easing(ease);
    element.with_animation(id, animation, move |element, t| {
        element.opacity(mix(from, 1., t))
    })
}

fn progress(start: Instant, time: Duration, now: Instant) -> f32 {
    if time.is_zero() {
        return 1.;
    }
    (now.saturating_duration_since(start).as_secs_f32() / time.as_secs_f32()).min(1.)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 正在变向目标的一个数。中途换目标时从当前的值接着变，不会跳。
#[derive(Clone, Copy, Debug)]
pub struct Eased {
    from: f32,
    to: f32,
    value: f32,
    run: Option<(Instant, Duration)>,
}

impl Eased {
    pub fn at(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            value,
            run: None,
        }
    }

    pub fn get(&self) -> f32 {
        self.value
    }

    pub fn go(&mut self, to: f32, time: Duration, now: Instant) {
        if self.to != to {
            (self.from, self.to) = (self.value, to);
            self.run = Some((now, time));
        }
    }

    fn restart(&mut self, time: Duration, now: Instant) {
        *self = Self::at(0.);
        self.go(1., time, now);
    }

    /// 推进到 `now`，返回是否还在动。
    pub fn step(&mut self, now: Instant) -> bool {
        let Some((start, time)) = self.run else {
            return false;
        };
        let t = progress(start, time, now);
        self.value = mix(self.from, self.to, ease(t));
        if t >= 1. {
            self.value = self.to;
            self.run = None;
        }
        self.run.is_some()
    }
}

struct Glide {
    from: View,
    start: Instant,
    time: Duration,
    /// 由拖选开始的缩放：选中的那块跟着放大到占满，看得出是哪一段。
    framed: bool,
}

/// 一个刻度。换一套刻度时新旧交替淡入淡出，不会突然全部换掉。
pub struct Tick {
    pub time: Timestamp,
    pub label: String,
    pub alpha: f32,
    on: bool,
}

struct Reveal {
    share: Eased,
    height: Rc<Cell<Pixels>>,
}

struct Scroll {
    from: f32,
    to: f32,
    /// 上一帧滚到的位置。和实际位置对不上，说明用户自己在滚。
    last: f32,
    start: Instant,
}

pub struct Motion {
    now: Instant,
    /// 时间轴这一帧画出的范围。点击和悬停按它换算，看到什么就点中什么。
    pub seen: View,
    glide: Option<Glide>,
    /// 拖选框剩下的不透明度。
    pub frame: f32,
    pub ticks: Vec<Tick>,
    /// 每行标记的不透明度，只看某一行时其余变淡。
    pub dims: [Eased; Lane::COUNT],
    /// 选中之后过了多少，用于标记变大、列表的选中条伸长。
    pub pick: Eased,
    /// 选中线从哪里移过来。None 表示原地出现。
    pub line_from: Option<Timestamp>,
    pub intro: Eased,
    reveals: HashMap<Source, Reveal>,
    /// 刚从折叠中展开的记录。
    unfolded: HashSet<Source>,
    unfolding: Eased,
    scroll: Option<Scroll>,
    /// 阅读区的页码，换一页就重新淡入一次。
    pub page: usize,
    turned: Option<Instant>,
    arrival: Option<Instant>,
}

impl Motion {
    pub fn new(view: View, now: Instant) -> Self {
        Self {
            now,
            seen: view,
            glide: None,
            frame: 0.,
            ticks: Vec::new(),
            dims: [Eased::at(1.); Lane::COUNT],
            pick: Eased::at(1.),
            line_from: None,
            intro: Eased::at(1.),
            reveals: HashMap::new(),
            unfolded: HashSet::new(),
            unfolding: Eased::at(1.),
            scroll: None,
            page: 0,
            turned: None,
            arrival: None,
        }
    }

    /// 展开了多少，以及内容自然高度的存放处。None 表示没有在动。
    pub fn reveal(&self, source: Source) -> Option<(f32, Rc<Cell<Pixels>>)> {
        let reveal = self.reveals.get(&source)?;
        Some((reveal.share.get(), reveal.height.clone()))
    }

    /// 刚展开的记录现在的不透明度。
    pub fn unfolded(&self, source: Source) -> f32 {
        if self.unfolded.contains(&source) {
            self.unfolding.get()
        } else {
            1.
        }
    }
}

impl Klio {
    /// 接下来时间范围的改变平滑地过渡，从现在画着的样子开始。
    pub fn glide(&mut self, time: Duration, framed: bool, cx: &Context<Self>) {
        self.motion.glide = Some(Glide {
            from: self.motion.seen,
            start: cx.background_executor().now(),
            time,
            framed,
        });
    }

    /// 时间范围跟手变化，不加过渡。
    pub fn stop_glide(&mut self) {
        self.motion.glide = None;
    }

    /// 换了一份日志，旧画面与它无关，重新画出来。
    pub fn sweep(&mut self, cx: &Context<Self>) {
        let now = cx.background_executor().now();
        let page = self.motion.page + 1;
        self.motion = Motion::new(self.view, now);
        self.motion.page = page;
        self.motion.intro.restart(SWEEP, now);
    }

    pub fn turn_page(&mut self, cx: &Context<Self>) {
        let now = cx.background_executor().now();
        let last = self.motion.turned.replace(now);
        if last.is_none_or(|last| now.saturating_duration_since(last) >= HURRY) {
            self.motion.page += 1;
        }
    }

    fn picked_time(&self) -> Option<Timestamp> {
        let source = self.picked?;
        match self.linked.get(&source) {
            Some(&index) => self.incident(index).map(|i| i.time),
            None => self.data.as_ref()?.change(source).map(|c| c.time),
        }
    }

    /// 在改变 `picked` 之前调用，记下选中线现在的位置。
    pub fn leave_picked(&mut self, cx: &Context<Self>) {
        let share = f64::from(self.motion.pick.get());
        self.motion.line_from = self.picked_time().map(|to| {
            let from = self.motion.line_from.unwrap_or(to);
            let part = to.duration_since(from).as_secs_f64() * share;
            from + SignedDuration::from_secs_f64(part)
        });
        let now = cx.background_executor().now();
        self.motion.pick.restart(MOVE, now);
    }

    /// 在改变 `expanded` 之后调用。
    pub fn unroll(&mut self, source: Source, cx: &Context<Self>) {
        let open = self.expanded.contains(&source);
        let (from, to) = if open { (0., 1.) } else { (1., 0.) };
        let reveal = self.motion.reveals.entry(source).or_insert(Reveal {
            share: Eased::at(from),
            height: Rc::default(),
        });
        let now = cx.background_executor().now();
        reveal.share.go(to, QUICK, now);
    }

    fn near_sources(&self) -> HashSet<Source> {
        let Some(data) = &self.data else {
            return HashSet::new();
        };
        let shown = self.near.iter().filter_map(|item| match item {
            Nearby::Record(n) => data.events.get(*n).map(source_of),
            _ => None,
        });
        shown.collect()
    }

    /// 执行 `change`，让它新列出的前后记录淡入。
    pub fn fading_in(&mut self, cx: &Context<Self>, change: impl FnOnce(&mut Self)) {
        let before = self.near_sources();
        change(self);
        self.motion.unfolded = self.near_sources().difference(&before).copied().collect();
        let now = cx.background_executor().now();
        self.motion.unfolding.restart(MOVE, now);
    }

    pub fn note_arrival(&mut self, cx: &Context<Self>) {
        self.motion.arrival = Some(cx.background_executor().now());
    }

    /// 刚写入的记录要亮一会儿，返回现在的亮度。
    pub fn glow(&self, source: Source, cx: &App) -> Option<f32> {
        let fresh = &self.data.as_ref()?.fresh;
        if cx.reduce_motion() || !fresh.contains(&source) {
            return None;
        }
        let t = progress(self.motion.arrival?, GLOW, cx.background_executor().now());
        (t < 1.).then_some(1. - t * t)
    }

    /// 把问题列表滚动到某一行，只滚必要的距离。
    pub fn show_row(&mut self, row: usize, cx: &Context<Self>) {
        let handle = &self.issues_scroll;
        let height = f32::from(handle.bounds().size.height);
        if height <= 0. || cx.reduce_motion() {
            handle.scroll_to_item(row, ScrollStrategy::Nearest);
            return;
        }
        let tall = |rows: &[gpui::Size<Pixels>]| rows.iter().map(|r| f32::from(r.height)).sum();
        let top: f32 = tall(&self.row_sizes[..row]);
        // 当天的第一行连同日期一起露出来。
        let top = match row.checked_sub(1).and_then(|above| self.rows.get(above)) {
            Some(Row::Day { .. }) => top - f32::from(self.row_sizes[row - 1].height),
            _ => top,
        };
        let bottom: f32 = tall(&self.row_sizes[..=row]);
        let at = -f32::from(handle.offset().y);
        let to = if top < at {
            top
        } else if bottom > at + height {
            bottom - height
        } else {
            self.motion.scroll = None;
            return;
        };
        // 很远时直接跳到附近，只滑最后一屏。
        let from = at.clamp(to - height, to + height);
        handle.set_offset(point(handle.offset().x, px(-from)));
        self.motion.scroll = Some(Scroll {
            from,
            to,
            last: from,
            start: cx.background_executor().now(),
        });
    }

    /// 算出这一帧的样子。还有东西在动时请求下一帧。
    pub fn animate(&mut self, window: &Window, cx: &Context<Self>) {
        let now = cx.background_executor().now();
        let still = cx.reduce_motion();
        let quick = if still { Duration::ZERO } else { QUICK };
        let wanted = match self.data {
            Some(_) => {
                let max = (chart_width(window) / px(96.)) as usize;
                data::ticks(self.view, max, &self.tz)
            }
            None => Vec::new(),
        };
        let only = self.only();
        let m = &mut self.motion;
        let passed = now.saturating_duration_since(m.now);
        m.now = now;
        if still {
            // 途中关掉了动画效果：全部直接到终点。
            m.glide = None;
            m.scroll = None;
            m.reveals.clear();
            for value in [&mut m.pick, &mut m.intro, &mut m.unfolding] {
                *value = Eased::at(1.);
            }
        }
        let mut moving = false;

        (m.seen, m.frame) = (self.view, 0.);
        if let Some(glide) = &m.glide {
            let t = progress(glide.start, glide.time, now);
            if t < 1. {
                m.seen = glide.from.toward(self.view, ease(t));
                m.frame = if glide.framed { 1. - t } else { 0. };
                moving = true;
            } else {
                m.glide = None;
            }
        }

        moving |= fade_ticks(&mut m.ticks, wanted, passed, still);
        for lane in Lane::all() {
            let dim = &mut m.dims[lane.row()];
            let on = only.is_none_or(|o| o == lane);
            dim.go(if on { 1. } else { 0.25 }, quick, now);
            moving |= dim.step(now);
        }
        for value in [&mut m.pick, &mut m.intro, &mut m.unfolding] {
            moving |= value.step(now);
        }
        m.reveals.retain(|_, reveal| reveal.share.step(now));
        moving |= !m.reveals.is_empty();

        if let Some(scroll) = &mut m.scroll {
            let at = self.issues_scroll.offset();
            let t = progress(scroll.start, MOVE, now);
            if (-f32::from(at.y) - scroll.last).abs() > 1. {
                m.scroll = None;
            } else {
                scroll.last = mix(scroll.from, scroll.to, ease(t));
                self.issues_scroll.set_offset(point(at.x, px(-scroll.last)));
                if t < 1. {
                    moving = true;
                } else {
                    m.scroll = None;
                }
            }
        }
        if moving {
            window.request_animation_frame();
        }
    }
}

/// 让 `shown` 逐渐变成 `wanted`，返回是否还在变。
fn fade_ticks(
    shown: &mut Vec<Tick>,
    wanted: Vec<(Timestamp, String)>,
    passed: Duration,
    still: bool,
) -> bool {
    let at_once = still || shown.is_empty();
    let change = passed.as_secs_f32() / QUICK.as_secs_f32();
    for tick in shown.iter_mut() {
        let on = wanted
            .iter()
            .any(|(t, l)| *t == tick.time && *l == tick.label);
        // 刚改变方向的这一帧先不动：上一帧可能是很久以前画的。
        if tick.on == on {
            // 旧的消失得更快：缩小时它们会越挤越近，不能留到叠在一起。
            let step = if on { change } else { -2.5 * change };
            tick.alpha = (tick.alpha + step).clamp(0., 1.);
        }
        tick.on = on;
    }
    for (time, label) in wanted {
        if !shown.iter().any(|t| t.time == time && t.label == label) {
            shown.push(Tick {
                time,
                label,
                alpha: if at_once { 1. } else { 0. },
                on: true,
            });
        }
    }
    shown.retain(|t| t.on || (t.alpha > 0. && !still));
    shown.iter().any(|t| !t.on || t.alpha < 1.)
}

/// 一组选项里标出当前项的底色，换选时滑过去。
#[derive(Clone, Default)]
pub struct Thumb(Rc<RefCell<ThumbState>>);

#[derive(Default)]
struct ThumbState {
    spots: Vec<Bounds<Pixels>>,
    on: Option<usize>,
    from: Option<Bounds<Pixels>>,
    drawn: Option<Bounds<Pixels>>,
    start: Option<Instant>,
}

impl Thumb {
    /// 记下各选项的位置，画的时候要用。
    pub fn place(&self, spots: &[Bounds<Pixels>]) {
        self.0.borrow_mut().spots = spots.to_vec();
    }

    pub fn paint(&self, on: Option<usize>, p: Palette, window: &mut Window, cx: &App) {
        let mut state = self.0.borrow_mut();
        let now = cx.background_executor().now();
        if state.on != on {
            state.on = on;
            state.from = state.drawn;
            state.start = Some(now);
        }
        let Some(to) = on.and_then(|n| state.spots.get(n).copied()) else {
            state.drawn = None;
            return;
        };
        let t = match state.start {
            Some(start) if !cx.reduce_motion() => progress(start, MOVE, now),
            _ => 1.,
        };
        let at = match state.from {
            Some(from) if t < 1. => {
                window.request_animation_frame();
                let mix = |a: Pixels, b: Pixels| a + (b - a) * ease(t);
                Bounds::new(
                    point(mix(from.left(), to.left()), to.top()),
                    size(mix(from.size.width, to.size.width), to.size.height),
                )
            }
            _ => to,
        };
        state.drawn = Some(at);
        window.paint_quad(fill(at, p.wash_strong).corner_radii(Corners::all(px(6.))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tests::at;

    #[test]
    fn a_new_target_continues_from_the_current_value() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut value = Eased::at(0.);
        assert!(!value.step(start), "没有目标时不该在动");
        value.go(1., Duration::from_millis(100), start);
        assert!(value.step(after(30)));
        let halfway = value.get();
        assert!(halfway > 0.3 && halfway < 1.);
        value.go(0., Duration::from_millis(100), after(30));
        value.step(after(30));
        assert_eq!(value.get(), halfway);
        assert!(!value.step(after(130)));
        assert_eq!(value.get(), 0.);
    }

    #[test]
    fn ticks_cross_fade_instead_of_popping() {
        let tick = |s: &str| (at(s), s.to_owned());
        let (a, b) = ("2026-12-01T00:00:00Z", "2026-12-02T00:00:00Z");
        let c = "2026-12-03T00:00:00Z";
        let frame = Duration::from_millis(16);
        let mut shown = Vec::new();
        let alphas = |shown: &[Tick]| -> Vec<f32> { shown.iter().map(|t| t.alpha).collect() };

        // 第一次直接出现。
        assert!(!fade_ticks(
            &mut shown,
            vec![tick(a), tick(b)],
            frame,
            false
        ));
        assert_eq!(alphas(&shown), [1., 1.]);
        // 上一帧是很久以前画的，也要从头开始淡。
        let long = Duration::from_secs(60);
        assert!(fade_ticks(&mut shown, vec![tick(b), tick(c)], long, false));
        assert_eq!(alphas(&shown), [1., 1., 0.]);
        assert!(fade_ticks(&mut shown, vec![tick(b), tick(c)], frame, false));
        let now = alphas(&shown);
        assert!(now[0] < 1. && now[1] == 1. && now[2] > 0.);
        while fade_ticks(&mut shown, vec![tick(b), tick(c)], frame, false) {}
        assert_eq!(alphas(&shown), [1., 1.]);
        // 关掉动画时一步到位。
        assert!(!fade_ticks(&mut shown, vec![tick(a)], frame, true));
        assert_eq!(alphas(&shown), [1.]);
    }
}
