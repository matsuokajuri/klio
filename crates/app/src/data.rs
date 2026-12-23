//! 载入日志，并按界面上的条件计算要显示的内容。这里没有界面代码，方便测试。

use std::collections::{BTreeSet, HashMap, HashSet};

use jiff::{SignedDuration, Timestamp, ToSpan as _, civil::Date, tz::TimeZone};
use klio_core::dump::{Dump, Verdict};
use klio_core::{
    Change, Channel, Event, Incident, Kind, Origin, Source, between, changes, diagnose, evt, lang,
};

pub fn source_of(event: &Event) -> Source {
    Source {
        channel: event.channel,
        record: event.record,
    }
}

pub struct Loaded {
    pub origin: Origin,
    /// 从新到旧。
    pub events: Vec<Event>,
    pub incidents: Vec<Incident>,
    /// 装过和卸载过什么，从新到旧。
    pub changes: Vec<Change>,
    /// 说明了某次改动的记录，值是 `changes` 的下标。
    pub changed: HashMap<Source, usize>,
    /// 每个日志最早的一条记录，决定了能往回看多远。
    pub oldest: Vec<(Channel, Timestamp)>,
    pub errors: Vec<String>,
    /// 最近一次实时并入的记录。
    pub fresh: HashSet<Source>,
}

impl Loaded {
    pub fn read(origin: Origin, tz: &TimeZone) -> Self {
        let (mut events, mut errors) = (Vec::new(), Vec::new());
        let mut reach = Vec::new();
        // 读到一半出错时，已读到的部分仍然有用。
        match &origin {
            Origin::File(path) => {
                if let Err(err) = evt::read_file(path, |batch| events.extend(batch)) {
                    errors.push(format!("{err:#}"));
                }
            }
            Origin::Local => {
                let read = |channel| {
                    let mut read = Vec::new();
                    let result = evt::read_channel(channel, |batch| read.extend(batch));
                    (channel, read, result)
                };
                let (results, installs) = std::thread::scope(|scope| {
                    let workers = Channel::LOCAL.map(|c| scope.spawn(move || read(c)));
                    // 安装记录只是锦上添花，读不了时照样能诊断，不必打扰。
                    let extra = Channel::INSTALLS.map(|c| {
                        scope.spawn(move || (c, read(c).1, evt::oldest(c).ok().flatten()))
                    });
                    (workers.map(|w| w.join()), extra.map(|w| w.join()))
                });
                for (channel, read, oldest) in installs.into_iter().flatten() {
                    events.extend(read);
                    reach.extend(oldest.map(|time| (channel, time)));
                }
                for result in results {
                    let Ok((channel, read, result)) = result else {
                        errors.push(t!("读取线程意外退出").to_owned());
                        continue;
                    };
                    if let Err(err) = result {
                        errors.push(lang::pair(
                            tf!("{log}日志", log = channel.label()),
                            format!("{err:#}"),
                        ));
                    }
                    events.extend(read);
                }
            }
        }
        let mut loaded = Self::build(origin, events, errors, tz);
        loaded.reach_back(&reach);
        loaded
    }

    /// 有的日志只取了其中几种记录，它实际能查到的比取出来的更早。
    fn reach_back(&mut self, known: &[(Channel, Timestamp)]) {
        for &(channel, time) in known {
            match self.oldest.iter_mut().find(|(c, _)| *c == channel) {
                Some((_, oldest)) => *oldest = time.min(*oldest),
                None => self.oldest.push((channel, time)),
            }
        }
    }

    pub fn build(
        origin: Origin,
        mut events: Vec<Event>,
        errors: Vec<String>,
        tz: &TimeZone,
    ) -> Self {
        events.sort_by_key(|e| std::cmp::Reverse((e.time, e.record)));
        let mut oldest: Vec<(Channel, Timestamp)> = Vec::new();
        for event in &events {
            match oldest.iter_mut().find(|(c, _)| *c == event.channel) {
                Some((_, time)) => *time = event.time,
                None => oldest.push((event.channel, event.time)),
            }
        }
        let incidents = diagnose(&events, tz);
        let changes = changes(&events);
        let changed = changes.iter().enumerate().map(|(n, c)| (c.source, n));
        Self {
            origin,
            events,
            incidents,
            changed: changed.collect(),
            changes,
            oldest,
            errors,
            fresh: HashSet::new(),
        }
    }

    /// 并入实时收到的记录。都已经有了时得 None。
    pub fn extended(&self, fresh: Vec<Event>, tz: &TimeZone) -> Option<Self> {
        // 订阅早于读取，所以两边会有重叠。只需和同一时段的记录比较。
        let since = fresh.iter().map(|e| e.time).min()?;
        let known = self.events.iter().take_while(|e| e.time >= since);
        let mut known: HashSet<Source> = known.map(source_of).collect();
        let fresh: Vec<Event> = fresh
            .into_iter()
            .filter(|e| known.insert(source_of(e)))
            .collect();
        if fresh.is_empty() {
            return None;
        }
        let sources = fresh.iter().map(source_of).collect();
        let events = fresh.into_iter().chain(self.events.iter().cloned());
        let (origin, errors) = (self.origin.clone(), self.errors.clone());
        let mut loaded = Self::build(origin, events.collect(), errors, tz);
        loaded.reach_back(&self.oldest);
        loaded.fresh = sources;
        Some(loaded)
    }

