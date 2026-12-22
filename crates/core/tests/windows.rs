//! 对本机真实日志的检查。只读；唯一写出的是临时文件夹里的导出文件。

use std::collections::HashSet;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use klio_core::{Channel, Event, Origin, Source, evt};

fn key(event: &Event) -> Source {
    Source {
        channel: event.channel,
        record: event.record,
    }
}

/// 刚装好的系统和自动检查用的机器可能没有这些日志，或者日志是空的，这时测试无从谈起。
/// 有没有记录由系统自带的 wevtutil 说了算：被测代码读不出来是失败，不能算作缺少日志。
fn lacks(test: &str, channels: &[Channel]) -> bool {
    let missing = channels.iter().find(|channel| {
        let found = Command::new("wevtutil")
            .args(["qe", channel.name(), "/c:1"])
            .output()
            .unwrap();
        !found.status.success() || found.stdout.is_empty()
    });
    if let Some(channel) = missing {
        // 不用 eprintln!：它的输出会被测试框架收起来，看不出测试其实没有做。
        let line = format!("跳过 {test}：{}日志不存在或没有记录\n", channel.label());
        std::io::stderr().write_all(line.as_bytes()).unwrap();
    }
    missing.is_some()
}

/// 用系统自带的 wevtutil 导出最近一小段日志。
fn export(name: &str, channel: Channel, query: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("klio-test-{}-{name}.evtx", std::process::id()));
    let done = Command::new("wevtutil")
        .args(["epl", channel.name()])
        .arg(&path)
        .arg(format!("/q:{query}"))
        .arg("/ow:true")
        .status()
        .unwrap();
    assert!(done.success());
    path
}

#[test]
fn exported_file_matches_the_live_log() {
    if lacks(
        "exported_file_matches_the_live_log",
        &[Channel::APPLICATION],
    ) {
        return;
    }
    let mut newest = Vec::new();
    evt::read_channel(Channel::APPLICATION, |batch| {
        if newest.is_empty() {
            newest = batch;
        }
    })
    .unwrap();
    let floor = newest.last().expect("一条记录都没读到").record;
    let path = export(
        "match",
        Channel::APPLICATION,
        &format!("*[System[EventRecordID>={floor}]]"),
    );

    let mut read = Vec::new();
    let result = evt::read_file(&path, |batch| read.extend(batch));
    let origin = Origin::File(path.as_path().into());
    let raws: Vec<_> = read
        .iter()
        .take(5)
        .map(|e| {
            (
                evt::read_raw(&origin, key(e)),
                evt::read_raw(&Origin::Local, key(e)),
            )
        })
        .collect();
    std::fs::remove_file(&path).unwrap();
    result.unwrap();

    // 导出期间可能又写入了新记录，所以只要求原来那批都在。
    let found: HashSet<_> = read.iter().map(key).collect();
    assert!(newest.iter().all(|e| found.contains(&key(e))));
    assert!(read.windows(2).all(|w| w[0].record > w[1].record));
    let same = read.iter().find(|e| key(e) == key(&newest[0])).unwrap();
    assert_eq!(
        (same.time, same.id, &same.data),
        (newest[0].time, newest[0].id, &newest[0].data)
    );
    for (file, live) in raws {
        assert_eq!(file.unwrap().message, live.unwrap().message);
    }
}

#[test]
fn a_file_that_is_not_a_log_is_an_error() {
    let path = std::env::temp_dir().join(format!("klio-test-{}-bad.evtx", std::process::id()));
    std::fs::write(&path, "这不是日志").unwrap();
    let result = evt::read_file(&path, |_| panic!("不该读到任何记录"));
    std::fs::remove_file(&path).unwrap();
    let text = result.unwrap_err().to_string();
    assert!(text.contains("不是有效的事件日志"), "{text}");
    let text = evt::read_file(&path, |_| ()).unwrap_err().to_string();
    assert!(text.contains("找不到这个文件"), "{text}");
}

#[test]
fn watching_stops_promptly_when_dropped() {
    if lacks("watching_stops_promptly_when_dropped", &Channel::LOCAL) {
        return;
    }
    let watch = evt::watch(|_| ()).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    let start = Instant::now();
    drop(watch);
    assert!(start.elapsed() < Duration::from_secs(1));
}
