<div align="center">

**简体中文** · [繁體中文](docs/i18n/README.zh-TW.md) · [English](docs/i18n/README.en.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Deutsch](docs/i18n/README.de.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Italiano](docs/i18n/README.it.md) · [Português (Brasil)](docs/i18n/README.pt-BR.md) · [Polski](docs/i18n/README.pl.md) · [Русский](docs/i18n/README.ru.md) · [Українська](docs/i18n/README.uk.md) · [Türkçe](docs/i18n/README.tr.md) · [Tiếng Việt](docs/i18n/README.vi.md) · [Bahasa Indonesia](docs/i18n/README.id.md) · [ไทย](docs/i18n/README.th.md) · [हिन्दी](docs/i18n/README.hi.md) · [বাংলা](docs/i18n/README.bn.md) · [العربية](docs/i18n/README.ar.md)

<img src="crates/app/assets/klio.svg" width="112" alt="">

# Klio

**看懂 Windows 事件日志**

蓝屏、异常关机、程序崩溃都画在一条时间轴上，并用平实的话解释发生了什么。

[![自动检查](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![支持 Windows 10 和 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![MIT 许可证](https://img.shields.io/badge/license-MIT-3DA639)](LICENSE)

[下载](#下载) · [怎么用](#怎么用) · [蓝屏转储](#蓝屏转储) · [让 Agent 读取](#让-agent-读取) · [参与开发](CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/main-dark.png">
  <img src="docs/images/main-light.png" alt="Klio 主界面：上方是六类问题的时间轴，左侧是问题列表，右侧解释一次蓝屏，并指出很可能是哪个驱动引起的">
</picture>

<sub>截图里的程序、驱动和公司都是虚构的。</sub>

</div>

## 能做什么

- **看出先后关系**：六类问题画在同一条时间轴上，蓝屏前后还出了哪些事，一眼可见。
- **看看之前改过什么**：装上的更新、驱动和软件也画在时间轴上，问题的说明里会列出出事前三天装过什么。只说先后，不说它就是原因。
- **解释原因**：每个问题都说明发生了什么、可能的原因、日志里的依据和下一步。日志证明不了的事，不下结论。
- **分析蓝屏转储**：找到对应的转储文件，指出可疑的驱动，并说明有几分把握。
- **分清要不要管**：很多“错误”其实无害，认得的会直接说能不能忽略。
- **让 Agent 读取**：通过 MCP 接口，Agent 可以查到同样的诊断和原始记录。
- **20 种语言**：界面和诊断都有译文，默认跟随 Windows 的显示语言。

Klio 目前是原型。它只读取日志和蓝屏转储，不会修改或清除任何记录，也不联网。

## 下载

到 [Releases](https://github.com/matsuokajuri/klio/releases) 下载 `klio-v版本号-windows-x64.zip`，解压后运行 `klio.exe`，不需要安装。支持 64 位的 Windows 10 和 11。

程序没有代码签名，第一次运行时 Windows 可能弹出 SmartScreen 提示“Windows 已保护你的电脑”。确认文件是从上面的页面下载的，再点“更多信息”>“仍要运行”。如果开着 Windows 11 的“智能应用控制”，它可能直接拦下没有签名的程序，这时只能[自己编译](CONTRIBUTING.md#编译和运行)。

想确认下载的文件完整，可以算出它的 SHA-256，和同一页面上 `.sha256` 文件里的对照：

```powershell
Get-FileHash klio-v0.3.0-windows-x64.zip
```

## 怎么用

窗口从上到下就是查问题的顺序：

1. **顶栏**决定看什么：本机日志还是 `.evtx` 文件、搜索词、时间范围。右边的齿轮是设置。
2. **时间轴**把六类问题分行画在同一条横轴上，同一时刻出了哪些事一眼可见。
   - 拖选一段或滚动滚轮可以放大，Shift + 滚轮左右移动。
   - 动画跟随 Windows 的“动画效果”开关（设置 > 辅助功能 > 视觉效果），也可以只在 Klio 的设置里关掉。
   - 点一个标记就打开那个问题，点行首的名称只看那一类。
   - 斜纹表示日志够不到的时段，不代表没出过问题。红色横条是停机到重新开机之间的时间。
   - 最下面一行是系统改动：装上的更新、驱动和软件，以及卸载的软件。点行首的名称，左侧就列出全部改动。不用 MSI 安装包的软件通常不在日志里留下记录，所以不一定全。
3. **左侧列表**列出“问题”或“全部记录”。两种列表共用同一个选中项，可以来回对照。
4. **阅读区**解释发生了什么、可能的原因和依据，下面接着列出前后的原始记录，点开就地看系统原文。

本机日志有新记录时会自动更新。

在“全部记录”里选中一条时，Klio 认得的会说明它的意思，以及能不能忽略：

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/records-dark.png">
  <img src="docs/images/records-light.png" alt="全部记录页：选中一条 DistributedCOM 警告，右侧说明它通常可以忽略，下面是前后的记录和系统原文">
</picture>

## 蓝屏转储

选中一次蓝屏时，Klio 会按时间找到对应的转储文件，看出错的指令落在哪个驱动里，并说明有几分把握：

- 指令就在某个驱动里，或系统直接指明了它，说“很可能”。
- 只在出错线程的栈上见过它，说“可能，还不能确定”。
- 代码来自处理器或主板的硬件报告时，不怪任何驱动。
- 全是 Windows 自己的组件时，直接说看不出来。

存放转储的文件夹有时只有管理员能看。这时可以点“以管理员身份读取”，经 Windows 确认后，由另一个临时的 Klio 进程读出这一份交回来，窗口本身始终没有管理员权限。

也可以直接打开别人发来的 `.dmp` 文件。Klio 只分析 64 位的小型转储（`C:\Windows\Minidump` 里的那种），更大的转储只看得到代码和参数。

## 让 Agent 读取

`klio.exe --mcp` 通过标准输入输出提供 MCP 接口，全部只读。设置页里有现成的配置可以复制，内容类似：

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| 工具 | 作用 |
| --- | --- |
| `get_overview` | 现在的时间、日志覆盖到哪天、各类问题的次数、出现最多和最新的问题 |
| `list_incidents` | 按类别、文字和时间列出问题 |
| `get_incident` | 一个问题的完整解释：原因、建议、依据、转储分析和系统原文 |
| `list_changes` | 装上的更新、驱动和软件，以及卸载的软件 |
| `search_records` | 搜索原始记录 |
| `get_record` | 一条记录的原文，以及它前后的记录 |

日志内容会交给调用它的程序。那个程序如果使用云端模型，内容也会发到云端。不想要时在设置里选“不允许”，立即生效。

## 语言

默认跟随 Windows 的显示语言，也可以在设置里固定为其中一种，选中后立即生效。没有译文的显示语言用英文。

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

诊断、转储分析、复制出来的报告和 MCP 的输出都用同一种语言。选阿拉伯语时，整个界面左右对调。

原文是简体中文，其他语言由 AI 翻译，还没有经过母语者校对。发现译得不对的地方，欢迎[直接改译文](CONTRIBUTING.md#翻译)。

## 快捷键

| 按键 | 作用 |
| --- | --- |
| Ctrl+F | 搜索 |
| ↑、↓ | 移动选中项，搜索时也可以用 |
| Ctrl+1、Ctrl+2 | 问题、全部记录 |
| Ctrl+O | 打开 `.evtx` 日志或 `.dmp` 转储，也可以直接拖进窗口 |
| Ctrl+C | 选中问题时复制整段诊断，选中记录时复制原文 |
| Esc | 离开设置，或依次取消搜索、选中、分类和放大 |
| F5 | 重新读取 |
| Ctrl+, | 设置 |

## 已知限制

- 本机读“系统”和“应用程序”两个日志，另外从 `Setup` 和 `Kernel-PnP/Configuration` 两个小日志里只取装上的更新和驱动。“安全”日志需要管理员权限，不读取。
- 搜索的是事件附带的参数，不包括系统说明文字。
- 转储里驱动的厂商取自本机的同名文件，分析别人的转储时可能查不到。
- 系统原文的语言取决于 Windows 的显示语言。打开别人的文件时，如果本机没有装对应的程序，可能没有说明文字。
- Windows 会覆盖最旧的记录，所以能查到多久以前取决于日志的大小上限。设置页里能看到现在的上限和调大的办法。

## 参与开发

编译方法、代码结构和发布步骤见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证

[MIT](LICENSE)。用到的第三方组件各有自己的许可证，清单在下载的压缩包里（`THIRD-PARTY-LICENSES.html`）。