    /// 时间轴的右端：本机是现在，文件是其中最新的一条。
    pub fn end(&self) -> Timestamp {
        match (&self.origin, self.events.first()) {
            (Origin::File(_), Some(newest)) => newest.time,
            _ => Timestamp::now(),
        }
    }

    /// 时间轴的左端。安装记录可能留了好几年，本机不为它们把时间轴拉长：那时出过什么问题已经查不到了。
    pub fn start(&self) -> Timestamp {
        let whole = |c: &Channel| self.origin != Origin::Local || !Channel::INSTALLS.contains(c);
        let logs = self.oldest.iter().filter(|(c, _)| whole(c));
        let oldest = logs.map(|(_, time)| *time).min();
        oldest.unwrap_or_else(|| self.end())
    }

    /// 这类问题最早能查到什么时候。None 表示根本没有对应的日志。
    pub fn coverage(&self, kind: Kind) -> Option<Timestamp> {
        self.reaches(&[channel_of(kind)])
    }

    /// 从什么时候起装过什么都查得到。None 表示没有任何日志会写这些。
    pub fn changes_since(&self) -> Option<Timestamp> {
        // 软件、驱动、更新各有各的去处，后两样还可能写在两个地方。
        [
            &[Channel::APPLICATION][..],
            &[Channel::DEVICES, Channel::SYSTEM],
            &[Channel::SETUP, Channel::SYSTEM],
        ]
        .into_iter()
        .filter_map(|logs| self.reaches(logs))
        .max()
    }

    fn reaches(&self, logs: &[Channel]) -> Option<Timestamp> {
        let found = self.oldest.iter().filter(|(c, _)| logs.contains(c));
        found.map(|(_, time)| *time).min()
    }

    /// 这条记录说明的改动。
    pub fn change(&self, source: Source) -> Option<&Change> {
        self.changes.get(*self.changed.get(&source)?)
    }
}

/// 程序类问题记在应用程序日志里，其余都在系统日志里。
pub fn channel_of(kind: Kind) -> Channel {
    match kind {
        Kind::Crash | Kind::Hang => Channel::APPLICATION,
        _ => Channel::SYSTEM,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Range {
    Day,
    Week,
    Month,
    All,
}

impl Range {
    pub const ALL: [Self; 4] = [Self::Day, Self::Week, Self::Month, Self::All];

    pub fn label(self) -> &'static str {
        match self {
            Self::Day => t!("24 小时"),
            Self::Week => t!("7 天"),
            Self::Month => t!("30 天"),
            Self::All => t!("全部"),
        }
    }

    pub fn view(self, start: Timestamp, end: Timestamp, tz: &TimeZone) -> View {
        // 按天显示时从当地零点起算，这样“7 天”就是含当天在内的 7 个日历日。
        let midnight = |days_ago: i64| {
            end.to_zoned(tz.clone())
                .checked_sub(days_ago.days())
                .and_then(|z| z.start_of_day())
                .map_or(end, |z| z.timestamp())
        };
        let from = match self {
            Self::Day => end - SignedDuration::from_hours(24),
            Self::Week => midnight(6),
            Self::Month => midnight(29),
            Self::All => start,
        };
        View::new(from, end)
    }
}

/// 时间轴上看得见的一段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub from: Timestamp,
    pub to: Timestamp,
}

impl View {
    /// 再短就没有意义了：日志里多数记录只精确到秒。
    const MIN: SignedDuration = SignedDuration::from_secs(60);

    pub fn new(from: Timestamp, to: Timestamp) -> Self {
        let from = from.min(to);
        if to.duration_since(from) < Self::MIN {
            return Self {
                from: to - Self::MIN,
                to,
            };
        }
        Self { from, to }
    }

    pub fn span(&self) -> SignedDuration {
        self.to.duration_since(self.from)
    }

    pub fn contains(&self, time: Timestamp) -> bool {
        self.from <= time && time <= self.to
    }

    /// 时刻在这段里的位置，0 是左端，1 是右端，可以超出。
    pub fn fraction(&self, time: Timestamp) -> f32 {
        let offset = time.duration_since(self.from).as_secs_f64();
        (offset / self.span().as_secs_f64()) as f32
    }

    pub fn at(&self, fraction: f32) -> Timestamp {
        let millis = self.span().as_millis() as f64 * f64::from(fraction.clamp(0., 1.));
        self.from + SignedDuration::from_millis(millis as i64)
    }

