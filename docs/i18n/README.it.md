<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · **Italiano** · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Per capire i registri eventi di Windows**

Schermate blu, spegnimenti improvvisi e crash dei programmi su un’unica linea temporale, con una spiegazione semplice di quello che è successo.

[![Controlli](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 e 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![Licenza MIT](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Download](#download) · [Come si usa](#usage) · [Dump delle schermate blu](#dumps) · [Per gli agenti IA](#agents) · [Contribuire](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="La finestra principale di Klio: in alto la linea temporale con sei tipi di problemi, a sinistra l’elenco dei problemi e a destra la spiegazione di una schermata blu, con il driver che molto probabilmente l’ha causata">
</picture>

<sub>Gli screenshot mostrano l’interfaccia in inglese. I programmi, i driver e le aziende che vi compaiono sono inventati.</sub>

</div>

## Cosa fa

- **Mostra cosa è successo e quando**: sei tipi di problemi condividono la stessa linea temporale, così vedi a colpo d’occhio che cos’altro è andato storto prima e dopo una schermata blu.
- **Mostra che cosa è cambiato prima**: anche gli aggiornamenti, i driver e i programmi installati compaiono sulla linea temporale, e la spiegazione di un problema elenca ciò che è stato installato nei tre giorni precedenti. Klio dice solo che cosa è venuto prima, non che sia la causa.
- **Spiega perché**: per ogni problema trovi cosa è successo, le possibili cause, gli indizi nel registro e cosa puoi fare. Quando il registro non dimostra nulla, Klio non trae conclusioni.
- **Analizza i dump delle schermate blu**: trova il file di dump corrispondente, indica il driver sospetto e dice quanto ne è sicuro.
- **Dice cosa puoi ignorare**: molti “errori” sono innocui. Per quelli che conosce, Klio ti dice se puoi ignorarli.
- **Funziona con gli agenti IA**: tramite MCP, un agente può leggere le stesse diagnosi e gli eventi originali.
- **Parla 20 lingue**: l’interfaccia e le diagnosi sono tradotte e di norma seguono la lingua di visualizzazione di Windows.

Klio è ancora un prototipo. Legge soltanto i registri eventi e i dump delle schermate blu. Non modifica e non cancella mai alcun evento, e non si collega mai a Internet.

## <a id="download"></a>Download

Scarica `klio-v<versione>-windows-x64.zip` dalla pagina [Releases](https://github.com/matsuokajuri/klio/releases), estrailo e avvia `klio.exe`. Non c’è nulla da installare. Funziona su Windows 10 e 11 a 64 bit.

Il programma non ha una firma digitale, quindi al primo avvio Windows potrebbe mostrare il messaggio SmartScreen “PC protetto da Windows”. Assicurati che il file provenga dalla pagina indicata sopra, poi scegli “Ulteriori informazioni” > “Esegui comunque”. Se in Windows 11 è attivo Controllo intelligente delle app (Smart App Control), i programmi senza firma potrebbero essere bloccati del tutto: in quel caso non resta che [compilare Klio da te](../../CONTRIBUTING.md#编译和运行) (la guida è in cinese).

Per verificare che il download sia completo, calcola l’hash SHA-256 del file e confrontalo con quello nel file `.sha256` della stessa pagina:

```powershell
Get-FileHash klio-v0.2.0-windows-x64.zip
```

## <a id="usage"></a>Come si usa

Dall’alto in basso, la finestra segue i passi con cui si cerca un problema:

1. La **barra in alto** stabilisce cosa stai guardando: i registri di questo PC o un file `.evtx`, una ricerca e un periodo. L’ingranaggio a destra apre le impostazioni.
2. La **linea temporale** mostra sei tipi di problemi, uno per riga, lungo lo stesso asse del tempo. Così vedi cosa è andato storto nello stesso momento.
   - Trascina il mouse su un intervallo o usa la rotellina per ingrandire. Con Shift + rotellina ti sposti a sinistra e a destra.
   - Le animazioni seguono l’opzione “Effetti animazione” di Windows (Impostazioni > Accessibilità > Effetti visivi). Puoi anche disattivarle solo per Klio, nelle sue impostazioni.
   - Fai clic su un segno per aprire quel problema, o sul nome di una riga per vedere solo quella categoria.
   - Le zone a strisce oblique sono periodi che il registro non copre. Non significano che sia andato tutto bene. Una barra rossa indica il tempo tra l’arresto e la riaccensione.
   - L’ultima riga mostra le modifiche al sistema: aggiornamenti, driver e programmi installati, e programmi disinstallati. Fai clic sul nome per elencarle tutte a sinistra. I programmi che non usano un pacchetto MSI di solito non lasciano tracce nel registro, quindi l’elenco può non essere completo.
3. L’**elenco a sinistra** mostra i “Problemi” oppure tutti gli “Eventi”. La selezione è la stessa in entrambi, quindi puoi passare dall’uno all’altro per confrontare.
4. Il **riquadro di lettura** spiega cosa è successo, le possibili cause e gli indizi, e sotto riporta gli eventi originali prima e dopo. Fai clic su un evento per leggere lì stesso il messaggio del sistema.

I registri di questo PC si aggiornano da soli quando arrivano nuovi eventi.

Quando in “Eventi” selezioni un evento che Klio conosce, vedi cosa significa e se puoi ignorarlo:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="La pagina con tutti gli eventi: è selezionato un avviso DistributedCOM; a destra Klio dice che di solito si può ignorare, e sotto ci sono gli eventi prima e dopo e il messaggio del sistema">
</picture>

## <a id="dumps"></a>Dump delle schermate blu

Quando selezioni una schermata blu, Klio trova il file di dump corrispondente in base all’ora, controlla a quale driver appartiene l’istruzione che ha causato l’errore e dice quanto ne è sicuro:

- Se l’istruzione si trova in un driver, o se il sistema indica direttamente il driver, dice “molto probabilmente”.
- Se il driver compare solo nello stack del thread in errore, dice “forse, ma non è certo”.
- Se il codice deriva da un errore hardware segnalato dal processore o dalla scheda madre, non dà la colpa ad alcun driver.
- Se ci sono solo componenti di Windows, dice che non emerge nessun driver in particolare.

A volte solo gli amministratori possono vedere la cartella dei dump. In quel caso scegli “Leggi come amministratore”. Dopo la tua conferma in Windows, un secondo processo di Klio, temporaneo, legge quel solo file e ne passa il contenuto alla finestra, che non ottiene mai i diritti di amministratore.

Puoi anche aprire un file `.dmp` che ti ha mandato qualcuno. Klio analizza solo i dump piccoli a 64 bit (quelli che si trovano in `C:\Windows\Minidump`). Di quelli più grandi mostra solo il codice e i suoi parametri.

## <a id="agents"></a>Per gli agenti IA

`klio.exe --mcp` offre un’interfaccia MCP su input e output standard, interamente in sola lettura. Nella pagina delle impostazioni c’è una configurazione pronta da copiare, simile a questa:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Strumento | Cosa restituisce |
| --- | --- |
| `get_overview` | L’ora attuale, fin dove arrivano i registri, il numero di problemi di ogni tipo e i problemi più frequenti e più recenti |
| `list_incidents` | I problemi per tipo, testo e data |
| `get_incident` | La spiegazione completa di un problema: cause, consigli, indizi, analisi del dump e messaggio del sistema |
| `list_changes` | Aggiornamenti, driver e programmi installati, e programmi disinstallati |
| `search_records` | Gli eventi originali che corrispondono a una ricerca |
| `get_record` | Il testo originale di un evento e gli eventi prima e dopo |

Il contenuto dei registri viene passato al programma che lo richiede. Se quel programma usa un modello nel cloud, viene inviato anche lì. Se non vuoi, scegli “Non consentire” nelle impostazioni: ha effetto subito.

## Lingue

Klio segue la lingua di visualizzazione di Windows. Nelle impostazioni puoi anche scegliere una delle lingue qui sotto, e il cambio è immediato. Se la lingua di Windows non è nell’elenco, Klio usa l’inglese.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Le diagnosi, l’analisi dei dump, i rapporti copiati e le risposte MCP sono tutti nella stessa lingua. In arabo l’intera interfaccia è speculare.

L’originale è in cinese semplificato. Le altre lingue, compresa questa pagina, sono state tradotte dall’IA e non sono state riviste da madrelingua. Se qualcosa suona sbagliato, puoi [correggere la traduzione](../../CONTRIBUTING.md#翻译).

## Scorciatoie da tastiera

| Tasto | Cosa fa |
| --- | --- |
| Ctrl+F | Cerca |
| ↑, ↓ | Sposta la selezione, anche durante la ricerca |
| Ctrl+1, Ctrl+2 | Problemi, Eventi |
| Ctrl+O | Apre un registro `.evtx` o un dump `.dmp`. Puoi anche trascinarlo nella finestra |
| Ctrl+C | Copia l’intera diagnosi del problema selezionato, o il testo originale dell’evento selezionato |
| Esc | Chiude le impostazioni, oppure annulla uno dopo l’altro ricerca, selezione, categoria e zoom |
| F5 | Rilegge i registri |
| Ctrl+, | Impostazioni |

## Limiti noti

- Su questo PC, Klio legge i registri Sistema e Applicazione. Da due registri più piccoli, `Setup` e `Kernel-PnP/Configuration`, prende solo gli aggiornamenti e i driver installati. Il registro Sicurezza richiede i diritti di amministratore e non viene letto.
- La ricerca riguarda i parametri allegati a un evento, non il testo della descrizione fornita dal sistema.
- Il produttore di un driver viene ricavato dal file con lo stesso nome su questo PC, quindi può mancare quando analizzi il dump di un altro computer.
- I messaggi del sistema sono nella lingua di visualizzazione di Windows. Quando apri un file di un altro computer, qualche descrizione può mancare se il programma in questione non è installato su questo PC.
- Windows sovrascrive gli eventi più vecchi, quindi quanto indietro puoi andare dipende dalla dimensione massima dei registri. La pagina delle impostazioni mostra il limite attuale e come aumentarlo.

## Contribuire

Come compilare Klio, com’è organizzato il codice e come si pubblica una versione è spiegato in [CONTRIBUTING.md](../../CONTRIBUTING.md) (in cinese).

## Licenza

[MIT](../../LICENSE). I componenti di terze parti hanno le proprie licenze, elencate nel pacchetto scaricato (`THIRD-PARTY-LICENSES.html`).
