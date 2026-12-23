//! Windows 更新、商店应用和安装包装不上。

use std::collections::{HashMap, HashSet};

use super::{Incident, Kind, closing, source};
use crate::model::Event;
use crate::{codes, lang};

const CLIENT: &str = "Microsoft-Windows-WindowsUpdateClient";

pub(super) fn find(events: &[Event]) -> Vec<Incident> {
    let mut found = updates(events);
    found.extend(
        events
            .iter()
            .filter(|event| !closing(events, event))
            .filter_map(package),
    );
    found
}

/// 从记录里的更新标题认出它是什么。
pub(super) struct Title {
    pub name: String,
    /// 同一个更新的不同版本共用，用来判断后来有没有装上。
    pub key: String,
    /// 会改动系统本身，不是商店应用，也不是病毒库。
    pub system: bool,
    store: bool,
}

/// 每天更新好几次的病毒库。
const DEFINITIONS: &str = "KB2267602";

impl Title {
    fn parse(text: &str) -> Self {
        // 商店应用写成“12 位产品编号-发布者.应用名”。
        let store = text.split_once('-').filter(|(id, _)| {
            id.len() == 12
                && id
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        });
        if let Some((_, package)) = store {
            let name = package.split_once('.').map_or(package, |(_, name)| name);
            return Self {
                name: name.to_owned(),
                key: package.to_lowercase(),
                system: false,
                store: true,
            };
        }
        let number = text.match_indices("KB").find_map(|(at, _)| {
            let rest = text[at + 2..].trim_start();
            let end = rest.find(|c: char| !c.is_ascii_digit());
            let digits = &rest[..end.unwrap_or(rest.len())];
            (digits.len() >= 6).then(|| format!("KB{digits}"))
        });
        let system = number.as_deref() != Some(DEFINITIONS);
        Self {
            name: text.to_owned(),
            key: number.unwrap_or_else(|| text.to_lowercase()),
            system,
            store: false,
        }
    }
}

/// 如果这条记录说明某个更新装上了，得到它的标题。
pub(super) fn installed(event: &Event) -> Option<Title> {
    event
        .is(CLIENT, 19)
        .then(|| event.arg(0).map(Title::parse))?
}

/// 失败后系统会自己重试，所以每个更新只算一次；后来装上了就不再提。
fn updates(events: &[Event]) -> Vec<Incident> {
    let mut done: HashSet<String> = HashSet::new();
    let mut open: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Incident> = Vec::new();
    for event in events {
        if let Some(title) = installed(event) {
            done.insert(title.key);
            continue;
        }
        if !event.is(CLIENT, 20) {
            continue;
        }
        let Some(title) = event.arg(1).map(Title::parse) else {
            continue;
        };
        let code = event.arg(0).and_then(codes::result);
        let known = code.and_then(codes::update);
        if done.contains(&title.key) || known.as_ref().is_some_and(|k| k.harmless) {
            continue;
        }
        if let Some(&index) = open.get(&title.key) {
            out[index].sources.push(source(event));
            continue;
        }
        open.insert(title.key.clone(), out.len());
        out.push(failed(event, title, code, known));
    }
    for incident in &mut out {
        if incident.sources.len() > 1 {
            let count = incident.sources.len();
            let count = tf!("{count} 次", count);
            incident.facts.push((t!("失败次数"), count));
        }
    }
    out
}

fn failed(
    event: &Event,
    title: Title,
    code: Option<u32>,
    known: Option<codes::UpdateError>,
) -> Incident {
    let mut facts = Vec::new();
    if let Some(code) = code {
        facts.push((t!("错误代码"), format!("0x{code:08X}")));
        // 更新组件自己的代码不在系统的说明表里，查出来只有一句“未知错误”。
        if known.is_none() && code >> 16 == 0x8007 {
            facts.push((t!("系统的说明"), codes::system_text(code)));
        }
    }
    if title.store {
        facts.push((t!("来自"), "Microsoft Store".into()));
    }
    let name = &title.name;
    let (cause, advice) = match known {
        Some(known) => (known.meaning, known.advice),
        None => (
            t!("安装途中出错，日志只留下了代码"),
            t!("重启电脑后再检查更新；仍然失败就用错误代码搜索"),
        ),
    };
    Incident {
        note: t!("更新没装上").into(),
        what: if title.store {
            tf!("应用“{name}”的更新没有装上，之后也没有成功的记录。", name)
        } else {
            tf!("“{name}”没有装上，之后也没有成功的记录。", name)
        },
        causes: vec![cause.into()],
        advice: vec![advice.into()],
        facts,
        subject: title.name.clone(),
        title: title.name,
        ..Incident::at(Kind::Update, event)
    }
}

/// 用 MSI 安装包安装、修改或卸载软件失败。
fn package(event: &Event) -> Option<Incident> {
    if !event.provider.eq_ignore_ascii_case("MsiInstaller") || !matches!(event.id, 1033..=1036) {
        return None;
    }
    // 0 是成功，1602 是用户取消，1641 和 3010 是成功但要重启。
    let status: u32 = event.arg(3)?.parse().ok()?;
    if matches!(status, 0 | 1602 | 1641 | 3010) {
        return None;
    }
    let name = event.arg(0)?;
    let mut facts = vec![(
        t!("错误代码"),
        lang::aside(status, codes::system_text(status)),
    )];
    for (label, index) in [(t!("版本"), 1), (t!("发布者"), 4)] {
        if let Some(value) = event.arg(index).filter(|v| *v != "(NULL)") {
            facts.push((label, value.to_owned()));
        }
    }
    let (note, what) = match event.id {
        1033 => (
            t!("安装失败"),
            tf!("安装“{name}”时失败，安装程序已经撤销了改动。", name),
        ),
        1034 => (
            t!("卸载失败"),
            tf!("卸载“{name}”时失败，安装程序已经撤销了改动。", name),
        ),
        1035 => (
            t!("修改失败"),
            tf!("修改“{name}”时失败，安装程序已经撤销了改动。", name),
        ),
        _ => (
            t!("打补丁失败"),
            tf!("给“{name}”打补丁时失败，安装程序已经撤销了改动。", name),
        ),
    };
    Some(Incident {
        subject: name.to_owned(),
        title: name.to_owned(),
        note: note.into(),
        what,
        causes: vec![match status {
            1618 => t!("另一个安装正在进行").into(),
            1625 | 1643 => t!("系统策略不允许安装").into(),
            1638 => t!("已经装了这个软件的另一个版本").into(),
            _ => t!("安装程序执行到一半出错，常见于旧版本没卸干净或权限不足").into(),
        }],
        advice: vec![t!("重启后以管理员身份再装一次；仍然失败就先卸载旧版本").into()],
        facts,
        ..Incident::at(Kind::Update, event)
    })
}