    /// 以 `anchor` 处为中心缩放，`factor` 小于 1 是放大。不会超出 `limits`。
    pub fn zoom(&self, anchor: f32, factor: f32, limits: View) -> View {
        let anchor = anchor.clamp(0., 1.);
        let span = self.span().as_secs_f64();
        let next = (span * f64::from(factor))
            .max(Self::MIN.as_secs_f64())
            .min(limits.span().as_secs_f64());
        let left = SignedDuration::from_secs_f64((span - next) * f64::from(anchor));
        View {
            from: self.from + left,
            to: self.from + left + SignedDuration::from_secs_f64(next),
        }
        .within(limits)
    }

    /// 平移自身长度的 `fraction` 倍，正数向右。
    pub fn pan(&self, fraction: f32, limits: View) -> View {
        let shift = SignedDuration::from_secs_f64(self.span().as_secs_f64() * f64::from(fraction));
        View {
            from: self.from + shift,
            to: self.to + shift,
        }
        .within(limits)
    }

    /// 变向 `to` 的途中看得见的一段，`t` 从 0 到 1。
    /// 长度按比例变化而不是匀速增减，否则大幅放大时会先几乎不动，最后突然冲过去。
    pub fn toward(self, to: View, t: f32) -> View {
        if t >= 1. {
            return to;
        }
        let t = f64::from(t.max(0.));
        let ratio = to.span().as_secs_f64() / self.span().as_secs_f64();
        let share = if (ratio - 1.).abs() < 0.01 {
            t
        } else {
            (1. - ratio.powf(t)) / (1. - ratio)
        };
        let mix = |a: Timestamp, b: Timestamp| {
            a + SignedDuration::from_secs_f64(b.duration_since(a).as_secs_f64() * share)
        };
        View {
            from: mix(self.from, to.from),
            to: mix(self.to, to.to),
        }
    }

    /// 保持长度不变，移回 `limits` 之内。
    fn within(self, limits: View) -> View {
        let span = self.span();
        if self.to > limits.to {
            View::new((limits.to - span).max(limits.from), limits.to)
        } else if self.from < limits.from {
            View::new(limits.from, (limits.from + span).min(limits.to))
        } else {
            self
        }
    }
}

/// 时间轴刻度，最多 `max` 个，落在整点、零点或月初。
pub fn ticks(view: View, max: usize, tz: &TimeZone) -> Vec<(Timestamp, String)> {
    const SECS: [i64; 12] = [
        10, 30, 60, 300, 600, 1800, 3600, 7200, 10_800, 21_600, 43_200, 86_400,
    ];
    let span = view.span().as_secs();
    let max = max.max(1) as i64;
    let mut date = view.from.to_zoned(tz.clone()).date();
    let midnight = |date: Date| date.to_zoned(tz.clone()).map(|z| z.timestamp());
    let mut out = Vec::new();

    if let Some(step) = SECS.into_iter().find(|s| span / s < max) {
        while let Ok(start) = midnight(date) {
            if start > view.to {
                break;
            }
            // 每天从零点重新数，夏令时切换日也能对齐。
            let Ok(next) = date.tomorrow() else { break };
            let end = midnight(next).unwrap_or(view.to);
            let skipped = view.from.duration_since(start).as_secs().max(0) / step;
            for n in skipped.. {
                let time = start + SignedDuration::from_secs(n * step);
                if time >= end || time > view.to {
                    break;
                }
                if time >= view.from {
                    let format = match (n, step) {
                        (0, _) => lang::SHORT_DATE,
                        (_, ..60) => "%H:%M:%S",
                        _ => "%H:%M",
                    };
                    let label = lang::clock(&time.to_zoned(tz.clone()), format);
                    out.push((time, label));
                }
            }
            date = next;
        }
        // 全在一天之内时没有零点，日期就写在第一个刻度上。
        let dated = |(time, _): &(Timestamp, String)| {
            let zoned = time.to_zoned(tz.clone());
            zoned.start_of_day().is_ok_and(|day| day == zoned)
        };
        if !out.iter().any(dated)
            && let Some((time, label)) = out.first_mut()
        {
            let day = lang::clock(&time.to_zoned(tz.clone()), lang::SHORT_DATE);
            *label = format!("{day} {label}");
        }
        return out;
    }

    let days = span / 86_400;
    // 按周时对齐到周一，按月时对齐到一号。
    let fits = |date: Date| -> bool {
        let epoch = i64::from(
            date.since(Date::constant(2024, 1, 1))
                .map_or(0, |s| s.get_days()),
        );
        let month = i64::from(date.month() - 1);
        let first = date.day() == 1;
        match () {
            _ if days / 2 < max => epoch % 2 == 0,
            _ if days / 7 < max => epoch % 7 == 0,
            _ if days / 14 < max => epoch % 14 == 0,
            _ if days / 30 < max => first,
            _ if days / 91 < max => first && month % 3 == 0,
            _ => {
                let years = days / 365 / max + 1;
                first && month == 0 && i64::from(date.year()) % years == 0
            }
        }
    };
    let long = days / 14 >= max;
    while let Ok(time) = midnight(date) {
        if time > view.to {
            break;
        }
        if time >= view.from && fits(date) {
            let picture = match (long, date.month()) {
                (false, _) => tc!("日期", "M-dd"),
                (true, 1) => tc!("日期", "yyyy' 年'"),
                (true, _) => tc!("日期", "M' 月'"),
            };
            let label = lang::date(date, picture);
            out.push((time, label));
        }
        let Ok(next) = date.tomorrow() else { break };
        date = next;
    }
    out
}

