//! 从原始事件里找出用户关心的问题，并用平实的话解释。
//!
//! 原则：日志没有记录的事不下结论。能确定的写进 `what`，推测的写进 `causes`。

use std::collections::HashMap;

use jiff::{SignedDuration, Timestamp, civil::Date, tz::TimeZone};

use crate::model::{Channel, Event, contains};

mod change;
mod hardware;
mod program;
mod remark;
mod service;
mod stop;
mod update;

pub use change::{Change, changes, installs};
pub use remark::{Remark, remark};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Stop,
    Crash,
    Hang,
    Service,
    Hardware,
    Update,
}

impl Kind {
    pub const COUNT: usize = 6;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Stop,
        Self::Crash,
        Self::Hang,
        Self::Service,
        Self::Hardware,
        Self::Update,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Stop => t!("蓝屏与异常关机"),
            Self::Crash => t!("程序崩溃"),
            Self::Hang => t!("程序无响应"),
            Self::Service => t!("服务故障"),
            Self::Hardware => t!("磁盘与硬件"),
            Self::Update => t!("更新与安装"),
        }
    }
}

/// 指向一条原始记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Source {
    pub channel: Channel,
    pub record: u64,
}

/// 内核出错的时刻落在这段时间里，对应的转储文件按它来找。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DumpWindow {
    pub from: Timestamp,
    pub to: Timestamp,
    /// 日志证明内核确实出过错，应该有转储。否则只是值得看一眼。
    pub expected: bool,
}

#[derive(Clone, Debug)]
pub struct Incident {
    pub kind: Kind,
    /// 问题发生的时刻。异常关机时是停止前的最后一条日志。
    pub time: Timestamp,
    /// 异常关机后重新开机的时刻。
    pub until: Option<Timestamp>,
    /// 出问题的对象，例如程序名。同一天内相同对象的问题会合并成一行。
    pub subject: String,
    pub title: String,
    /// 列表里标题后面的短说明。
    pub note: String,
    pub what: String,
    pub causes: Vec<String>,
    pub advice: Vec<String>,
    pub facts: Vec<(&'static str, String)>,
    /// 同样的问题在日志里第一次出现的时刻。None 表示就是这一次，或者说不准。
    pub first: Option<Timestamp>,
    /// 之前三天装过的更新、驱动和软件，从新到旧。只是时间上接近，不等于原因。
    /// 异常关机从这一次往前看，其他问题从第一次出现时往前看。
    pub changes: Vec<Change>,
    /// 值得去看第一次出现之前装过什么。
    traced: bool,
    /// 去哪段时间里找转储文件。None 表示不会有转储。
    pub dump: Option<DumpWindow>,
    /// 依据的原始记录，最重要的在前。
    pub sources: Vec<Source>,
}

impl Incident {
    /// 只填好时刻和来源，其余留空。
    fn at(kind: Kind, event: &Event) -> Self {
        Self {
            kind,
            time: event.time,
            until: None,
            subject: String::new(),
            title: String::new(),
            note: String::new(),
            what: String::new(),
            causes: Vec::new(),
            advice: Vec::new(),
            facts: Vec::new(),
            first: None,
            changes: Vec::new(),
            traced: matches!(kind, Kind::Crash | Kind::Hang | Kind::Service),
            dump: None,
            sources: vec![source(event)],
        }
    }

