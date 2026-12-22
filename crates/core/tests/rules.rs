//! 用取自真实日志的字段顺序构造事件，检查诊断规则。

use jiff::{Timestamp, tz::TimeZone};
use klio_core::{Channel, Event, Incident, Kind, Level, by_day, diagnose, remark};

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
    let texts: Vec<_> = stop.changes.iter().map(|(_, text)| text.as_str()).collect();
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
