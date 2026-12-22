//! 在命令行里核对结果：`cargo run --release -p klio-core --example dump`

use std::time::Instant;

use jiff::tz::TimeZone;
use klio_core::{Channel, Kind, Origin, diagnose, evt};

fn main() -> anyhow::Result<()> {
    let start = Instant::now();
    let workers = Channel::LOCAL.map(|channel| {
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
    for worker in workers {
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
    for i in &incidents {
        let time = i.time.to_zoned(tz.clone()).strftime("%m-%d %H:%M:%S");
        println!(
            "{time} [{}] {} | {} | {:?}",
            i.kind.label(),
            i.title,
            i.note,
            i.facts
        );
    }
    Ok(())
}
