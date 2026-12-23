//! 单条记录的说明：哪些“错误”其实可以忽略，哪些值得看一眼。
//!
//! 只收录看过真实记录、或微软文档写明了含义的，其余的不猜。

use super::{SERVICES, closing};
use crate::codes;
use crate::model::{Event, Level};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remark {
    /// 通常不用管。
    pub ignorable: bool,
    pub text: String,
}

/// `events` 是这条记录所在的整份日志，从新到旧，用来判断当时是不是正在关机。
pub fn remark(events: &[Event], event: &Event) -> Option<Remark> {
    let provider = event.provider.to_ascii_lowercase();
    let provider = provider
        .strip_prefix("microsoft-windows-")
        .unwrap_or(&provider);
    let skip = |text: &str| {
        Some(Remark {
            ignorable: true,
            text: text.to_owned(),
        })
    };
    let look = |text: &str| {
        Some(Remark {
            ignorable: false,
            text: text.to_owned(),
        })
    };
    // 不管是谁写的，只要错误码说的是“正在关机”，就只是关机途中的动静。
    // 服务在关机途中被直接结束时没有错误码，要看随后是不是真的关了机。
    let stopped = event.provider.eq_ignore_ascii_case(SERVICES)
        && matches!(event.id, 7031 | 7034)
        && closing(events, event);
    if event.level != Level::Info && (stopped || shutting_down(event)) {
        return skip(t!(
            "写下它的时候系统正在关机，别的组件已经停了，所以才报错。重新开机后就没事。"
        ));
    }
    match (provider, event.id) {
        ("ndis", 10317) => skip(t!(
            "网卡的接口被移除时留下的说明，原文里也写了它不一定是错误。睡眠唤醒、开关 VPN 或虚拟网卡时都会出现。"
        )),
        ("distributedcom", 10016) => skip(t!(
            "后台组件想用一个没有权限的功能，被系统拒绝。微软说明这是设计如此，不影响使用。"
        )),
        ("distributedcom", 10005 | 10010) => skip(t!(
            "某个后台组件没有按时启动。偶尔出现不影响使用，系统需要时会再试。"
        )),
        ("windowsupdateclient", 20) => {
            let code = event.arg(0).and_then(codes::result)?;
            let known = codes::update(code)?;
            Some(Remark {
                ignorable: known.harmless,
                text: tf!(
                    "错误 {code}：{meaning}。{advice}。",
                    code = format!("0x{code:08X}"),
                    meaning = known.meaning,
                    advice = known.advice
                ),
            })
        }
        ("windows error reporting", 1001) => report(event),
        (".net runtime", 1022) => skip(t!(
            "一个性能分析工具想附加到 .NET 程序上，没有成功。程序本身照常运行。"
        )),
        ("perflib", _) => skip(t!(
            "某个软件的性能计数器没法读取，只影响性能监视，不影响使用。"
        )),
        ("bthusb", 5) => skip(t!(
            "蓝牙适配器有一次回应不符合预期，驱动已经跳过它。蓝牙设备没有断开的话不用管。"
        )),
        ("kernel-boot", 29) => skip(t!(
            "快速启动没有成功，这次改成了普通开机，只是慢一点，不影响使用。"
        )),
        ("kernel-pnp", 219) => skip(t!(
            "某个设备的驱动在开机时没有马上加载好，通常随后会自动重试。设备能用就不用管。"
        )),
        ("service control manager", 7026) => skip(t!(
            "有驱动没有在开机时加载。其中 dam 在台式机上常年如此；其他名字多半来自已经不用的软件。"
        )),
        ("restartmanager", 10006) => skip(t!(
            "安装程序想先关掉一个正在运行的程序，没有成功。最多是装完要重启一次。"
        )),
        ("sidebyside", 33 | 35 | 59 | 63 | 72 | 80) => {
            let file = event.arg(10).unwrap_or(t!("这个程序"));
            look(&match event.id {
                33 => tf!(
                    "{file} 需要的运行库没有找到。如果它打不开，安装对应的 Microsoft Visual C++ 运行库；能正常打开就不用管。",
                    file
                ),
                _ => tf!(
                    "{file} 自带的清单文件写得不合规范。它能正常打开就不用管，打不开就重装。",
                    file
                ),
            })
        }
        ("search", 3602 | 7040 | 7042) => skip(t!(
            "Windows 搜索的索引没法接着用，服务会自动重启并重建索引。这段时间里搜索可能找不全。"
        )),
        ("volmgr", 46 | 49) => look(t!(
            "系统没能为蓝屏转储做好准备，以后蓝屏可能不会留下转储文件。检查虚拟内存是否被关掉。"
        )),
        _ => None,
    }
}

/// 1115 和 0x8007045B 是同一个意思：正在关机。
fn shutting_down(event: &Event) -> bool {
    event.data.iter().any(|d| {
        let d = d.trim();
        d == "%%1115"
            || d.get(..10)
                .is_some_and(|s| s.eq_ignore_ascii_case("0x8007045b"))
    })
}

/// 错误报告的类型很多，大部分只是统计，不是出了问题。
fn report(event: &Event) -> Option<Remark> {
    let app = event.arg(5).unwrap_or(t!("某个程序"));
    let kind = event.arg(2)?;
    let text = if kind.starts_with("RADAR_PRE_LEAK") {
        tf!(
            "Windows 发现 {app} 的内存占用涨得比较快，记下来做统计。不代表它一定有问题；如果它一直越用越多，可以重启它。",
            app
        )
    } else if kind.starts_with("StoreAgent") {
        t!("Microsoft Store 的一次安装或更新没有完成，这是给微软的统计，会自动重试。").into()
    } else if kind == "crashpad_log" {
        tf!(
            "{app} 自带的错误上报组件留下的记录，不是 Windows 发现的故障。",
            app
        )
    } else {
        return None;
    };
    Some(Remark {
        ignorable: true,
        text,
    })
}
