//! 转储文件夹有时只有管理员能看。经用户同意后，让另一个提升了权限的 Klio 读出内容传回来。
//!
//! 提升权限的一方只做一件事：在系统固定的位置里按时间找一份转储，把内容写进管道。
//! 它不接受路径，也不解析文件；解析由没有权限的一方来做。

use std::fs::OpenOptions;
use std::io::Write as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context as _, Result, bail};
use jiff::Timestamp;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_BROKEN_PIPE, ERROR_CANCELLED, ERROR_IO_PENDING, ERROR_MORE_DATA,
    ERROR_PIPE_CONNECTED, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_INBOUND, ReadFile,
    SECURITY_ANONYMOUS,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HSTRING, PCWSTR, w};

use super::{Found, LARGEST, locate, read};
use crate::lang;

/// 命令行的第一个参数是它时，这个进程就是来读转储的。
pub const FLAG: &str = "--read-dump";

/// 回传内容开头的一个字节。
const DATA: u8 = b'+';
const NOTHING: u8 = b'0';
const FAILED: u8 = b'!';

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: 句柄由系统返回，且只在这里关闭一次。
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// 弹出系统的权限确认，由提升权限的 `exe` 找到并读出转储。
/// 没有找到时得 None；用户拒绝时返回错误。会一直等到用户作出决定，不要在界面线程上调用。
pub fn read_elevated(exe: &Path, from: Timestamp, to: Timestamp) -> Result<Option<Vec<u8>>> {
    ask(from, to, |arguments| {
        let (file, arguments) = (HSTRING::from(exe), HSTRING::from(arguments));
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(arguments.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        // SAFETY: 结构里的字符串在调用期间有效，返回的进程句柄交给 Owned 关闭。
        match unsafe { ShellExecuteExW(&mut info) } {
            Ok(()) if !info.hProcess.is_invalid() => Ok(Owned(info.hProcess)),
            Ok(()) => bail!(t!("没能启动读取程序")),
            Err(err) if err.code() == ERROR_CANCELLED.to_hresult() => bail!(t!("没有得到许可")),
            Err(err) => Err(err).context(t!("没能启动读取程序")),
        }
    })
}

/// 建好管道，用 `start` 启动对方，再收下它写来的内容。
fn ask(
    from: Timestamp,
    to: Timestamp,
    start: impl FnOnce(String) -> Result<Owned>,
) -> Result<Option<Vec<u8>>> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "klio-{}-{}-{:x}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed),
        Timestamp::now().as_nanosecond() as u64
    );
    let path = HSTRING::from(format!(r"\\.\pipe\{name}"));
    // 默认的访问控制只允许当前用户和管理员写入。
    // SAFETY: 字符串在调用期间有效，返回的句柄交给 Owned 关闭。
    let pipe = unsafe {
        CreateNamedPipeW(
            &path,
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            1 << 16,
            0,
            None,
        )
    };
    if pipe.is_invalid() {
        return Err(windows::core::Error::from_thread()).context(t!("无法建立管道"));
    }
    let pipe = Owned(pipe);
    // SAFETY: 不传入任何指针。
    let ready = Owned(unsafe { CreateEventW(None, true, false, None)? });
    let mut waiting = OVERLAPPED {
        hEvent: ready.0,
        ..Default::default()
    };
    // SAFETY: waiting 在下面等到结果或取消之前一直有效。
    let connected = match unsafe { ConnectNamedPipe(pipe.0, Some(&mut waiting)) } {
        Ok(()) => true,
        Err(err) if err.code() == ERROR_PIPE_CONNECTED.to_hresult() => true,
        Err(err) if err.code() == ERROR_IO_PENDING.to_hresult() => false,
        Err(err) => return Err(err).context(t!("无法建立管道")),
    };
    // 之后不管怎么结束，都要先取消还没完成的等待，waiting 才能释放。
    let cancel = || {
        let mut count = 0;
        // SAFETY: 取消后等它真正结束，此后系统不再使用 waiting。
        unsafe {
            let _ = CancelIoEx(pipe.0, Some(&waiting));
            let _ = GetOverlappedResult(pipe.0, &waiting, &mut count, true);
        }
    };
    let process = match start(format!(
        "{FLAG} {name} {} {} {}",
        from.as_second(),
        to.as_second(),
        lang::current().tag
    )) {
        Ok(process) => process,
        Err(err) => {
            if !connected {
                cancel();
            }
            return Err(err);
        }
    };
    if !connected {
        // SAFETY: 两个句柄在等待期间都有效。
        let woke = unsafe { WaitForMultipleObjects(&[ready.0, process.0], false, 60_000) };
        if woke != WAIT_OBJECT_0 {
            cancel();
            bail!(t!("读取程序没有回应"));
        }
    }
    let reply = drain(&pipe)?;
    match reply.split_first() {
        Some((&DATA, bytes)) => Ok(Some(bytes.to_vec())),
        Some((&NOTHING, _)) => Ok(None),
        Some((&FAILED, text)) => bail!("{}", String::from_utf8_lossy(text)),
        _ => bail!(t!("读取程序没有回应")),
    }
}

