//! 用取自真实日志的字段顺序构造事件，检查诊断规则。

use jiff::{Timestamp, tz::TimeZone};
use klio_core::{Channel, Event, Incident, Kind, Level, by_day, diagnose};

fn event(time: &str, record: u64, provider: &str, id: u32, data: &[&str]) -> Event {
    Event {
        channel: Channel::SYSTEM,
        record,
        time: time.parse::<Timestamp>().unwrap(),
        level: Level::Error,
        provider: provider.into(),
        id,
        data: data.iter().map(|s| s.to_string()).collect(),
    }
}

fn run(mut events: Vec<Event>) -> Vec<Incident> {
    events.sort_by_key(|e| std::cmp::Reverse(e.time));
    diagnose(&events, &TimeZone::UTC)
}

fn fact<'a>(incident: &'a Incident, label: &str) -> Option<&'a str> {
    let found = incident.facts.iter().find(|(l, _)| *l == label);
    found.map(|(_, v)| v.as_str())
}

const POWER: &str = "Microsoft-Windows-Kernel-Power";
const GENERAL: &str = "Microsoft-Windows-Kernel-General";
const BUGCHECK: &str = "Microsoft-Windows-WER-SystemErrorReporting";

fn power_loss(bugcheck: &str) -> Vec<Event> {
    vec![
        event("2026-12-15T18:14:24Z", 1, "googledrivefs", 1, &["mounted"]),
        event("2026-12-16T09:50:24Z", 2, GENERAL, 12, &["10"]),
        event(
            "2026-12-16T09:50:29Z",
            4,
            POWER,
            41,
            &[bugcheck, "0x0", "0x0", "0x0", "0x0", "6", "0"],
        ),
        event(
            "2026-12-16T09:50:43Z",
            3,
            "EventLog",
            6008,
            &["3:06:08", "2026/12/16"],
        ),
    ]
}

#[test]
fn unexpected_stop_is_one_incident() {
    let found = run(power_loss("0"));
    assert_eq!(found.len(), 1);
    let stop = &found[0];
    assert_eq!(stop.kind, Kind::Stop);
    assert_eq!(stop.title, "电脑没有正常关机");
    // 记在真正停下的时刻，而不是重新开机后写下记录的时刻。
    assert_eq!(stop.time, "2026-12-15T18:14:24Z".parse().unwrap());
    assert_eq!(stop.until, Some("2026-12-16T09:50:24Z".parse().unwrap()));
    // 以最后一条日志为准，而不是 6008 里偏早的心跳时间。
    assert_eq!(fact(stop, "最后一条日志"), Some("12-15 18:14:24"));
    assert_eq!(fact(stop, "中断时长"), Some("15 小时 36 分"));
    let records: Vec<_> = stop.sources.iter().map(|s| s.record).collect();
    assert_eq!(records, [4, 3]);
}

#[test]
fn sleep_field_alone_is_not_evidence() {
    let stop = &run(power_loss("0"))[0];
    assert!(!stop.what.contains("睡眠") && !stop.what.contains("关机流程"));
}

#[test]
fn shutdown_request_before_stop_changes_the_story() {
    let mut events = power_loss("0");
    events.push(event(
        "2026-12-15T18:10:00Z",
        0,
        "User32",
        1074,
        &["StartMenu"],
    ));
    let found = run(events);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "关机过程没有完成");
}

#[test]
fn blue_screen_code_is_read_as_decimal_from_41() {
    // 41 用十进制记录代码：159 = 0x9F。
    let found = run(power_loss("159"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "电脑蓝屏");
    assert_eq!(
        fact(&found[0], "蓝屏代码"),
        Some("0x0000009F DRIVER_POWER_STATE_FAILURE")
    );
}

#[test]
fn blue_screen_without_41_uses_hex_from_1001() {
    let found = run(vec![event(
        "2026-12-16T09:51:00Z",
        9,
        BUGCHECK,
        1001,
        &["0x00000124 (0x0, 0x1, 0x2, 0x3)", r"C:\WINDOWS\MEMORY.DMP"],
    )]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].note, "WHEA_UNCORRECTABLE_ERROR");
    assert_eq!(fact(&found[0], "转储文件"), Some(r"C:\WINDOWS\MEMORY.DMP"));
}