/// 时间轴上的一行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Kind(Kind),
    /// 装过和卸载过什么。
    Changes,
}

impl Lane {
    pub const COUNT: usize = Kind::COUNT + 1;

    pub fn all() -> impl Iterator<Item = Self> {
        let kinds = Kind::ALL.into_iter().map(Self::Kind);
        kinds.chain([Self::Changes])
    }

    /// 从上往下数第几行。
    pub fn row(self) -> usize {
        match self {
            Self::Kind(kind) => kind as usize,
            Self::Changes => Kind::COUNT,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Kind(kind) => kind.label(),
            Self::Changes => t!("系统改动"),
        }
    }
}

/// 符合搜索词的内容，不限时间。都是下标，从新到旧。
#[derive(Default)]
pub struct Matched {
    pub incidents: Vec<usize>,
    pub changes: Vec<usize>,
}

/// 泳道上的一个标记：离得太近、分不开的几次合成一个。
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// 离时间轴左端多远，单位是像素。
    pub x: f32,
    /// `incidents` 或 `changes` 的下标，从新到旧。
    pub members: Vec<usize>,
}

/// 把 `matched` 中属于这一行的画在 `width` 宽的时间轴上，相隔不到 `gap` 的合成一个标记。
/// 结果从左到右。
///
/// 看不见的也参与合并，标记的位置又只取决于其中最早的一次，所以平移和缩放时不会来回跳。
pub fn marks(
    data: &Loaded,
    matched: &Matched,
    lane: Lane,
    view: View,
    width: f32,
    gap: f32,
) -> Vec<Mark> {
    let mut out: Vec<Mark> = Vec::new();
    let mut add = |n: usize, time: Timestamp| {
        let x = view.fraction(time) * width;
        if out.last().is_none_or(|last| x - last.x >= gap) {
            let members = Vec::new();
            out.push(Mark { x, members });
        }
        if let Some(mark) = out.last_mut().filter(|_| view.contains(time)) {
            mark.members.push(n);
        }
    };
    match lane {
        Lane::Kind(kind) => {
            for &n in matched.incidents.iter().rev() {
                let incident = &data.incidents[n];
                if incident.kind == kind {
                    add(n, incident.time);
                }
            }
        }
        Lane::Changes => {
            for &n in matched.changes.iter().rev() {
                add(n, data.changes[n].time);
            }
        }
    }
    for mark in &mut out {
        mark.members.reverse();
        mark.x = mark.x.clamp(0., width);
    }
    out.retain(|mark| !mark.members.is_empty());
    out
}

/// 同一个对象出问题的次数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rank {
    pub kind: Kind,
    pub subject: String,
    pub count: usize,
    /// 最近一次，`incidents` 的下标。
    pub newest: usize,
}

/// 按对象统计次数，从多到少；次数相同时最近出现的在前。`picked` 从新到旧。
pub fn ranking(incidents: &[Incident], picked: &[usize]) -> Vec<Rank> {
    let mut out: Vec<Rank> = Vec::new();
    for &n in picked {
        let incident = &incidents[n];
        let known = out
            .iter_mut()
            .find(|r| r.kind == incident.kind && r.subject.eq_ignore_ascii_case(&incident.subject));
        match known {
            Some(rank) => rank.count += 1,
            None => out.push(Rank {
                kind: incident.kind,
                subject: incident.subject.clone(),
                count: 1,
                newest: n,
            }),
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.count));
    out
}

/// “前后记录”里的一行，按时间从早到晚。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nearby {
    /// `events` 的下标。
    Record(usize),
    /// 相邻两条之间隔了很久，电脑当时多半没有运行。
    Gap(SignedDuration),
    /// 没有列出的记录。展开时把 `open` 这段时间加入已展开的范围。
    Folded {
        count: usize,
        open: (Timestamp, Timestamp),
    },
}

/// 一次展开多少条。
const UNFOLD: usize = 20;

