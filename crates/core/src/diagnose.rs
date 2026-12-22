//! 从原始事件里找出用户关心的问题，并用平实的话解释。
//!
//! 原则：日志没有记录的事不下结论。能确定的写进 `what`，推测的写进 `causes`。

use jiff::{SignedDuration, Timestamp, civil::Date, tz::TimeZone};

use crate::codes;
use crate::model::{Channel, Event, contains};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Stop,
    Crash,
    Hang,
    Service,
    Hardware,
}

impl Kind {
    pub const ALL: [Self; 5] = [
        Self::Stop,
        Self::Crash,
        Self::Hang,
        Self::Service,
        Self::Hardware,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Stop => "蓝屏与异常关机",
            Self::Crash => "程序崩溃",
            Self::Hang => "程序无响应",
            Self::Service => "服务故障",
            Self::Hardware => "磁盘与硬件",
        }
    }
}

/// 指向一条原始记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Source {
    pub channel: Channel,
    pub record: u64,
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
    /// 依据的原始记录，最重要的在前。
    pub sources: Vec<Source>,
}

impl Incident {
    /// `needle` 必须已转为小写。
    pub fn matches(&self, needle: &str) -> bool {
        contains(&self.title, needle)
            || contains(&self.note, needle)
            || contains(self.kind.label(), needle)
            || self.facts.iter().any(|(_, v)| contains(v, needle))
    }
}

