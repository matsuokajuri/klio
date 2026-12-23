//! 用取自真实日志的字段顺序构造事件，检查诊断规则。

use jiff::{Timestamp, tz::TimeZone};
use klio_core::{Channel, Event, Incident, Kind, Level, by_day, changes, diagnose, remark};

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

const SERVICES: &str = "Service Control Manager";
const UPDATES: &str = "Microsoft-Windows-WindowsUpdateClient";
const REPORTS: &str = "Windows Error Reporting";

#[test]
fn stops_minutes_apart_keep_their_own_records() {
    let mut events = Vec::new();
    for (n, minute, code) in [(0, 0, "159"), (10, 4, "80")] {
        let at = |s: u32| format!("2026-12-16T09:{:02}:{s:02}Z", minute + 1);
        events.push(event(&at(0), n, "googledrivefs", 1, &["running"]));
        events.push(event(&at(20), n + 1, GENERAL, 12, &["10"]));
        events.push(event(&at(25), n + 2, POWER, 41, &[code, "0x0"]));
        events.push(event(&at(30), n + 3, "EventLog", 6008, &["x"]));
    }
    let found = run(events);
    let records: Vec<Vec<u64>> = found
        .iter()
        .map(|i| i.sources.iter().map(|s| s.record).collect())
        .collect();
    assert_eq!(records, [[12, 13], [2, 3]]);
    assert_eq!(found[0].subject, "蓝屏 0x00000050");
}

#[test]
fn overheating_is_not_reported_as_a_power_cut() {
    let mut events = power_loss("0");
    let heat = ["8", "TZ00", "2026-12-15T18:14:25Z", "378"];
    events.push(event("2026-12-16T09:50:30Z", 5, POWER, 86, &heat));
    let found = run(events);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "电脑因过热关机");

    // 系统来得及走完关机流程时，只会留下这一条。
    let found = run(vec![event("2026-12-16T09:50:30Z", 5, POWER, 86, &heat)]);
    assert_eq!(found.len(), 1);
}

#[test]
fn a_failed_dump_is_not_offered_as_a_file() {
    let report = [
        "0x00000050 (0x0, 0x1, 0x2, 0x3)",
        r"C:\WINDOWS\Minidump\a.dmp",
    ];
    let written = event("2026-12-16T09:51:00Z", 9, BUGCHECK, 1001, &report);
    let failed = event("2026-12-16T09:50:40Z", 8, "volmgr", 161, &["", "261"]);
    assert!(run(vec![written.clone()])[0].dump.is_some());
    let stop = &run(vec![written, failed])[0];
    assert_eq!(stop.dump, None);
    assert!(fact(stop, "转储文件").unwrap().contains("没有留下"));
}

#[test]
fn changes_before_a_stop_leave_out_what_cannot_matter() {
    let driver = |time, record, name, path| event(time, record, SERVICES, 7045, &[name, path]);
    let mut events = power_loss("159");
    events.extend([
        // 每次运行都重新注册的驱动不算新装。
        driver("2026-11-01T00:00:00Z", 20, "IOMap", r"C:\w\IOMap64.sys"),
        driver("2026-12-15T10:00:00Z", 21, "IOMap", r"C:\w\IOMap64.sys"),
        driver(
            "2026-12-15T11:00:00Z",
            22,
            "NewDriver",
            r"\SystemRoot\new.SYS",
        ),
        driver(
            "2026-12-15T11:30:00Z",
            23,
            "Helper",
            r#""C:\a\helper.exe" -k"#,
        ),
        event(
            "2026-12-14T10:00:00Z",
            24,
            UPDATES,
            19,
            &["2026-12 Security Update (KB5143579) (26300.10251)"],
        ),
        event(
            "2026-12-15T12:00:00Z",
            25,
            UPDATES,
            19,
            &["Security Intelligence Update - KB2267602 (Version 1.465.53.0)"],
        ),
        event(
            "2026-12-15T12:10:00Z",
            26,
            UPDATES,
            19,
            &["9NM4T8B9JQZ1-AppleInc.AppleTVWin"],
        ),
        event(
            "2026-12-15T13:00:00Z",
            27,
            "MsiInstaller",
            1033,
            &["Tool", "1.2", "1033", "0"],
        ),
        event(
            "2026-12-15T13:30:00Z",
            28,
            "MsiInstaller",
            1033,
            &["Broken", "1.2", "1033", "1603", "Someone"],
        ),
        // 三天以前的不算。
        driver("2026-12-10T10:00:00Z", 29, "Old", r"C:\old.sys"),
    ]);
    let found = run(events);
    let stop = found.iter().find(|i| i.kind == Kind::Stop).unwrap();
    let texts: Vec<_> = stop.changes.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "安装了软件：Tool 1.2",
            "新增了驱动：NewDriver",
            "装上了 Windows 更新：2026-12 Security Update (KB5143579) (26300.10251)",
        ]
    );
    let failed = found.iter().find(|i| i.kind == Kind::Update).unwrap();
    assert_eq!((&*failed.title, &*failed.note), ("Broken", "安装失败"));
}

