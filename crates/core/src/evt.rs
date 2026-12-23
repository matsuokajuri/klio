//! Windows 事件日志 API（wevtapi）的安全封装。只读，不写入也不清除日志。

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;

use anyhow::{Context as _, Result, anyhow, bail};
use jiff::Timestamp;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_EVENTLOG_FILE_CORRUPT, ERROR_FILE_CORRUPT, ERROR_FILE_NOT_FOUND,
    ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_DATA, ERROR_INVALID_OPERATION, ERROR_NO_MORE_ITEMS,
    ERROR_PATH_NOT_FOUND, ERROR_TIMEOUT, ERROR_UNIDENTIFIED_ERROR, HANDLE, WAIT_OBJECT_0,
    WIN32_ERROR,
};
use windows::Win32::System::EventLog::*;
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, ResetEvent, SetEvent, WaitForMultipleObjects,
};
use windows::core::{HSTRING, PCWSTR};

use crate::diagnose::{Source, installs};
use crate::model::{Channel, Event, Level, Origin};

/// 一次向系统要多少条。太小则往返多，太大则第一屏要等。
const BATCH: usize = 256;

struct Handle(EVT_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: 句柄由 wevtapi 返回，且只在这里关闭一次。
        unsafe {
            let _ = EvtClose(self.0);
        }
    }
}

fn is(err: &windows::core::Error, code: WIN32_ERROR) -> bool {
    err.code() == code.to_hresult()
}

fn query(path: &HSTRING, filter: PCWSTR, flags: u32) -> windows::core::Result<Handle> {
    // SAFETY: 指针参数在调用期间有效，返回的句柄由 Handle 负责关闭。
    unsafe { EvtQuery(None, path, filter, flags) }.map(Handle)
}

/// 本机的这个日志里只要哪些记录。
fn wanted(channel: Channel) -> HSTRING {
    HSTRING::from(match channel {
        Channel::SETUP => "*[System[(EventID=2)]]",
        Channel::DEVICES => "*[System[(EventID=400)]]",
        _ => "*",
    })
}

/// 去掉 [`wanted`] 挑不出来的：Windows 自带的驱动、还没装完的更新。
fn sift(mut batch: Vec<Event>) -> Vec<Event> {
    batch.retain(|e| !Channel::INSTALLS.contains(&e.channel) || installs(e));
    batch
}

/// 从新到旧读取本机的一个日志，每凑满一批就交给 `sink`。
pub fn read_channel(channel: Channel, mut sink: impl FnMut(Vec<Event>)) -> Result<()> {
    let path = HSTRING::from(channel.name());
    let filter = wanted(channel);
    let flags = EvtQueryChannelPath.0 | EvtQueryReverseDirection.0;
    let results = query(&path, PCWSTR(filter.as_ptr()), flags).context(t!("无法打开"))?;
    drain(&results, |batch| sink(sift(batch)))
}

/// 本机的这个日志里最早一条记录的时刻，不管 [`read_channel`] 会不会给出它。
pub fn oldest(channel: Channel) -> Result<Option<Timestamp>> {
    let path = HSTRING::from(channel.name());
    let results = query(&path, PCWSTR::null(), EvtQueryChannelPath.0).context(t!("无法打开"))?;
    let first = next(&results, 1)?;
    let Some(first) = first.first() else {
        return Ok(None);
    };
    Ok(Some(Reader::new()?.event(first)?.time))
}

/// 读取导出的 `.evtx` 文件，顺序同上。
pub fn read_file(path: &Path, sink: impl FnMut(Vec<Event>)) -> Result<()> {
    let flags = EvtQueryFilePath.0 | EvtQueryReverseDirection.0;
    let results = query(&HSTRING::from(path), PCWSTR::null(), flags).map_err(|err| {
        anyhow!(tf!(
            "无法打开 {path}：{err}",
            path = path.display(),
            err = explain(&err)
        ))
    })?;
    drain(&results, sink)
}

