# 参与开发

## 编译和运行

需要 Windows 10 或 11、Rust 1.100 以上，以及 Visual Studio 的 C++ 生成工具和 Windows SDK。

```powershell
cargo run --release -p klio
```

也可以直接打开一个文件：

```powershell
cargo run --release -p klio -- D:\路径\System.evtx
```

运行测试：

```powershell
cargo test --workspace
```

## 代码结构

- `crates/core`：读取日志、实时订阅（`evt.rs`）、诊断规则（`diagnose/`）、错误代码的含义（`codes.rs`）和转储分析（`dump/`），不依赖界面。
- `crates/app/src/data.rs`：时间轴、统计、前后记录等计算，也不依赖界面。
- `crates/app/src/app.rs`：界面状态和操作。
- `crates/app/src/view/`：画面，分为顶栏（`mod.rs`）、时间轴（`lanes.rs`）、列表（`list.rs`）、阅读区（`reader.rs`）、转储（`autopsy.rs`）和设置页（`settings.rs`）。
- `crates/app/src/mcp.rs` 和 `mcp/tools.rs`：MCP 协议和各个工具。
- `crates/app/src/settings.rs`：设置，存在 `%APPDATA%\Klio\settings.json`。
- `crates/app/src/theme.rs`：全部颜色和尺寸。

要增加一条诊断规则，先在 `diagnose/` 里对应类别的文件中按“来源 + 事件 ID”匹配，再到 `crates/core/tests/rules.rs` 加上取自真实日志的样本。不算问题、只是值得说明的记录放在 `diagnose/remark.rs`。

三个命令行工具可以用来核对结果：`dump` 输出本机的全部诊断，`watch` 打印实时收到的记录，`minidump` 分析一份转储。

```powershell
cargo run --release -p klio-core --example dump
```

开发时可以用环境变量 `KLIO_THEME=light` 或 `KLIO_THEME=dark` 固定配色。

## 发布

推送到 `main` 的提交和拉取请求都会自动检查格式、Clippy、测试和第三方许可证（`.github/workflows/check.yml`）。

发布新版本时，先改 `Cargo.toml` 里的 `version`，编译一次让 `Cargo.lock` 跟着更新，提交后推送同名标签，例如 `v0.1.0`。检查全部通过后，`release.yml` 会生成一份 Release 草稿，确认无误再手动发布。

第三方许可证清单由 [cargo-about](https://github.com/EmbarkStudios/cargo-about) 生成，可以接受的许可证列在 `about.toml` 里。在本地生成：

```powershell
cargo install cargo-about --locked --features cli
cargo about generate --workspace --locked --fail -o THIRD-PARTY-LICENSES.html about.hbs
```
