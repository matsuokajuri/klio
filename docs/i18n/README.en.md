<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · **English** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Make sense of the Windows event logs**

Blue screens, sudden power loss and program crashes on one timeline, with a plain explanation of what happened.

[![Checks](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![MIT License](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Download](#download) · [How to use it](#usage) · [Blue screen dumps](#dumps) · [For AI agents](#agents) · [Contributing](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="The main window of Klio: a timeline of six kinds of problems at the top, the list of problems on the left, and on the right the explanation of a blue screen, naming the driver that most likely caused it">
</picture>

<sub>The programs, drivers and companies in the screenshots are made up.</sub>

</div>

## What it does

- **Shows what happened when**: six kinds of problems share one timeline, so you can see at a glance what else went wrong around a blue screen.
- **Shows what changed before**: installed updates, drivers and programs are on the timeline too, and the explanation of a problem lists what was installed in the three days before it began. Klio only says what came first, not that it was the cause.
- **Explains why**: every problem comes with what happened, possible causes, the evidence in the log and what to do next. Where the log proves nothing, Klio does not draw a conclusion.
- **Analyzes blue screen dumps**: it finds the matching dump file, points out the suspicious driver and says how sure it is.
- **Tells you what to ignore**: many “errors” are harmless. For the ones it knows, Klio says whether you can ignore them.
- **Works with AI agents**: through MCP, an agent can read the same diagnoses and the original records.
- **Speaks 20 languages**: the interface and the diagnoses are translated, and follow the display language of Windows by default.

Klio is still a prototype. It only reads event logs and blue screen dumps. It never changes or clears a record, and never connects to the internet.

## <a id="download"></a>Download

Get `klio-v<version>-windows-x64.zip` from [Releases](https://github.com/matsuokajuri/klio/releases), unpack it and run `klio.exe`. There is nothing to install. It runs on 64-bit Windows 10 and 11.

The program is not code-signed, so Windows may show a SmartScreen message, “Windows protected your PC”, the first time you run it. Make sure the file came from the page above, then choose “More info” > “Run anyway”. If Smart App Control is on in Windows 11, it may block unsigned programs altogether, and [building Klio yourself](../../CONTRIBUTING.md#编译和运行) is the only way (the guide is in Chinese).

To check that the download is complete, compute its SHA-256 and compare it with the `.sha256` file on the same page:

```powershell
Get-FileHash klio-v0.2.0-windows-x64.zip
```

## <a id="usage"></a>How to use it

From top to bottom, the window follows the steps of tracking down a problem:

1. The **top bar** decides what you look at: the logs of this PC or an `.evtx` file, a search, and a time range. The gear on the right opens the settings.
2. The **timeline** shows six kinds of problems in rows that share one time axis, so you can see what went wrong at the same moment.
   - Drag across a stretch or scroll to zoom in, and use Shift + scroll to move left and right.
   - Animations follow “Animation effects” in Windows (Settings > Accessibility > Visual effects). You can also turn them off just for Klio in its settings.
   - Click a mark to open that problem, or the name of a row to see only that kind.
   - Hatched areas are times the log does not reach. They do not mean that nothing went wrong. A red bar is the time between the stop and the next start.
   - The bottom row is system changes: updates, drivers and programs that were installed, and programs that were removed. Click its name to list them all on the left. Programs that do not use an MSI package usually leave nothing in the log, so the list may not be complete.
3. The **list on the left** shows either “Problems” or “All records”. Both share the same selection, so you can switch back and forth to compare.
4. The **reading pane** explains what happened, the possible causes and the evidence, followed by the original records before and after. Click a record to read the system's own message in place.

The logs of this PC update by themselves when new records arrive.

When you select a record in “All records” that Klio knows, it says what the record means and whether you can ignore it:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="The page with all records: a DistributedCOM warning is selected, the right side says that it is usually safe to ignore, followed by the records before and after and the message from the system">
</picture>

## <a id="dumps"></a>Blue screen dumps

When you select a blue screen, Klio finds the matching dump file by its time, checks which driver the failing instruction belongs to, and says how sure it is:

- If the instruction is inside a driver, or the system names the driver directly, it says “most likely”.
- If the driver only appears on the stack of the failing thread, it says “possibly, but not certain”.
- If the code comes from a hardware report by the processor or the motherboard, it blames no driver.
- If there is nothing but parts of Windows itself, it says that no single driver stands out.

Sometimes only administrators may see the folder with the dumps. You can then choose “Read as administrator”. After you confirm in Windows, a second, temporary Klio process reads that one file and hands it back. The window itself never gets administrator rights.

You can also open a `.dmp` file that someone sent you. Klio only analyzes 64-bit small dumps (the kind in `C:\Windows\Minidump`). For larger dumps it shows just the code and its parameters.

## <a id="agents"></a>For AI agents

`klio.exe --mcp` offers an MCP interface over standard input and output. It is read-only throughout. The settings page has a ready-made configuration to copy, similar to this:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Tool | What it returns |
| --- | --- |
| `get_overview` | The current time, how far back the logs go, the number of problems of each kind, and the most frequent and latest problems |
| `list_incidents` | Problems by kind, text and time |
| `get_incident` | The full explanation of one problem: causes, advice, evidence, dump analysis and the system's own message |
| `list_changes` | Updates, drivers and programs that were installed, and programs that were removed |
| `search_records` | Original records that match a search |
| `get_record` | The original text of one record, and the records before and after it |

What is in the logs goes to the program that asks for it. If that program uses a cloud model, it goes to the cloud as well. If you do not want that, choose “Don't allow” in the settings; it takes effect at once.

## Languages

Klio follows the display language of Windows. You can also pick one of these in the settings, and it switches at once. If Windows uses a language that is not listed, Klio uses English.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Diagnoses, dump analysis, copied reports and MCP output all use the same language. In Arabic, the whole interface is mirrored.

The original is Simplified Chinese. The other languages, including this page, were translated by AI and have not been checked by native speakers. If something reads wrong, you are welcome to [correct the translation](../../CONTRIBUTING.md#翻译).

## Keyboard shortcuts

| Key | What it does |
| --- | --- |
| Ctrl+F | Search |
| ↑, ↓ | Move the selection, also while searching |
| Ctrl+1, Ctrl+2 | Problems, All records |
| Ctrl+O | Open an `.evtx` log or a `.dmp` dump. You can also drag it into the window |
| Ctrl+C | Copy the whole diagnosis of the selected problem, or the original text of the selected record |
| Esc | Leave the settings, or clear the search, the selection, the category and the zoom, one after another |
| F5 | Read again |
| Ctrl+, | Settings |

## Known limits

- On this PC, Klio reads the System and Application logs. From two smaller logs, `Setup` and `Kernel-PnP/Configuration`, it takes only the installed updates and drivers. The Security log needs administrator rights and is not read.
- Search covers the parameters attached to an event, not the description text from the system.
- The maker of a driver is taken from the file of the same name on this PC, so it may be missing when you analyze a dump from another computer.
- System messages are in the display language of Windows. When you open a file from another computer, descriptions may be missing if the program in question is not installed on this PC.
- Windows overwrites the oldest records, so how far back you can look depends on the size limit of the logs. The settings page shows the current limit and how to raise it.

## Contributing

How to build Klio, how the code is organized and how to publish a release are described in [CONTRIBUTING.md](../../CONTRIBUTING.md) (in Chinese).

## License

[MIT](../../LICENSE). Third-party components have their own licenses, listed in the download (`THIRD-PARTY-LICENSES.html`).
