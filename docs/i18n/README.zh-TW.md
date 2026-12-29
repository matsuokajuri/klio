<div align="center">

[简体中文](../../README.md) · **繁體中文** · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**看懂 Windows 事件記錄檔**

藍畫面、異常關機和程式當機都畫在同一條時間軸上，並用淺白的話說明發生了什麼事。

[![自動檢查](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![支援 Windows 10 和 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![MIT 授權條款](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[下載](#download) · [使用方式](#usage) · [藍畫面傾印檔](#dumps) · [供 AI 代理程式使用](#agents) · [參與開發](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="Klio 的主視窗：上方是六類問題的時間軸，左側是問題清單，右側說明一次藍畫面，並指出很可能是哪個驅動程式造成的">
</picture>

<sub>截圖是英文介面，其中的程式、驅動程式和公司都是虛構的。</sub>

</div>

## 能做什麼

- **看出先後關係**：六類問題畫在同一條時間軸上，藍畫面前後還發生了哪些事，一眼就能看出來。
- **看看之前動過什麼**：安裝的更新、驅動程式和軟體也畫在時間軸上，問題的說明裡會列出問題發生前三天安裝過什麼。只說先後，不說它就是原因。
- **說明原因**：每個問題都會說明發生了什麼事、可能的原因、記錄檔中的依據，以及接下來可以怎麼做。記錄檔證明不了的事，Klio 不會下結論。
- **分析藍畫面傾印檔**：找出對應的傾印檔，指出可疑的驅動程式，並說明有多少把握。
- **分清楚要不要理會**：很多「錯誤」其實無害。Klio 認得的，會直接告訴你能不能忽略。
- **可搭配 AI 代理程式**：代理程式可以透過 MCP 讀取同樣的診斷和原始記錄。
- **支援 20 種語言**：介面和診斷都有翻譯，預設跟隨 Windows 的顯示語言。

Klio 目前還是原型。它只讀取事件記錄檔和藍畫面傾印檔，不會修改或清除任何記錄，也不會連上網路。

## <a id="download"></a>下載

到 [Releases](https://github.com/matsuokajuri/klio/releases) 下載 `klio-v<版本>-windows-x64.zip`，解壓縮後執行 `klio.exe` 即可，不需要安裝。支援 64 位元的 Windows 10 和 11。

這個程式沒有程式碼簽章，第一次執行時，Windows 可能會跳出 SmartScreen 訊息「Windows 已保護您的電腦」。請先確認檔案是從上面的頁面下載的，再選擇「其他資訊」>「仍要執行」。如果 Windows 11 開啟了「智慧型應用程式控制」（Smart App Control），它可能會直接封鎖沒有簽章的程式，這時只能[自己編譯 Klio](../../CONTRIBUTING.md#编译和运行)（說明文件為簡體中文）。

想確認下載的檔案是否完整，可以算出它的 SHA-256，再和同一頁面上的 `.sha256` 檔案比對：

```powershell
Get-FileHash klio-v0.3.0-windows-x64.zip
```

## <a id="usage"></a>使用方式

視窗由上到下，就是追查問題的順序：

1. **頂端列**決定要看什麼：本機的記錄檔或 `.evtx` 檔案、搜尋字詞，以及時間範圍。右邊的齒輪是設定。
2. **時間軸**把六類問題分列畫在同一條橫軸上，同一時刻出了哪些問題，一眼就能看出來。
   - 拖曳選取一段或滾動滾輪可以放大，Shift + 滾輪可以左右移動。
   - 動畫跟隨 Windows 的「動畫效果」開關（設定 > 協助工具 > 視覺效果），也可以只在 Klio 的設定中關閉。
   - 按一下標記會開啟那個問題，按一下列首的名稱則只看那個類別。
   - 斜線區域是記錄檔沒有涵蓋的時段，不代表沒有出過問題。紅色橫條是從停止到重新開機之間的時間。
   - 最下面一列是系統變動：安裝的更新、驅動程式和軟體，以及解除安裝的軟體。按列首的名稱，左側就會列出所有變動。不使用 MSI 安裝套件的軟體通常不會在記錄檔中留下記錄，所以不一定完整。
3. **左側的清單**可以顯示「問題」或「所有記錄」。兩者共用同一個選取項目，可以來回對照。
4. **閱讀區**說明發生了什麼事、可能的原因和依據，下面接著列出前後的原始記錄。按一下任何一筆，就能直接在原處閱讀系統原始訊息。

本機的記錄檔有新記錄時會自動更新。

在「所有記錄」中選取一筆 Klio 認得的記錄時，它會說明這筆記錄的意思，以及能不能忽略：

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="所有記錄的頁面：選取了一筆 DistributedCOM 警告，右側說明它通常可以忽略，下面是前後的記錄和系統原始訊息">
</picture>

## <a id="dumps"></a>藍畫面傾印檔

選取一次藍畫面時，Klio 會依時間找出對應的傾印檔，查看出錯的指令屬於哪個驅動程式，並說明有多少把握：

- 指令就在某個驅動程式中，或系統直接指明了它，會說「很可能」是它造成的。
- 只在出錯執行緒的堆疊上看到它，會說「可能」與它有關，「還不能確定」。
- 藍畫面代碼來自處理器或主機板的硬體回報時，不會歸咎於任何驅動程式。
- 只有 Windows 自己的元件時，會直接說「看不出是哪個驅動程式」。

存放傾印檔的資料夾有時只有系統管理員能查看。這時可以選擇「以系統管理員身分讀取」，在 Windows 中確認後，會由另一個暫時的 Klio 處理程序讀取這一個檔案再交回來。視窗本身始終沒有系統管理員權限。

你也可以直接開啟別人傳來的 `.dmp` 檔案。Klio 只分析 64 位元的小型傾印檔（`C:\Windows\Minidump` 中的那種）；更大的傾印檔只會顯示代碼和參數。

## <a id="agents"></a>供 AI 代理程式使用

`klio.exe --mcp` 透過標準輸入和輸出提供 MCP 介面，全部唯讀。設定頁面中有現成的設定可以複製，內容類似這樣：

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| 工具 | 傳回的內容 |
| --- | --- |
| `get_overview` | 現在的時間、記錄檔最早到什麼時候、各類問題的次數，以及出現最多和最近的問題 |
| `list_incidents` | 依類別、文字和時間列出問題 |
| `get_incident` | 一個問題的完整說明：原因、建議、依據、傾印檔分析和系統原始訊息 |
| `list_changes` | 安裝的更新、驅動程式和軟體，以及解除安裝的軟體 |
| `search_records` | 符合搜尋條件的原始記錄 |
| `get_record` | 一筆記錄的原始訊息，以及它前後的記錄 |

記錄檔內容會交給提出要求的程式。如果那個程式使用雲端模型，內容也會傳送到雲端。不希望這樣的話，請在設定中選擇「不允許」，立即生效。

## 語言

Klio 預設跟隨 Windows 的顯示語言，也可以在設定中固定使用下列其中一種，選擇後立即切換。如果 Windows 的顯示語言不在其中，Klio 會使用英文。

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

診斷、傾印檔分析、複製出來的報告和 MCP 的輸出，都會使用同一種語言。選擇阿拉伯文時，整個介面會左右對調。

原文是簡體中文。包括本頁在內的其他語言都由 AI 翻譯，還沒有經過母語人士校對。如果發現翻譯有誤，歡迎[直接修正譯文](../../CONTRIBUTING.md#翻译)。

## 鍵盤快速鍵

| 按鍵 | 作用 |
| --- | --- |
| Ctrl+F | 搜尋 |
| ↑、↓ | 移動選取項目，搜尋時也可以使用 |
| Ctrl+1、Ctrl+2 | 問題、所有記錄 |
| Ctrl+O | 開啟 `.evtx` 記錄檔或 `.dmp` 傾印檔，也可以直接拖曳到視窗中 |
| Ctrl+C | 選取問題時複製完整的診斷，選取記錄時複製原始訊息 |
| Esc | 離開設定，或依序取消搜尋、選取、類別和放大 |
| F5 | 重新讀取 |
| Ctrl+, | 設定 |

## 已知限制

- 在本機上，Klio 讀取「系統」和「應用程式」記錄檔，另外從 `Setup` 和 `Kernel-PnP/Configuration` 這兩個較小的記錄檔中只取出安裝的更新和驅動程式。「安全性」記錄檔需要系統管理員權限，因此不會讀取。
- 搜尋的範圍是事件附帶的參數，不包括系統的說明文字。
- 驅動程式的廠商取自本機上的同名檔案，因此分析其他電腦的傾印檔時，可能會查不到。
- 系統原始訊息使用 Windows 的顯示語言。開啟其他電腦的檔案時，如果本機沒有安裝對應的程式，可能會沒有說明文字。
- Windows 會覆寫最舊的記錄，所以能查到多久以前，取決於記錄檔的大小上限。設定頁面會顯示目前的上限，以及調高的方法。

## 參與開發

編譯方法、程式碼結構和發布步驟，請見 [CONTRIBUTING.md](../../CONTRIBUTING.md)（簡體中文）。

## 授權條款

[MIT](../../LICENSE)。第三方元件各有自己的授權條款，清單在下載的壓縮檔中（`THIRD-PARTY-LICENSES.html`）。
