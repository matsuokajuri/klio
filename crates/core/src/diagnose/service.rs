//! 后台服务启动失败或意外停止。

use jiff::SignedDuration;

use super::{Incident, Kind, SERVICES, closing, merge_bursts};
use crate::model::Event;
use crate::{codes, lang};

/// 正在关机时，服务和依赖它的程序会报这个错。
const SHUTTING_DOWN: &str = "1115";

pub(super) fn find(events: &[Event]) -> Vec<Incident> {
    let found = events
        .iter()
        .filter_map(|event| Some((event, service(event).or_else(|| shadow_copy(event))?)))
        .filter(|(event, _)| !closing(events, event))
        .map(|(_, incident)| incident)
        .collect();
    // 同一次失败常常写两条：先说为什么停，再说会重新启动它。
    merge_bursts(found, SignedDuration::from_secs(10))
}

fn service(event: &Event) -> Option<Incident> {
    if !event.provider.eq_ignore_ascii_case(SERVICES) {
        return None;
    }
    // 等待超时的两条，第一个参数是毫秒数，第二个才是服务名。
    let name = match event.id {
        7009 | 7011 => event.arg(1)?,
        _ => event.arg(0)?,
    };
    let mut facts = Vec::new();
    let mut error = |index: usize| {
        if let Some((code, text)) = event.arg(index).and_then(codes::win32) {
            facts.push((t!("错误代码"), lang::aside(code, text)));
        }
    };
    let mut cause = t!("服务所属的软件有缺陷，或它依赖的组件不可用").to_owned();
    let mut advice = t!("如果相关软件工作正常，可以忽略；否则更新或重装那个软件");
    let (note, what) = match event.id {
        7031 | 7034 => {
            if let Some(count) = event.arg(1) {
                facts.push((t!("本次开机累计"), tf!("{count} 次", count)));
            }
            (t!("意外终止"), tf!("服务“{name}”意外终止。", name))
        }
        7000 | 7023 => {
            if event.arg(1)?.trim_start_matches('%') == SHUTTING_DOWN {
                return None;
            }
            error(1);
            if event.id == 7000 {
                (t!("启动失败"), tf!("服务“{name}”没能启动。", name))
            } else {
                (t!("出错停止"), tf!("服务“{name}”出错后停止。", name))
            }
        }
        7001 => {
            let needs = event.arg(1)?;
            error(2);
            cause = tf!("它依赖的服务“{needs}”没有启动成功", needs);
            advice = t!("先解决它依赖的那个服务，这一个通常会跟着恢复");
            facts.push((t!("依赖的服务"), needs.to_owned()));
            (t!("启动失败"), tf!("服务“{name}”没能启动。", name))
        }
        7009 | 7011 | 7022 => {
            if let Some(ms) = event.arg(0).and_then(|s| s.parse::<i64>().ok()) {
                facts.push((t!("等待了"), super::span(SignedDuration::from_millis(ms))));
            }
            cause = t!("当时磁盘或处理器很忙，或者服务自己卡住了").into();
            advice = t!("刚开机时偶尔一次可以忽略；反复出现时更新它所属的软件");
            (t!("没有响应"), tf!("服务“{name}”迟迟没有响应。", name))
        }
        // 7024 的代码由服务自己定义，不能当作系统错误码解释。
        7024 => {
            if let Some(code) = event.arg(1) {
                facts.push((
                    t!("服务自定义代码"),
                    code.trim_start_matches('%').to_owned(),
                ));
            }
            (t!("出错停止"), tf!("服务“{name}”出错后停止。", name))
        }
        7038 => {
            error(2);
            if let Some(account) = event.arg(1) {
                facts.push((t!("登录账户"), account.to_owned()));
            }
            cause = t!("账户的密码改过，或者账户被停用、没有登录权限").into();
            advice = t!("在“服务”管理工具里打开它的属性，重新填写登录账户的密码");
            (
                t!("登录失败"),
                tf!("服务“{name}”没能用指定的账户登录。", name),
            )
        }
        _ => return None,
    };
    Some(Incident {
        subject: name.to_owned(),
        title: name.to_owned(),
        note: note.into(),
        what,
        causes: vec![cause],
        advice: vec![advice.into()],
        facts,
        ..Incident::at(Kind::Service, event)
    })
}

/// 卷影复制负责还原点和多数备份软件的快照。
fn shadow_copy(event: &Event) -> Option<Incident> {
    if !event.provider.eq_ignore_ascii_case("VSS") || !matches!(event.id, 8193 | 12289 | 12293) {
        return None;
    }
    // 8193 在关机途中、或后台组件没有权限时也会写，都不影响备份。
    let harmless = ["0x8007045b", "0x80070005"];
    if event.data.iter().any(|d| {
        let lower = d.trim_start().to_ascii_lowercase();
        harmless.iter().any(|code| lower.starts_with(code))
    }) {
        return None;
    }
    let mut facts = Vec::new();
    if let Some(call) = event.arg(0) {
        facts.push((t!("出错的步骤"), call.to_owned()));
    }
    let error = event.data.iter().find(|d| d.trim_start().starts_with("0x"));
    if let Some(error) = error {
        facts.push((t!("错误"), error.trim().to_owned()));
    }
    Some(Incident {
        subject: t!("卷影复制").into(),
        title: t!("卷影复制出错").into(),
        note: t!("还原点或备份可能没做成").into(),
        what: t!("负责生成还原点和备份快照的服务出错了，当时的备份可能没有完成。").into(),
        causes: vec![
            t!("磁盘空间不足，或者两个备份软件同时在运行").into(),
            t!("备份软件的组件损坏或没有卸载干净").into(),
        ],
        advice: vec![t!("打开备份软件，确认最近一次备份是否成功；没有就手动再做一次").into()],
        facts,
        ..Incident::at(Kind::Service, event)
    })
}
