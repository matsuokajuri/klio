<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · **Polski** · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Zrozum dzienniki zdarzeń systemu Windows**

Niebieskie ekrany, nagłe wyłączenia i awarie programów na jednej osi czasu, z prostym wyjaśnieniem, co się stało.

[![Automatyczne sprawdzanie](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 i 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![Licencja MIT](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Pobieranie](#download) · [Jak używać](#usage) · [Zrzuty pamięci niebieskiego ekranu](#dumps) · [Dla agentów AI](#agents) · [Współtworzenie](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="Główne okno programu Klio: u góry oś czasu z sześcioma rodzajami problemów, po lewej lista problemów, a po prawej wyjaśnienie niebieskiego ekranu ze wskazaniem sterownika, który najprawdopodobniej go wywołał">
</picture>

<sub>Zrzuty ekranu pokazują interfejs w języku angielskim. Widoczne na nich programy, sterowniki i firmy są zmyślone.</sub>

</div>

## Co potrafi

- **Pokazuje, co i kiedy się stało**: sześć rodzajów problemów ma wspólną oś czasu, więc od razu widać, co jeszcze poszło nie tak przed niebieskim ekranem i po nim.
- **Pokazuje, co zmieniło się wcześniej**: zainstalowane aktualizacje, sterowniki i programy też są na osi czasu, a opis problemu wymienia, co zainstalowano w ciągu trzech dni przed nim. Klio mówi tylko, co było pierwsze, a nie że to przyczyna.
- **Wyjaśnia dlaczego**: przy każdym problemie znajdziesz opis tego, co się stało, możliwe przyczyny, ślady w dzienniku i wskazówki, co możesz zrobić. Jeśli dziennik niczego nie dowodzi, Klio nie wyciąga wniosków.
- **Analizuje zrzuty pamięci**: znajduje plik zrzutu z danego niebieskiego ekranu, wskazuje podejrzany sterownik i mówi, na ile jest to pewne.
- **Mówi, co można zignorować**: wiele „błędów” jest nieszkodliwych. Jeśli Klio zna dany błąd, mówi, czy można go zignorować.
- **Współpracuje z agentami AI**: przez MCP agent może odczytać te same diagnozy i oryginalne zdarzenia.
- **Mówi w 20 językach**: interfejs i diagnozy są przetłumaczone i domyślnie używają języka wyświetlania systemu Windows.

Klio to wciąż prototyp. Jedynie odczytuje dzienniki zdarzeń i zrzuty pamięci. Nigdy nie zmienia ani nie usuwa żadnych zdarzeń i nigdy nie łączy się z internetem.

## <a id="download"></a>Pobieranie

Pobierz `klio-v<wersja>-windows-x64.zip` ze strony [Releases](https://github.com/matsuokajuri/klio/releases), rozpakuj i uruchom `klio.exe`. Niczego nie trzeba instalować. Program działa w 64-bitowych systemach Windows 10 i 11.

Program nie ma podpisu cyfrowego, więc przy pierwszym uruchomieniu może się pojawić komunikat SmartScreen „System Windows ochronił ten komputer”. Upewnij się, że plik pochodzi z powyższej strony, a potem wybierz „Więcej informacji” > „Uruchom mimo to”. Jeśli w systemie Windows 11 włączona jest Inteligentna kontrola aplikacji (Smart App Control), może ona całkowicie blokować niepodpisane programy. Wtedy pozostaje tylko [samodzielna kompilacja](../../CONTRIBUTING.md#编译和运行) (instrukcja jest po chińsku).

Aby sprawdzić, czy plik pobrał się w całości, oblicz jego sumę SHA-256 i porównaj ją z sumą podaną w pliku `.sha256` na tej samej stronie:

```powershell
Get-FileHash klio-v0.3.0-windows-x64.zip
```

## <a id="usage"></a>Jak używać

Układ okna od góry do dołu odpowiada kolejnym krokom szukania przyczyny problemu:

1. **Górny pasek** decyduje o tym, co oglądasz: dzienniki tego komputera lub plik `.evtx`, wyszukiwany tekst i zakres czasu. Koło zębate po prawej otwiera ustawienia.
2. **Oś czasu** pokazuje sześć rodzajów problemów, każdy w osobnym wierszu, na wspólnej skali czasu. Dzięki temu widać, co poszło nie tak w tym samym momencie.
   - Przeciągnij myszą po wybranym odcinku lub użyj kółka, aby powiększyć. Shift + kółko przesuwa widok w lewo i w prawo.
   - Animacje zależą od przełącznika „Efekty animacji” w systemie Windows (Ustawienia > Ułatwienia dostępu > Efekty wizualne). Możesz je też wyłączyć tylko w Klio, w ustawieniach programu.
   - Kliknij znacznik, aby otworzyć dany problem, lub nazwę wiersza, aby zobaczyć tylko tę kategorię.
   - Zakreskowane obszary to okresy, których dziennik nie obejmuje. Nie oznacza to, że nic złego się wtedy nie działo. Czerwony pasek to czas od zatrzymania komputera do ponownego włączenia.
   - Najniższy wiersz to zmiany w systemie: zainstalowane aktualizacje, sterowniki i programy oraz odinstalowane programy. Kliknij jego nazwę, aby wyświetlić wszystkie po lewej. Programy bez pakietu MSI zwykle nie zostawiają śladu w dzienniku, więc lista może być niepełna.
3. **Lista po lewej** pokazuje „Problemy” albo wszystkie „Zdarzenia”. Zaznaczenie jest wspólne, więc możesz przełączać się między nimi i porównywać.
4. **Panel szczegółów** wyjaśnia, co się stało, podaje możliwe przyczyny i ślady w dzienniku, a niżej pokazuje oryginalne zdarzenia przed i po. Kliknij zdarzenie, aby w tym samym miejscu przeczytać komunikat systemu.

Dzienniki tego komputera odświeżają się same, gdy pojawią się nowe zdarzenia.

Gdy na liście „Zdarzenia” zaznaczysz takie, które Klio zna, zobaczysz, co ono oznacza i czy można je zignorować:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="Strona ze wszystkimi zdarzeniami: zaznaczone jest ostrzeżenie DistributedCOM, po prawej widać informację, że zwykle można je zignorować, a niżej zdarzenia przed i po oraz komunikat systemu">
</picture>

## <a id="dumps"></a>Zrzuty pamięci niebieskiego ekranu

Gdy zaznaczysz niebieski ekran, Klio na podstawie czasu znajdzie właściwy plik zrzutu, sprawdzi, do którego sterownika należy instrukcja, która wywołała błąd, i powie, na ile jest to pewne:

- Jeśli instrukcja znajduje się w sterowniku albo system wskazuje go wprost, Klio mówi „najprawdopodobniej”.
- Jeśli sterownik widać tylko na stosie wątku, w którym wystąpił błąd, Klio mówi „możliwy związek, ale nie ma pewności”.
- Jeśli kod pochodzi z błędu sprzętowego zgłoszonego przez procesor lub płytę główną, Klio nie obwinia żadnego sterownika.
- Jeśli są tam tylko składniki systemu Windows, Klio mówi, że nie widać, który sterownik zawinił.

Czasem folder ze zrzutami pamięci widzą tylko administratorzy. Możesz wtedy wybrać „Odczytaj jako administrator”. Gdy potwierdzisz to w systemie Windows, drugi, tymczasowy proces Klio odczyta ten jeden plik i przekaże jego zawartość. Samo okno nigdy nie dostaje uprawnień administratora.

Możesz też otworzyć plik `.dmp`, który ktoś Ci przysłał. Klio analizuje tylko małe zrzuty pamięci z systemów 64-bitowych (takie jak w `C:\Windows\Minidump`). W przypadku większych pokazuje tylko kod i jego parametry.

## <a id="agents"></a>Dla agentów AI

`klio.exe --mcp` udostępnia interfejs MCP przez standardowe wejście i wyjście, wyłącznie do odczytu. W ustawieniach jest gotowa konfiguracja do skopiowania, podobna do tej:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Narzędzie | Co zwraca |
| --- | --- |
| `get_overview` | Bieżący czas, jak daleko sięgają dzienniki, liczbę problemów każdego rodzaju oraz problemy najczęstsze i najnowsze |
| `list_incidents` | Problemy według rodzaju, tekstu i czasu |
| `get_incident` | Pełne wyjaśnienie jednego problemu: przyczyny, wskazówki, ślady, analizę zrzutu pamięci i komunikat systemu |
| `list_changes` | Zainstalowane aktualizacje, sterowniki i programy oraz odinstalowane programy |
| `search_records` | Oryginalne zdarzenia pasujące do wyszukiwania |
| `get_record` | Oryginalny tekst jednego zdarzenia oraz zdarzenia przed nim i po nim |

Zawartość dzienników trafia do programu, który o nią prosi. Jeśli korzysta on z modelu w chmurze, trafia też do chmury. Jeśli tego nie chcesz, wybierz w ustawieniach „Nie zezwalaj”; działa to od razu.

## Języki

Klio używa języka wyświetlania systemu Windows. W ustawieniach możesz też wybrać jeden z poniższych języków, a zmiana nastąpi od razu. Jeśli języka systemu Windows nie ma na liście, Klio używa angielskiego.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Diagnozy, analiza zrzutów pamięci, kopiowane raporty i odpowiedzi MCP są zawsze w tym samym języku. Po wybraniu arabskiego cały interfejs jest odbity lustrzanie.

Oryginał powstał w uproszczonym chińskim. Pozostałe wersje językowe, w tym ta strona, zostały przetłumaczone przez AI i nie sprawdzili ich rodzimi użytkownicy tych języków. Jeśli coś brzmi źle, możesz [poprawić tłumaczenie](../../CONTRIBUTING.md#翻译).

## Skróty klawiszowe

| Klawisz | Działanie |
| --- | --- |
| Ctrl+F | Wyszukiwanie |
| ↑, ↓ | Przesuwa zaznaczenie, także podczas wyszukiwania |
| Ctrl+1, Ctrl+2 | Problemy, Zdarzenia |
| Ctrl+O | Otwiera dziennik `.evtx` lub zrzut pamięci `.dmp`. Plik można też przeciągnąć do okna |
| Ctrl+C | Kopiuje całą diagnozę zaznaczonego problemu lub oryginalny tekst zaznaczonego zdarzenia |
| Esc | Zamyka ustawienia albo kolejno czyści wyszukiwanie, zaznaczenie, kategorię i powiększenie |
| F5 | Odczytuje dzienniki ponownie |
| Ctrl+, | Ustawienia |

## Znane ograniczenia

- Na tym komputerze Klio odczytuje dzienniki System i Aplikacja. Z dwóch mniejszych dzienników, `Setup` i `Kernel-PnP/Configuration`, bierze tylko zainstalowane aktualizacje i sterowniki. Dziennik Zabezpieczenia wymaga uprawnień administratora i nie jest odczytywany.
- Wyszukiwanie obejmuje parametry dołączone do zdarzenia, a nie tekst opisu z systemu.
- Producent sterownika jest odczytywany z pliku o tej samej nazwie na tym komputerze, więc może go brakować, gdy analizujesz zrzut pamięci z innego komputera.
- Komunikaty systemu są w języku wyświetlania systemu Windows. Gdy otworzysz plik z innego komputera, może brakować opisów, jeśli dany program nie jest zainstalowany na tym komputerze.
- System Windows nadpisuje najstarsze zdarzenia, więc to, jak daleko wstecz sięgniesz, zależy od limitu rozmiaru dzienników. W ustawieniach widać obecny limit i sposób jego zwiększenia.

## Współtworzenie

Jak skompilować Klio, jak zorganizowany jest kod i jak wydać nową wersję, opisuje [CONTRIBUTING.md](../../CONTRIBUTING.md) (po chińsku).

## Licencja

[MIT](../../LICENSE). Składniki innych firm mają własne licencje, wymienione w pobranym pliku (`THIRD-PARTY-LICENSES.html`).