/// 找出全部问题，从新到旧。`events` 须按时间从新到旧排列。
pub fn diagnose(events: &[Event], tz: &TimeZone) -> Vec<Incident> {
    let mut found = stops(events, tz);
    found.extend(crashes(events));
    found.extend(events.iter().filter_map(hang));
    found.extend(events.iter().filter_map(service));
    found.extend(events.iter().filter_map(hardware));
    found.sort_by_key(|i| std::cmp::Reverse(i.time));
    found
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

const KERNEL_POWER: &str = "Microsoft-Windows-Kernel-Power";
const KERNEL_GENERAL: &str = "Microsoft-Windows-Kernel-General";
const BUGCHECK: &str = "Microsoft-Windows-WER-SystemErrorReporting";

fn mins(n: i64) -> SignedDuration {
    SignedDuration::from_mins(n)
}

/// 一次异常关机会留下好几条记录（41、6008、蓝屏时还有 1001），合并成一件事。
fn stops(events: &[Event], tz: &TimeZone) -> Vec<Incident> {
    let mut out: Vec<Incident> = Vec::new();
    // 41 的信息最全，先处理；后两类只在没有被合并过时才单独成立。
    for pass in 0..3 {
        for event in events {
            let hit = match pass {
                0 => event.is(KERNEL_POWER, 41),
                1 => event.is(BUGCHECK, 1001),
                _ => event.is("EventLog", 6008),
            };
            let known = out.iter().any(|i| i.sources.contains(&source(event)));
            if hit && !known {
                out.push(stop(events, event, tz));
            }
        }
    }
    out
}

fn stop(events: &[Event], event: &Event, tz: &TimeZone) -> Incident {
    let near = between(events, event.time - mins(10), event.time + mins(10));
    let find = |provider: &str, id: u32| near.iter().find(|e| e.is(provider, id));
    let power = find(KERNEL_POWER, 41);
    let dump = find(BUGCHECK, 1001);
    let unexpected = find("EventLog", 6008);

    // 本次开机的时刻：41 之前最近的一条系统启动记录。
    let boot = near
        .iter()
        .find(|e| e.is(KERNEL_GENERAL, 12) && e.time <= event.time)
        .map_or(event.time, |e| e.time);
    // 开机前的最后一条日志，就是系统最后还在运行的证据。6008 自带的时间来自定时心跳，会偏早。
    let cutoff = boot - SignedDuration::from_secs(2);
    let last = events.get(events.partition_point(|e| e.time >= cutoff));

    let mut facts = Vec::new();
    let clock = |t: Timestamp| {
        t.to_zoned(tz.clone())
            .strftime("%m-%d %H:%M:%S")
            .to_string()
    };
    if let Some(last) = last {
        facts.push(("最后一条日志", clock(last.time)));
    }
    facts.push(("重新开机", clock(boot)));
    if let Some(last) = last {
        facts.push(("中断时长", span(boot.duration_since(last.time))));
    }

    let mut sources: Vec<Source> = [power, dump, unexpected]
        .into_iter()
        .flatten()
        .map(source)
        .collect();
    if !sources.contains(&source(event)) {
        sources.push(source(event));
    }

    let code = power
        .and_then(|e| e.arg(0))
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&c| c != 0)
        .or_else(|| {
            dump.and_then(|e| e.arg(0))
                .and_then(|s| codes::hex(s.split_whitespace().next()?))
        });
    let time = last.map_or(event.time, |l| l.time);
    let until = last.map(|_| boot);
    if let Some(code) = code {
        return Incident {
            time,
            until,
            ..blue_screen(event, code, dump, facts, sources)
        };
    }

    let held =
        power.is_some_and(|e| e.arg(6).is_some_and(|v| v != "0") || e.arg(15) == Some("true"));
    // 停机前不久有人要求关机，说明是关机过程没走完，而不是突然断电。
    let request = last.and_then(|last| {
        between(events, last.time - mins(15), last.time)
            .iter()
            .find(|e| e.is("User32", 1074))
    });
    let base = Incident {
        kind: Kind::Stop,
        time,
        until,
        subject: "异常关机".into(),
        title: "电脑没有正常关机".into(),
        note: last.map_or_else(String::new, |l| {
            format!("中断 {}", span(boot.duration_since(l.time)))
        }),
        what: String::new(),
        causes: Vec::new(),
        advice: Vec::new(),
        facts,
        sources,
    };
    if held {
        Incident {
            title: "长按电源键强制关机".into(),
            subject: "强制关机".into(),
            what: "日志记录到电源键被长按，电脑因此被强制关闭。".into(),
            causes: vec!["通常是系统卡死后手动强制关机".into()],
            advice: vec!["如果经常卡死，留意卡死前在运行什么程序".into()],
            ..base
        }
    } else if let Some(request) = request {
        let mut base = base;
        base.sources.push(source(request));
        Incident {
            title: "关机过程没有完成".into(),
            what: "系统收到了关机或重启请求，但没有走完关机流程就停止了。".into(),
            causes: vec![
                "某个驱动或程序卡住了关机过程".into(),
                "关机时被切断了电源".into(),
            ],
            advice: vec!["如果反复出现，先更新主板、显卡和网卡驱动".into()],
            ..base
        }
    } else {
        // 蓝屏或死机重启通常一两分钟就回来；隔很久才开机，说明是有人重新按了电源。
        let gap = last.map(|l| boot.duration_since(l.time));
        let away = gap
            .filter(|&g| g >= mins(30))
            .map_or_else(String::new, |g| {
                format!("停止后过了 {}才重新开机，不是自动重启。", span(g))
            });
        Incident {
            what: format!(
                "系统突然停止，之前没有任何关机记录，也没有留下蓝屏代码。{away}\
                 日志只能证明没有正常关机，看不出具体原因。"
            ),
            causes: vec![
                "停电、关掉插排或拔了电源".into(),
                "长按电源键或按了重启键".into(),
                "系统彻底卡死，来不及写日志".into(),
                "电源或主板供电不稳".into(),
            ],
            advice: vec![
                "先回想当时有没有断电或手动断开电源".into(),
                "如果没有，且总在高负载时发生，再检查电源和温度".into(),
            ],
            ..base
        }
    }
}

