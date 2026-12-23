//! 装过的更新、驱动和软件。只说先后，不说因果。
//!
//! 只有写进日志的才查得到：不用 MSI 安装包的软件通常不留记录。

use std::collections::HashMap;

use jiff::{SignedDuration, Timestamp};

use super::{SERVICES, Source, mins, source, update};
use crate::lang;
use crate::model::{Channel, Event, contains};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub time: Timestamp,
    pub text: String,
    pub source: Source,
}

impl Change {
    /// `needle` 须为小写。
    pub fn matches(&self, needle: &str) -> bool {
        contains(&self.text, needle)
    }
}

/// 往前看多久。
pub(super) const RECENT: SignedDuration = SignedDuration::from_hours(72);

/// 一条记录说了什么。
struct Note {
    /// 说的是同一样东西时相同。
    key: String,
    text: String,
    what: What,
}

enum What {
    Update,
    Driver,
    Installed(String),
    Removed(String),
}

/// 这条记录说明装过或卸载过什么。不代表它一定算一次改动，见 [`changes`]。
pub fn installs(event: &Event) -> bool {
    read(event).is_some()
}

/// 找出全部改动，从新到旧。`events` 须按时间从新到旧排列。
pub fn changes(events: &[Event]) -> Vec<Change> {
    struct Seen {
        change: Change,
        what: What,
        last: Timestamp,
        /// 日志一开始就有，而且后来又出现过。
        always: bool,
    }
    let mut oldest: HashMap<Channel, Timestamp> = HashMap::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    let mut found: Vec<Seen> = Vec::new();
    for event in events.iter().rev() {
        let start = *oldest.entry(event.channel).or_insert(event.time);
        let Some(note) = read(event) else { continue };
        if let Some(seen) = known.get(&note.key).map(|&n| &mut found[n]) {
            // 有些软件每次运行都重新注册自己的驱动，设备重新接上时也会再配置一遍，都不是新装的。
            // 更新和软件隔几天又装一次，就是另一次改动。
            let driver = matches!(note.what, What::Driver);
            if driver || event.time.duration_since(seen.last) <= RECENT {
                seen.last = event.time;
                seen.always = driver && seen.change.time.duration_since(start) <= RECENT;
                // 同一个更新，有的日志只写编号，有的写了完整的标题。
                if note.text.len() > seen.change.text.len() {
                    seen.change.text = note.text;
                }
                continue;
            }
        }
        known.insert(note.key, found.len());
        found.push(Seen {
            change: Change {
                time: event.time,
                text: note.text,
                source: source(event),
            },
            what: note.what,
            last: event.time,
            always: false,
        });
    }
    // 升级软件时会先卸载旧版本，只留“安装”那一条。
    let upgraded = |seen: &Seen, name: &str| {
        found.iter().any(|other| {
            let apart = other.change.time.duration_since(seen.change.time).abs();
            matches!(&other.what, What::Installed(new) if new == name) && apart <= mins(60)
        })
    };
    let kept = found.iter().rev().filter(|seen| match &seen.what {
        What::Driver => !seen.always,
        What::Removed(name) => !upgraded(seen, name),
        _ => true,
    });
    let mut out: Vec<Change> = kept.map(|seen| seen.change.clone()).collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.time));
    out
}

/// `moment` 之前三天内的改动，从新到旧。`changes` 也从新到旧。
pub(super) fn before(changes: &[Change], moment: Timestamp) -> Vec<Change> {
    const SHOWN: usize = 8;
    let recent = changes
        .iter()
        .skip_while(|c| c.time > moment)
        .take_while(|c| moment.duration_since(c.time) <= RECENT);
    recent.take(SHOWN).cloned().collect()
}