/// 系统对打不开的文件给出的说明很含糊，常见的几种换成说得清的。
fn explain(err: &windows::core::Error) -> String {
    let any = |codes: &[WIN32_ERROR]| codes.iter().any(|&code| is(err, code));
    if any(&[ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]) {
        t!("找不到这个文件").into()
    } else if any(&[
        ERROR_UNIDENTIFIED_ERROR,
        ERROR_EVENTLOG_FILE_CORRUPT,
        ERROR_FILE_CORRUPT,
        ERROR_INVALID_DATA,
    ]) {
        t!("它不是有效的事件日志，或者已经损坏").into()
    } else {
        err.to_string()
    }
}

/// 取出查询或订阅里现有的全部记录。
fn drain(results: &Handle, mut sink: impl FnMut(Vec<Event>)) -> Result<()> {
    let mut reader = Reader::new()?;
    loop {
        let handles = next(results, BATCH)?;
        if handles.is_empty() {
            return Ok(());
        }
        // 单条损坏不影响其余记录。
        sink(
            handles
                .iter()
                .filter_map(|h| reader.event(h).ok())
                .collect(),
        );
    }
}

/// 取下一批，最多 `max` 条；没有更多时为空。
fn next(results: &Handle, max: usize) -> Result<Vec<Handle>> {
    let mut raw = vec![0isize; max];
    loop {
        let mut count = 0u32;
        // SAFETY: raw 的长度由切片给出，count 指向有效内存。
        match unsafe { EvtNext(results.0, &mut raw, u32::MAX, 0, &mut count) } {
            Ok(()) => {
                let handles = raw[..count as usize].iter();
                return Ok(handles.map(|&h| Handle(EVT_HANDLE(h))).collect());
            }
            // 订阅暂时没有新记录时，有的系统版本报告后一种错误。
            Err(err) if is(&err, ERROR_NO_MORE_ITEMS) || is(&err, ERROR_INVALID_OPERATION) => {
                return Ok(Vec::new());
            }
            Err(err) if is(&err, ERROR_TIMEOUT) => continue,
            Err(err) => return Err(err).context(t!("读取事件失败")),
        }
    }
}

/// 系统的事件对象，用来唤醒等待中的线程。
struct Signal(HANDLE);

// SAFETY: 事件对象可以在任意线程上设置、等待和关闭。
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}

impl Signal {
    fn new() -> Result<Self> {
        // SAFETY: 不传入任何指针。手动复位，初始为未触发。
        Ok(Self(unsafe { CreateEventW(None, true, false, None)? }))
    }

    fn set(&self) {
        // SAFETY: 句柄在 self 存活期间有效。
        unsafe {
            let _ = SetEvent(self.0);
        }
    }

