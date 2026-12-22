//! 在命令行里核对实时订阅：`cargo run -p klio-core --example watch -- 60`（秒）

use std::time::{Duration, Instant};

use jiff::{Timestamp, tz::TimeZone};
use klio_core::evt;

fn main() -> anyhow::Result<()> {
    let secs = std::env::args().nth(1).map_or(Ok(60), |s| s.parse())?;
    let (send, fresh) = std::sync::mpsc::channel();
    let _watch = evt::watch(move |batch| {
        let _ = send.send((Timestamp::now(), batch));
    })?;
    let end = Instant::now() + Duration::from_secs(secs);
    let mut total = 0;
    while let Ok((seen, batch)) = fresh.recv_timeout(end.saturating_duration_since(Instant::now()))
    {
        for event in batch {
            total += 1;
            let time = event.time.to_zoned(TimeZone::system());
            println!(
                "{} {} {} {} 第 {} 条，写入后 {:.2} 秒收到",
                time.strftime("%H:%M:%S"),
                event.channel.label(),
                event.provider,
                event.id,
                event.record,
                seen.duration_since(event.time).as_secs_f64()
            );
        }
    }
    println!("{secs} 秒内收到 {total} 条");
    Ok(())
}
