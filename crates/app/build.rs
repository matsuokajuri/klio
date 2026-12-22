//! 把图标和版本信息嵌入 exe，任务栏和资源管理器才能显示它们。

use std::path::Path;

fn main() {
    // 版本号只写在 Cargo.toml 里，这里转成资源脚本能引用的宏。
    let var = |name: &str| std::env::var(name).unwrap();
    let numbers = ["MAJOR", "MINOR", "PATCH"].map(|part| var(&format!("CARGO_PKG_VERSION_{part}")));
    let header = format!(
        "#define KLIO_VERSION_NUMBERS {},0\n#define KLIO_VERSION \"{}\"\n",
        numbers.join(","),
        var("CARGO_PKG_VERSION"),
    );
    // OUT_DIR 本来就在资源编译器的查找路径里。
    std::fs::write(Path::new(&var("OUT_DIR")).join("version.h"), header).unwrap();

    println!("cargo:rerun-if-changed=assets/klio.ico");
    println!("cargo:rerun-if-changed=assets/klio.rc");
    embed_resource::compile("assets/klio.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("无法嵌入图标和版本信息");
}
