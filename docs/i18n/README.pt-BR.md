<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · **Português (Brasil)** · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Entenda os logs de eventos do Windows**

Telas azuis, desligamentos repentinos e falhas de programas em uma única linha do tempo, com uma explicação clara do que aconteceu.

[![Verificações automáticas](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 e 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![Licença MIT](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Download](#download) · [Como usar](#usage) · [Despejos de tela azul](#dumps) · [Para agentes de IA](#agents) · [Como contribuir](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="A janela principal do Klio: no alto, uma linha do tempo com seis tipos de problemas; à esquerda, a lista de problemas; à direita, a explicação de uma tela azul com o driver que muito provavelmente a causou">
</picture>

<sub>As capturas de tela mostram a interface em inglês. Os programas, drivers e empresas que aparecem nelas são fictícios.</sub>

</div>

## O que ele faz

- **Mostra o que aconteceu e quando**: seis tipos de problemas ficam na mesma linha do tempo, e você vê na hora o que mais deu errado perto de uma tela azul.
- **Mostra o que mudou antes**: as atualizações, os drivers e os programas instalados também aparecem na linha do tempo, e a explicação de um problema lista o que foi instalado nos três dias anteriores. O Klio só diz o que veio primeiro, não que essa seja a causa.
- **Explica por quê**: para cada problema, ele diz o que aconteceu, as causas possíveis, os indícios no log e o que fazer em seguida. Quando o log não comprova algo, o Klio não tira conclusões.
- **Analisa despejos de tela azul**: encontra o arquivo de despejo correspondente, aponta o driver suspeito e diz qual é o grau de certeza.
- **Diz o que você pode ignorar**: muitos “erros” são inofensivos. Quando o Klio conhece um deles, diz se você pode ignorá-lo.
- **Funciona com agentes de IA**: via MCP, um agente pode ler os mesmos diagnósticos e os registros originais.
- **Fala 20 idiomas**: a interface e os diagnósticos são traduzidos e, por padrão, seguem o idioma de exibição do Windows.

O Klio ainda é um protótipo. Ele só lê logs de eventos e despejos de tela azul. Nunca altera nem apaga registros e nunca se conecta à internet.

## <a id="download"></a>Download

Baixe `klio-v<versão>-windows-x64.zip` em [Releases](https://github.com/matsuokajuri/klio/releases), descompacte e execute `klio.exe`. Não é preciso instalar nada. Funciona no Windows 10 e 11 de 64 bits.

O programa não tem assinatura digital, então o Windows pode mostrar um aviso do SmartScreen, “O Windows protegeu seu computador” (“Windows protected your PC”), na primeira vez que você o executar. Confira se o arquivo veio da página acima e escolha “Mais informações” > “Executar assim mesmo”. Se o “Controle Inteligente de Aplicativos” (Smart App Control) estiver ativado no Windows 11, ele pode bloquear totalmente os programas sem assinatura. Nesse caso, só resta [compilar o Klio por conta própria](../../CONTRIBUTING.md#编译和运行) (o guia está em chinês).

Para conferir se o download está completo, calcule o SHA-256 dele e compare com o do arquivo `.sha256` na mesma página:

```powershell
Get-FileHash klio-v0.3.0-windows-x64.zip
```

## <a id="usage"></a>Como usar

De cima para baixo, a janela segue os passos de quem investiga um problema:

1. Na **barra superior**, você decide o que quer ver: os logs deste computador ou um arquivo `.evtx`, uma pesquisa e um período. A engrenagem à direita abre as configurações.
2. A **linha do tempo** mostra seis tipos de problemas, cada um em uma linha, para você ver o que deu errado no mesmo momento.
   - Arraste sobre um trecho ou use a roda do mouse para ampliar. Use Shift + roda para ir para a esquerda ou para a direita.
   - As animações seguem a opção “Efeitos de animação” do Windows (Configurações > Acessibilidade > Efeitos visuais). Você também pode desativá-las só no Klio, nas configurações dele.
   - Clique em uma marca para abrir o problema ou no nome de uma linha para ver só aquele tipo.
   - As áreas hachuradas são períodos que o log não cobre. Elas não significam que nada deu errado. Uma barra vermelha é o tempo entre a parada e a próxima inicialização.
   - A última linha são as mudanças no sistema: atualizações, drivers e programas instalados, e programas removidos. Clique no nome dela para listar todas à esquerda. Programas que não usam um pacote MSI geralmente não deixam nada no log, então a lista pode não estar completa.
3. A **lista à esquerda** mostra “Problemas” ou “Registros”. As duas compartilham a mesma seleção, então você pode alternar entre elas para comparar.
4. O **painel de leitura** explica o que aconteceu, as causas possíveis e os indícios. Logo abaixo ficam os registros originais anteriores e posteriores. Clique em um deles para ler ali mesmo a mensagem original do sistema.

Os logs deste computador se atualizam sozinhos quando chegam novos registros.

Quando você seleciona em “Registros” um registro que o Klio conhece, ele diz o que o registro significa e se você pode ignorá-lo:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="A página com todos os registros: um aviso do DistributedCOM está selecionado; à direita, a informação de que ele geralmente pode ser ignorado e, abaixo, os registros anteriores e posteriores e a mensagem original do sistema">
</picture>

## <a id="dumps"></a>Despejos de tela azul

Quando você seleciona uma tela azul, o Klio encontra pelo horário o arquivo de despejo correspondente, verifica a qual driver pertence a instrução que falhou e diz qual é o grau de certeza:

- Se a instrução está dentro de um driver, ou se o próprio sistema aponta o driver, ele diz “muito provavelmente”.
- Se o driver só aparece na pilha do thread que falhou, ele diz “possivelmente, mas não é certo”.
- Se o código vem de um relatório de hardware do processador ou da placa-mãe, ele não culpa nenhum driver.
- Se só há componentes do próprio Windows, ele diz “Nenhum driver específico se destaca”.

Às vezes, só administradores podem ver a pasta dos despejos. Nesse caso, você pode escolher “Ler como administrador”. Depois que você confirma no Windows, um segundo processo temporário do Klio lê só aquele arquivo e o entrega à janela, que nunca recebe direitos de administrador.

Você também pode abrir um arquivo `.dmp` que alguém enviou. O Klio só analisa despejos pequenos de 64 bits (como os de `C:\Windows\Minidump`). Dos maiores, ele mostra apenas o código e os parâmetros.

## <a id="agents"></a>Para agentes de IA

`klio.exe --mcp` oferece uma interface MCP pela entrada e saída padrão. Ela é somente leitura. Na página de configurações há um trecho pronto para copiar, parecido com este:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Ferramenta | O que ela retorna |
| --- | --- |
| `get_overview` | A hora atual, até onde vão os logs, o número de problemas de cada tipo e os problemas mais frequentes e mais recentes |
| `list_incidents` | Problemas por tipo, texto e data |
| `get_incident` | A explicação completa de um problema: causas, recomendações, indícios, análise do despejo e mensagem original do sistema |
| `list_changes` | Atualizações, drivers e programas instalados, e programas removidos |
| `search_records` | Os registros originais que correspondem a uma pesquisa |
| `get_record` | O texto original de um registro e os registros anteriores e posteriores |

O conteúdo dos logs é entregue ao programa que o solicita. Se esse programa usar um modelo na nuvem, o conteúdo também vai para a nuvem. Se você não quiser isso, escolha “Não permitir” nas configurações. A mudança vale na hora.

## Idiomas

O Klio segue o idioma de exibição do Windows. Você também pode escolher um destes nas configurações, e a troca é imediata. Se o idioma do Windows não estiver na lista, o Klio usa o inglês.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Os diagnósticos, a análise de despejos, os relatórios copiados e a saída do MCP usam todos o mesmo idioma. Em árabe, a interface inteira é espelhada.

O original está em chinês simplificado. Os outros idiomas, inclusive esta página, foram traduzidos por IA e ainda não foram revisados por falantes nativos. Se algo soar errado, fique à vontade para [corrigir a tradução](../../CONTRIBUTING.md#翻译).

## Atalhos de teclado

| Tecla | O que faz |
| --- | --- |
| Ctrl+F | Pesquisar |
| ↑, ↓ | Mover a seleção, também durante uma pesquisa |
| Ctrl+1, Ctrl+2 | Problemas, Registros |
| Ctrl+O | Abrir um log `.evtx` ou um despejo `.dmp`. Você também pode arrastá-lo para a janela |
| Ctrl+C | Copiar o diagnóstico completo do problema selecionado ou o texto original do registro selecionado |
| Esc | Sair das configurações ou limpar, um após o outro, a pesquisa, a seleção, a categoria e o zoom |
| F5 | Ler novamente |
| Ctrl+, | Configurações |

## Limitações conhecidas

- Neste computador, o Klio lê os logs Sistema e Aplicativo. De dois logs menores, `Setup` e `Kernel-PnP/Configuration`, ele pega só as atualizações e os drivers instalados. O log Segurança exige direitos de administrador e não é lido.
- A pesquisa abrange os parâmetros de cada evento, não o texto descritivo do sistema.
- O fabricante de um driver é obtido do arquivo de mesmo nome neste computador, então pode faltar quando você analisa um despejo de outro computador.
- As mensagens originais do sistema aparecem no idioma de exibição do Windows. Ao abrir um arquivo de outro computador, a descrição pode faltar se o programa em questão não estiver instalado neste.
- O Windows sobrescreve os registros mais antigos, então até onde você consegue consultar depende do tamanho máximo dos logs. Nas configurações, você vê o limite atual e como aumentá-lo.

## Como contribuir

O arquivo [CONTRIBUTING.md](../../CONTRIBUTING.md) (em chinês) explica como compilar o Klio, como o código está organizado e como publicar uma versão.

## Licença

[MIT](../../LICENSE). Os componentes de terceiros têm licenças próprias, listadas em um arquivo incluído no download (`THIRD-PARTY-LICENSES.html`).
