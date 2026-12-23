//! 磁盘、显卡、内存等硬件和它们的驱动报告的问题。

use super::{DumpWindow, Incident, Kind, merge_bursts, mins};
use crate::model::Event;
use crate::{codes, lang};

pub(super) fn find(events: &[Event]) -> Vec<Incident> {
    let found = events
        .iter()
        .filter_map(|event| {
            let incident = disk(event)
                .or_else(|| device(event))
                .or_else(|| live_dump(event))
                .or_else(|| memory(event))?;
            Some(Incident {
                traced: driven(event),
                ..incident
            })
        })
        .collect();
    let mut found = merge_bursts(found, mins(10));
    for incident in &mut found {
        if incident.sources.len() > 1 {
            let count = incident.sources.len();
            let count = tf!("{count} 条", count);
            incident.facts.push((t!("连续记录"), count));
        }
    }
    found
}

/// 可能是驱动引起的，值得看看之前装过什么。坏块、内存出错和装了什么没有关系。
fn driven(event: &Event) -> bool {
    [
        "display",
        "nvlddmkm",
        "microsoft-windows-ndis",
        "bthusb",
        "storahci",
        "stornvme",
        "iastora",
        "iastorvd",
        "windows error reporting",
    ]
    .contains(&&*event.provider.to_ascii_lowercase())
}