    /// `needle` 必须已转为小写。
    pub fn matches(&self, needle: &str) -> bool {
        contains(&self.title, needle)
            || contains(&self.subject, needle)
            || contains(&self.note, needle)
            || contains(self.kind.label(), needle)
            || self.facts.iter().any(|(_, v)| contains(v, needle))
    }
}

/// 找出全部问题，从新到旧。`events` 须按时间从新到旧排列。
pub fn diagnose(events: &[Event], tz: &TimeZone) -> Vec<Incident> {
    let changes = changes(events);
    let mut found = stop::find(events, &changes, tz);
    found.extend(program::find(events));
    found.extend(service::find(events));
    found.extend(hardware::find(events));
    found.extend(update::find(events));
    found.sort_by_key(|i| std::cmp::Reverse(i.time));
    trace(&mut found, events, &changes);
    found
}

/// 找出每个问题第一次出现的时刻，以及那之前装过什么。
fn trace(found: &mut [Incident], events: &[Event], changes: &[Change]) {
    let key = |i: &Incident| (i.kind, i.subject.to_lowercase());
    let mut first: HashMap<(Kind, String), Timestamp> = HashMap::new();
    for incident in found.iter().rev().filter(|i| i.traced) {
        first.entry(key(incident)).or_insert(incident.time);
    }
    let mut oldest: HashMap<Channel, Timestamp> = HashMap::new();
    for event in events.iter().rev() {
        oldest.entry(event.channel).or_insert(event.time);
    }
    for incident in found.iter_mut().filter(|i| i.traced) {
        let time = first[&key(incident)];
        let start = oldest[&incident.sources[0].channel];
        // 日志刚开始不久就有的问题，更早的已经被覆盖，不能说是第一次。
        if time.duration_since(start) >= change::RECENT {
            incident.first = Some(time).filter(|&t| t != incident.time);
            incident.changes = change::before(changes, time);
        }
    }
}

fn source(event: &Event) -> Source {
    Source {
        channel: event.channel,
        record: event.record,
    }
}

/// `events` 中时间落在 [from, to] 内的一段。要求从新到旧排列。
pub fn between(events: &[Event], from: Timestamp, to: Timestamp) -> &[Event] {
    let start = events.partition_point(|e| e.time > to);
    let end = events.partition_point(|e| e.time >= from);
    &events[start..end.max(start)]
}

const SERVICES: &str = "Service Control Manager";
const KERNEL_GENERAL: &str = "Microsoft-Windows-Kernel-General";

fn mins(n: i64) -> SignedDuration {
    SignedDuration::from_mins(n)
}

/// `event` 之后半分钟内系统就正常关机了。关机时各个组件陆续停下，
/// 先停的会让还没停的报错，开机后一切正常，不算故障。
fn closing(events: &[Event], event: &Event) -> bool {
    between(
        events,
        event.time,
        event.time + SignedDuration::from_secs(30),
    )
    .iter()
    .any(|e| e.is("EventLog", 6006) || e.is(KERNEL_GENERAL, 13))
}

/// 同一个问题往往在短时间内连着写下好几条，并成一次，时间取最早的一条。
/// `found` 从新到旧；相邻两条的间隔不超过 `gap` 就算同一次。
fn merge_bursts(found: Vec<Incident>, gap: SignedDuration) -> Vec<Incident> {
    let mut out: Vec<Incident> = Vec::new();
    // 每个对象最近一次的下标，以及它最后一条记录的时刻。
    let mut open: HashMap<String, (usize, Timestamp)> = HashMap::new();
    for incident in found.into_iter().rev() {
        let time = incident.time;
        let slot = open.entry(incident.subject.to_lowercase());
        let slot = slot.or_insert((usize::MAX, time));
        if let Some(known) = out.get_mut(slot.0)
            && time.duration_since(slot.1) <= gap
        {
            for (label, value) in incident.facts {
                if known.facts.iter().all(|(l, _)| *l != label) {
                    known.facts.push((label, value));
                }
            }
            known.sources.extend(incident.sources);
        } else {
            slot.0 = out.len();
            out.push(incident);
        }
        slot.1 = time;
    }
    out
}

/// 时间线上的一行：同一天里同一对象的同类问题。
#[derive(Clone, Debug)]
pub struct Group {
    pub kind: Kind,
    /// 在传入切片中的下标，从新到旧，至少一个。
    pub members: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Day {
    pub date: Date,
    pub groups: Vec<Group>,
}

/// 把 `picked`（`incidents` 的下标，从新到旧）按天分组。
pub fn by_day(incidents: &[Incident], picked: &[usize], tz: &TimeZone) -> Vec<Day> {
    let mut days: Vec<Day> = Vec::new();
    for &index in picked {
        let incident = &incidents[index];
        let date = incident.time.to_zoned(tz.clone()).date();
        if days.last().is_none_or(|d| d.date != date) {
            days.push(Day {
                date,
                groups: Vec::new(),
            });
        }
        let groups = &mut days.last_mut().expect("刚刚放入").groups;
        let same = groups.iter_mut().find(|g| {
            let first = &incidents[g.members[0]];
            g.kind == incident.kind && first.subject.eq_ignore_ascii_case(&incident.subject)
        });
        match same {
            Some(group) => group.members.push(index),
            None => groups.push(Group {
                kind: incident.kind,
                members: vec![index],
            }),
        }
    }
    days
}

/// 把时长写成“15 小时 36 分”这样最多两级的形式。
pub fn span(duration: SignedDuration) -> String {
    let secs = duration.as_secs().max(0);
    let (d, h, m, s) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    match (d, h, m) {
        (0, 0, 0) => tf!("{s} 秒", s),
        (0, 0, _) => tf!("{m} 分 {s} 秒", m, s),
        (0, _, _) => tf!("{h} 小时 {m} 分", h, m),
        _ => tf!("{d} 天 {h} 小时", d, h),
    }
}