fn blue_screen(
    event: &Event,
    code: u64,
    dump: Option<&Event>,
    mut facts: Vec<(&'static str, String)>,
    sources: Vec<Source>,
) -> Incident {
    let known = codes::bugcheck(code);
    let hex = format!("0x{code:08X}");
    let name = known.map(|(name, _)| name);
    facts.insert(
        0,
        (
            "蓝屏代码",
            name.map_or_else(|| hex.clone(), |n| format!("{hex} {n}")),
        ),
    );
    if let Some(path) = dump.and_then(|e| e.arg(1)) {
        facts.push(("转储文件", path.to_owned()));
    }
    Incident {
        kind: Kind::Stop,
        time: event.time,
        until: None,
        subject: format!("蓝屏 {hex}"),
        title: "电脑蓝屏".into(),
        note: name.map_or(hex, str::to_owned),
        what: "Windows 遇到无法恢复的错误，蓝屏后重新启动。".into(),
        causes: known
            .map(|(_, cause)| vec![format!("这个代码常见于：{cause}")])
            .unwrap_or_default(),
        advice: vec![
            "回想蓝屏前是否新装了驱动、软件或硬件".into(),
            "更新或回退相关驱动；反复蓝屏时检查内存和硬盘".into(),
        ],
        facts,
        sources,
    }
}

fn crashes(events: &[Event]) -> Vec<Incident> {
    let mut out: Vec<Incident> = events.iter().filter_map(native_crash).collect();
    let native = out.len();
    // .NET 程序崩溃时会同时写两条，把异常详情并入对应的那一条。
    // 一条只能配一次：短时间内连续崩溃几次，就该算几次。
    let mut paired = vec![false; native];
    for event in events.iter().filter(|e| e.is(".NET Runtime", 1026)) {
        let Some(crash) = DotNet::parse(event) else {
            continue;
        };
        let gap = |i: &Incident| i.time.duration_since(event.time).abs();
        let twin = (0..native)
            .filter(|&n| !paired[n] && out[n].subject.eq_ignore_ascii_case(crash.app))
            .filter(|&n| gap(&out[n]) <= SignedDuration::from_secs(60))
            .min_by_key(|&n| gap(&out[n]));
        if let Some(n) = twin {
            paired[n] = true;
            let twin = &mut out[n];
            twin.sources.push(source(event));
            if let Some(info) = crash.exception {
                twin.facts.insert(0, (".NET 异常", info.to_owned()));
                twin.note = short_exception(info).to_owned();
            }
        } else {
            out.push(crash.incident(event));
        }
    }
    out
}

struct DotNet<'a> {
    app: &'a str,
    exception: Option<&'a str>,
}

impl<'a> DotNet<'a> {
    /// 说明文字随系统语言变化，但“标签: 值”的结构不变，因此只看位置和冒号。
    fn parse(event: &'a Event) -> Option<Self> {
        let text = event.arg(0)?;
        let value = |line: &'a str| line.split_once([':', '：']).map(|(_, v)| v.trim());
        let app = text.lines().next().and_then(value)?;
        if app.is_empty() {
            return None;
        }
        let exception = text.lines().skip(1).filter_map(value).find(|v| {
            v.split([':', ' '])
                .next()
                .is_some_and(|t| t.ends_with("Exception"))
        });
        Some(Self { app, exception })
    }

    fn incident(&self, event: &Event) -> Incident {
        let mut facts = Vec::new();
        if let Some(info) = self.exception {
            facts.push((".NET 异常", info.to_owned()));
        }
        Incident {
            kind: Kind::Crash,
            time: event.time,
            until: None,
            subject: self.app.to_owned(),
            title: self.app.to_owned(),
            note: self
                .exception
                .map_or(".NET 未处理异常", short_exception)
                .to_owned(),
            what: format!("{} 因未处理的 .NET 异常而退出。", self.app),
            causes: vec!["程序自身的缺陷，或它依赖的文件、配置有问题".into()],
            advice: vec!["更新程序；如果是你自己开发的，原始记录里有调用栈".into()],
            facts,
            sources: vec![source(event)],
        }
    }
}

/// `System.UriFormatException: Invalid…` 只留 `UriFormatException`。
fn short_exception(info: &str) -> &str {
    let name = info.split([':', ' ']).next().unwrap_or(info);
    name.rsplit('.').next().unwrap_or(name)
}

fn native_crash(event: &Event) -> Option<Incident> {
    if !event.is("Application Error", 1000) {
        return None;
    }
    let app = event.arg(0)?.to_owned();
    let named = |index| {
        event
            .arg(index)
            .filter(|m| !m.eq_ignore_ascii_case("unknown"))
    };
    let module = named(3);
    let code = event.arg(6).and_then(codes::hex).map(|c| c as u32);
    let meaning = code.and_then(codes::exception);

    let mut facts = Vec::new();
    if let Some(code) = code {
        let hex = format!("0x{code:08X}");
        facts.push((
            "异常代码",
            meaning.map_or_else(|| hex.clone(), |m| format!("{hex}（{m}）")),
        ));
    }
    if let Some(module) = module {
        facts.push(("出错模块", module.to_owned()));
    }
    for (label, index) in [("程序版本", 1), ("程序路径", 10), ("模块路径", 11)] {
        if let Some(value) = named(index) {
            facts.push((label, value.to_owned()));
        }
    }

    let (cause, advice) = blame(&app, module);
    Some(Incident {
        kind: Kind::Crash,
        time: event.time,
        until: None,
        what: format!(
            "{app} 意外退出{}。",
            meaning.map_or_else(String::new, |m| format!("，原因是{m}"))
        ),
        note: match (module, meaning) {
            (Some(module), _) => format!("出错模块 {module}"),
            (None, Some(meaning)) => meaning.to_owned(),
            (None, None) => String::new(),
        },
        title: app.clone(),
        subject: app,
        causes: vec![cause],
        advice: vec![advice],
        facts,
        sources: vec![source(event)],
    })
}

