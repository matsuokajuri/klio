//! 把图标嵌入 exe，任务栏和资源管理器才能显示它。

fn main() {
    println!("cargo:rerun-if-changed=assets/klio.ico");
    embed_resource::compile("assets/klio.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("无法嵌入图标");
}