fn read(event: &Event) -> Option<Note> {
    if let Some(title) = update::installed(event) {
        // 商店应用和每天几次的病毒库更新碰不到系统，列出来只会淹没有用的。
        return title.system.then(|| Note {
            key: title.key,
            text: tf!("装上了 Windows 更新：{name}", name = title.name),
            what: What::Update,
        });
    }
    if event.is("Microsoft-Windows-Servicing", 2) {
        // 5112 是“已安装”。同一个更新在此之前还有下载、暂存等好几步。
        let name = event.arg(0).filter(|n| n.starts_with("KB"))?;
        return (event.arg(1) == Some("5112")).then(|| Note {
            key: name.to_owned(),
            text: tf!("装上了 Windows 更新：{name}", name),
            what: What::Update,
        });
    }
    if event.is(SERVICES, 7045) {
        // 路径以 .sys 结尾的是驱动；服务类型的文字随系统语言变化，不能用。
        let path = event.arg(1)?.trim_matches('"').to_ascii_lowercase();
        let name = event.arg(0).filter(|_| path.ends_with(".sys"))?;
        return Some(Note {
            key: format!("service {name}"),
            text: tf!("新增了驱动：{name}", name),
            what: What::Driver,
        });
    }
    if event.is("Microsoft-Windows-Kernel-PnP", 400) {
        return device(event);
    }
    if event.is("Microsoft-Windows-UserPnp", 20001) {
        let name = event.arg(9).or_else(|| event.arg(0))?;
        return Some(Note {
            key: format!("device {name}"),
            text: tf!("安装了设备驱动：{name}", name),
            what: What::Update,
        });
    }
    package(event)
}

/// 给设备配好了驱动。
fn device(event: &Event) -> Option<Note> {
    // 不是 Windows 自带的驱动，安装时都会改名成“oem 加编号”。
    let published = event.arg(1).filter(|n| n.starts_with("oem"))?;
    let class = event.arg(2).unwrap_or_default().to_ascii_lowercase();
    let class = class.trim_start_matches('{');
    let label = match class.get(..8).unwrap_or_default() {
        // 扩展和附带的软件组件总是跟着真正的驱动一起装。
        "e2f84ce7" | "5c4c3332" => return None,
        "4d36e968" => Some(t!("显卡")),
        "4d36e96c" => Some(t!("声音设备")),
        "4d36e972" => Some(t!("网卡")),
        "4d36e96a" | "4d36e97b" => Some(t!("存储控制器")),
        "e0cbf06c" => Some(t!("蓝牙")),
        _ => None,
    };
    let version = event.arg(4).unwrap_or_default();
    // 新一些的系统会写出原来的文件名，后面跟着架构和校验值，版本不同就不同。
    let mut data = event.data.iter();
    let package = data.find_map(|d| Some((d, &d[..d.find(".inf_")? + 4])));
    let (key, file) = match package {
        Some((package, file)) => (package.clone(), file),
        None => (format!("{published} {version}"), published),
    };
    let maker = event.arg(5).unwrap_or_default();
    let name = format!("{maker} {file} {version}").trim().to_owned();
    let name = label.map_or(name.clone(), |label| lang::aside(&name, label));
    Some(Note {
        key,
        text: tf!("安装了设备驱动：{name}", name),
        what: What::Driver,
    })
}

/// 用 MSI 安装包装上或卸载了软件。
fn package(event: &Event) -> Option<Note> {
    let removed = event.is("MsiInstaller", 1034);
    if !removed && !event.is("MsiInstaller", 1033) {
        return None;
    }
    // 1641 和 3010 也是成功，只是要重启。
    event
        .arg(3)
        .filter(|s| matches!(*s, "0" | "1641" | "3010"))?;
    let product = event.arg(0)?;
    let version = event.arg(1).filter(|v| *v != "(NULL)").unwrap_or_default();
    let name = format!("{product} {version}").trim().to_owned();
    // 名字里常常带着版本号，升级后就不一样了。
    let stem = product.split(|c: char| c.is_ascii_digit()).next();
    let stem = stem.map(str::trim).filter(|s| !s.is_empty());
    let stem = stem.unwrap_or(product).to_lowercase();
    Some(Note {
        key: format!("package {removed} {name}"),
        text: if removed {
            tf!("卸载了软件：{name}", name)
        } else {
            tf!("安装了软件：{name}", name)
        },
        what: if removed {
            What::Removed(stem)
        } else {
            What::Installed(stem)
        },
    })
}