/// 列出 `anchors` 前后的记录。第一个是重点，多列几条。
/// `opened` 是用户展开过的时间段。用时间而不是下标，这样有新记录写入也不会错位。
pub fn nearby(
    events: &[Event],
    anchors: &[Source],
    moment: Timestamp,
    opened: &[(Timestamp, Timestamp)],
) -> Vec<Nearby> {
    const LONG: SignedDuration = SignedDuration::from_mins(10);
    if events.is_empty() {
        return Vec::new();
    }
    let last = events.len() - 1;
    let mut shown = BTreeSet::new();
    let mut around = |at: usize, reach: usize| {
        shown.extend(at.saturating_sub(reach)..=(at + reach).min(last));
    };
    let start = events.partition_point(|e| e.time > moment).min(last);
    around(start, 4);
    for anchor in anchors {
        if let Some(at) = events.iter().position(|e| source_of(e) == *anchor) {
            around(at, 1);
        }
    }
    for &(from, to) in opened {
        let first = events.partition_point(|e| e.time > to);
        shown.extend(first..first + between(events, from, to).len());
    }

    // `newer` 与 `older` 是下标，下标越小越新。把两者之间没列出的折叠成一行。
    let fold = |older: usize, newer: usize, from_newer: bool| {
        let (far, near) = if from_newer {
            ((newer + UNFOLD - 1).min(older), newer)
        } else {
            (older, older.saturating_sub(UNFOLD - 1).max(newer))
        };
        Nearby::Folded {
            count: older - newer + 1,
            open: (events[far].time, events[near].time),
        }
    };
    let mut out = Vec::new();
    let oldest = *shown.last().expect("至少有一条");
    if oldest < last {
        out.push(fold(last, oldest + 1, true));
    }
    let mut previous: Option<usize> = None;
    for &at in shown.iter().rev() {
        if let Some(previous) = previous {
            let gap = events[at].time.duration_since(events[previous].time);
            if previous - at > 1 {
                out.push(fold(previous - 1, at + 1, false));
            } else if gap >= LONG {
                out.push(Nearby::Gap(gap));
            }
        }
        out.push(Nearby::Record(at));
        previous = Some(at);
    }
    let newest = *shown.first().expect("至少有一条");
    if newest > 0 {
        out.push(fold(newest - 1, 0, false));
    }
    out
}

/// 列出改动时的标题：是从这一次往前看，还是从第一次出现时往前看。
pub fn changes_title(incident: &Incident) -> &'static str {
    match incident.first {
        Some(_) => t!("第一次出现前三天的变化"),
        None => t!("出事前三天的变化"),
    }
}

/// 可以直接发给别人求助的一段文字。
pub fn report(
    incident: &Incident,
    verdict: Option<&Verdict>,
    message: Option<&str>,
    tz: &TimeZone,
) -> String {
    let time = incident.time.to_zoned(tz.clone());
    let mut out = format!(
        "{}\n{}\n\n{}\n",
        lang::aside(&incident.title, incident.kind.label()),
        lang::pair(t!("时间"), time.strftime("%Y-%m-%d %H:%M:%S")),
        incident.what
    );
    let head = |title: &str| format!("\n{}\n", tf!("{title}：", title));
    for (title, items) in [
        (t!("可能的原因"), &incident.causes),
        (t!("可以这样做"), &incident.advice),
    ] {
        if !items.is_empty() {
            out.push_str(&head(title));
            out.extend(items.iter().map(|i| format!("- {i}\n")));
        }
    }
    if !incident.facts.is_empty() {
        out.push_str(&head(t!("日志里的依据")));
        out.extend(
            incident
                .facts
                .iter()
                .map(|(l, v)| format!("- {}\n", lang::pair(l, v))),
        );
    }
    if let Some(verdict) = verdict {
        out.push_str(&head(t!("转储分析")));
        out.push_str(&verdict_text(verdict));
    }
    if !incident.changes.is_empty() {
        let clock = |time: Timestamp| lang::clock(&time.to_zoned(tz.clone()), "%-m-%d %H:%M");
        out.push_str(&head(changes_title(incident)));
        if let Some(first) = incident.first {
            let first = tf!("日志里最早一次是 {time}。", time = clock(first));
            out.push_str(&format!("{first}\n"));
        }
        let changes = incident.changes.iter();
        out.extend(changes.map(|c| format!("- {} {}\n", clock(c.time), c.text)));
        out.push_str(&format!("{}\n", t!("只是时间上接近，不代表就是原因。")));
    }
    if let Some(message) = message.filter(|m| !m.is_empty()) {
        out.push_str(&head(t!("系统原文")));
        out.push_str(&format!("{message}\n"));
    }
    out
}

/// 单独打开的转储的分析结果。
pub fn dump_report(dump: &Dump, verdict: &Verdict, tz: &TimeZone) -> String {
    let time = dump.time.to_zoned(tz.clone());
    format!(
        "{}\n{}\n\n{}",
        t!("蓝屏转储"),
        lang::pair(t!("时间"), time.strftime("%Y-%m-%d %H:%M:%S")),
        verdict_text(verdict)
    )
}

