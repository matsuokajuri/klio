<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Deutsch** · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Windows-Ereignisprotokolle verstehen**

Bluescreens, plötzliche Abschaltungen und Programmabstürze auf einer Zeitachse, dazu eine verständliche Erklärung, was passiert ist.

[![Automatische Prüfungen](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 und 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![MIT-Lizenz](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Download](#download) · [Bedienung](#usage) · [Bluescreen-Speicherabbilder](#dumps) · [Für KI-Agenten](#agents) · [Mitwirken](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="Das Hauptfenster von Klio: oben eine Zeitachse mit sechs Arten von Problemen, links die Liste der Probleme, rechts die Erklärung eines Bluescreens mit dem Treiber, der ihn sehr wahrscheinlich verursacht hat">
</picture>

<sub>Die Screenshots zeigen die englische Oberfläche. Die Programme, Treiber und Firmen darin sind erfunden.</sub>

</div>

## Was Klio kann

- **Zeigt, was wann passiert ist**: Sechs Arten von Problemen liegen auf einer gemeinsamen Zeitachse. So sehen Sie auf einen Blick, was rund um einen Bluescreen noch schiefgegangen ist.
- **Zeigt, was sich vorher geändert hat**: Installierte Updates, Treiber und Programme stehen ebenfalls auf der Zeitachse, und die Erklärung eines Problems nennt, was in den drei Tagen davor installiert wurde. Klio sagt nur, was zuerst kam, nicht, dass es die Ursache war.
- **Erklärt die Gründe**: Zu jedem Problem erfahren Sie, was passiert ist, welche Ursachen möglich sind, welche Belege im Protokoll stehen und was Sie als Nächstes tun können. Was das Protokoll nicht belegt, behauptet Klio auch nicht.
- **Analysiert Bluescreen-Speicherabbilder**: Klio findet das passende Speicherabbild, nennt den verdächtigen Treiber und sagt, wie sicher das ist.
- **Sagt, was Sie ignorieren können**: Viele „Fehler“ sind harmlos. Bei denen, die Klio kennt, steht dabei, ob Sie sie ignorieren können.
- **Arbeitet mit KI-Agenten zusammen**: Über MCP kann ein Agent dieselben Diagnosen und die Originaleinträge lesen.
- **Spricht 20 Sprachen**: Oberfläche und Diagnosen sind übersetzt und richten sich standardmäßig nach der Anzeigesprache von Windows.

Klio ist noch ein Prototyp. Es liest nur Ereignisprotokolle und Bluescreen-Speicherabbilder. Es ändert oder löscht keine Einträge und verbindet sich nie mit dem Internet.

## <a id="download"></a>Download

Laden Sie `klio-v<Version>-windows-x64.zip` von der Seite [Releases](https://github.com/matsuokajuri/klio/releases) herunter, entpacken Sie die Datei und starten Sie `klio.exe`. Eine Installation ist nicht nötig. Klio läuft auf 64-Bit-Versionen von Windows 10 und 11.

Das Programm ist nicht signiert. Beim ersten Start zeigt Windows deshalb vielleicht die SmartScreen-Meldung „Der Computer wurde durch Windows geschützt“. Vergewissern Sie sich, dass die Datei von der oben genannten Seite stammt, und wählen Sie dann „Weitere Informationen“ > „Trotzdem ausführen“. Ist in Windows 11 die „Intelligente App-Steuerung“ (Smart App Control) eingeschaltet, blockiert sie Programme ohne Signatur möglicherweise ganz. Dann bleibt nur, [Klio selbst zu kompilieren](../../CONTRIBUTING.md#编译和运行) (die Anleitung ist auf Chinesisch).

Ob der Download vollständig ist, können Sie mit dem SHA-256-Wert prüfen. Berechnen Sie ihn und vergleichen Sie ihn mit der `.sha256`-Datei auf derselben Seite:

```powershell
Get-FileHash klio-v0.2.0-windows-x64.zip
```

## <a id="usage"></a>Bedienung

Das Fenster ist von oben nach unten so aufgebaut, wie man einem Problem nachgeht:

1. In der **oberen Leiste** legen Sie fest, was Sie ansehen: die Protokolle dieses PCs oder eine `.evtx`-Datei, einen Suchbegriff und einen Zeitraum. Das Zahnrad rechts öffnet die Einstellungen.
2. Die **Zeitachse** zeigt sechs Arten von Problemen, jede in einer eigenen Zeile. So sehen Sie, was zur selben Zeit schiefgegangen ist.
   - Zum Vergrößern ziehen Sie über einen Abschnitt oder scrollen. Mit Shift + Scrollen bewegen Sie sich nach links und rechts.
   - Animationen richten sich nach dem Schalter „Animationseffekte“ in Windows (Einstellungen > Barrierefreiheit > Visuelle Effekte). Sie können sie in den Einstellungen von Klio auch nur für Klio ausschalten.
   - Ein Klick auf eine Markierung öffnet das Problem. Ein Klick auf den Namen einer Zeile zeigt nur diese Art von Problemen.
   - Schraffiert sind Zeiten, die das Protokoll nicht abdeckt. Das heißt nicht, dass dort nichts schiefgegangen ist. Ein roter Balken steht für die Zeit vom Ausfall bis zum nächsten Start.
   - Die unterste Zeile zeigt Systemänderungen: installierte Updates, Treiber und Programme sowie entfernte Programme. Ein Klick auf ihren Namen listet links alle auf. Programme ohne MSI-Paket hinterlassen meist nichts im Protokoll, die Liste ist also nicht unbedingt vollständig.
3. Die **Liste links** zeigt entweder „Probleme“ oder „Alle Einträge“. Die Auswahl gilt für beide, Sie können also zum Vergleichen hin und her wechseln.
4. Der **Lesebereich** erklärt, was passiert ist, und nennt mögliche Ursachen und Belege. Darunter stehen die Originaleinträge davor und danach. Klicken Sie auf einen Eintrag, um die Originalmeldung des Systems gleich an dieser Stelle zu lesen.

Kommen neue Einträge hinzu, werden die Protokolle dieses PCs automatisch aktualisiert.

Wählen Sie unter „Alle Einträge“ einen Eintrag aus, den Klio kennt, erfahren Sie, was er bedeutet und ob Sie ihn ignorieren können:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="Die Seite mit allen Einträgen: Eine DistributedCOM-Warnung ist ausgewählt. Rechts steht, dass sie meist unbedenklich ist, darunter folgen die Einträge davor und danach und die Originalmeldung des Systems">
</picture>

## <a id="dumps"></a>Bluescreen-Speicherabbilder

Wenn Sie einen Bluescreen auswählen, sucht Klio anhand des Zeitpunkts das passende Speicherabbild. Es prüft, in welchem Treiber der fehlerhafte Befehl lag, und sagt, wie sicher das Ergebnis ist:

- Liegt der Befehl in einem Treiber oder nennt das System den Treiber direkt, heißt es „sehr wahrscheinlich“.
- Taucht der Treiber nur auf dem Stapel des fehlerhaften Threads auf, heißt es „möglicherweise, aber nicht sicher“.
- Stammt der Code aus einer Hardwaremeldung des Prozessors oder Mainboards, gibt Klio keinem Treiber die Schuld.
- Finden sich nur Komponenten von Windows selbst, heißt es „Kein bestimmter Treiber erkennbar“.

Manchmal können nur Administratoren den Ordner mit den Speicherabbildern öffnen. Dann können Sie „Als Administrator lesen“ wählen. Sobald Sie das in Windows bestätigt haben, liest ein zweiter, nur kurz laufender Klio-Prozess diese eine Datei und gibt sie weiter. Das Fenster selbst bekommt nie Administratorrechte.

Sie können auch eine `.dmp`-Datei öffnen, die Ihnen jemand geschickt hat. Klio analysiert nur kleine Speicherabbilder von 64-Bit-Systemen (wie die in `C:\Windows\Minidump`). Bei größeren zeigt es nur den Code und die Parameter.

## <a id="agents"></a>Für KI-Agenten

`klio.exe --mcp` bietet eine MCP-Schnittstelle über die Standardein- und -ausgabe. Sie kann nur lesen. In den Einstellungen finden Sie eine fertige Konfiguration zum Kopieren, die etwa so aussieht:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Tool | Was es liefert |
| --- | --- |
| `get_overview` | Die aktuelle Zeit, wie weit die Protokolle zurückreichen, die Anzahl der Probleme jeder Art sowie die häufigsten und die neuesten Probleme |
| `list_incidents` | Probleme nach Art, Text und Zeit |
| `get_incident` | Die vollständige Erklärung eines Problems: Ursachen, Empfehlungen, Belege, Analyse des Speicherabbilds und Originalmeldung des Systems |
| `list_changes` | Installierte Updates, Treiber und Programme sowie entfernte Programme |
| `search_records` | Originaleinträge, die zu einer Suche passen |
| `get_record` | Den Originaltext eines Eintrags sowie die Einträge davor und danach |

Die Protokollinhalte gehen an das Programm, das sie abfragt. Nutzt es ein Cloud-Modell, gelangen sie auch in die Cloud. Wenn Sie das nicht möchten, wählen Sie in den Einstellungen „Nicht erlauben“. Das gilt sofort.

## Sprachen

Klio richtet sich nach der Anzeigesprache von Windows. Sie können in den Einstellungen auch eine der folgenden Sprachen wählen, die Oberfläche wechselt dann sofort. Ist die Sprache Ihres Windows nicht dabei, verwendet Klio Englisch.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Diagnosen, Analysen von Speicherabbildern, kopierte Berichte und die MCP-Ausgabe verwenden alle dieselbe Sprache. Auf Arabisch ist die gesamte Oberfläche gespiegelt.

Das Original ist auf vereinfachtem Chinesisch. Die anderen Sprachen und auch diese Seite hat eine KI übersetzt; Muttersprachler haben sie noch nicht geprüft. Wenn etwas falsch klingt, können Sie gern [die Übersetzung verbessern](../../CONTRIBUTING.md#翻译).

## Tastenkombinationen

| Taste | Funktion |
| --- | --- |
| Ctrl+F | Suchen |
| ↑, ↓ | Auswahl bewegen, auch beim Suchen |
| Ctrl+1, Ctrl+2 | Probleme, Alle Einträge |
| Ctrl+O | Ein `.evtx`-Protokoll oder ein `.dmp`-Speicherabbild öffnen. Sie können die Datei auch ins Fenster ziehen |
| Ctrl+C | Die ganze Diagnose des ausgewählten Problems oder den Originaltext des ausgewählten Eintrags kopieren |
| Esc | Die Einstellungen verlassen oder nacheinander Suche, Auswahl, Kategorie und Zoom aufheben |
| F5 | Neu einlesen |
| Ctrl+, | Einstellungen |

## Bekannte Einschränkungen

- Auf diesem PC liest Klio die Protokolle „System“ und „Anwendung“. Aus zwei kleineren Protokollen, `Setup` und `Kernel-PnP/Configuration`, übernimmt es nur die installierten Updates und Treiber. Das Protokoll „Sicherheit“ erfordert Administratorrechte und wird nicht gelesen.
- Die Suche erfasst die Parameter eines Ereignisses, nicht den Beschreibungstext des Systems.
- Den Hersteller eines Treibers entnimmt Klio der gleichnamigen Datei auf diesem PC. Bei Speicherabbildern von einem anderen Computer kann er deshalb fehlen.
- Die Originalmeldungen des Systems erscheinen in der Anzeigesprache von Windows. Bei Dateien von einem anderen Computer kann die Beschreibung fehlen, wenn das zugehörige Programm auf diesem PC nicht installiert ist.
- Windows überschreibt die ältesten Einträge. Wie weit Sie zurückblicken können, hängt also davon ab, wie groß die Protokolle werden dürfen. In den Einstellungen sehen Sie die aktuelle Grenze und wie Sie sie erhöhen.

## Mitwirken

Wie Sie Klio kompilieren, wie der Code aufgebaut ist und wie eine neue Version veröffentlicht wird, steht in [CONTRIBUTING.md](../../CONTRIBUTING.md) (auf Chinesisch).

## Lizenz

[MIT](../../LICENSE). Komponenten von Drittanbietern haben eigene Lizenzen. Eine Liste liegt dem Download bei (`THIRD-PARTY-LICENSES.html`).
