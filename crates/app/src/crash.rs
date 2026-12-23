//! Klio 自己出错时留下的记录，存在 `%APPDATA%\Klio\crash.log`。
//!
//! 窗口程序没有控制台，这样退出时 Windows 也不会记录，不写下来就没有线索。记录只在本机，由用户决定要不要附在反馈里。

use std::cell::Cell;
use std::io::Write as _;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};

use jiff::Zoned;
use klio_core::lang;

use crate::settings;

/// 写满就从头开始，免得反复出错时越积越多。
const FULL: u64 = 64 << 10;
/// 出错信息里可能带着一大段数据，只留开头。
const LONGEST: usize = 2000;
/// 设置页里给出最近几次。
const SHOWN: usize = 3;
/// 每次记录都以它开头。
const MARK: &str = "=== ";

fn file() -> Option<PathBuf> {
    Some(settings::folder()?.join("crash.log"))
}

/// 从现在起，出错时记下来。`role` 说明这个进程在做什么。
pub fn watch(role: &'static str) {
    let Some(path) = file() else { return };
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        print(info);
        // 一个线程只记第一次，后面的多半是它引起的，只会盖住真正的原因。
        thread_local!(static SEEN: Cell<bool> = const { Cell::new(false) });
        if !SEEN.try_with(|seen| seen.replace(true)).unwrap_or(false) {
            // 已经在出错了，写不下来也没有别的办法。
            let _ = append(&path, &entry(role, info));
        }
    }));
}

/// 给开发者看的，所以不翻译。
fn entry(role: &str, info: &PanicHookInfo) -> String {
    let now = Zoned::now().strftime("%Y-%m-%dT%H:%M:%S%:z");
    let version = env!("CARGO_PKG_VERSION");
    let windows = windows_version::OsVersion::current();
    let (major, minor, build) = (windows.major, windows.minor, windows.build);
    let language = lang::current().tag;
    let thread = std::thread::current();
    let thread = thread.name().unwrap_or("?");
    let what: String = info.to_string().chars().take(LONGEST).collect();
    format!(
        "{MARK}{now} | Klio {version} | Windows {major}.{minor}.{build} | {language} | {role}\n\
         thread {thread} {what}\n\n"
    )
}

fn append(path: &Path, entry: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let full = std::fs::metadata(path).is_ok_and(|m| m.len() >= FULL);
    let mut options = std::fs::OpenOptions::new();
    if full {
        options.write(true).truncate(true);
    } else {
        options.append(true).create(true);
    }
    options.open(path)?.write_all(entry.as_bytes())
}

/// 最近几次出错的记录，从旧到新。没有出过错时得 None。
pub fn recent() -> Option<String> {
    // 测试不受这台电脑上的记录影响。
    if cfg!(test) {
        return None;
    }
    read(&file()?)
}

fn read(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let starts = text.match_indices(MARK).map(|(at, _)| at);
    let starts: Vec<usize> = starts
        .filter(|&at| at == 0 || text.as_bytes()[at - 1] == b'\n')
        .collect();
    let from = *starts.get(starts.len().saturating_sub(SHOWN))?;
    Some(text[from..].trim_end().to_owned())
}

/// 删掉全部记录。
pub fn clear() -> std::io::Result<()> {
    match file().filter(|_| !cfg!(test)) {
        Some(path) => std::fs::remove_file(path),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_entries_are_shown_and_the_file_stays_small() {
        let folder = std::env::temp_dir().join(format!("klio-crash-{}", std::process::id()));
        let path = folder.join("Klio\\crash.log");
        assert_eq!(read(&path), None);
        for n in 1..=4 {
            // 信息里出现同样的记号时，不能当成新的一次。
            append(&path, &format!("{MARK}{n}\nthread main a {MARK}b\n\n")).unwrap();
        }
        let shown = read(&path).unwrap();
        assert!(shown.starts_with("=== 2\n"), "{shown}");
        assert!(shown.ends_with("=== 4\nthread main a === b"), "{shown}");

        append(&path, &"x".repeat(FULL as usize)).unwrap();
        append(&path, &format!("{MARK}5\n\n")).unwrap();
        assert_eq!(read(&path).as_deref(), Some("=== 5"));
        std::fs::write(&path, "").unwrap();
        assert_eq!(read(&path), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