fn verdict_text(verdict: &Verdict) -> String {
    let mut out = format!("{}\n", verdict.headline);
    let lines = verdict.reasons.iter().chain(&verdict.advice);
    out.extend(lines.map(|line| format!("- {line}\n")));
    out.extend(
        verdict
            .facts
            .iter()
            .map(|(l, v)| format!("- {}\n", lang::pair(l, v))),
    );
    out
}

#[cfg(test)]
pub mod tests {
    use klio_core::Level;

    use super::*;

    pub fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    pub fn event(time: Timestamp, record: u64, provider: &str, id: u32, data: &[&str]) -> Event {
        Event {
            channel: Channel::APPLICATION,
            record,
            time,
            level: Level::Error,
            provider: provider.into(),
            id,
            data: data.iter().map(|s| s.to_string()).collect(),
        }
    }

    pub fn crash(time: Timestamp, record: u64, app: &str) -> Event {
        let data = [
            app, "1.0", "0", "bad.dll", "1.0", "0", "c0000005", "0", "0", "0", "C:\\app",
        ];
        event(time, record, "Application Error", 1000, &data)
    }

    /// 装上了一个软件。
    pub fn install(time: Timestamp, record: u64, name: &str) -> Event {
        let data = [name, "1.0", "1033", "0", "Maker"];
        event(time, record, "MsiInstaller", 1033, &data)
    }

    pub fn file() -> Origin {
        Origin::File(std::path::Path::new("D:\\test.evtx").into())
    }

    fn load(events: Vec<Event>) -> Loaded {
        Loaded::build(file(), events, vec![], &TimeZone::UTC)
    }

    #[test]
    fn week_covers_seven_local_calendar_days() {
        let tz = TimeZone::fixed(jiff::tz::offset(9));
        let now = at("2026-12-22T09:00:00Z"); // 当地 18:00
        let view = Range::Week.view(now, now, &tz);
        assert_eq!(view.from, at("2026-12-15T15:00:00Z"));
        assert_eq!(view.to, now);
    }

    #[test]
    fn a_view_is_never_empty() {
        let now = at("2026-12-22T09:00:00Z");
        let view = Range::All.view(now, now, &TimeZone::UTC);
        assert_eq!(view.span(), View::MIN);
        assert!(view.contains(now));
    }

    #[test]
    fn zoom_keeps_the_moment_under_the_cursor() {
        let limits = View::new(at("2026-12-01T00:00:00Z"), at("2026-12-31T00:00:00Z"));
        let under = limits.at(0.25);
        let near = limits.zoom(0.25, 0.1, limits);
        assert!((near.fraction(under) - 0.25).abs() < 0.001);
        assert_eq!(near.span().as_hours(), 72);
        // 缩小时不超出范围，放大时不短于下限。
        assert_eq!(near.zoom(0.9, 100., limits), limits);
        assert_eq!(limits.zoom(0.5, 0., limits).span(), View::MIN);
    }

    #[test]
    fn pan_stops_at_the_ends() {
        let limits = View::new(at("2026-12-01T00:00:00Z"), at("2026-12-31T00:00:00Z"));
        let day = View::new(at("2026-12-10T00:00:00Z"), at("2026-12-11T00:00:00Z"));
        assert_eq!(day.pan(1., limits).from, at("2026-12-11T00:00:00Z"));
        assert_eq!(day.pan(99., limits).to, limits.to);
        assert_eq!(day.pan(-99., limits).from, limits.from);
        assert_eq!(day.pan(-99., limits).span(), day.span());
    }

    #[test]
    fn ticks_fall_on_round_times_and_never_crowd() {
        let to = at("2026-12-22T09:17:23Z");
        for secs in [
            60,
            200,
            3_000,
            40_000,
            86_400,
            300_000,
            2_600_000,
            9_000_000,
            99_000_000,
            900_000_000,
        ] {
            let view = View::new(to - SignedDuration::from_secs(secs), to);
            let ticks = ticks(view, 8, &TimeZone::UTC);
            assert!((1..=8).contains(&ticks.len()), "{secs}: {ticks:?}");
            assert!(ticks.iter().all(|(t, _)| view.contains(*t)), "{secs}");
        }
        let day = View::new(at("2026-12-21T09:17:23Z"), to);
        let labels: Vec<_> = ticks(day, 9, &TimeZone::UTC)
            .into_iter()
            .map(|(_, l)| l)
            .collect();
        assert_eq!(
            labels,
            [
                "12:00", "15:00", "18:00", "21:00", "12-22", "03:00", "06:00", "09:00"
            ]
        );
    }

    #[test]
    fn ticks_within_one_day_still_tell_the_date() {
        let view = View::new(at("2026-12-17T13:04:00Z"), at("2026-12-17T16:30:00Z"));
        let labels = ticks(view, 6, &TimeZone::UTC).into_iter().map(|(_, l)| l);
        assert_eq!(
            labels.collect::<Vec<_>>(),
            ["12-17 14:00", "15:00", "16:00"]
        );
    }

