//! 蓝屏转储：认出文件、找出当时在运行的驱动，并说明能看出什么。
//!
//! 只解析 64 位的小型转储，也就是 `C:\\Windows\\Minidump` 里的那种；它由 Windows 默认生成，
//! 不管主转储选了哪一种。更大的转储只读文件头，得到代码和参数。
//!
//! 文件头的布局有公开资料；小型转储内部的布局没有，是用微软的 kd 逐项核对出来的。

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use jiff::{SignedDuration, Timestamp};

pub mod admin;
mod maker;
mod verdict;

pub use maker::{Maker, maker};
pub use verdict::{Place, Suspect, Verdict, judge};

const HEADER: usize = 0x2000;
/// 小型转储通常不到 10 MB，超过这个大小说明文件不对。
const LARGEST: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// 小型转储，带驱动列表和出错线程的栈。
    Small,
    /// 完整、内核或活动内存转储，只读了文件头。
    Large,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    pub base: u64,
    pub size: u32,
}

#[derive(Clone, Debug)]
pub struct Dump {
    pub form: Form,
    pub code: u32,
    pub params: [u64; 4],
    pub time: Timestamp,
    /// 蓝屏前已经运行了多久。
    pub uptime: SignedDuration,
    pub build: u32,
    pub processors: u32,
    /// 出错时正在执行的指令。
    pub instruction: u64,
    pub modules: Vec<Module>,
    /// 出错线程的栈，从栈顶往下，每 8 字节一个数。
    pub stack: Vec<u64>,
}

/// 按偏移量取数。文件可能不完整，越界时得 None。
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn array<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.0.get(at..at.checked_add(N)?)?.try_into().ok()
    }

    fn u32(&self, at: usize) -> Option<u32> {
        self.array(at).map(u32::from_le_bytes)
    }

    fn u64(&self, at: usize) -> Option<u64> {
        self.array(at).map(u64::from_le_bytes)
    }

    /// 长度（字符数）在前、UTF-16 在后的字符串。
    fn name(&self, at: usize) -> Option<String> {
        let length = self.u32(at)? as usize;
        if length > 1024 {
            return None;
        }
        let start = at.checked_add(4)?;
        let bytes = self.0.get(start..start.checked_add(length * 2)?)?;
        let units = bytes.as_chunks::<2>().0.iter();
        let units = units.map(|&c| u16::from_le_bytes(c));
        let text: String = char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect();
        // 有时是完整路径，只要文件名。
        text.rsplit('\\').next().map(str::to_owned)
    }
}

/// 解析转储的内容。只有文件头时也能得到代码和参数。
pub fn parse(bytes: &[u8]) -> Result<Dump> {
    let data = Bytes(bytes);
    match bytes.get(..8) {
        Some(b"PAGEDU64") => {}
        Some(b"PAGEDUMP") => bail!(t!("这是 32 位系统的转储，Klio 只能分析 64 位的")),
        Some(head) if head.starts_with(b"MDMP") => {
            bail!(t!("这是某个程序崩溃时的转储，不是蓝屏转储，Klio 不分析它"))
        }
        _ => bail!(t!("它不是蓝屏转储，或者已经损坏")),
    }
    let header = || {
        // x64 是 0x8664，ARM64 是 0xAA64。两者的寄存器布局不同。
        let machine = data.u32(0x30)?;
        let context = 0x348;
        Some(Dump {
            form: if data.u32(0xF98)? == 4 {
                Form::Small
            } else {
                Form::Large
            },
            code: data.u32(0x38)?,
            params: [
                data.u64(0x40)?,
                data.u64(0x48)?,
                data.u64(0x50)?,
                data.u64(0x58)?,
            ],
            time: filetime(data.u64(0xFA8)?)?,
            uptime: SignedDuration::from_secs((data.u64(0x1030)? / 10_000_000).min(1 << 40) as i64),
            build: data.u32(0x0C)?,
            processors: data.u32(0x34)?,
            instruction: match machine {
                0x8664 => data.u64(context + 0xF8)?,
                0xAA64 => data.u64(context + 0x108)?,
                _ => 0,
            },
            modules: Vec::new(),
            stack: Vec::new(),
        })
    };
    let mut dump = header().context(t!("转储文件不完整"))?;
    if dump.form == Form::Small {
        dump.modules = modules(&data);
        dump.stack = stack(&data).unwrap_or_default();
    }
    Ok(dump)
}

fn modules(data: &Bytes) -> Vec<Module> {
    const ENTRY: usize = 0x90;
    let (Some(list), Some(count)) = (data.u32(HEADER + 0x30), data.u32(HEADER + 0x34)) else {
        return Vec::new();
    };
    let module = |n: usize| {
        let at = (list as usize).checked_add(n * ENTRY)?;
        Some(Module {
            name: data.name(data.u32(at)? as usize)?,
            base: data.u64(at + 0x38)?,
            size: data.u32(at + 0x48)?,
        })
    };
    // 个别驱动的名字可能没有存进来，跳过它们。
    (0..count.min(4096) as usize).filter_map(module).collect()
}

