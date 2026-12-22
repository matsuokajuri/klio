//! 分析一份蓝屏转储：`cargo run -p klio-core --example minidump -- 文件.dmp`

use anyhow::Context as _;
use klio_core::dump;

fn main() -> anyhow::Result<()> {
    let path = std::env::args_os().nth(1).context("缺少文件路径")?;
    let dump = dump::parse(&dump::read(path.as_ref())?)?;
    for module in &dump.modules {
        println!("{:016x} {:8x} {}", module.base, module.size, module.name);
    }
    let verdict = dump::judge(&dump, dump::maker);
    println!("{:?} {}\n{}", dump.form, dump.time, verdict.headline);
    for line in verdict.reasons.iter().chain(&verdict.advice) {
        println!("- {line}");
    }
    for (label, value) in &verdict.facts {
        println!("{label}：{value}");
    }
    Ok(())
}
