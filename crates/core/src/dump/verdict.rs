//! 从转储里能看出什么。只说看得出来的，看不出就明说。

use super::{Dump, Form, Maker, Module};
use crate::diagnose::span;
use crate::{codes, lang};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// 出错的指令就在它里面。
    Fault,
    /// 系统在参数里直接指明了它。
    Named,
    /// 只在出错线程的栈上出现过。
    Stack,
}

/// 可能有关的驱动。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suspect {
    pub name: String,
    pub place: Place,
    pub maker: Option<Maker>,
}

impl Suspect {
    /// `nvlddmkm.sys（NVIDIA Corporation）`
    pub fn label(&self) -> String {
        match &self.maker {
            Some(maker) => lang::aside(&self.name, &maker.company),
            None => self.name.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Verdict {
    /// 一句话的结论。
    pub headline: String,
    pub reasons: Vec<String>,
    pub advice: Vec<String>,
    pub facts: Vec<(&'static str, String)>,
    /// 最可疑的在前。
    pub suspects: Vec<Suspect>,
}

/// `maker` 用来查一个驱动是谁做的，平时就是 [`super::maker`]。
pub fn judge(dump: &Dump, maker: impl Fn(&str) -> Option<Maker>) -> Verdict {
    // 小型转储里的代码会带上标志位，例如 0x1000007E 就是 0x7E。
    let code = dump.code & 0x0FFF_FFFF;
    let suspects = if hardware(code) {
        Vec::new()
    } else {
        suspects(dump, code, maker)
    };
    let mut reasons = Vec::new();
    let mut advice = Vec::new();
    if let Some(text) = detail(code, &dump.params) {
        reasons.push(text.to_owned());
    }
    let headline = match suspects.first() {
        _ if hardware(code) => {
            reasons.push(
                t!("这个代码由处理器或主板直接报告，当时在运行哪个驱动没有参考价值。").into(),
            );
            advice.push(t!("先取消处理器和内存超频，检查温度和供电").into());
            advice.push(t!("仍然出现就逐条测试内存，并更新主板 BIOS").into());
            t!("硬件报告了错误，不是某个驱动的问题").to_owned()
        }
        Some(first) => {
            let (name, driver) = (&first.name, first.label());
            // 全角括号后面不用再空格。
            let tight = |text: String| text.replace("） ", "）");
            advice.push(match &first.maker {
                Some(maker) if !maker.product.is_empty() => {
                    // 有的厂商把版本号也写进名称里：“… Driver, Version 621.40”。
                    let product = maker.product.split(", Version").next();
                    let product = product.unwrap_or(&maker.product);
                    tf!("更新“{product}”；如果最近刚更新过，退回上一版", product)
                }
                _ => tf!("查清 {name} 属于哪个软件或设备，更新或卸载它", name),
            });
            match first.place {
                Place::Fault => {
                    reasons.push(tf!("出错的指令就在 {name} 里。", name));
                    tight(tf!("很可能是 {driver} 引起的", driver))
                }
                Place::Named => {
                    reasons.push(tf!("系统记下的出错驱动是 {name}。", name));
                    tight(tf!("很可能和 {driver} 有关", driver))
                }
                Place::Stack => {
                    reasons.push(tf!(
                        "出错的线程上有 {name} 的痕迹，但出错的指令不在它里面，它也可能只是碰巧经过。",
                        name
                    ));
                    advice.push(t!("只有一次时先观察；几次蓝屏都指向它，才能认定").into());
                    tight(tf!("可能和 {driver} 有关，还不能确定", driver))
                }
            }
        }
        None if dump.form == Form::Large => {
            reasons.push(
                t!("这是完整或内核转储，Klio 只读取了其中的代码和参数，没有分析驱动。").into(),
            );
            advice
                .push(t!("C:\\Windows\\Minidump 里通常有同一次蓝屏的小型转储，打开那一份").into());
            t!("只看得到蓝屏代码").to_owned()
        }
        None if dump.modules.is_empty() => {
            reasons.push(t!("转储里没有驱动列表，可能没有写完整。").into());
            t!("只看得到蓝屏代码").to_owned()
        }
        None => {
            reasons.push(
                t!("出错的线程上只有 Windows 自己的组件。多半是别的驱动或内存先写坏了数据，系统后来才发现。")
                    .into(),
            );
            advice.push(t!("运行 Windows 内存诊断；反复蓝屏时对比几次的代码是否相同").into());
            t!("看不出是哪个驱动").to_owned()
        }
    };
    if corrupted(code) && !suspects.is_empty() {
        reasons.push(
            t!("这个代码表示内存里的数据已经被写坏，发现问题的地方不一定就是写坏它的地方。").into(),
        );
    }

    let mut facts = vec![(t!("蓝屏代码"), codes::bugcheck_label(u64::from(code)))];
    let params = dump.params.map(|p| format!("0x{p:X}"));
    facts.push((t!("参数"), lang::list(&params)));
    if let Some(module) = dump.module_at(dump.instruction) {
        facts.push((t!("出错位置"), place(module, dump.instruction)));
    }
    facts.push((t!("蓝屏前运行了"), span(dump.uptime)));
    facts.push((t!("系统版本"), dump.build.to_string()));
    if !dump.modules.is_empty() {
        facts.push((
            t!("已加载驱动"),
            tf!("{count} 个", count = dump.modules.len()),
        ));
    }
    for suspect in &suspects {
        let version = suspect.maker.as_ref().map(|m| m.version.as_str());
        let version = version.filter(|v| !v.is_empty());
        // 版本取自现在磁盘上的文件，蓝屏之后可能更新过。
        let driver = suspect.label();
        let text = match version {
            Some(version) => tf!("{driver}，现在的版本 {version}", driver, version),
            None => driver,
        };
        facts.push((t!("可疑的驱动"), text));
    }
    Verdict {
        headline,
        reasons,
        advice,
        facts,
        suspects,
    }
}

fn place(module: &Module, address: u64) -> String {
    format!("{}+0x{:X}", module.name, address - module.base)
}

/// 错误来自硬件本身，当时在运行什么代码只是碰巧。
fn hardware(code: u32) -> bool {
    matches!(code, 0x80 | 0x9C | 0x101 | 0x124 | 0x12B)
}

/// 发现得晚：数据早已被写坏。
fn corrupted(code: u32) -> bool {
    matches!(
        code,
        0x19 | 0x1A | 0x4E | 0xC1 | 0xC2 | 0xC5 | 0xDE | 0x109 | 0x139 | 0x13A
    )
}

/// 哪个参数是出错指令的地址，见微软的蓝屏代码说明。
fn blamed(code: u32, params: &[u64; 4]) -> Option<(u64, Place)> {
    Some(match code {
        0x1E | 0x3B | 0x7E | 0x8E => (params[1], Place::Fault),
        0x50 | 0xCE | 0xD5 => (params[2], Place::Fault),
        0x0A | 0xC5 | 0xD1 => (params[3], Place::Fault),
        0x116 | 0x117 => (params[1], Place::Named),
        _ => return None,
    })
}

fn suspects(dump: &Dump, code: u32, maker: impl Fn(&str) -> Option<Maker>) -> Vec<Suspect> {
    const SHOWN: usize = 3;
    let mut out: Vec<Suspect> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let direct = blamed(code, &dump.params);
    let instruction = Some((dump.instruction, Place::Fault));
    let traces = dump.stack.iter().map(|&word| (word, Place::Stack));
    for (address, place) in direct.into_iter().chain(instruction).chain(traces) {
        let Some(module) = dump.module_at(address) else {
            continue;
        };
        if seen.contains(&module.name.as_str()) {
            continue;
        }
        seen.push(&module.name);
        let maker = maker(&module.name);
        let ours = match &maker {
            Some(maker) => maker.is_microsoft(),
            None => part_of_windows(&module.name),
        };
        if !ours {
            out.push(Suspect {
                name: module.name.clone(),
                place,
                maker,
            });
            if out.len() == SHOWN {
                break;
            }
        }
    }
    out
}

/// 本机查不到时用：转储里几乎一定会有、又确定属于 Windows 的组件。
fn part_of_windows(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "ntoskrnl",
        "ntkrnlmp",
        "hal",
        "kdcom",
        "ci",
        "cng",
        "clfs",
        "tm",
        "pshed",
        "bootvid",
        "fltmgr",
        "ksecdd",
        "ksecpkg",
        "msrpc",
        "wdf01000",
        "wdfldr",
        "wppRecorder",
        "acpi",
        "acpiex",
        "pci",
        "pcw",
        "partmgr",
        "volmgr",
        "volmgrx",
        "volume",
        "volsnap",
        "mountmgr",
        "storport",
        "storahci",
        "stornvme",
        "spaceport",
        "classpnp",
        "disk",
        "crashdmp",
        "ntfs",
        "refs",
        "fastfat",
        "fileinfo",
        "wof",
        "fvevol",
        "rdyboost",
        "iorate",
        "ndis",
        "netio",
        "tcpip",
        "fwpkclnt",
        "afd",
        "tdx",
        "http",
        "netbt",
        "nsiproxy",
        "srv2",
        "srvnet",
        "mrxsmb",
        "rdbss",
        "mup",
        "win32k",
        "win32kbase",
        "win32kfull",
        "win32ksgd",
        "dxgkrnl",
        "dxgmms1",
        "dxgmms2",
        "watchdog",
        "basicdisplay",
        "basicrender",
        "cdd",
        "monitor",
        "usbport",
        "usbhub",
        "usbhub3",
        "usbxhci",
        "ucx01000",
        "usbccgp",
        "hidusb",
        "hidclass",
        "hidparse",
        "kbdhid",
        "kbdclass",
        "mouhid",
        "mouclass",
        "i8042prt",
        "portcls",
        "drmk",
        "ks",
        "hdaudbus",
        "hdaudio",
        "usbaudio",
        "usbaudio2",
        "intelppm",
        "amdppm",
        "processr",
        "wdfilter",
        "wdnisdrv",
        "vmbus",
        "winhv",
        "hvix64",
        "hvax64",
        "securekernel",
        "skci",
    ];
    let lower = name.to_ascii_lowercase();
    let stem = lower.rsplit_once('.').map_or(&*lower, |(stem, _)| stem);
    // 写转储时系统会把存储驱动复制一份，名字前面加上 dump_。
    let stem = stem.strip_prefix("dump_").unwrap_or(stem);
    NAMES.iter().any(|known| known.eq_ignore_ascii_case(stem))
}

/// 参数里能直接读出的含义，见微软的蓝屏代码说明。
fn detail(code: u32, params: &[u64; 4]) -> Option<&'static str> {
    Some(match (code, params[0]) {
        (0x9F, 3) => t!("某个设备太久没有完成睡眠、唤醒或关机的请求。"),
        (0x124, 0) => t!("处理器报告了机器检查错误，常见于处理器、内存或供电。"),
        (0x124, 4) => t!("PCIe 设备报告了无法纠正的错误，常见于显卡、固态硬盘或它们的插槽。"),
        (0x133, 0) => t!("某个驱动的一次后台处理超过了时限。"),
        (0x133, 1) => t!("系统长时间忙于驱动的后台处理，抽不出身。"),
        (0x7A, _) => match params[1] as u32 {
            0xC000_009C => t!("读取硬盘时遇到坏块。"),
            0xC000_009D | 0xC000_000E => t!("读取时硬盘掉线了，检查连接和供电。"),
            0xC000_0185 => t!("读取硬盘时出错，常见于数据线或接口接触不良。"),
            _ => return None,
        },
        _ => return None,
    })
}
