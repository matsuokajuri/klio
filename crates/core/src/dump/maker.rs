//! 驱动是谁做的：从本机上的同名文件读取版本信息。

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{HSTRING, PCWSTR, w};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Maker {
    pub company: String,
    pub product: String,
    pub version: String,
}

impl Maker {
    pub fn is_microsoft(&self) -> bool {
        self.company.to_ascii_lowercase().contains("microsoft")
    }
}

/// 在本机查这个驱动。转储可能来自别的电脑，这时多半查不到。
pub fn maker(name: &str) -> Option<Maker> {
    // 名字来自转储文件，不能让它带着路径跑到别处去。
    if name.is_empty() || name.contains(['\\', '/', ':']) || name.contains("..") {
        return None;
    }
    let system = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32");
    let near = [system.join("drivers").join(name), system.join(name)];
    let found = near.into_iter().find(|p| p.is_file()).or_else(|| {
        // 显卡等驱动直接从驱动仓库里加载，每个版本一个文件夹，取最新的。
        let store = std::fs::read_dir(system.join("DriverStore\\FileRepository")).ok()?;
        store
            .flatten()
            .map(|dir| dir.path().join(name))
            .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
            .max()
            .map(|(_, path)| path)
    })?;
    version_info(&found)
}

fn version_info(path: &Path) -> Option<Maker> {
    let path = HSTRING::from(path);
    // SAFETY: 字符串在调用期间有效。
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    let mut block = vec![0u8; size as usize];
    // SAFETY: 缓冲区大小就是上面问到的大小。
    unsafe { GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()) }.ok()?;

    let value = |key: &str| -> Option<&[u8]> {
        let (mut at, mut len) = (std::ptr::null_mut::<c_void>(), 0u32);
        let key = HSTRING::from(key);
        // SAFETY: block 是完整的版本信息；得到的指针指向 block 内部。
        let ok = unsafe { VerQueryValueW(block.as_ptr().cast(), &key, &mut at, &mut len) };
        if !ok.as_bool() || at.is_null() {
            return None;
        }
        // 返回的长度对字符串按字符计，对其他内容按字节计，所以自己算到块尾为止。
        let start = (at as usize).checked_sub(block.as_ptr() as usize)?;
        block.get(start..).map(|rest| {
            let bytes = if key.to_string().starts_with("\\Var") {
                len as usize
            } else {
                len as usize * 2
            };
            &rest[..bytes.min(rest.len())]
        })
    };
    let languages = value("\\VarFileInfo\\Translation").unwrap_or_default();
    // 有英文就用英文，公司名才认得出来；没有就用第一种。
    let mut tables: Vec<String> = languages
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| {
            let (language, page) = (
                u16::from_le_bytes([c[0], c[1]]),
                u16::from_le_bytes([c[2], c[3]]),
            );
            format!("{language:04x}{page:04x}")
        })
        .collect();
    tables.sort_by_key(|t| !t.starts_with("0409"));
    tables.push("040904b0".into());
    let text = |field: &str| {
        tables.iter().find_map(|table| {
            let bytes = value(&format!("\\StringFileInfo\\{table}\\{field}"))?;
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&c| u16::from_le_bytes(c))
                .take_while(|&u| u != 0)
                .collect();
            Some(String::from_utf16_lossy(&units).trim().to_owned()).filter(|s| !s.is_empty())
        })
    };
    Some(Maker {
        company: text("CompanyName")?,
        product: text("FileDescription").unwrap_or_default(),
        version: text("FileVersion").unwrap_or_default(),
    })
}

/// 系统设置里指定的转储位置，环境变量已经展开。
pub(super) fn crash_control(name: &str) -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    let name = HSTRING::from(name);
    // SAFETY: 传入的字节数等于缓冲区大小；RRF_RT_REG_SZ 会自动展开环境变量。
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SYSTEM\\CurrentControlSet\\Control\\CrashControl"),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.ok().ok()?;
    let end = buffer.iter().position(|&u| u == 0)?;
    (end > 0).then(|| String::from_utf16_lossy(&buffer[..end]).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_own_driver_is_recognized() {
        let ntfs = maker("ntfs.sys").unwrap();
        assert!(ntfs.is_microsoft(), "{ntfs:?}");
        assert!(!ntfs.version.is_empty());
        assert_eq!(maker("no-such-driver.sys"), None);
    }

    #[test]
    fn names_from_a_dump_cannot_leave_the_driver_folders() {
        for name in ["..\\ntdll.dll", "C:ntdll.dll", "drivers/ntfs.sys", ""] {
            assert_eq!(maker(name), None, "{name}");
        }
    }
}