fn texts(events: Vec<Event>) -> Vec<(String, String)> {
    let mut events = events;
    events.sort_by_key(|e| std::cmp::Reverse(e.time));
    let found = changes(&events).into_iter();
    found
        .map(|c| (c.time.strftime("%m-%d %H:%M").to_string(), c.text))
        .collect()
}

fn shown(found: &[(String, String)]) -> Vec<(&str, &str)> {
    found.iter().map(|(a, b)| (&**a, &**b)).collect()
}

/// 配置设备的记录。`package` 是驱动包的名字，带着架构和校验值。
fn device(time: &str, record: u64, inf: &str, class: &str, version: &str, package: &str) -> Event {
    let inbox = if inf.starts_with("oem") {
        "false"
    } else {
        "true"
    };
    let class = format!("{{{class}-e325-11ce-bfc1-08002be10318}}");
    let data = [
        r"PCI\VEN_1",
        inf,
        &class,
        "06/04/2026",
        version,
        "Maker",
        inbox,
        "S",
        "0",
        "PCI",
        "",
        "true",
        "0x0",
        "PCI",
        package,
    ];
    Event {
        channel: Channel::DEVICES,
        ..event(time, record, "Microsoft-Windows-Kernel-PnP", 400, &data)
    }
}

#[test]
fn a_driver_counts_when_it_first_appears() {
    let (net, screen, extra) = ("4d36e972", "4d36e968", "e2f84ce7");
    let found = texts(vec![
        // 日志一开始就有，之后每次连接都重新配置：不是新装的。
        device(
            "2026-10-01T00:00:00Z",
            1,
            "oem1.inf",
            net,
            "0.14",
            "vpn_x.inf_amd64_1",
        ),
        device(
            "2026-10-09T00:00:00Z",
            2,
            "oem1.inf",
            net,
            "0.14",
            "vpn_x.inf_amd64_1",
        ),
        device(
            "2026-10-20T00:00:00Z",
            3,
            "oem1.inf",
            net,
            "0.14",
            "vpn_x.inf_amd64_1",
        ),
        // Windows 自带的，以及跟着显卡驱动一起来的扩展。
        device(
            "2026-10-10T00:00:00Z",
            4,
            "usb.inf",
            "36fc9e60",
            "10.0",
            "usb.inf_amd64_2",
        ),
        device(
            "2026-10-11T00:00:00Z",
            5,
            "oem3.inf",
            extra,
            "3.0",
            "nv_ext.inf_amd64_3",
        ),
        device(
            "2026-10-11T00:00:00Z",
            6,
            "oem2.inf",
            screen,
            "3.0",
            "nv_dispi.inf_amd64_4",
        ),
        device(
            "2026-10-15T00:00:00Z",
            7,
            "oem2.inf",
            screen,
            "3.0",
            "nv_dispi.inf_amd64_4",
        ),
        // 同一个驱动换了版本。
        device(
            "2026-10-18T00:00:00Z",
            8,
            "oem4.inf",
            screen,
            "3.1",
            "nv_dispi.inf_amd64_5",
        ),
        // 旧一些的系统不写驱动包的名字。
        device("2026-10-19T00:00:00Z", 9, "oem5.inf", "4d36e96c", "1.0", ""),
    ]);
    assert_eq!(
        shown(&found),
        [
            (
                "10-19 00:00",
                "安装了设备驱动：Maker oem5.inf 1.0（声音设备）"
            ),
            (
                "10-18 00:00",
                "安装了设备驱动：Maker nv_dispi.inf 3.1（显卡）"
            ),
            (
                "10-11 00:00",
                "安装了设备驱动：Maker nv_dispi.inf 3.0（显卡）"
            ),
        ]
    );
}