fn crash(time: &str, record: u64, app: &str, module: &str, code: &str) -> Event {
    let path = format!(r"C:\Apps\{app}");
    event(
        time,
        record,
        "Application Error",
        1000,
        &[
            app, "1.0", "0", module, "2.0", "0", code, "0", "0x1", "0x2", &path, "m", "guid",
        ],
    )
}

#[test]
fn dotnet_details_merge_into_the_native_crash() {
    let text = "Application: Demo.exe\nCoreCLR Version: 10.0\nDescription: The process was terminated.\n\
                Exception Info: System.UriFormatException: Invalid URI";
    let found = run(vec![
        crash(
            "2026-12-20T10:00:02Z",
            2,
            "Demo.exe",
            "KERNELBASE.dll",
            "e0434352",
        ),
        event("2026-12-20T10:00:00Z", 1, ".NET Runtime", 1026, &[text]),
    ]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].note, "UriFormatException");
    assert_eq!(found[0].sources.len(), 2);

    // 连续崩溃两次、只有一次留下 1000：仍然是两次，详情也不重复。
    let found = run(vec![
        crash("2026-12-20T10:00:02Z", 3, "Demo.exe", "unknown", "e0434352"),
        event("2026-12-20T10:00:01Z", 2, ".NET Runtime", 1026, &[text]),
        event("2026-12-20T09:59:50Z", 1, ".NET Runtime", 1026, &[text]),
    ]);
    assert_eq!(found.len(), 2);
    for i in &found {
        assert_eq!(i.facts.iter().filter(|(l, _)| *l == ".NET 异常").count(), 1);
        assert_eq!(fact(i, "出错模块"), None);
    }

    // 隔得太久就是两次崩溃。
    let found = run(vec![
        crash(
            "2026-12-20T10:05:00Z",
            2,
            "Demo.exe",
            "KERNELBASE.dll",
            "e0434352",
        ),
        event("2026-12-20T10:00:00Z", 1, ".NET Runtime", 1026, &[text]),
    ]);
    assert_eq!(found.len(), 2);
}

#[test]
fn unrelated_ids_and_providers_are_ignored() {
    let found = run(vec![
        event("2026-12-20T10:00:00Z", 1, "Other", 41, &["159"]),
        event(
            "2026-12-20T10:00:00Z",
            2,
            "Windows Error Reporting",
            1001,
            &["x"],
        ),
        event(
            "2026-12-20T10:00:00Z",
            3,
            "Service Control Manager",
            7036,
            &["svc", "running"],
        ),
        event("2026-12-20T10:00:00Z", 4, "Application Error", 1000, &[]),
    ]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn service_error_codes_are_translated_only_when_they_are_system_codes() {
    let found = run(vec![
        event(
            "2026-12-20T10:00:02Z",
            1,
            "Service Control Manager",
            7023,
            &["Maps", "%%50"],
        ),
        event(
            "2026-12-20T10:00:01Z",
            2,
            "Service Control Manager",
            7024,
            &["Custom", "%%50"],
        ),
    ]);
    assert!(fact(&found[0], "错误代码").unwrap().starts_with("50（"));
    assert_eq!(fact(&found[1], "服务自定义代码"), Some("50"));
    assert_eq!(fact(&found[1], "错误代码"), None);
}

#[test]
fn repeats_on_one_day_share_a_row() {
    let found = run(vec![
        crash("2026-12-20T10:00:00Z", 1, "A.exe", "A.exe", "c0000005"),
        crash("2026-12-20T11:00:00Z", 2, "B.exe", "ntdll.dll", "c0000374"),
        crash("2026-12-20T12:00:00Z", 3, "a.EXE", "A.exe", "c0000005"),
        crash("2026-12-21T12:00:00Z", 4, "A.exe", "A.exe", "c0000005"),
    ]);
    let picked: Vec<usize> = (0..found.len()).collect();
    let days = by_day(&found, &picked, &TimeZone::UTC);
    let sizes: Vec<Vec<usize>> = days
        .iter()
        .map(|d| d.groups.iter().map(|g| g.members.len()).collect())
        .collect();
    assert_eq!(sizes, [vec![1], vec![2, 1]]);
}

#[test]
fn search_ignores_case_and_handles_chinese() {
    let e = event(
        "2026-12-20T10:00:00Z",
        1,
        "Disk",
        7,
        &["设备 HarddiskVolume3 有坏块"],
    );
    for needle in ["harddisk", "坏块", "disk", "7", ""] {
        assert!(e.matches(needle), "{needle}");
    }
    assert!(!e.matches("77") && !e.matches("网络"));
}