/// 一直读到对方关闭管道。
fn drain(pipe: &Owned) -> Result<Vec<u8>> {
    // SAFETY: 不传入任何指针。
    let done = Owned(unsafe { CreateEventW(None, true, false, None)? });
    let (mut all, mut chunk) = (Vec::new(), vec![0u8; 1 << 16]);
    loop {
        let mut state = OVERLAPPED {
            hEvent: done.0,
            ..Default::default()
        };
        let mut count = 0;
        // SAFETY: chunk 和 state 在 GetOverlappedResult 等到结果之前一直有效。
        let result = unsafe {
            match ReadFile(pipe.0, Some(&mut chunk), None, Some(&mut state)) {
                Err(err) if err.code() != ERROR_IO_PENDING.to_hresult() => Err(err),
                _ => GetOverlappedResult(pipe.0, &state, &mut count, true),
            }
        };
        match result {
            Ok(()) => all.extend_from_slice(&chunk[..count as usize]),
            Err(err) if err.code() == ERROR_BROKEN_PIPE.to_hresult() => return Ok(all),
            Err(err) if err.code() == ERROR_MORE_DATA.to_hresult() => {
                all.extend_from_slice(&chunk[..count as usize]);
            }
            Err(err) => return Err(err).context(t!("读取中断")),
        }
        if all.len() as u64 > LARGEST + 1 {
            bail!(t!("收到的内容太大"));
        }
    }
}

/// 提升权限的一方。`arguments` 是 [`FLAG`] 之后的参数。
pub fn serve(arguments: &[String]) -> Result<()> {
    let [name, from, to, tag] = arguments else {
        bail!(t!("参数不对"));
    };
    // 这边写的错误说明会原样显示在那边。
    lang::by_tag(tag).map(lang::set);
    if name.contains(['\\', '/']) {
        bail!(t!("管道名不对"));
    }
    let (from, to) = (
        Timestamp::from_second(from.parse()?)?,
        Timestamp::from_second(to.parse()?)?,
    );
    let mut pipe = OpenOptions::new()
        .write(true)
        // 不让管道另一端借用这边的管理员身份。
        .security_qos_flags(SECURITY_ANONYMOUS.0)
        .open(format!(r"\\.\pipe\{name}"))?;
    let reply = match locate(from, to) {
        Found::Nothing => vec![NOTHING],
        Found::Denied => failed(t!("管理员也没有权限读取转储文件夹")),
        Found::File(path) => match read(&path) {
            Ok(bytes) => [&[DATA], &*bytes].concat(),
            Err(err) => failed(&format!("{err:#}")),
        },
    };
    pipe.write_all(&reply)?;
    pipe.flush()?;
    Ok(())
}

fn failed(text: &str) -> Vec<u8> {
    [&[FAILED], text.as_bytes()].concat()
}

#[cfg(test)]
mod tests {
    use std::os::windows::io::IntoRawHandle as _;
    use std::time::Duration;

    use super::*;

    /// 代替提升权限的进程：在另一个线程里走同样的流程，返回一个可以等待的句柄。
    fn helper(
        run: impl FnOnce(Vec<String>) + Send + 'static,
    ) -> impl FnOnce(String) -> Result<Owned> {
        move |arguments| {
            let arguments = arguments.split(' ').skip(1).map(str::to_owned).collect();
            let thread = std::thread::spawn(move || run(arguments));
            Ok(Owned(HANDLE(thread.into_raw_handle())))
        }
    }

    #[test]
    fn the_reply_travels_through_the_pipe() {
        // 1990 年不会有转储，走完整流程后应当得到“没有”。
        let (from, to) = (
            Timestamp::UNIX_EPOCH,
            Timestamp::from_second(700_000_000).unwrap(),
        );
        let reply = ask(from, to, helper(|a| serve(&a).unwrap()));
        match reply {
            Ok(None) => {}
            // 普通权限看不到某些文件夹时，会如实说明。
            Err(err) => assert!(err.to_string().contains("没有权限"), "{err:#}"),
            Ok(Some(_)) => panic!("不该找到转储"),
        }
    }

    #[test]
    fn large_replies_arrive_whole() {
        let content: Vec<u8> = (0..3_000_000u32).map(|n| (n % 251) as u8).collect();
        let sent = content.clone();
        let reply = ask(
            Timestamp::UNIX_EPOCH,
            Timestamp::UNIX_EPOCH,
            helper(move |a| {
                let path = format!(r"\\.\pipe\{}", a[0]);
                let mut pipe = OpenOptions::new().write(true).open(path).unwrap();
                pipe.write_all(&[DATA]).unwrap();
                pipe.write_all(&sent).unwrap();
            }),
        );
        assert!(reply.unwrap() == Some(content));
    }

    #[test]
    fn a_helper_that_never_connects_does_not_hang() {
        let epoch = Timestamp::UNIX_EPOCH;
        let reply = ask(
            epoch,
            epoch,
            helper(|_| std::thread::sleep(Duration::from_millis(50))),
        );
        assert!(reply.unwrap_err().to_string().contains("没有回应"));
        let refused = ask(epoch, epoch, |_| bail!("没有得到许可"));
        assert!(refused.unwrap_err().to_string().contains("许可"));
    }
}