/// 出错模块只说明崩在哪里，不等于谁有错，所以措辞留有余地。
fn blame(app: &str, module: Option<&str>) -> (String, String) {
    let Some(module) = module else {
        return (
            "日志没有记下崩溃发生在哪个模块".into(),
            "更新或重装这个程序".into(),
        );
    };
    let lower = module.to_ascii_lowercase();
    let starts = |list: &[&str]| list.iter().any(|p| lower.starts_with(p));
    if lower == app.to_ascii_lowercase() {
        (
            "崩溃发生在程序自己的代码里，多半是程序缺陷".into(),
            "更新或重装这个程序".into(),
        )
    } else if starts(&[
        "nvwgf2", "nvoglv", "nvd3d", "nvlddm", "atidx", "amdx", "amdvlk", "igd", "igc",
    ]) {
        (
            format!("崩溃发生在显卡驱动 {module} 里"),
            "更新显卡驱动；如果最近刚更新过，试试回退到上一版".into(),
        )
    } else if starts(&[
        "ntdll",
        "kernelbase",
        "kernel32",
        "ucrtbase",
        "combase",
        "rpcrt4",
        "msvc",
        "vcruntime",
        "clr",
        "coreclr",
        "mscor",
    ]) {
        (
            format!(
                "崩溃发生在公共系统组件 {module} 里，但通常是程序自身或它的插件用错了，不代表 Windows 坏了"
            ),
            "更新这个程序，并停用它的插件再试".into(),
        )
    } else {
        (
            format!("崩溃发生在 {module} 里，它可能是程序的组件，也可能是注入进来的其他软件"),
            "更新程序和这个模块所属的软件".into(),
        )
    }
}

fn hang(event: &Event) -> Option<Incident> {
    if !event.is("Application Hang", 1002) {
        return None;
    }
    let app = event.arg(0)?.to_owned();
    let mut facts = Vec::new();
    for (label, index) in [("程序版本", 1), ("程序路径", 5)] {
        if let Some(value) = event.arg(index) {
            facts.push((label, value.to_owned()));
        }
    }
    Some(Incident {
        kind: Kind::Hang,
        time: event.time,
        until: None,
        what: format!("{app} 的窗口停止响应，随后被关闭。"),
        note: "停止响应后被关闭".into(),
        title: app.clone(),
        subject: app,
        causes: vec![
            "程序正在等待磁盘、网络或其他程序".into(),
            "程序内部死锁或计算量过大".into(),
        ],
        advice: vec!["偶尔一次可以忽略；反复出现时更新程序，并看看当时磁盘是否繁忙".into()],
        facts,
        sources: vec![source(event)],
    })
}

fn service(event: &Event) -> Option<Incident> {
    if !event
        .provider
        .eq_ignore_ascii_case("Service Control Manager")
    {
        return None;
    }
    let name = event.arg(0)?.to_owned();
    let mut facts = Vec::new();
    let (note, what) = match event.id {
        7031 | 7034 => {
            if let Some(count) = event.arg(1) {
                facts.push(("本次开机累计", format!("{count} 次")));
            }
            ("意外终止", format!("服务“{name}”意外终止。"))
        }
        // 7024 的代码由服务自己定义，不能当作系统错误码解释。
        7000 | 7023 => {
            if let Some((code, text)) = event.arg(1).and_then(codes::win32) {
                facts.push(("错误代码", format!("{code}（{text}）")));
            }
            if event.id == 7000 {
                ("启动失败", format!("服务“{name}”没能启动。"))
            } else {
                ("出错停止", format!("服务“{name}”出错后停止。"))
            }
        }
        7024 => {
            if let Some(code) = event.arg(1) {
                facts.push(("服务自定义代码", code.trim_start_matches('%').to_owned()));
            }
            ("出错停止", format!("服务“{name}”出错后停止。"))
        }
        _ => return None,
    };
    Some(Incident {
        kind: Kind::Service,
        time: event.time,
        until: None,
        subject: name.clone(),
        title: name,
        note: note.into(),
        what,
        causes: vec!["服务所属的软件有缺陷，或它依赖的组件不可用".into()],
        advice: vec!["如果相关软件工作正常，可以忽略；否则更新或重装那个软件".into()],
        facts,
        sources: vec![source(event)],
    })
}

