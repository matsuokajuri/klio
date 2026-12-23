//! 程序崩溃和无响应。

use jiff::SignedDuration;

use super::{Incident, Kind, source};
use crate::model::Event;
use crate::{codes, lang};

pub(super) fn find(events: &[Event]) -> Vec<Incident> {
    let mut found = crashes(events);
    found.extend(events.iter().filter_map(hang));
    found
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
                twin.facts.insert(0, (t!(".NET 异常"), info.to_owned()));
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
            facts.push((t!(".NET 异常"), info.to_owned()));
        }
        Incident {
            subject: self.app.to_owned(),
            title: self.app.to_owned(),
            note: self
                .exception
                .map_or(t!(".NET 未处理异常"), short_exception)
                .to_owned(),
            what: tf!("{app} 因未处理的 .NET 异常而退出。", app = self.app),
            causes: vec![t!("程序自身的缺陷，或它依赖的文件、配置有问题").into()],
            advice: vec![t!("更新程序；如果是你自己开发的，原始记录里有调用栈").into()],
            facts,
            ..Incident::at(Kind::Crash, event)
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
            t!("异常代码"),
            meaning.map_or_else(|| hex.clone(), |m| lang::aside(&hex, m)),
        ));
    }
    if let Some(module) = module {
        facts.push((t!("出错模块"), module.to_owned()));
    }
    for (label, index) in [
        (t!("程序版本"), 1),
        (t!("程序路径"), 10),
        (t!("模块路径"), 11),
    ] {
        if let Some(value) = named(index) {
            facts.push((label, value.to_owned()));
        }
    }

    let (cause, advice) = blame(&app, module);
    Some(Incident {
        what: match meaning {
            Some(reason) => tf!("{app} 意外退出，原因是{reason}。", app, reason),
            None => tf!("{app} 意外退出。", app),
        },
        note: match (module, meaning) {
            (Some(module), _) => tf!("出错模块 {module}", module),
            (None, Some(meaning)) => meaning.to_owned(),
            (None, None) => String::new(),
        },
        title: app.clone(),
        subject: app,
        causes: vec![cause],
        advice: vec![advice],
        facts,
        ..Incident::at(Kind::Crash, event)
    })
}

/// 出错模块只说明崩在哪里，不等于谁有错，所以措辞留有余地。
fn blame(app: &str, module: Option<&str>) -> (String, String) {
    let Some(module) = module else {
        return (
            t!("日志没有记下崩溃发生在哪个模块").into(),
            t!("更新或重装这个程序").into(),
        );
    };
    let lower = module.to_ascii_lowercase();
    let starts = |list: &[&str]| list.iter().any(|p| lower.starts_with(p));
    if lower == app.to_ascii_lowercase() {
        (
            t!("崩溃发生在程序自己的代码里，多半是程序缺陷").into(),
            t!("更新或重装这个程序").into(),
        )
    } else if starts(&[
        "nvwgf2", "nvoglv", "nvd3d", "nvlddm", "atidx", "amdx", "amdvlk", "igd", "igc",
    ]) {
        (
            tf!("崩溃发生在显卡驱动 {module} 里", module),
            t!("更新显卡驱动；如果最近刚更新过，试试回退到上一版").into(),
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
            tf!(
                "崩溃发生在公共系统组件 {module} 里，但通常是程序自身或它的插件用错了，不代表 Windows 坏了",
                module
            ),
            t!("更新这个程序，并停用它的插件再试").into(),
        )
    } else {
        (
            tf!(
                "崩溃发生在 {module} 里，它可能是程序的组件，也可能是注入进来的其他软件",
                module
            ),
            t!("更新程序和这个模块所属的软件").into(),
        )
    }
}

fn hang(event: &Event) -> Option<Incident> {
    if !event.is("Application Hang", 1002) {
        return None;
    }
    let app = event.arg(0)?.to_owned();
    let mut facts = Vec::new();
    for (label, index) in [(t!("程序版本"), 1), (t!("程序路径"), 5)] {
        if let Some(value) = event.arg(index) {
            facts.push((label, value.to_owned()));
        }
    }
    Some(Incident {
        what: tf!("{app} 的窗口停止响应，随后被关闭。", app),
        note: t!("停止响应后被关闭").into(),
        title: app.clone(),
        subject: app,
        causes: vec![
            t!("程序正在等待磁盘、网络或其他程序").into(),
            t!("程序内部死锁或计算量过大").into(),
        ],
        advice: vec![t!("偶尔一次可以忽略；反复出现时更新程序，并看看当时磁盘是否繁忙").into()],
        facts,
        ..Incident::at(Kind::Hang, event)
    })
}