    fn reset(&self) {
        // SAFETY: 同上。
        unsafe {
            let _ = ResetEvent(self.0);
        }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        // SAFETY: 句柄由 CreateEventW 返回，且只在这里关闭一次。
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// 正在进行的实时订阅，丢弃即停止。
pub struct Watch {
    stop: Arc<Signal>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.set();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// 订阅本机日志今后写入的记录。返回时订阅已经生效，`sink` 在单独的线程上调用。
pub fn watch(sink: impl Fn(Vec<Event>) + Send + 'static) -> Result<Watch> {
    let stop = Arc::new(Signal::new()?);
    let mut feeds = Vec::new();
    for channel in Channel::LOCAL.into_iter().chain(Channel::INSTALLS) {
        let ready = Signal::new()?;
        let (path, filter) = (HSTRING::from(channel.name()), wanted(channel));
        // SAFETY: 字符串在调用期间有效；ready 与订阅存放在一起，比订阅活得更久。
        let feed = unsafe {
            EvtSubscribe(
                None,
                Some(ready.0),
                &path,
                &filter,
                None,
                None,
                None,
                EvtSubscribeToFutureEvents.0,
            )
        };
        // 安装记录只是锦上添花，订阅不了也不影响其余的。
        if feed.is_err() && Channel::INSTALLS.contains(&channel) {
            continue;
        }
        let feed = feed.with_context(|| tf!("无法订阅{log}日志", log = channel.label()))?;
        feeds.push((Handle(feed), ready));
    }
    let halt = stop.clone();
    let sink = move |batch| {
        let batch = sift(batch);
        if !batch.is_empty() {
            sink(batch);
        }
    };
    let worker = std::thread::Builder::new()
        .name("event-watch".into())
        .spawn(move || {
            let mut waits = vec![halt.0];
            waits.extend(feeds.iter().map(|(_, ready)| ready.0));
            // 系统要等取空过一次之后，才会在有新记录时发信号，所以先各取一次。
            if feeds.iter().any(|(feed, _)| drain(feed, &sink).is_err()) {
                return;
            }
            loop {
                // SAFETY: 这些句柄由 halt 和 feeds 持有，等待期间不会关闭。
                let woke = unsafe { WaitForMultipleObjects(&waits, false, INFINITE) };
                let index = woke.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
                // 0 是停止信号；超出范围说明等待本身失败。
                let Some((feed, ready)) = index.checked_sub(1).and_then(|n| feeds.get(n)) else {
                    return;
                };
                // 先复位再取，取的途中到达的记录会重新触发，不会漏。
                ready.reset();
                if drain(feed, &sink).is_err() {
                    return;
                }
            }
        })?;
    Ok(Watch {
        stop,
        worker: Some(worker),
    })
}

/// 复用渲染上下文和缓冲区，避免每条记录都重新分配。
struct Reader {
    system: Handle,
    user: Handle,
    buffer: Vec<u64>,
    providers: HashMap<String, Arc<str>>,
}

impl Reader {
    fn new() -> Result<Self> {
        // SAFETY: 不传入任何指针。
        let (system, user) = unsafe {
            (
                Handle(EvtCreateRenderContext(None, EvtRenderContextSystem.0)?),
                Handle(EvtCreateRenderContext(None, EvtRenderContextUser.0)?),
            )
        };
        Ok(Self {
            system,
            user,
            buffer: vec![0; 1024],
            providers: HashMap::new(),
        })
    }

    fn event(&mut self, event: &Handle) -> Result<Event> {
        let count = render_values(&self.system, event, &mut self.buffer)?;
        let values = values(&self.buffer, count);
        if values.len() <= EvtSystemEventRecordId.0 as usize {
            bail!(t!("系统字段不完整"));
        }
        let at = |id: EVT_SYSTEM_PROPERTY_ID| &values[id.0 as usize];
        let name = text(at(EvtSystemProviderName));
        let provider = match self.providers.get(&name) {
            Some(known) => known.clone(),
            None => {
                let shared: Arc<str> = name.as_str().into();
                self.providers.insert(name, shared.clone());
                shared
            }
        };
        let channel = Channel::named(&text(at(EvtSystemChannel)));
        let id = number(at(EvtSystemEventID)) as u32;
        let level = Level::from_raw(number(at(EvtSystemLevel)) as u8);
        let record = number(at(EvtSystemEventRecordId));
        let time = filetime(number(at(EvtSystemTimeCreated)))?;

        let count = render_values(&self.user, event, &mut self.buffer)?;
        let data = self::values(&self.buffer, count).iter().map(text).collect();
        Ok(Event {
            channel,
            record,
            time,
            level,
            provider,
            id,
            data,
        })
    }
}

fn render_values(context: &Handle, event: &Handle, buffer: &mut Vec<u64>) -> Result<usize> {
    loop {
        let (mut used, mut count) = (0u32, 0u32);
        // SAFETY: 传入的字节数等于缓冲区实际大小；u64 保证 EVT_VARIANT 的对齐。
        let result = unsafe {
            EvtRender(
                Some(context.0),
                event.0,
                EvtRenderEventValues.0,
                (buffer.len() * 8) as u32,
                Some(buffer.as_mut_ptr().cast()),
                &mut used,
                &mut count,
            )
        };
        match result {
            Ok(()) => return Ok(count as usize),
            Err(err) if is(&err, ERROR_INSUFFICIENT_BUFFER) && used as usize > buffer.len() * 8 => {
                buffer.resize((used as usize).div_ceil(8), 0);
            }
            Err(err) => return Err(err.into()),
        }
    }
}

fn values(buffer: &[u64], count: usize) -> &[EVT_VARIANT] {
    assert!(count * size_of::<EVT_VARIANT>() <= buffer.len() * 8);
    // SAFETY: EvtRender 在缓冲区开头写入了 count 个 EVT_VARIANT，长度已在上面核对。
    unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast(), count) }
}

const ARRAY: u32 = 128;

/// 把数值类字段统一读成 u64；其他类型得 0。
fn number(value: &EVT_VARIANT) -> u64 {
    let v = &value.Anonymous;
    // SAFETY: 按 Type 指明的成员读取联合体。
    unsafe {
        match value.Type {
            3 => v.SByteVal as u64,
            4 => v.ByteVal as u64,
            5 => v.Int16Val as u64,
            6 => v.UInt16Val as u64,
            7 => v.Int32Val as u64,
            8 | 20 => v.UInt32Val as u64,
            9 => v.Int64Val as u64,
            10 | 17 | 21 => v.UInt64Val,
            16 => v.SizeTVal as u64,
            _ => 0,
        }
    }
}

fn text(value: &EVT_VARIANT) -> String {
    let v = &value.Anonymous;
    // SAFETY: 按 Type 指明的成员读取联合体；指针指向同一次 EvtRender 的缓冲区，此时仍然有效。
    unsafe {
        match value.Type {
            0 => String::new(),
            1 if v.StringVal.is_null() => String::new(),
            1 => String::from_utf16_lossy(v.StringVal.as_wide()),
            2 if v.AnsiStringVal.is_null() => String::new(),
            2 => String::from_utf8_lossy(v.AnsiStringVal.as_bytes()).into_owned(),
            3 => v.SByteVal.to_string(),
            5 => v.Int16Val.to_string(),
            7 => v.Int32Val.to_string(),
            9 => v.Int64Val.to_string(),
            4 | 6 | 8 | 10 | 16 => number(value).to_string(),
            11 => v.SingleVal.to_string(),
            12 => v.DoubleVal.to_string(),
            13 => v.BooleanVal.as_bool().to_string(),
            14 if v.BinaryVal.is_null() => String::new(),
            // 二进制只留开头，足够人工核对，也不会撑大内存。
            14 => std::slice::from_raw_parts(v.BinaryVal, value.Count.min(64) as usize)
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect(),
            15 if !v.GuidVal.is_null() => format!("{{{:?}}}", *v.GuidVal).to_lowercase(),
            17 => filetime(v.FileTimeVal).map_or_else(|_| String::new(), |t| t.to_string()),
            20 | 21 => format!("0x{:x}", number(value)),
            t if t == ARRAY | 1 && !v.StringArr.is_null() => {
                std::slice::from_raw_parts(v.StringArr, value.Count as usize)
                    .iter()
                    .filter(|s| !s.is_null())
                    .map(|s| String::from_utf16_lossy(s.as_wide()))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            _ => String::new(),
        }
    }
}

/// FILETIME（1601 年起的 100 纳秒数）转为时间戳。
fn filetime(ticks: u64) -> Result<Timestamp> {
    const TO_UNIX: i128 = 116_444_736_000_000_000;
    Ok(Timestamp::from_nanosecond((ticks as i128 - TO_UNIX) * 100)?)
}

/// 一条记录的系统原文：说明文字和 XML。说明按需读取，因为它比字段慢得多。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raw {
    /// 提供程序的说明资源可能已被卸载，这时为 None。
    pub message: Option<String>,
    pub xml: String,
}

pub fn read_raw(origin: &Origin, source: Source) -> Result<Raw> {
    let filter = HSTRING::from(format!("*[System[(EventRecordID={})]]", source.record));
    let filter = PCWSTR(filter.as_ptr());
    let (results, archive) = match origin {
        Origin::Local => {
            let path = HSTRING::from(source.channel.name());
            (query(&path, filter, EvtQueryChannelPath.0)?, None)
        }
        Origin::File(path) => {
            let path = HSTRING::from(&**path);
            (query(&path, filter, EvtQueryFilePath.0)?, Some(path))
        }
    };
    let mut reader = Reader::new()?;
    // 一个文件可以混有几个日志的记录，编号会重复，所以要核对日志名。
    loop {
        let batch = next(&results, 8)?;
        if batch.is_empty() {
            bail!(t!("找不到这条记录，可能已被系统清除"));
        }
        for handle in batch {
            let event = reader.event(&handle)?;
            if event.channel == source.channel {
                return Ok(Raw {
                    message: format_message(&event.provider, archive.as_ref(), &handle),
                    xml: render_xml(&handle)?,
                });
            }
        }
    }
}

fn render_xml(event: &Handle) -> Result<String> {
    let mut buffer = vec![0u16; 4096];
    loop {
        let (mut used, mut count) = (0u32, 0u32);
        // SAFETY: 传入的字节数等于缓冲区实际大小。
        let result = unsafe {
            EvtRender(
                None,
                event.0,
                EvtRenderEventXml.0,
                (buffer.len() * 2) as u32,
                Some(buffer.as_mut_ptr().cast()),
                &mut used,
                &mut count,
            )
        };
        match result {
            Ok(()) => return Ok(until_nul(&buffer)),
            Err(err) if is(&err, ERROR_INSUFFICIENT_BUFFER) && used as usize > buffer.len() * 2 => {
                buffer.resize((used as usize).div_ceil(2), 0);
            }
            Err(err) => return Err(err.into()),
        }
    }
}

/// 文件里可能自带说明文字；没有时再用本机上同名程序的。
fn format_message(provider: &str, archive: Option<&HSTRING>, event: &Handle) -> Option<String> {
    let provider = HSTRING::from(provider);
    let from = |archive: PCWSTR| {
        // SAFETY: 字符串在调用期间有效，返回的句柄由 Handle 负责关闭。
        let metadata = unsafe { EvtOpenPublisherMetadata(None, &provider, archive, 0, 0) };
        format_with(&Handle(metadata.ok()?), event)
    };
    archive
        .and_then(|path| from(PCWSTR(path.as_ptr())))
        .or_else(|| from(PCWSTR::null()))
}

fn format_with(metadata: &Handle, event: &Handle) -> Option<String> {
    let mut buffer = vec![0u16; 2048];
    loop {
        let mut used = 0u32;
        // SAFETY: 缓冲区长度由切片给出，used 指向有效内存。
        let result = unsafe {
            EvtFormatMessage(
                Some(metadata.0),
                Some(event.0),
                0,
                None,
                EvtFormatMessageEvent.0,
                Some(&mut buffer),
                &mut used,
            )
        };
        match result {
            Ok(()) => return Some(until_nul(&buffer).trim().to_owned()),
            Err(err) if is(&err, ERROR_INSUFFICIENT_BUFFER) && used as usize > buffer.len() => {
                buffer.resize(used as usize, 0);
            }
            Err(_) => return None,
        }
    }
}

fn until_nul(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// 一个日志能占多大。写满后系统会从最早的开始覆盖。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity {
    pub used: u64,
    pub limit: u64,
}

pub fn capacity(channel: Channel) -> Result<Capacity> {
    let path = HSTRING::from(channel.name());
    let mut value = EVT_VARIANT::default();
    let size = size_of::<EVT_VARIANT>() as u32;
    let mut used = 0u32;
    // SAFETY: 传入的字节数等于 value 的大小；这两项都是数字，不含指向别处的指针。
    unsafe {
        let log = Handle(EvtOpenLog(None, &path, EvtOpenChannelPath.0)?);
        EvtGetLogInfo(log.0, EvtLogFileSize, size, Some(&mut value), &mut used)?;
        let file = number(&value);
        let config = Handle(EvtOpenChannelConfig(None, &path, 0)?);
        EvtGetChannelConfigProperty(
            config.0,
            EvtChannelLoggingConfigMaxSize,
            0,
            size,
            Some(&mut value),
            &mut used,
        )?;
        Ok(Capacity {
            used: file,
            limit: number(&value),
        })
    }
}
