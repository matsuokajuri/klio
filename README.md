# Klio

看懂 Windows 事件日志：蓝屏、异常关机、程序崩溃都画在一条时间轴上，并用平实的话解释发生了什么。

Klio 目前是原型。它只读取日志，不会修改或清除任何记录，也不联网。

## 怎么用

窗口从上到下就是查问题的顺序：

1. **顶栏**决定看什么：本机日志还是 `.evtx` 文件、搜索词、时间范围。
2. **时间轴**把五类问题分行画在同一条横轴上，同一时刻出了哪些事一眼可见。
   - 拖选一段或滚动滚轮可以放大，Shift + 滚轮左右移动。
   - 动画跟随 Windows 的“动画效果”开关（设置 > 辅助功能 > 视觉效果），关掉后切换都是即时的。
   - 点一个标记就打开那个问题，点行首的名称只看那一类。
   - 斜纹表示日志够不到的时段，不代表没出过问题。红色横条是停机到重新开机之间的时间。
3. **左侧列表**列出“问题”或“全部记录”。两种列表共用同一个选中项，可以来回对照。
4. **阅读区**解释发生了什么、可能的原因和依据，下面接着列出前后的原始记录，点开就地看系统原文。

本机日志有新记录时会自动更新。日志证明不了的事，Klio 不下结论。

## 快捷键

| 按键 | 作用 |
| --- | --- |
| Ctrl+F | 搜索 |
| ↑、↓ | 移动选中项，搜索时也可以用 |
| Ctrl+1、Ctrl+2 | 问题、全部记录 |
| Ctrl+O | 打开 `.evtx` 文件，也可以直接拖进窗口 |
| Ctrl+C | 选中问题时复制整段诊断，选中记录时复制原文 |
| Esc | 依次取消搜索、选中、分类和放大 |
| F5 | 重新读取 |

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

- `crates/core`：读取日志、实时订阅（`evt.rs`）和诊断规则（`diagnose.rs`），不依赖界面。
- `crates/app/src/data.rs`：时间轴、统计、前后记录等计算，也不依赖界面。
- `crates/app/src/app.rs`：界面状态和操作。
- `crates/app/src/view/`：画面，分为顶栏（`mod.rs`）、时间轴（`lanes.rs`）、列表（`list.rs`）和阅读区（`reader.rs`）。
- `crates/app/src/theme.rs`：全部颜色和尺寸。

要增加一条诊断规则，先在 `diagnose.rs` 里按“来源 + 事件 ID”匹配，再到 `crates/core/tests/rules.rs` 加上取自真实日志的样本。

两个命令行工具可以用来核对结果：`dump` 输出本机的全部诊断，`watch` 打印实时收到的记录。

```powershell
cargo run --release -p klio-core --example dump
```

开发时可以用环境变量 `KLIO_THEME=light` 或 `KLIO_THEME=dark` 固定配色。

## 已知限制

- 本机只读“系统”和“应用程序”两个日志。“安全”日志需要管理员权限，不读取。
- 搜索的是事件附带的参数，不包括系统说明文字。
- 系统原文的语言取决于 Windows 的显示语言。打开别人的文件时，如果本机没有装对应的程序，可能没有说明文字。
- Windows 会覆盖最旧的记录，所以能查到多久以前取决于日志的大小上限。

## 许可证

[MIT](LICENSE)
