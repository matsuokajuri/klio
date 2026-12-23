<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · **Español** · [Français](README.fr.md) · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Entiende los registros de eventos de Windows**

Pantallas azules, apagados repentinos y fallos de programas en una sola línea de tiempo, con una explicación clara de lo que pasó.

[![Comprobaciones automáticas](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 y 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![Licencia MIT](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Descarga](#download) · [Cómo se usa](#usage) · [Volcados de pantalla azul](#dumps) · [Para agentes de IA](#agents) · [Colaborar](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="La ventana principal de Klio: arriba, una línea de tiempo con seis tipos de problemas; a la izquierda, la lista de problemas; a la derecha, la explicación de una pantalla azul con el controlador que muy probablemente la causó">
</picture>

<sub>Las capturas muestran la interfaz en inglés. Los programas, controladores y empresas que aparecen en ellas son inventados.</sub>

</div>

## Qué hace

- **Muestra qué pasó y cuándo**: seis tipos de problemas comparten una línea de tiempo, así que ves de un vistazo qué más falló alrededor de una pantalla azul.
- **Muestra qué cambió antes**: las actualizaciones, los controladores y los programas instalados también aparecen en la línea de tiempo, y la explicación de cada problema indica qué se instaló en los tres días anteriores. Klio solo dice qué ocurrió primero, no que esa sea la causa.
- **Explica por qué**: de cada problema te dice qué pasó, las posibles causas, los indicios que hay en el registro y qué hacer a continuación. Si el registro no demuestra algo, Klio no saca conclusiones.
- **Analiza los volcados de pantalla azul**: encuentra el archivo de volcado correspondiente, señala el controlador sospechoso e indica el grado de certeza.
- **Te dice qué puedes ignorar**: muchos “errores” son inofensivos. Si Klio conoce uno, te dice si puedes ignorarlo.
- **Funciona con agentes de IA**: mediante MCP, un agente puede leer los mismos diagnósticos y las entradas originales.
- **Habla 20 idiomas**: la interfaz y los diagnósticos están traducidos y, de forma predeterminada, usan el idioma para mostrar de Windows.

Klio todavía es un prototipo. Solo lee registros de eventos y volcados de pantalla azul. Nunca modifica ni borra entradas y nunca se conecta a Internet.

## <a id="download"></a>Descarga

Descarga `klio-v<versión>-windows-x64.zip` desde [Releases](https://github.com/matsuokajuri/klio/releases), descomprímelo y ejecuta `klio.exe`. No hay que instalar nada. Funciona en Windows 10 y 11 de 64 bits.

El programa no tiene firma digital, así que es posible que Windows muestre un aviso de SmartScreen, “Windows protegió su PC”, la primera vez que lo ejecutes. Asegúrate de que el archivo viene de la página indicada arriba y elige “Más información” > “Ejecutar de todas formas”. Si en Windows 11 está activado el “Control inteligente de aplicaciones” (Smart App Control), puede bloquear por completo los programas sin firma. En ese caso, la única opción es [compilar Klio por tu cuenta](../../CONTRIBUTING.md#编译和运行) (la guía está en chino).

Para comprobar que la descarga está completa, calcula su SHA-256 y compáralo con el del archivo `.sha256` de la misma página:

```powershell
Get-FileHash klio-v0.2.0-windows-x64.zip
```

## <a id="usage"></a>Cómo se usa

De arriba abajo, la ventana sigue los pasos con los que se investiga un problema:

1. En la **barra superior** decides qué quieres ver: los registros de este equipo o un archivo `.evtx`, una búsqueda y un período. El engranaje de la derecha abre la configuración.
2. La **línea de tiempo** muestra seis tipos de problemas, cada uno en su fila, para que veas qué falló en un mismo momento.
   - Arrastra sobre un tramo o usa la rueda para ampliar, y usa Shift + rueda para moverte a izquierda y derecha.
   - Las animaciones dependen de la opción “Efectos de animación” de Windows (Configuración > Accesibilidad > Efectos visuales). También puedes desactivarlas solo en Klio, desde su configuración.
   - Haz clic en una marca para abrir ese problema, o en el nombre de una fila para ver solo ese tipo.
   - Las zonas rayadas son períodos que el registro no cubre. Eso no quiere decir que no fallara nada. Una barra roja es el tiempo entre la parada y el siguiente encendido.
   - La última fila son los cambios del sistema: actualizaciones, controladores y programas instalados, y programas desinstalados. Haz clic en su nombre para verlos todos a la izquierda. Los programas que no usan un paquete MSI no suelen dejar rastro en el registro, así que la lista puede no estar completa.
3. La **lista de la izquierda** muestra “Problemas” o “Entradas”. Las dos comparten la misma selección, así que puedes ir de una a otra para comparar.
4. El **panel de lectura** explica qué pasó, las posibles causas y los indicios. Debajo están las entradas originales anteriores y posteriores. Haz clic en una para leer ahí mismo el mensaje original del sistema.

Los registros de este equipo se actualizan solos cuando llegan entradas nuevas.

Si en “Entradas” seleccionas una que Klio reconoce, verás qué significa y si puedes ignorarla:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="La página con todas las entradas: hay seleccionada una advertencia de DistributedCOM; a la derecha se indica que suele poder ignorarse y, debajo, están las entradas anteriores y posteriores y el mensaje original del sistema">
</picture>

## <a id="dumps"></a>Volcados de pantalla azul

Al seleccionar una pantalla azul, Klio busca por la hora el archivo de volcado correspondiente, comprueba a qué controlador pertenece la instrucción que falló e indica el grado de certeza:

- Si la instrucción está dentro de un controlador, o el propio sistema lo señala, dice “muy probablemente”.
- Si el controlador solo aparece en la pila del subproceso que falló, dice “posiblemente, pero no es seguro”.
- Si el código viene de un informe de hardware del procesador o de la placa base, no culpa a ningún controlador.
- Si solo hay componentes del propio Windows, dice “No destaca ningún controlador concreto”.

A veces solo los administradores pueden ver la carpeta de los volcados. En ese caso puedes elegir “Leer como administrador”. Cuando lo confirmes en Windows, un segundo proceso temporal de Klio leerá ese único archivo y se lo pasará a la ventana, que nunca obtiene permisos de administrador.

También puedes abrir un archivo `.dmp` que te haya enviado otra persona. Klio solo analiza volcados pequeños de 64 bits (como los de `C:\Windows\Minidump`). De los más grandes solo muestra el código y sus parámetros.

## <a id="agents"></a>Para agentes de IA

`klio.exe --mcp` ofrece una interfaz MCP a través de la entrada y la salida estándar. Es de solo lectura. En la página de configuración hay un bloque listo para copiar, parecido a este:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Herramienta | Qué devuelve |
| --- | --- |
| `get_overview` | La hora actual, hasta dónde llegan los registros, el número de problemas de cada tipo y los problemas más frecuentes y más recientes |
| `list_incidents` | Problemas por tipo, texto y fecha |
| `get_incident` | La explicación completa de un problema: causas, consejos, indicios, análisis del volcado y mensaje original del sistema |
| `list_changes` | Actualizaciones, controladores y programas instalados, y programas desinstalados |
| `search_records` | Las entradas originales que coinciden con una búsqueda |
| `get_record` | El texto original de una entrada y las entradas anteriores y posteriores |

El contenido de los registros se entrega al programa que lo pide. Si ese programa usa un modelo en la nube, también se envía a la nube. Si no quieres que pase, elige “No permitir” en la configuración; se aplica al instante.

## Idiomas

Klio usa el idioma para mostrar de Windows. También puedes elegir uno de estos en la configuración, y el cambio es inmediato. Si el idioma de Windows no está en la lista, Klio usa el inglés.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Los diagnósticos, el análisis de volcados, los informes copiados y la salida de MCP usan el mismo idioma. En árabe, toda la interfaz se muestra invertida, de derecha a izquierda.

El original está en chino simplificado. Los demás idiomas, incluida esta página, los tradujo una IA y todavía no los ha revisado ningún hablante nativo. Si algo suena mal, puedes [corregir la traducción](../../CONTRIBUTING.md#翻译).

## Atajos de teclado

| Tecla | Qué hace |
| --- | --- |
| Ctrl+F | Buscar |
| ↑, ↓ | Mover la selección, también durante una búsqueda |
| Ctrl+1, Ctrl+2 | Problemas, Entradas |
| Ctrl+O | Abrir un registro `.evtx` o un volcado `.dmp`. También puedes arrastrarlo a la ventana |
| Ctrl+C | Copiar todo el diagnóstico del problema seleccionado o el texto original de la entrada seleccionada |
| Esc | Salir de la configuración o quitar, uno tras otro, la búsqueda, la selección, la categoría y el zoom |
| F5 | Volver a leer |
| Ctrl+, | Configuración |

## Limitaciones conocidas

- En este equipo, Klio lee los registros Sistema y Aplicación. De otros dos más pequeños, `Setup` y `Kernel-PnP/Configuration`, toma solo las actualizaciones y los controladores instalados. El registro Seguridad requiere permisos de administrador y no se lee.
- La búsqueda abarca los parámetros de cada evento, no el texto descriptivo del sistema.
- El fabricante de un controlador se obtiene del archivo del mismo nombre en este equipo, así que puede faltar cuando analizas un volcado de otro equipo.
- Los mensajes originales del sistema aparecen en el idioma para mostrar de Windows. Al abrir un archivo de otro equipo, puede faltar la descripción si el programa correspondiente no está instalado en este.
- Windows sobrescribe las entradas más antiguas, así que hasta dónde puedes consultar depende del tamaño máximo de los registros. En la configuración puedes ver el límite actual y cómo aumentarlo.

## Colaborar

En [CONTRIBUTING.md](../../CONTRIBUTING.md) (en chino) se explica cómo compilar Klio, cómo está organizado el código y cómo publicar una versión.

## Licencia

[MIT](../../LICENSE). Los componentes de terceros tienen sus propias licencias, que se detallan en un archivo incluido en la descarga (`THIRD-PARTY-LICENSES.html`).