/// 一条规则的固定文字：对象、标题、发生了什么、原因、建议。
type Story = [&'static str; 5];

fn told(event: &Event, note: String, [subject, title, what, cause, advice]: Story) -> Incident {
    Incident {
        subject: subject.into(),
        title: title.into(),
        note,
        what: what.into(),
        causes: vec![cause.into()],
        advice: vec![advice.into()],
        facts: vec![(t!("来源"), format!("{} {}", event.provider, event.id))],
        ..Incident::at(Kind::Hardware, event)
    }
}

/// `\\Device\\Harddisk0\\DR0` 里的 0，和“磁盘管理”里的编号一致。
fn disk_number(path: &str) -> Option<u32> {
    let at = path.to_ascii_lowercase().find("harddisk")? + "harddisk".len();
    let digits = &path[at..];
    let end = digits.find(|c: char| !c.is_ascii_digit());
    digits[..end.unwrap_or(digits.len())].parse().ok()
}

fn disk(event: &Event) -> Option<Incident> {
    let provider = event.provider.to_ascii_lowercase();
    let story: Story = match (provider.as_str(), event.id) {
        ("disk", 7 | 154) => [
            t!("磁盘坏块"),
            t!("磁盘有坏块"),
            t!("读写磁盘时遇到了坏块，这部分数据可能读不出来。"),
            t!("硬盘老化或损坏"),
            t!("尽快备份重要数据，再检查硬盘健康状态"),
        ],
        ("disk", 52) => [
            t!("硬盘预警"),
            t!("硬盘预告自己快要坏了"),
            t!("硬盘的自我检测认为它即将损坏，随时可能丢失数据。"),
            t!("硬盘老化或损坏"),
            t!("现在就备份数据，然后更换这块硬盘"),
        ],
        ("disk", 11) => [
            t!("磁盘控制器"),
            t!("磁盘控制器出错"),
            t!("磁盘控制器报告了错误。"),
            t!("数据线、接口或硬盘有问题"),
            t!("重新插好或更换数据线；仍然出现就先备份数据"),
        ],
        ("disk", 51 | 153) => [
            t!("磁盘读写"),
            t!("磁盘读写出现异常"),
            t!("磁盘的一次读写没有顺利完成，系统进行了重试。"),
            t!("硬盘、数据线或 USB 连接不稳定"),
            t!("确认是哪块硬盘；如果不是移动硬盘，先备份再检查健康状态"),
        ],
        ("storahci" | "stornvme" | "iastora" | "iastorvd", 129) => [
            t!("存储重置"),
            t!("硬盘没有及时响应"),
            t!("硬盘长时间没有响应，系统重置了它的连接。这会让电脑短暂卡住。"),
            t!("硬盘固件、存储驱动、数据线或节能设置有问题"),
            t!("更新硬盘固件和主板驱动；反复出现时先备份数据"),
        ],
        ("ntfs" | "microsoft-windows-ntfs", 55) => [
            t!("文件系统"),
            t!("文件系统有损坏"),
            t!("Windows 发现磁盘上的文件系统结构有损坏。"),
            t!("异常断电，或硬盘出现故障"),
            t!("先备份，再对该磁盘运行错误检查"),
        ],
        ("ntfs" | "microsoft-windows-ntfs", 50 | 140) => [
            t!("写入丢失"),
            t!("有数据没能写进磁盘"),
            t!("Windows 没能把缓存里的数据写进磁盘，那部分内容已经丢失。"),
            t!("移动硬盘或 U 盘没有安全弹出就拔掉，或者连接中断"),
            t!("检查当时正在写的文件；如果是固定硬盘，尽快备份并检查健康状态"),
        ],
        ("volsnap", 25 | 27 | 36) => [
            t!("还原点"),
            t!("还原点被系统删除"),
            t!(
                "系统没法继续保留卷影副本，已把它们删掉。这个盘之前的还原点和“以前的版本”不能再用。"
            ),
            t!("留给还原点的空间不够，或当时磁盘太忙"),
            t!("需要还原点的话，在“系统保护”里调大它能用的空间"),
        ],
        _ => return None,
    };
    let device = event.arg(if provider == "volsnap" { 1 } else { 0 });
    let number = device.and_then(disk_number);
    let note = match number {
        Some(number) => tf!("磁盘 {number}", number),
        None => device.unwrap_or_default().to_owned(),
    };
    let mut incident = told(event, note, story);
    // 几块硬盘同时出问题时要分得开。
    if number.is_some() {
        incident.subject = format!("{} · {}", incident.subject, incident.note);
        incident
            .advice
            .push(t!("在“磁盘管理”里能看到这个编号对应哪块硬盘").into());
    }
    if let Some(device) = device {
        incident.facts.push((t!("设备"), device.to_owned()));
    }
    Some(incident)
}

fn processor(event: &Event) -> String {
    tf!("处理器 APIC ID {id}", id = event.arg(1).unwrap_or_default())
}

fn device(event: &Event) -> Option<Incident> {
    let provider = event.provider.to_ascii_lowercase();
    let arg = |n: usize| event.arg(n).unwrap_or_default().to_owned();
    let (note, story): (String, Story) = match (provider.as_str(), event.id) {
        ("microsoft-windows-whea-logger", id @ (17 | 19 | 47)) => (
            match id {
                17 => arg(24),
                19 => processor(event),
                _ => String::new(),
            },
            [
                t!("已纠正的硬件错误"),
                t!("硬件错误（已自动纠正）"),
                t!("处理器、内存或 PCIe 设备报告了一个错误，硬件已自动纠正。"),
                t!("超频、供电或某个设备接触不良"),
                t!("偶尔出现可以忽略；大量出现时先取消超频，再更新主板 BIOS"),
            ],
        ),
        ("microsoft-windows-whea-logger", id @ (1 | 18 | 20 | 46)) => (
            if id == 18 {
                processor(event)
            } else {
                String::new()
            },
            [
                t!("严重硬件错误"),
                t!("严重硬件错误"),
                t!("处理器、内存或 PCIe 设备报告了无法纠正的错误。"),
                t!("超频不稳定、温度过高，或硬件有故障"),
                t!("先取消超频并检查温度；仍然出现就逐一排查内存和处理器"),
            ],
        ),
        ("display", 4101) => (
            arg(0),
            [
                t!("显卡驱动"),
                t!("显卡驱动停止响应"),
                t!("显卡驱动一度没有响应，系统已将它恢复。当时屏幕可能黑了一下。"),
                t!("显卡驱动有缺陷、超频或显卡过热"),
                t!("更新显卡驱动，取消显卡超频"),
            ],
        ),
        ("nvlddmkm", 13 | 14 | 153) => (
            arg(1),
            [
                t!("显卡驱动"),
                t!("显卡驱动报告错误"),
                t!("NVIDIA 显卡驱动记下了一个错误。当时画面可能卡住、花屏或闪黑。"),
                t!("显卡驱动有缺陷、超频不稳定或显卡过热"),
                t!("更新显卡驱动，取消显卡超频；只在某个游戏里出现时先更新那个游戏"),
            ],
        ),
        ("microsoft-windows-ndis", 10400) => (
            arg(3),
            [
                t!("网卡重置"),
                t!("网卡被重置"),
                t!("网卡没有正常工作，系统把它重置了。网络会短暂中断。"),
                t!("网卡驱动有缺陷，或网卡节能设置有问题"),
                t!("更新网卡驱动；反复出现时，在设备管理器里关掉它的节能选项"),
            ],
        ),
        ("bthusb", 17) => (
            String::new(),
            [
                t!("蓝牙适配器"),
                t!("蓝牙适配器停止工作"),
                t!("蓝牙适配器出错，系统停用了它。蓝牙设备会全部断开。"),
                t!("蓝牙驱动有缺陷，或适配器接触不良"),
                t!("重启电脑；反复出现时更新蓝牙驱动，USB 适配器换一个接口"),
            ],
        ),
        ("microsoft-windows-memorydiagnostics-results", 1102 | 1202) => (
            String::new(),
            [
                t!("内存检测"),
                t!("内存检测发现错误"),
                t!("Windows 内存诊断查出内存有硬件错误。这会造成蓝屏、程序崩溃和文件损坏。"),
                t!("内存条损坏、没插好，或内存超频不稳定"),
                t!("先恢复内存默认频率并重新插好；再测仍有错误，就逐条测试并更换坏的那条"),
            ],
        ),
        _ => return None,
    };
    Some(told(event, note, story))
}

/// 内核出了问题但救了回来，没有蓝屏，只在错误报告里留下代码。
fn live_dump(event: &Event) -> Option<Incident> {
    if !event.is("Windows Error Reporting", 1001) || event.arg(2) != Some("LiveKernelEvent") {
        return None;
    }
    let code = codes::hex(event.arg(5)?)?;
    let name = codes::bugcheck(code).map_or("", |(name, _)| name);
    let story: Story = if name.starts_with("VIDEO_") {
        [
            t!("显卡驱动"),
            t!("显卡一度停止响应"),
            t!("显卡没有及时完成工作，系统重置了它，没有蓝屏。当时画面可能卡住或闪黑。"),
            t!("显卡驱动有缺陷、超频不稳定或显卡过热"),
            t!("更新显卡驱动，取消显卡超频；只在某个程序里出现时先更新那个程序"),
        ]
    } else if name.starts_with("BUGCODE_USB") {
        [
            t!("USB 控制器"),
            t!("USB 控制器出错"),
            t!("USB 控制器或某个 USB 设备出错，系统把它恢复了，没有蓝屏。"),
            t!("USB 设备、线材或主板芯片组驱动有问题"),
            t!("回想当时插拔或使用了哪个 USB 设备，换一个接口再试"),
        ]
    } else {
        [
            t!("内核错误"),
            t!("系统内核出过一次错"),
            t!("Windows 内核或某个驱动出错，系统自己恢复了，没有蓝屏。"),
            t!("驱动程序有缺陷"),
            t!("偶尔一次可以忽略；反复出现时更新主板、显卡和网卡驱动"),
        ]
    };
    let mut incident = told(event, name.to_owned(), story);
    if incident.note.is_empty() {
        incident.note = format!("0x{code:X}");
    }
    let label = codes::bugcheck_label(code);
    incident.facts.insert(0, (t!("错误代码"), label));
    incident.dump = Some(DumpWindow {
        from: event.time - mins(120),
        to: event.time + mins(2),
        expected: true,
    });
    // 错误报告常常过一会儿才写，不能当作准确的时刻。
    incident
        .facts
        .push((t!("时间"), t!("写错误报告的时刻，出错会更早一点").into()));
    Some(incident)
}

fn memory(event: &Event) -> Option<Incident> {
    if !event.is("Microsoft-Windows-Resource-Exhaustion-Detector", 2004) {
        return None;
    }
    // 从第 20 个参数起，每 7 个描述一个程序：名称、PID、启动时间、占用字节数……
    let heavy: Vec<_> = (0..3)
        .filter_map(|n| {
            let at = 20 + n * 7;
            let bytes: f64 = event.arg(at + 3)?.parse().ok()?;
            let size = bytes / f64::from(1 << 30);
            let size = format!("{size:.1}").replace('.', tc!("小数点", "."));
            Some((event.arg(at)?, format!("{size} GiB")))
        })
        .collect();
    let list: Vec<_> = heavy
        .iter()
        .map(|(name, size)| format!("{name} {size}"))
        .collect();
    let first = heavy.first().map_or("", |(name, _)| name);
    let mut incident = told(
        event,
        first.to_owned(),
        [
            t!("内存不足"),
            t!("内存不够用了"),
            t!("内存和虚拟内存几乎用尽。这时程序会变得很慢，也可能崩溃。"),
            t!("某个程序占用过多内存，或者内存在慢慢泄漏"),
            t!("关掉占用最多的程序；经常出现时让系统自动管理虚拟内存，或加装内存"),
        ],
    );
    if !list.is_empty() {
        incident
            .facts
            .insert(0, (t!("占用最多"), lang::list(&list)));
    }
    Some(incident)
}