#[test]
fn one_update_in_two_logs_is_one_change() {
    let setup = |time, record, name, state: &str| Event {
        channel: Channel::SETUP,
        ..event(
            time,
            record,
            "Microsoft-Windows-Servicing",
            2,
            &[name, state, "Installed", "0x0", "UpdateAgentLCU"],
        )
    };
    let tool = "Removal Tool x64 - v5.1 (KB890830)";
    let found = texts(vec![
        // 5000 和 5080 是还没装上的中间状态。
        setup("2026-12-11T10:00:00Z", 1, "KB5143579", "5080"),
        setup("2026-12-12T08:57:00Z", 2, "KB5143579", "5112"),
        event(
            "2026-12-12T17:05:00Z",
            3,
            UPDATES,
            19,
            &["2026-12 Patch (KB5143579)"],
        ),
        setup("2026-12-12T08:58:00Z", 4, "Some-Feature-Package", "5112"),
        // 同一个编号每个月都会再来一次。
        event("2026-11-11T00:00:00Z", 5, UPDATES, 19, &[tool]),
        event("2026-12-09T00:00:00Z", 6, UPDATES, 19, &[tool]),
    ]);
    let again = format!("装上了 Windows 更新：{tool}");
    assert_eq!(
        shown(&found),
        [
            (
                "12-12 08:57",
                "装上了 Windows 更新：2026-12 Patch (KB5143579)"
            ),
            ("12-09 00:00", &again),
            ("11-11 00:00", &again),
        ]
    );
}

#[test]
fn upgrading_a_program_is_not_a_removal() {
    let package = |time, record, id, name: &str, version: &str, status: &str| {
        event(
            time,
            record,
            "MsiInstaller",
            id,
            &[name, version, "1033", status, "Maker"],
        )
    };
    let found = texts(vec![
        package(
            "2026-12-01T10:00:00Z",
            1,
            1034,
            "Tool 1.2 (x64)",
            "1.2",
            "0",
        ),
        package(
            "2026-12-01T10:01:00Z",
            2,
            1033,
            "Tool 1.3 (x64)",
            "1.3",
            "3010",
        ),
        package("2026-12-02T10:00:00Z", 3, 1034, "Other", "(NULL)", "0"),
        package("2026-12-03T10:00:00Z", 4, 1033, "Broken", "1.0", "1603"),
    ]);
    assert_eq!(
        shown(&found),
        [
            ("12-02 10:00", "卸载了软件：Other"),
            ("12-01 10:01", "安装了软件：Tool 1.3 (x64) 1.3"),
        ]
    );
}

#[test]
fn a_problem_is_traced_back_to_where_it_began() {
    let app = |time, record| crash(time, record, "Demo.exe", "Demo.exe", "c0000005");
    let driver =
        |time, record, name| event(time, record, SERVICES, 7045, &[name, r"\SystemRoot\x.sys"]);
    let events = |start: &str| {
        vec![
            event(start, 1, "plain", 1, &[]),
            driver("2026-12-18T10:00:00Z", 2, "Before"),
            app("2026-12-20T10:00:00Z", 3),
            driver("2026-12-21T10:00:00Z", 4, "Between"),
            app("2026-12-22T10:00:00Z", 5),
            // 坏块和装了什么没有关系。
            event(
                "2026-12-20T11:00:00Z",
                6,
                "disk",
                7,
                &[r"\Device\Harddisk0\DR0"],
            ),
        ]
    };
    let found = run(events("2026-12-01T00:00:00Z"));
    let crashes: Vec<_> = found.iter().filter(|i| i.kind == Kind::Crash).collect();
    let began = "2026-12-20T10:00:00Z".parse::<Timestamp>().unwrap();
    assert_eq!([crashes[0].first, crashes[1].first], [Some(began), None]);
    for crash in crashes {
        let texts: Vec<_> = crash.changes.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["新增了驱动：Before"]);
    }
    let disk = found.iter().find(|i| i.kind == Kind::Hardware).unwrap();
    assert!(disk.changes.is_empty());

    // 日志从两天前才开始，之前有没有出过问题无从知道。
    let found = run(events("2026-12-18T09:00:00Z"));
    assert!(
        found
            .iter()
            .all(|i| i.first.is_none() && i.changes.is_empty())
    );
}

