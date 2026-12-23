use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex};

use jiff::Timestamp;

/// 日志名，例如 `System`。导出的文件里可能有任意名字，所以不是枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Channel(&'static str);

impl Channel {
    pub const SYSTEM: Self = Self("System");
    pub const APPLICATION: Self = Self("Application");
    /// 查看本机时读取的日志。
    pub const LOCAL: [Self; 2] = [Self::SYSTEM, Self::APPLICATION];
    /// Windows 更新的安装过程。
    pub const SETUP: Self = Self("Setup");
    /// 给设备配置驱动的过程。
    pub const DEVICES: Self = Self("Microsoft-Windows-Kernel-PnP/Configuration");
    /// 这两个日志写得少，比系统日志留得久。查看本机时只取其中的安装记录。
    pub const INSTALLS: [Self; 2] = [Self::SETUP, Self::DEVICES];

    /// 同名的只存一份，存下后不再释放：日志名种类很少，换来的是到处可以直接复制。
    pub fn named(name: &str) -> Self {
        static KNOWN: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
        let mut fixed = Self::LOCAL.into_iter().chain(Self::INSTALLS);
        if let Some(known) = fixed.find(|c| c.0 == name) {
            return known;
        }
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(name) = known.get(name) {
            return Self(name);
        }
        let name: &'static str = Box::leak(name.into());
        known.insert(name);
        Self(name)
    }

    /// 传给系统 API 的日志名。
    pub fn name(self) -> &'static str {
        self.0
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SYSTEM => t!("系统"),
            Self::APPLICATION => t!("应用程序"),
            Self::SETUP => tc!("日志", "安装"),
            Self::DEVICES => tc!("日志", "设备配置"),
            Self(name) => name,
        }
    }
}

/// 日志从哪里来。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Local,
    /// 导出的 `.evtx` 文件。
    File(Arc<Path>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    Critical,
    Error,
    Warning,
    Info,
}

impl Level {
    pub const ALL: [Self; 4] = [Self::Critical, Self::Error, Self::Warning, Self::Info];

    /// 0 是“始终记录”，5 是“详细”，事件查看器里都当作信息。
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            1 => Self::Critical,
            2 => Self::Error,
            3 => Self::Warning,
            _ => Self::Info,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Critical => t!("严重"),
            Self::Error => t!("错误"),
            Self::Warning => t!("警告"),
            Self::Info => t!("信息"),
        }
    }
}

/// 一条日志记录。说明原文不在这里，要用 [`crate::evt::read_raw`] 按需读取。
#[derive(Clone, Debug)]
pub struct Event {
    pub channel: Channel,
    /// 在所属日志内唯一。
    pub record: u64,
    pub time: Timestamp,
    pub level: Level,
    pub provider: Arc<str>,
    pub id: u32,
    /// 事件附带的参数，顺序由提供程序决定。共享存放，这样复制整份日志很便宜。
    pub data: Arc<[String]>,
}

impl Event {
    pub fn is(&self, provider: &str, id: u32) -> bool {
        self.id == id && self.provider.eq_ignore_ascii_case(provider)
    }

    /// 第 `index` 个参数；没有或为空时得 None。
    pub fn arg(&self, index: usize) -> Option<&str> {
        self.data
            .get(index)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
    }

    /// 列表里的一行内容：把参数连起来，去掉换行。
    pub fn brief(&self) -> String {
        const MAX: usize = 240;
        let mut out = String::new();
        for part in self.data.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            if !out.is_empty() {
                out.push_str("  ·  ");
            }
            out.extend(part.chars().map(|c| if c.is_control() { ' ' } else { c }));
            if out.len() > MAX {
                break;
            }
        }
        if out.chars().count() > MAX {
            out = out.chars().take(MAX).collect();
            out.push('…');
        }
        out
    }

    /// `needle` 必须已转为小写。
    pub fn matches(&self, needle: &str) -> bool {
        contains(&self.provider, needle)
            || self.id.to_string() == needle
            || self.data.iter().any(|d| contains(d, needle))
    }
}

/// 不区分大小写的子串查找。`needle` 必须已转为小写。
pub fn contains(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        let (h, n) = (haystack.as_bytes(), needle.as_bytes());
        return h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    haystack.to_lowercase().contains(needle)
}