    #[test]
    fn close_incidents_share_a_mark() {
        let start = at("2026-12-22T00:00:00Z");
        let mins = |n| start + SignedDuration::from_mins(n);
        let data = load(vec![
            crash(mins(1), 1, "a.exe"),
            crash(mins(2), 2, "a.exe"),
            crash(mins(90), 3, "b.exe"),
        ]);
        let matched = Matched {
            incidents: (0..3).collect(),
            changes: Vec::new(),
        };
        let view = View::new(start, mins(100));
        let marks = |kind, view| marks(&data, &matched, Lane::Kind(kind), view, 100., 6.);
        let shape: Vec<_> = marks(Kind::Crash, view)
            .into_iter()
            .map(|m| (m.x.round(), m.members))
            .collect();
        assert_eq!(shape, [(1., vec![1, 2]), (90., vec![0])]);
        assert!(marks(Kind::Hang, view).is_empty());
        // 只看得见其中一次时，标记留在边上，只算看得见的那次。
        let cut = View::new(start + SignedDuration::from_secs(90), mins(100));
        assert_eq!(marks(Kind::Crash, cut)[0].members, [1]);
        assert_eq!(marks(Kind::Crash, cut)[0].x, 0.);
    }

    #[test]
    fn changes_have_a_lane_of_their_own() {
        let start = at("2026-12-01T00:00:00Z");
        let hours = |n| start + SignedDuration::from_hours(n);
        let data = load(vec![
            install(hours(10), 1, "Old"),
            install(hours(90), 2, "New"),
            crash(hours(99), 3, "a.exe"),
            crash(hours(100), 4, "a.exe"),
        ]);
        let matched = Matched {
            incidents: vec![0, 1],
            changes: vec![0, 1],
        };
        let view = View::new(start, hours(100));
        let shape = |lane| -> Vec<_> {
            let marks = marks(&data, &matched, lane, view, 100., 6.);
            marks
                .into_iter()
                .map(|m| (m.x.round(), m.members))
                .collect()
        };
        assert_eq!(shape(Lane::Changes), [(10., vec![1]), (90., vec![0])]);
        assert_eq!(shape(Lane::Kind(Kind::Crash)), [(99., vec![0, 1])]);
        assert_eq!(
            data.change(data.changes[0].source).unwrap().text,
            "安装了软件：New 1.0"
        );
        let rows: Vec<_> = Lane::all().map(Lane::row).collect();
        assert_eq!(rows, (0..Lane::COUNT).collect::<Vec<_>>());

        let text = report(&data.incidents[0], None, None, &TimeZone::UTC);
        for part in [
            "第一次出现前三天的变化：\n日志里最早一次是 12-05 03:00。\n",
            "- 12-04 18:00 安装了软件：New 1.0\n",
        ] {
            assert!(text.contains(part), "缺少 {part}：\n{text}");
        }
        assert!(!text.contains("Old"));
    }

    #[test]
    fn an_old_installation_log_does_not_stretch_the_axis() {
        let (long_ago, month, now) = (
            at("2023-01-01T00:00:00Z"),
            at("2026-12-01T00:00:00Z"),
            at("2026-12-22T00:00:00Z"),
        );
        let setup = |time, record| Event {
            channel: Channel::SETUP,
            ..event(
                time,
                record,
                "Microsoft-Windows-Servicing",
                2,
                &["KB1", "5112"],
            )
        };
        let events = vec![
            setup(at("2025-05-05T00:00:00Z"), 1),
            crash(month, 2, "a.exe"),
            crash(now, 3, "a.exe"),
        ];
        let mut data = Loaded::build(Origin::Local, events.clone(), vec![], &TimeZone::UTC);
        data.reach_back(&[(Channel::SETUP, long_ago)]);
        assert_eq!(data.start(), month);
        // 每样都查得到，才算查得全。
        assert_eq!(data.changes_since(), Some(month));
        // 并入新记录后，仍然记得日志实际从什么时候开始。
        let more = data.extended(vec![setup(now, 4)], &TimeZone::UTC).unwrap();
        assert!(more.oldest.contains(&(Channel::SETUP, long_ago)));
        assert_eq!(load(events).start(), at("2025-05-05T00:00:00Z"));
    }

    #[test]
    fn a_view_changes_shape_steadily_around_a_fixed_moment() {
        let limits = View::new(at("2026-12-01T00:00:00Z"), at("2026-12-31T00:00:00Z"));
        let near = limits.zoom(0.25, 0.001, limits);
        let under = limits.at(0.25);
        let steps: Vec<_> = (0..=10)
            .map(|n| limits.toward(near, n as f32 / 10.))
            .collect();
        assert_eq!((steps[0], steps[10]), (limits, near));
        for pair in steps.windows(2) {
            let ratio = pair[1].span().as_secs_f64() / pair[0].span().as_secs_f64();
            assert!((ratio - 0.501).abs() < 0.01, "{ratio}");
            assert!((pair[1].fraction(under) - 0.25).abs() < 0.001);
        }
        // 只平移时匀速移动，长度不变。
        let next = near.pan(1., limits);
        let half = near.toward(next, 0.5);
        assert_eq!(half.span().as_secs(), near.span().as_secs());
        assert!((near.fraction(half.from) - 0.5).abs() < 0.001);
    }