fn stack(data: &Bytes) -> Option<Vec<u64>> {
    let start = data.u32(HEADER + 0x28)? as usize;
    let size = data.u32(HEADER + 0x2C)? as usize;
    let bytes = data.0.get(start..start.checked_add(size)?)?;
    let words = bytes.as_chunks::<8>().0.iter();
    Some(words.map(|&c| u64::from_le_bytes(c)).collect())
}

/// FILETIME（1601 年起的 100 纳秒数，UTC）。
fn filetime(ticks: u64) -> Option<Timestamp> {
    const TO_UNIX: i128 = 116_444_736_000_000_000;
    Timestamp::from_nanosecond((i128::from(ticks) - TO_UNIX) * 100).ok()
}

impl Dump {
    /// 包含这个地址的驱动。
    pub fn module_at(&self, address: u64) -> Option<&Module> {
        self.modules
            .iter()
            .find(|m| address >= m.base && address - m.base < u64::from(m.size))
    }
}

/// 读出分析需要的部分：小型转储读全部，更大的只读文件头。
pub fn read(path: &Path) -> Result<Vec<u8>> {
    let shown = path.display();
    let explain = |err: io::Error| match err.kind() {
        io::ErrorKind::PermissionDenied => {
            anyhow::anyhow!(tf!("没有权限读取 {path}", path = shown))
        }
        io::ErrorKind::NotFound => anyhow::anyhow!(tf!("找不到 {path}", path = shown)),
        _ => anyhow::anyhow!(tf!("无法读取 {path}：{err}", path = shown, err)),
    };
    let mut file = File::open(path).map_err(explain)?;
    let mut bytes = Vec::new();
    let mut take = |limit: u64, bytes: &mut Vec<u8>| -> Result<()> {
        file.by_ref()
            .take(limit)
            .read_to_end(bytes)
            .map_err(explain)?;
        Ok(())
    };
    take(HEADER as u64, &mut bytes)?;
    if parse(&bytes)?.form == Form::Small {
        take(LARGEST - HEADER as u64, &mut bytes)?;
    }
    Ok(bytes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    File(PathBuf),
    Nothing,
    /// 有些位置没有权限看，不能断定没有。
    Denied,
}

/// 在 Windows 存放转储的位置里，找蓝屏时刻落在 [from, to] 内的那一份。
pub fn locate(from: Timestamp, to: Timestamp) -> Found {
    pick(&places(), from, to)
}

/// 每个位置是一个文件，或者一个文件夹（连同它的下一级）。
fn pick(places: &[PathBuf], from: Timestamp, to: Timestamp) -> Found {
    let mut denied = false;
    let mut files = Vec::new();
    for place in places {
        collect(place, 1, &mut files, &mut denied);
    }
    let mut best: Option<(bool, Timestamp, PathBuf)> = None;
    for path in files {
        let mut head = Vec::new();
        let opened = File::open(&path).and_then(|f| f.take(HEADER as u64).read_to_end(&mut head));
        if let Err(err) = opened {
            denied |= err.kind() == io::ErrorKind::PermissionDenied;
            continue;
        }
        let Ok(dump) = parse(&head) else { continue };
        if !(from..=to).contains(&dump.time) {
            continue;
        }
        // 同一次蓝屏常有大小两份，小的才能分析。
        let rank = (dump.form == Form::Small, dump.time);
        if best
            .as_ref()
            .is_none_or(|(small, time, _)| rank > (*small, *time))
        {
            best = Some((rank.0, rank.1, path));
        }
    }
    match best {
        Some((_, _, path)) => Found::File(path),
        None if denied => Found::Denied,
        None => Found::Nothing,
    }
}

fn collect(place: &Path, depth: usize, files: &mut Vec<PathBuf>, denied: &mut bool) {
    let mut note = |err: &io::Error| *denied |= err.kind() == io::ErrorKind::PermissionDenied;
    let meta = match fs::metadata(place) {
        Ok(meta) => meta,
        Err(err) => return note(&err),
    };
    if meta.is_file() {
        let dump = place
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("dmp"));
        if dump {
            files.push(place.to_owned());
        }
        return;
    }
    match fs::read_dir(place) {
        Err(err) => note(&err),
        Ok(entries) => {
            for entry in entries.flatten() {
                if depth > 0 || entry.file_type().is_ok_and(|t| t.is_file()) {
                    collect(&entry.path(), depth.saturating_sub(1), files, denied);
                }
            }
        }
    }
}

fn places() -> Vec<PathBuf> {
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into()));
    let set = |name| maker::crash_control(name).unwrap_or_default();
    let mut out = vec![
        windows.join("Minidump"),
        windows.join("MEMORY.DMP"),
        windows.join("LiveKernelReports"),
        set("MinidumpDir"),
        set("DumpFile"),
    ];
    out.retain(|p| p.is_absolute());
    out.sort_by_key(|p| p.as_os_str().to_ascii_lowercase());
    out.dedup_by_key(|p| p.as_os_str().to_ascii_lowercase());
    out
}

#[cfg(test)]
mod tests;
