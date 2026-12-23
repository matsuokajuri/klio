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

- `crates/core`：读取日志、实时订阅（`evt.rs`）、诊断规则（`diagnose/`）、错误代码的含义（`codes.rs`）、转储分析（`dump/`）和翻译（`lang.rs`），不依赖界面。
- `crates/app/src/data.rs`：时间轴、统计、前后记录等计算，也不依赖界面。
- `crates/app/src/app.rs`：界面状态和操作。
- `crates/app/src/view/`：画面，分为顶栏（`mod.rs`）、时间轴（`lanes.rs`）、列表（`list.rs`）、阅读区（`reader.rs`）、转储（`autopsy.rs`）和设置页（`settings.rs`）。左右方向和从右往左的文字由 `flow.rs` 处理。
- `crates/app/src/mcp.rs` 和 `mcp/tools.rs`：MCP 协议和各个工具。
- `crates/app/src/settings.rs`：设置，存在 `%APPDATA%\Klio\settings.json`。
- `crates/app/src/crash.rs`：Klio 自己出错时的记录，存在同一个文件夹的 `crash.log`，出过错时设置页里会显示。
- `crates/app/src/theme.rs`：全部颜色、尺寸和各语言的字体。

要增加一条诊断规则，先在 `diagnose/` 里对应类别的文件中按“来源 + 事件 ID”匹配，再到 `crates/core/tests/rules.rs` 加上取自真实日志的样本。不算问题、只是值得说明的记录放在 `diagnose/remark.rs`，说明装过或卸载过什么的放在 `diagnose/change.rs`。

三个命令行工具可以用来核对结果：`dump` 输出本机的全部诊断，`watch` 打印实时收到的记录，`minidump` 分析一份转储。

```powershell
cargo run --release -p klio-core --example dump
```

开发时可以用环境变量 `KLIO_THEME=light` 或 `KLIO_THEME=dark` 固定配色。

## 翻译

代码里直接写简体中文原文，译文在 `crates/core/locales/` 里，每种语言一个 `.po` 文件，用文本编辑器或 [Poedit](https://poedit.net/) 都能改。

写代码时：

- 不变的文字用 `t!("原文")`，带数值的用 `tf!("磁盘 {number}", number)`。同一个词在不同场合要分开翻译时，用 `tc!("场合", "原文")`。
- 句子要写完整，不要把几段译文拼成一句，别的语言语序不同。
- 日期和时间交给 `lang::clock`、`lang::date`，不要自己拼。
- 界面里单行的文字用 `line()`，会折行的用 `prose()`，横排用 `.row()`，这样从右往左的语言才排得对。

加了或改了原文之后运行下面的命令，新的句子会以空译文加进每个文件，不再使用的会去掉：

```powershell
$env:KLIO_UPDATE_LOCALES = 1; cargo test -p klio-core --test locales every_language_is; $env:KLIO_UPDATE_LOCALES = $null
```

译文要注意：

- `{name}` 这样的占位符要原样保留，前后次序可以变。
- 随数量变化的说法写成 `{count|1 problem|# problems}`，`#` 是数值。每种语言有几种说法，见 `lang.rs` 里的 `Plural`。
- 场合是“日期”的几条是 Windows 的[日期格式](https://learn.microsoft.com/windows/win32/intl/day--month--year--and-era-format-pictures)，不是普通文字。

译文缺了、占位符对不上或说法个数不对，`cargo test` 都会指出来。

README 的译文在 `docs/i18n/`，结构和 `README.md` 一一对应。改了 README 的内容，各个译文也要跟着改。外文版共用 `docs/images/en/` 里的英文界面截图。

要加一种语言：

1. 在 `lang.rs` 的 `ALL` 里加一行，建一个同名的 `.po` 空文件，再运行上面的命令，然后填好译文。
2. 照 `docs/i18n/README.en.md` 译一份 README，把它加到每份 README 开头的语言列表里。

## 发布

推送到 `main` 的提交和拉取请求都会自动检查格式、Clippy、测试和第三方许可证（`.github/workflows/check.yml`）。

发布新版本时，先改 `Cargo.toml` 里的 `version`，编译一次让 `Cargo.lock` 跟着更新，再把各份 README 里 `Get-FileHash` 那行的版本号改过来。提交后推送同名标签，例如 `v0.1.0`。检查全部通过后，`release.yml` 会生成一份 Release 草稿，确认无误再手动发布。

第三方许可证清单由 [cargo-about](https://github.com/EmbarkStudios/cargo-about) 生成，可以接受的许可证列在 `about.toml` 里。在本地生成：

```powershell
cargo install cargo-about --locked --features cli
cargo about generate --workspace --locked --fail -o THIRD-PARTY-LICENSES.html about.hbs
```
