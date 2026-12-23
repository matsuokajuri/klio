<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **Français** · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Comprendre les journaux d’événements de Windows**

Écrans bleus, arrêts brutaux et plantages de programmes sur une même chronologie, avec une explication simple de ce qui s’est passé.

[![Vérifications](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 et 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![Licence MIT](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Télécharger](#download) · [Mode d’emploi](#usage) · [Vidages d’écran bleu](#dumps) · [Pour les agents IA](#agents) · [Contribuer](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="La fenêtre principale de Klio : en haut, une chronologie de six types de problèmes ; à gauche, la liste des problèmes ; à droite, l’explication d’un écran bleu, avec le pilote qui l’a très probablement causé">
</picture>

<sub>Les captures d’écran montrent l’interface en anglais. Les programmes, les pilotes et les entreprises qui y figurent sont fictifs.</sub>

</div>

## Ce que fait Klio

- **Montrer ce qui s’est passé, et quand** : six types de problèmes partagent la même chronologie. Vous voyez d’un coup d’œil ce qui a mal tourné juste avant et juste après un écran bleu.
- **Montrer ce qui a changé avant** : les mises à jour, pilotes et logiciels installés figurent aussi sur la chronologie, et l’explication d’un problème indique ce qui a été installé dans les trois jours précédents. Klio dit seulement ce qui est arrivé en premier, pas que c’est la cause.
- **Expliquer pourquoi** : pour chaque problème, Klio indique ce qui s’est passé, les causes possibles, les indices dans le journal et ce que vous pouvez faire. Quand le journal ne prouve rien, Klio ne tire pas de conclusion.
- **Analyser les vidages d’écran bleu** : Klio retrouve le fichier de vidage mémoire correspondant, désigne le pilote suspect et dit à quel point il en est sûr.
- **Dire ce que vous pouvez ignorer** : beaucoup d’« erreurs » sont sans conséquence. Pour celles qu’il connaît, Klio précise si vous pouvez les ignorer.
- **Fonctionner avec les agents IA** : via MCP, un agent peut lire les mêmes diagnostics et les événements d’origine.
- **Parler 20 langues** : l’interface et les diagnostics sont traduits, et suivent par défaut la langue d’affichage de Windows.

Klio est encore un prototype. Il se contente de lire les journaux d’événements et les vidages d’écran bleu. Il ne modifie et n’efface jamais aucun événement, et ne se connecte jamais à Internet.

## <a id="download"></a>Télécharger

Téléchargez `klio-v<version>-windows-x64.zip` sur la page [Releases](https://github.com/matsuokajuri/klio/releases), décompressez-le et lancez `klio.exe`. Il n’y a rien à installer. Klio fonctionne sur Windows 10 et 11, en version 64 bits.

Le programme n’a pas de signature numérique. Au premier lancement, Windows peut donc afficher le message SmartScreen « Windows a protégé votre ordinateur ». Assurez-vous que le fichier vient bien de la page ci-dessus, puis cliquez sur « Informations complémentaires » > « Exécuter quand même ». Si le Contrôle intelligent des applications (Smart App Control) est activé dans Windows 11, il peut bloquer complètement les programmes non signés. Il ne reste alors qu’à [compiler Klio vous-même](../../CONTRIBUTING.md#编译和运行) (le guide est en chinois).

Pour vérifier que le téléchargement est complet, calculez son empreinte SHA-256 et comparez-la à celle du fichier `.sha256` proposé sur la même page :

```powershell
Get-FileHash klio-v0.2.0-windows-x64.zip
```

## <a id="usage"></a>Mode d’emploi

De haut en bas, la fenêtre suit les étapes de la recherche d’un problème :

1. La **barre du haut** définit ce que vous regardez : les journaux de ce PC ou un fichier `.evtx`, une recherche et une période. L’engrenage à droite ouvre les paramètres.
2. La **chronologie** présente six types de problèmes, chacun sur sa ligne, le long d’un même axe du temps. Vous voyez ainsi ce qui a mal tourné au même moment.
   - Faites glisser la souris sur une période ou tournez la molette pour zoomer. Shift + molette permet de se déplacer vers la gauche ou la droite.
   - Les animations suivent le réglage « Effets d’animation » de Windows (Paramètres > Accessibilité > Effets visuels). Vous pouvez aussi les désactiver uniquement pour Klio, dans ses paramètres.
   - Cliquez sur un repère pour ouvrir le problème, ou sur le nom d’une ligne pour ne voir que cette catégorie.
   - Les zones hachurées sont des périodes que le journal ne couvre pas. Elles ne veulent pas dire que tout allait bien. Une barre rouge correspond au temps écoulé entre l’arrêt et la remise en marche.
   - La dernière ligne montre les changements du système : mises à jour, pilotes et logiciels installés, et logiciels désinstallés. Cliquez sur son nom pour tous les lister à gauche. Les logiciels sans paquet MSI ne laissent en général rien dans le journal, la liste peut donc être incomplète.
3. La **liste de gauche** affiche soit les « Problèmes », soit tous les « Événements ». La sélection est commune aux deux : vous pouvez passer de l’une à l’autre pour comparer.
4. Le **volet de lecture** explique ce qui s’est passé, les causes possibles et les indices, puis affiche les événements d’origine avant et après. Cliquez sur un événement pour lire sur place le message du système.

Les journaux de ce PC se mettent à jour tout seuls dès que de nouveaux événements arrivent.

Quand vous sélectionnez dans « Événements » un événement que Klio connaît, vous voyez ce qu’il signifie et si vous pouvez l’ignorer :

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="La page de tous les événements : un avertissement DistributedCOM est sélectionné ; à droite, Klio indique qu’il peut généralement être ignoré, puis affiche les événements avant et après et le message du système">
</picture>

## <a id="dumps"></a>Vidages d’écran bleu

Quand vous sélectionnez un écran bleu, Klio retrouve le fichier de vidage correspondant d’après l’heure, cherche à quel pilote appartient l’instruction en cause et dit à quel point il en est sûr :

- Si l’instruction se trouve dans un pilote, ou si le système désigne directement ce pilote, Klio dit « très probablement ».
- Si le pilote n’apparaît que dans la pile du thread en cause, Klio dit « peut-être, sans certitude ».
- Si le code vient d’une erreur matérielle signalée par le processeur ou la carte mère, Klio ne met en cause aucun pilote.
- S’il n’y a que des composants de Windows, Klio dit qu’aucun pilote précis ne ressort.

Parfois, seuls les administrateurs peuvent voir le dossier des vidages. Cliquez alors sur « Lire en tant qu’administrateur ». Une fois que vous avez confirmé dans Windows, un second processus Klio, temporaire, lit ce seul fichier et en transmet le contenu. La fenêtre elle-même n’obtient jamais les droits d’administrateur.

Vous pouvez aussi ouvrir un fichier `.dmp` que quelqu’un vous a envoyé. Klio n’analyse que les petits vidages 64 bits (comme ceux de `C:\Windows\Minidump`). Pour les vidages plus gros, il affiche seulement le code et ses paramètres.

## <a id="agents"></a>Pour les agents IA

`klio.exe --mcp` fournit une interface MCP sur l’entrée et la sortie standard, entièrement en lecture seule. La page des paramètres propose une configuration prête à copier, qui ressemble à ceci :

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Outil | Ce qu’il renvoie |
| --- | --- |
| `get_overview` | L’heure actuelle, la date jusqu’à laquelle remontent les journaux, le nombre de problèmes de chaque type, et les problèmes les plus fréquents et les plus récents |
| `list_incidents` | Les problèmes, par type, par texte et par date |
| `get_incident` | L’explication complète d’un problème : causes, conseils, indices, analyse du vidage et message du système |
| `list_changes` | Les mises à jour, pilotes et logiciels installés, et les logiciels désinstallés |
| `search_records` | Les événements d’origine qui correspondent à une recherche |
| `get_record` | Le texte d’origine d’un événement, ainsi que les événements avant et après |

Le contenu des journaux est transmis au programme qui le demande. Si ce programme utilise un modèle dans le cloud, ce contenu y est envoyé aussi. Si vous ne le souhaitez pas, choisissez « Refuser » dans les paramètres ; c’est immédiat.

## Langues

Klio suit la langue d’affichage de Windows. Vous pouvez aussi choisir l’une des langues ci-dessous dans les paramètres ; le changement est immédiat. Si la langue de Windows ne figure pas dans la liste, Klio s’affiche en anglais.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Les diagnostics, l’analyse des vidages, les rapports copiés et les réponses MCP sont tous dans la même langue. En arabe, toute l’interface est affichée en miroir.

La version originale est en chinois simplifié. Les autres langues, y compris cette page, ont été traduites par une IA et n’ont pas été relues par des locuteurs natifs. Si une phrase vous semble fausse ou maladroite, vous pouvez [corriger la traduction](../../CONTRIBUTING.md#翻译).

## Raccourcis clavier

| Touche | Action |
| --- | --- |
| Ctrl+F | Rechercher |
| ↑, ↓ | Déplacer la sélection, même pendant une recherche |
| Ctrl+1, Ctrl+2 | Problèmes, Événements |
| Ctrl+O | Ouvrir un journal `.evtx` ou un vidage `.dmp`. Vous pouvez aussi le faire glisser dans la fenêtre |
| Ctrl+C | Copier tout le diagnostic du problème sélectionné, ou le texte d’origine de l’événement sélectionné |
| Esc | Quitter les paramètres, ou annuler tour à tour la recherche, la sélection, la catégorie et le zoom |
| F5 | Relire les journaux |
| Ctrl+, | Paramètres |

## Limites connues

- Sur ce PC, Klio lit les journaux Système et Application. Dans deux journaux plus petits, `Setup` et `Kernel-PnP/Configuration`, il ne prend que les mises à jour et les pilotes installés. Le journal Sécurité exige des droits d’administrateur et n’est pas lu.
- La recherche porte sur les paramètres joints à un événement, pas sur la description fournie par le système.
- L’éditeur d’un pilote est lu dans le fichier du même nom sur ce PC. Il peut donc manquer quand vous analysez le vidage d’un autre ordinateur.
- Les messages du système sont dans la langue d’affichage de Windows. Quand vous ouvrez un fichier venant d’un autre ordinateur, des descriptions peuvent manquer si le programme concerné n’est pas installé sur ce PC.
- Windows écrase les événements les plus anciens. Vous pouvez donc remonter plus ou moins loin selon la taille maximale des journaux. La page des paramètres indique la limite actuelle et explique comment l’augmenter.

## Contribuer

Pour savoir comment compiler Klio, comment le code est organisé et comment publier une version, consultez [CONTRIBUTING.md](../../CONTRIBUTING.md) (en chinois).

## Licence

[MIT](../../LICENSE). Les composants tiers ont leurs propres licences, dont la liste est fournie dans l’archive téléchargée (`THIRD-PARTY-LICENSES.html`).
