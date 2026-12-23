//! 在命令行里核对结果：`cargo run --release -p klio-core --example dump`

use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

use jiff::{Timestamp, tz::TimeZone};
use klio_core::{Change, Channel, Kind, Level, Origin, Source, changes, diagnose, evt, remark};

fn main() -> anyhow::Result<()> {
    let start = Instant::now();
    let channels = Channel::LOCAL.into_iter().chain(Channel::INSTALLS);
    let workers = channels.map(|channel| {
        std::thread::spawn(move || {
            let (mut all, mut first) = (Vec::new(), None);
            let result = evt::read_channel(channel, |batch| {
                first.get_or_insert_with(|| start.elapsed());
                all.extend(batch);
            });
            (channel, result, first, start.elapsed(), all)
        })
    });
    let mut events = Vec::new();
    for worker in workers.collect::<Vec<_>>() {
        let (channel, result, first, total, all) = worker.join().expect("读取线程崩溃");
        result?;
        println!(
            "{} {} 条，首批 {first:?}，读完 {total:?}",
            channel.name(),
            all.len()
        );
        events.extend(all);
    }
    events.sort_by_key(|e| std::cmp::Reverse(e.time));

    let tz = TimeZone::system();
    let timer = Instant::now();
    let incidents = diagnose(&events, &tz);
    println!("诊断 {:?}，共 {} 个问题", timer.elapsed(), incidents.len());
    for kind in Kind::ALL {
        let of_kind = incidents.iter().filter(|i| i.kind == kind);
        println!("  {} {}", kind.label(), of_kind.count());
    }
    let timer = Instant::now();
    for source in incidents.iter().take(20).map(|i| i.sources[0]) {
        evt::read_raw(&Origin::Local, source)?;
    }
    println!("读取 20 条原文 {:?}", timer.elapsed());
    let minute = |time: Timestamp| time.to_zoned(tz.clone()).strftime("%m-%d %H:%M");
    let timer = Instant::now();
    let found = changes(&events);
    println!("改动 {:?}，共 {} 次", timer.elapsed(), found.len());
    for Change { time, text, .. } in &found {
        println!("  {} {text}", minute(*time));
    }
    for i in &incidents {
        let time = i.time.to_zoned(tz.clone()).strftime("%m-%d %H:%M:%S");
        println!(
            "{time} [{}] {} | {} | {:?}",
            i.kind.label(),
            i.title,
            i.note,
            i.facts
        );
        if let Some(first) = i.first {
            println!("    第一次 {}", minute(first));
        }
        for Change { time, text, .. } in &i.changes {
            println!("    此前 {} {text}", minute(*time));
        }
    }

    // 错误级别的记录里，哪些还没有任何说法。
    let told: HashSet<Source> = incidents.iter().flat_map(|i| i.sources.clone()).collect();
    let (mut total, mut explained, mut noted) = (0, 0, 0);
    let mut rest: BTreeMap<(String, u32), usize> = BTreeMap::new();
    for e in events.iter().filter(|e| e.level <= Level::Error) {
        total += 1;
        let source = Source {
            channel: e.channel,
            record: e.record,
        };
        if told.contains(&source) {
            explained += 1;
        } else if remark(&events, e).is_some() {
            noted += 1;
        } else {
            *rest.entry((e.provider.to_string(), e.id)).or_default() += 1;
        }
    }
    println!("严重和错误 {total} 条：算作问题 {explained}，说明可忽略或要留意 {noted}，其余：");
    let mut rest: Vec<_> = rest.into_iter().collect();
    rest.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for ((provider, id), n) in rest.iter().take(25) {
        println!("  {n:4} {provider} {id}");
    }
    Ok(())
}
