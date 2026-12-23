//! 蓝屏、突然断电和其他没有正常关机的情况。

use jiff::{SignedDuration, Timestamp, tz::TimeZone};

use super::{
    DumpWindow, Incident, KERNEL_GENERAL, Kind, SERVICES, Source, between, mins, source, span,
    update,
};
use crate::model::Event;
use crate::{codes, lang};

const KERNEL_POWER: &str = "Microsoft-Windows-Kernel-Power";
const BUGCHECK: &str = "Microsoft-Windows-WER-SystemErrorReporting";

/// 一次异常关机会留下好几条记录（41、6008、蓝屏时还有 1001），合并成一件事。
pub(super) fn find(events: &[Event], tz: &TimeZone) -> Vec<Incident> {
    let mut out: Vec<Incident> = Vec::new();
    // 41 的信息最全，先处理；后几类只在没有被合并过时才单独成立。
    for pass in 0..4 {
        for event in events {
            let hit = match pass {
                0 => event.is(KERNEL_POWER, 41),
                1 => event.is(BUGCHECK, 1001),
                2 => event.is("EventLog", 6008),
                _ => event.is(KERNEL_POWER, 86),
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
    // 反复蓝屏时，几分钟内会有好几组同样的记录，各取离得最近的那条。
    let find = |provider: &str, id: u32| {
        let same = near.iter().filter(|e| e.is(provider, id));
        same.min_by_key(|e| e.time.duration_since(event.time).abs())
    };
    let power = find(KERNEL_POWER, 41);
    let dump = find(BUGCHECK, 1001);
    let unexpected = find("EventLog", 6008);
    let heat = find(KERNEL_POWER, 86);

    // 本次开机的时刻：41 之前最近的一条系统启动记录。
    let boot = near
        .iter()
        .find(|e| e.is(KERNEL_GENERAL, 12) && e.time <= event.time)
        .map_or(event.time, |e| e.time);
    // 开机前的最后一条日志，就是系统最后还在运行的证据。6008 自带的时间来自定时心跳，会偏早。
    let cutoff = boot - SignedDuration::from_secs(2);
    let last = events.get(events.partition_point(|e| e.time >= cutoff));

    let mut facts = Vec::new();
    let clock = |t: Timestamp| lang::clock(&t.to_zoned(tz.clone()), "%-m-%d %H:%M:%S");
    if let Some(last) = last {
        facts.push((t!("最后一条日志"), clock(last.time)));
    }
    facts.push((t!("重新开机"), clock(boot)));
    if let Some(last) = last {
        facts.push((t!("中断时长"), span(boot.duration_since(last.time))));
    }

    let mut sources: Vec<Source> = [power, dump, unexpected, heat]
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
    let base = Incident {
        time,
        until: last.map(|_| boot),
        changes: changes(events, time),
        // 停机前的最后一条日志不会晚于蓝屏，重新开机不会早于它。时钟可能差一点，两头放宽。
        dump: Some(DumpWindow {
            from: last.map_or(event.time - mins(30), |l| l.time - mins(2)),
            to: boot + mins(2),
            expected: code.is_some(),
        }),
        facts,
        sources,
        ..Incident::at(Kind::Stop, event)
    };
    if let Some(code) = code {
        // 转储没写成时系统会留下一条记录，免得用户去找不存在的文件。
        let failed = find("volmgr", 161).is_some();
        return blue_screen(code, dump, failed, base);
    }
    let gap = last.map(|l| boot.duration_since(l.time));
    let base = Incident {
        subject: t!("异常关机").into(),
        title: t!("电脑没有正常关机").into(),
        note: gap.map_or_else(String::new, |g| tf!("中断 {span}", span = span(g))),
        ..base
    };
    if heat.is_some() {
        return Incident {
            subject: t!("过热关机").into(),
            title: t!("电脑因过热关机").into(),
            what: t!("温度达到了主板设定的上限，Windows 为了保护硬件把电脑关掉了。").into(),
            causes: vec![
                t!("散热器积灰、风扇不转或硅脂老化").into(),
                t!("通风不好，或长时间高负载").into(),
            ],
            advice: vec![t!("先清灰并确认风扇在转，再看看高负载时的温度").into()],
            // 温度的事和装了什么关系不大，列出来反而误导。
            changes: Vec::new(),
            ..base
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
    if held {
        Incident {
            title: t!("长按电源键强制关机").into(),
            subject: t!("强制关机").into(),
            what: t!("日志记录到电源键被长按，电脑因此被强制关闭。").into(),
            causes: vec![t!("通常是系统卡死后手动强制关机").into()],
            advice: vec![t!("如果经常卡死，留意卡死前在运行什么程序").into()],
            ..base
        }
    } else if let Some(request) = request {
        let mut base = base;
        base.sources.push(source(request));
        Incident {
            title: t!("关机过程没有完成").into(),
            what: t!("系统收到了关机或重启请求，但没有走完关机流程就停止了。").into(),
            causes: vec![
                t!("某个驱动或程序卡住了关机过程").into(),
                t!("关机时被切断了电源").into(),
            ],
            advice: vec![t!("如果反复出现，先更新主板、显卡和网卡驱动").into()],
            ..base
        }
    } else {
        // 蓝屏或死机重启通常一两分钟就回来；隔很久才开机，说明是有人重新按了电源。
        let away = gap.filter(|&g| g >= mins(30)).map(span);
        Incident {
            what: match away {
                Some(span) => tf!(
                    "系统突然停止，之前没有任何关机记录，也没有留下蓝屏代码。停止后过了 {span}才重新开机，不是自动重启。日志只能证明没有正常关机，看不出具体原因。",
                    span
                ),
                None => t!(
                    "系统突然停止，之前没有任何关机记录，也没有留下蓝屏代码。日志只能证明没有正常关机，看不出具体原因。"
                )
                .into(),
            },
            causes: vec![
                t!("停电、关掉插排或拔了电源").into(),
                t!("长按电源键或按了重启键").into(),
                t!("系统彻底卡死，来不及写日志").into(),
                t!("电源或主板供电不稳").into(),
            ],
            advice: vec![
                t!("先回想当时有没有断电或手动断开电源").into(),
                t!("如果没有，且总在高负载时发生，再检查电源和温度").into(),
            ],
            ..base
        }
    }
}

fn blue_screen(code: u64, dump: Option<&Event>, failed: bool, base: Incident) -> Incident {
    let known = codes::bugcheck(code);
    let hex = format!("0x{code:08X}");
    let mut facts = base.facts;
    facts.insert(0, (t!("蓝屏代码"), codes::bugcheck_label(code)));
    let path = dump.and_then(|e| e.arg(1)).filter(|_| !failed);
    if let Some(path) = path {
        facts.push((t!("转储文件"), path.to_owned()));
    } else if failed {
        facts.push((t!("转储文件"), t!("写入时出错，没有留下").into()));
    }
    Incident {
        subject: tf!("蓝屏 {hex}", hex),
        title: t!("电脑蓝屏").into(),
        note: known.map_or(hex, |(name, _)| name.to_owned()),
        what: t!("Windows 遇到无法恢复的错误，蓝屏后重新启动。").into(),
        causes: known
            .map(|(_, cause)| vec![tf!("这个代码常见于：{cause}", cause)])
            .unwrap_or_default(),
        advice: vec![
            t!("回想蓝屏前是否新装了驱动、软件或硬件").into(),
            t!("更新或回退相关驱动；反复蓝屏时检查内存和硬盘").into(),
        ],
        facts,
        dump: base.dump.filter(|_| !failed),
        ..base
    }
}

/// 停机前三天内装过的东西，从新到旧。
fn changes(events: &[Event], stopped: Timestamp) -> Vec<(Timestamp, String)> {
    const SHOWN: usize = 8;
    let recent = between(events, stopped - SignedDuration::from_hours(72), stopped);
    let before = &events[events.partition_point(|e| e.time >= stopped)..];
    // 有些软件每次运行都重新注册一遍自己的驱动，那不是新装的。
    let old_driver = |event: &Event| {
        event.is(SERVICES, 7045)
            && before
                .iter()
                .any(|e| e.time < event.time && e.is(SERVICES, 7045) && e.arg(0) == event.arg(0))
    };
    let mut out: Vec<(Timestamp, String)> = Vec::new();
    for event in recent {
        let Some(text) = change(event).filter(|_| !old_driver(event)) else {
            continue;
        };
        if out.iter().all(|(_, known)| *known != text) {
            out.push((event.time, text));
        }
        if out.len() == SHOWN {
            break;
        }
    }
    out
}

fn change(event: &Event) -> Option<String> {
    if let Some(title) = update::installed(event) {
        // 商店应用和每天几次的病毒库更新碰不到内核，列出来只会淹没有用的。
        return title
            .system
            .then(|| tf!("装上了 Windows 更新：{name}", name = title.name));
    }
    if event.is(SERVICES, 7045) {
        // 路径以 .sys 结尾的是驱动；服务类型的文字随系统语言变化，不能用。
        let path = event.arg(1)?.trim_matches('"').to_ascii_lowercase();
        return path
            .ends_with(".sys")
            .then(|| event.arg(0).map(|name| tf!("新增了驱动：{name}", name)))?;
    }
    if event.is("Microsoft-Windows-UserPnp", 20001) {
        let name = event.arg(9).or_else(|| event.arg(0))?;
        return Some(tf!("安装了设备驱动：{name}", name));
    }
    if event.is("MsiInstaller", 1033) && event.arg(3) == Some("0") {
        let version = event.arg(1).unwrap_or_default();
        let name = format!("{} {version}", event.arg(0)?);
        return Some(tf!("安装了软件：{name}", name));
    }
    None
}