#[test]
fn services_ending_with_the_system_are_not_failures() {
    let killed = event(
        "2026-12-12T08:56:41Z",
        1,
        SERVICES,
        7034,
        &["OpenSSH SSH Server", "1"],
    );
    let off = event("2026-12-12T08:56:42Z", 2, "EventLog", 6006, &[]);
    assert_eq!(run(vec![killed.clone()]).len(), 1);
    let events = vec![off, killed];
    assert!(diagnose(&events, &TimeZone::UTC).is_empty());
    assert!(remark(&events, &events[1]).unwrap().ignorable);
    // 1115 就是“正在关机”。
    let phone = event(
        "2026-12-12T08:57:45Z",
        3,
        SERVICES,
        7023,
        &["Phone Service", "%%1115"],
    );
    assert!(run(vec![phone]).is_empty());
}

#[test]
fn one_service_failure_written_twice_is_counted_once() {
    let found = run(vec![
        event(
            "2026-12-16T18:50:47.1Z",
            1,
            SERVICES,
            7023,
            &["Windows Search", "%%1312"],
        ),
        event(
            "2026-12-16T18:50:47.2Z",
            2,
            SERVICES,
            7031,
            &["Windows Search", "1", "30000", "1", "restart"],
        ),
        event(
            "2026-12-16T18:51:47Z",
            3,
            SERVICES,
            7031,
            &["Windows Search", "2", "30000", "1", "restart"],
        ),
    ]);
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].note, "出错停止");
    assert_eq!(fact(&found[1], "本次开机累计"), Some("1 次"));
}

#[test]
fn service_timeouts_name_the_service_not_the_milliseconds() {
    let found = run(vec![event(
        "2026-12-16T18:50:47Z",
        1,
        SERVICES,
        7009,
        &["45000", "Steam Client Service"],
    )]);
    assert_eq!(found[0].title, "Steam Client Service");
    assert_eq!(fact(&found[0], "等待了"), Some("45 秒"));
}