    #[test]
    fn ranking_puts_the_most_frequent_first() {
        let start = at("2026-12-22T00:00:00Z");
        let mins = |n| start + SignedDuration::from_mins(n);
        let data = load(vec![
            crash(mins(1), 1, "B.exe"),
            crash(mins(2), 2, "b.exe"),
            crash(mins(3), 3, "a.exe"),
        ]);
        let ranks = ranking(&data.incidents, &[0, 1, 2]);
        assert_eq!(ranks[0].subject, "b.exe");
        assert_eq!((ranks[0].count, ranks[0].newest), (2, 1));
        assert_eq!(ranks.len(), 2);
    }

    #[test]
    fn live_events_already_read_are_not_added_twice() {
        let start = at("2026-12-22T00:00:00Z");
        let mins = |n| start + SignedDuration::from_mins(n);
        let data = load(vec![crash(mins(1), 1, "a.exe"), crash(mins(2), 2, "a.exe")]);
        assert!(
            data.extended(vec![crash(mins(2), 2, "a.exe")], &TimeZone::UTC)
                .is_none()
        );
        let more = data
            .extended(
                vec![crash(mins(2), 2, "a.exe"), crash(mins(3), 3, "a.exe")],
                &TimeZone::UTC,
            )
            .unwrap();
        assert_eq!(more.incidents.len(), 3);
        assert_eq!(more.events[0].record, 3);
        let fresh: Vec<_> = more.fresh.iter().map(|s| s.record).collect();
        assert_eq!(fresh, [3]);
    }

    #[test]
    fn nearby_shows_context_folds_the_rest_and_marks_long_gaps() {
        let start = at("2026-12-22T00:00:00Z");
        // 记录 0..=49 每秒一条，隔两小时后再有 50..=99。
        let events: Vec<Event> = (0..100u64)
            .map(|n| {
                let pause = if n >= 50 { 7200 } else { 0 };
                let time = start + SignedDuration::from_secs(n as i64 + pause);
                event(time, n, "test", 1, &[])
            })
            .collect();
        let data = load(events);
        let moment = start + SignedDuration::from_secs(49);
        let far = Source {
            channel: Channel::APPLICATION,
            record: 80,
        };
        let records = |items: &[Nearby]| -> Vec<u64> {
            let records = items.iter().filter_map(|i| match i {
                Nearby::Record(n) => Some(data.events[*n].record),
                _ => None,
            });
            records.collect()
        };
        let items = nearby(&data.events, &[far], moment, &[]);
        assert_eq!(
            records(&items),
            [45, 46, 47, 48, 49, 50, 51, 52, 53, 79, 80, 81]
        );
        let gaps: Vec<_> = items
            .iter()
            .filter(|i| matches!(i, Nearby::Gap(_)))
            .collect();
        assert_eq!(gaps, [&Nearby::Gap(SignedDuration::from_secs(7201))]);
        let folded: Vec<_> = items
            .iter()
            .filter_map(|i| match i {
                Nearby::Folded { count, open } => Some((*count, *open)),
                _ => None,
            })
            .collect();
        assert_eq!(
            folded.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            [45, 25, 18]
        );

        // 展开后紧挨着原来的内容继续，不会跳着显示。
        let opened: Vec<_> = folded.iter().map(|(_, open)| *open).collect();
        let more = records(&nearby(&data.events, &[far], moment, &opened));
        assert_eq!(
            more,
            [
                (25..=73).collect::<Vec<u64>>(),
                (79..=99).collect::<Vec<u64>>()
            ]
            .concat()
        );
    }

    #[test]
    fn report_reads_on_its_own() {
        let data = load(vec![crash(at("2026-12-22T09:00:00Z"), 1, "a.exe")]);
        let text = report(&data.incidents[0], None, Some("原文"), &TimeZone::UTC);
        for part in [
            "a.exe（程序崩溃）",
            "2026-12-22 09:00:00",
            "可以这样做",
            "bad.dll",
            "系统原文：\n原文",
        ] {
            assert!(text.contains(part), "缺少 {part}：\n{text}");
        }
    }

    #[test]
    fn a_file_ends_at_its_newest_record() {
        let time = at("2020-01-05T09:00:00Z");
        let data = load(vec![crash(time, 1, "a.exe")]);
        assert_eq!(data.end(), time);
        assert_eq!(data.coverage(Kind::Crash), Some(time));
        assert_eq!(data.coverage(Kind::Stop), None);
    }
}