fn hardware(event: &Event) -> Option<Incident> {
    let provider = event.provider.to_ascii_lowercase();
    let (subject, title, what, cause, advice) = match (provider.as_str(), event.id) {
        ("disk", 7) => (
            "磁盘坏块",
            "磁盘有坏块",
            "读写磁盘时遇到了坏块。",
            "硬盘老化或损坏",
            "尽快备份重要数据，再检查硬盘健康状态",
        ),
        ("disk", 11) => (
            "磁盘控制器",
            "磁盘控制器出错",
            "磁盘控制器报告了错误。",
            "数据线、接口或硬盘有问题",
            "重新插好或更换数据线；仍然出现就先备份数据",
        ),
        ("disk", 51 | 153) => (
            "磁盘读写",
            "磁盘读写出现异常",
            "磁盘的一次读写没有顺利完成，系统进行了重试。",
            "硬盘、数据线或 USB 连接不稳定",
            "确认是哪块硬盘；如果不是移动硬盘，先备份再检查健康状态",
        ),
        ("storahci" | "stornvme" | "iastora" | "iastorvd", 129) => (
            "存储重置",
            "硬盘没有及时响应",
            "硬盘长时间没有响应，系统重置了它的连接。这会让电脑短暂卡住。",
            "硬盘固件、存储驱动、数据线或节能设置有问题",
            "更新硬盘固件和主板驱动；反复出现时先备份数据",
        ),
        ("ntfs" | "microsoft-windows-ntfs", 55) => (
            "文件系统",
            "文件系统有损坏",
            "Windows 发现磁盘上的文件系统结构有损坏。",
            "异常断电，或硬盘出现故障",
            "先备份，再对该磁盘运行错误检查",
        ),
        ("microsoft-windows-whea-logger", 17 | 19 | 47) => (
            "已纠正的硬件错误",
            "硬件错误（已自动纠正）",
            "处理器、内存或 PCIe 设备报告了一个错误，硬件已自动纠正。",
            "超频、供电或某个设备接触不良",
            "偶尔出现可以忽略；大量出现时先取消超频，再更新主板 BIOS",
        ),
        ("microsoft-windows-whea-logger", 1 | 18 | 20 | 46) => (
            "严重硬件错误",
            "严重硬件错误",
            "处理器、内存或 PCIe 设备报告了无法纠正的错误。",
            "超频不稳定、温度过高，或硬件有故障",
            "先取消超频并检查温度；仍然出现就逐一排查内存和处理器",
        ),
        ("display", 4101) => (
            "显卡驱动",
            "显卡驱动停止响应",
            "显卡驱动一度没有响应，系统已将它恢复。当时屏幕可能黑了一下。",
            "显卡驱动有缺陷、超频或显卡过热",
            "更新显卡驱动，取消显卡超频",
        ),
        _ => return None,
    };
    Some(Incident {
        kind: Kind::Hardware,
        time: event.time,
        until: None,
        subject: subject.into(),
        title: title.into(),
        note: event.arg(0).unwrap_or_default().to_owned(),
        what: what.into(),
        causes: vec![cause.into()],
        advice: vec![advice.into()],
        facts: vec![("来源", format!("{} {}", event.provider, event.id))],
        sources: vec![source(event)],
    })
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
        (0, 0, 0) => format!("{s} 秒"),
        (0, 0, _) => format!("{m} 分 {s} 秒"),
        (0, _, _) => format!("{h} 小时 {m} 分"),
        _ => format!("{d} 天 {h} 小时"),
    }
}