#[test]
fn an_update_counts_once_and_only_until_it_succeeds() {
    let fail = |time, record, code, title| event(time, record, UPDATES, 20, &[code, title]);
    let done = |time, record, title| event(time, record, UPDATES, 19, &[title]);
    let codex = "9PLM9XGG6VKS-OpenAI.Codex";
    let phone = "9NMPJ99VJBWV-Microsoft.YourPhone";
    let found = run(vec![
        fail("2026-12-20T18:17:00Z", 1, "-2147009278", codex),
        fail("2026-12-22T19:53:00Z", 2, "0x80073d02", codex),
        fail("2026-12-08T19:53:00Z", 3, "0x80073d02", phone),
        done("2026-12-09T19:53:00Z", 4, phone),
        // 病毒库天天更新，版本不同也是同一个。
        fail(
            "2026-12-12T17:07:00Z",
            5,
            "0x80070643",
            "Definition Update - KB2267602 (Version 1.465.53.0)",
        ),
        done(
            "2026-12-12T20:07:00Z",
            6,
            "Definition Update - KB2267602 (Version 1.465.60.0)",
        ),
        // 0x80240017：已经不需要了。
        fail(
            "2026-12-13T17:07:00Z",
            7,
            "0x80240017",
            "Other - KB5007651 (Version 1.0)",
        ),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    let update = &found[0];
    assert_eq!((&*update.title, update.kind), ("Codex", Kind::Update));
    assert_eq!(update.time, "2026-12-22T19:53:00Z".parse().unwrap());
    assert_eq!(fact(update, "错误代码"), Some("0x80073D02"));
    assert_eq!(fact(update, "失败次数"), Some("2 次"));
}

#[test]
fn a_burst_of_disk_errors_is_one_incident_per_disk() {
    let retry = |time, record, disk| {
        let device = format!(r"\Device\Harddisk{disk}\DR{disk}");
        event(time, record, "disk", 153, &[&device, "0x1", "1"])
    };
    let mut found = run(vec![
        retry("2026-12-16T18:00:00Z", 1, 1),
        retry("2026-12-16T18:00:00.5Z", 2, 1),
        retry("2026-12-16T18:08:00Z", 3, 1),
        retry("2026-12-16T18:08:01Z", 4, 0),
        retry("2026-12-16T19:00:00Z", 5, 1),
    ]);
    found.reverse();
    let shape: Vec<_> = found
        .iter()
        .map(|i| (i.note.as_str(), i.sources.len()))
        .collect();
    assert_eq!(shape, [("磁盘 1", 3), ("磁盘 0", 1), ("磁盘 1", 1)]);
    // 时间取最早的一条，实时并入新记录时不会变来变去。
    assert_eq!(found[0].sources[0].record, 1);
    assert_eq!(found[0].time, "2026-12-16T18:00:00Z".parse().unwrap());
    assert_eq!(fact(&found[0], "连续记录"), Some("3 条"));
}

#[test]
fn recovered_kernel_errors_are_found_in_error_reports() {
    let live = |time, record, code| {
        let data = [
            "",
            "0",
            "LiveKernelEvent",
            "Not available",
            "0",
            code,
            "ffff",
        ];
        event(time, record, REPORTS, 1001, &data)
    };
    let found = run(vec![
        live("2026-11-15T00:04:06Z", 1, "141"),
        live("2026-11-15T00:04:21Z", 2, "141"),
        live("2026-11-16T00:04:21Z", 3, "144"),
        live("2026-11-17T00:04:21Z", 4, "1cc"),
    ]);
    let titles: Vec<_> = found.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(
        titles,
        ["系统内核出过一次错", "USB 控制器出错", "显卡一度停止响应"]
    );
    assert_eq!(
        fact(&found[2], "错误代码"),
        Some("0x00000141 VIDEO_ENGINE_TIMEOUT_DETECTED")
    );
}

#[test]
fn low_memory_names_the_biggest_programs() {
    let mut data = vec!["0"; 20];
    for (name, bytes) in [("chrome.exe", "13207024435"), ("game.exe", "8589934592")] {
        data.extend([name, "100", "2026-12-16T18:00:00Z", bytes, "10", "1.0", "1"]);
    }
    let found = run(vec![event(
        "2026-12-16T18:50:47Z",
        1,
        "Microsoft-Windows-Resource-Exhaustion-Detector",
        2004,
        &data,
    )]);
    assert_eq!(found[0].title, "内存不够用了");
    assert_eq!(
        fact(&found[0], "占用最多"),
        Some("chrome.exe 12.3 GiB、game.exe 8.0 GiB")
    );
}

#[test]
fn shadow_copy_errors_during_shutdown_are_noise() {
    let vss = |record, code| {
        event(
            "2026-12-12T08:57:43Z",
            record,
            "VSS",
            8193,
            &["CoCreateInstance", code],
        )
    };
    assert!(
        run(vec![vss(
            1,
            "0x8007045b, A system shutdown is in progress."
        )])
        .is_empty()
    );
    let found = run(vec![vss(2, "0x8004230f, Unexpected error.")]);
    assert_eq!(found[0].title, "卷影复制出错");
    let events = [vss(1, "0x8007045b, A system shutdown is in progress.")];
    assert!(remark(&events, &events[0]).unwrap().ignorable);
}

#[test]
fn remarks_only_cover_what_is_known() {
    let say = |provider: &str, id, data: &[&str]| {
        let events = [event("2026-12-12T08:57:43Z", 1, provider, id, data)];
        remark(&events, &events[0])
    };
    assert!(
        say("Microsoft-Windows-NDIS", 10317, &["x"])
            .unwrap()
            .ignorable
    );
    let manifest = ["", "", "", "", "", "", "", "", "", "", r"D:\a.exe", "", "0"];
    let missing = say("SideBySide", 33, &manifest).unwrap();
    assert!(!missing.ignorable && missing.text.contains(r"D:\a.exe"));
    let leak = say(
        REPORTS,
        1001,
        &["", "0", "RADAR_PRE_LEAK_64", "", "0", "b.exe"],
    )
    .unwrap();
    assert!(leak.ignorable && leak.text.contains("b.exe"));
    assert_eq!(
        say(REPORTS, 1001, &["", "0", "APPCRASH", "", "0", "b.exe"]),
        None
    );
    assert_eq!(say("Someone", 1, &[]), None);
}
