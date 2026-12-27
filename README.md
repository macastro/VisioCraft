<p align="center">
  <img src="docs/images/icon.png" width="112" height="112" alt="VisioCraft icon">
</p>

<h1 align="center">VisioCraft</h1>

<p align="center">
  <b>Technical diagrams, whiteboards and data-connected drawings in one app, built in pure Rust.</b><br>
  <b>Diagramas técnicos, pizarra y dibujos conectados a datos en una sola aplicación, en Rust puro.</b>
</p>

<p align="center">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-184858?style=flat-square&logo=rust&logoColor=white">
  <img alt="Windows, Linux, macOS and web" src="https://img.shields.io/badge/runs%20on-Windows%20%C2%B7%20Linux%20%C2%B7%20macOS%20%C2%B7%20Web-2f5d8a?style=flat-square">
  <img alt="License: MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-184858?style=flat-square">
  <img alt="Agents: MCP and CLI" src="https://img.shields.io/badge/agents-MCP%20%C2%B7%20CLI-2f5d8a?style=flat-square">
</p>

<p align="center">
  <a href="#english"><b>English</b></a> · <a href="#español"><b>Español</b></a>
</p>

---

<a id="english"></a>

# English

<p align="center">
  <img src="docs/images/hero-en.png" alt="VisioCraft with the Home tab open over an incident-response flowchart with gradients, shadows and a glow. The Shapes panel is on the left, the Format Shape pane on the right and the page tabs at the bottom." width="100%">
  <br><sub><b>Incident response.</b> The ribbon, the Shapes panel, the Format Shape pane and the page tabs.</sub>
</p>

VisioCraft draws flowcharts, BPMN, UML, database models, networks and org charts, and it is also a
whiteboard with sticky notes, voting and live sessions. It opens and saves Visio `.vsdx` files,
turns Mermaid, PlantUML and DOT into editable drawings, and can be driven from the command line or
by an AI agent.

[A tour](#a-tour) · [Why VisioCraft](#why-visiocraft) · [What it does](#what-it-does) ·
[File formats](#file-formats) · [Quick start](#quick-start) ·
[Command line and agents](#command-line-and-agents) · [Architecture](#architecture) ·
[Status](#status) · [License](#license)

## A tour

Every picture is VisioCraft itself. The sample drawing is in Spanish; the interface is available in
English and Spanish.

<table>
<tr>
<td width="50%" valign="top"><img src="docs/images/board.png" alt="A Kanban board with four coloured columns of cards, and the Board tab of the ribbon" width="100%"><p align="center"><sub><b>Whiteboard.</b> Sticky notes, frames, cards, tags, voting, a timer and presentation mode.</sub></p></td>
<td width="50%" valign="top"><img src="docs/images/mindmap.png" alt="A mind map with a central topic and four coloured branches" width="100%"><p align="center"><sub><b>Mind maps</b> that arrange themselves as you add topics.</sub></p></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/images/code.png" alt="A UML class diagram next to a pane with the same diagram written in Mermaid" width="100%"><p align="center"><sub><b>Diagrams as code.</b> Mermaid, PlantUML and DOT, from code to drawing and back.</sub></p></td>
<td width="50%" valign="top"><img src="docs/images/bpmn.png" alt="A BPMN process with events, tasks and a gateway; the Issues pane reports no problems" width="100%"><p align="center"><sub><b>Processes.</b> BPMN 2.0 with validation, subprocesses and swimlanes.</sub></p></td>
</tr>
<tr>
<td colspan="2"><img src="docs/images/dark.png" alt="A network diagram in dark mode, with load bars under each server and one server highlighted in red" width="100%"><p align="center"><sub><b>Data on the drawing, in dark mode.</b> Bars and colours come from the data linked to each shape.</sub></p></td>
</tr>
</table>

## Why VisioCraft

- **Familiar.** A ribbon with the usual tabs, a shapes panel, contextual menus and shortcuts, plus a
  search box (Alt+Q) that finds any command.
- **Three tools in one.** Technical diagrams, a collaborative whiteboard and drawings fed by data
  share the same file and the same canvas.
- **Your files stay yours.** Reads and writes `.vsdx`, and keeps the parts of the package it does not
  understand. Its own `.vcraft` format is plain, ordered JSON that works well with git.
- **It understands diagrams.** Connectors route around shapes, automatic layouts tidy the page and
  validation finds loose connectors and broken rules.
- **Built for automation.** Everything is a command: the ribbon, shortcuts, CLI, macros and
  the MCP server all use the same 239.
- **Private.** No telemetry. The AI assistant is optional, uses your own key and also works with local
  models. Live sessions can run on your own server.
- **Native and safe.** Pure Rust with no unsafe code of its own and no embedded browser.
- **Open.** MIT or Apache-2.0. All shapes and icons are drawn in the project's own code.

## What it does

| Area | Highlights |
|---|---|
| **Diagrams** | Flowcharts, cross-functional lanes, BPMN 2.0, UML, entity-relationship, org charts, mind maps, networks, blocks, timelines, floor plans and electrical (IEC); 15 templates |
| **Shapes** | 17 built-in galleries with search, your own shapes and SVG import, a master editor, groups, containers, layers and Boolean operations |
| **Connectors** | Glue to shapes or to exact points, orthogonal routing around obstacles, line jumps, labels and automatic connection |
| **Formatting** | Themes and variants, quick styles, gradients, patterns, shadows, reflection, glow, soft edges, 3-D format and rotation |
| **Layout** | Layered, tree, radial, force-directed and mind-map layouts; automatic align and space |
| **Data** | CSV and XLSX import, rows linked to shapes, bars, icons and conditional colours, refresh; org charts from CSV, ER models from SQL, flowcharts from a table |
| **Whiteboard** | Sticky notes, frames, pen and ink-to-shapes, cards, tags, mind maps, voting, timer, presentation, note clustering and whiteboard-to-diagram |
| **Collaboration** | Live sessions with cursors, roles, invitations, follow mode, comments with mentions, history and restore |
| **AI assistant** | 13 providers, including local models; proposes changes as a preview that you apply or discard |
| **Engineering** | Drawing scale and dimensions, ShapeSheet-style formulas, shape actions, DXF import and export |
| **Review** | Diagram validation, spelling, accessibility checks (contrast, alternative text), reports |
| **Extending** | Recorded macros and sandboxed WebAssembly plugins ([guide](docs/plugins.md)) |
| **Comfort** | Light and dark mode, customisable ribbon, autosave and recovery on the desktop, tiled printing |

## File formats

| Format | Open | Save |
|---|:-:|:-:|
| `.vcraft` (native) | ✅ | ✅ |
| Visio `.vsdx` | ✅ | ✅ |
| Visio `.vdx` | ✅ | — |
| draw.io | ✅ | ✅ |
| Mermaid, PlantUML (subset), DOT | ✅ | ✅ |
| SVG | ✅ | ✅ |
| DXF | ✅ (insert) | ✅ (outlines) |
| PNG | ✅ (insert) | ✅ |
| PDF | — | ✅ (vector) |

Old binary `.vsd` files are not supported: save them as `.vsdx` first. Details:
[file format parity](docs/file-format-parity.md).

## Quick start

You need [Rust](https://rustup.rs/) 1.95 or newer.

```sh
git clone https://github.com/macastro/VisioCraft.git
cd VisioCraft
cargo run --release -p visiocraft -- --sample        # the app with a sample flowchart
cargo run --release -p visiocraft -- drawing.vsdx    # open a file
```

To build the packages (they are written to `target/dist/`):

```sh
cargo xtask dist windows    # portable .zip, and .msi with the WiX Toolset installed
cargo xtask dist linux      # .deb and .tar.gz
cargo xtask dist macos      # .app and .dmg
cargo xtask dist web        # static site; needs wasm-bindgen
```

More in [distribution](docs/distribution.md).

## Command line and agents

```sh
visiocraft-cli convert flow.mmd flow.vsdx                 # between the formats above
visiocraft-cli render drawing.vsdx page.png --dpi 200     # a page as an image
visiocraft-cli layout drawing.vcraft --algo layered --out tidy.vcraft
visiocraft-cli run --cmd 'shape.add={"master":"flow.process","text":"Start"}' --save out.vcraft
visiocraft-cli commands                                   # every command with its JSON Schema
```

`visiocraft-cli mcp` is an [MCP](https://modelcontextprotocol.io/) server over standard input and
output. An agent can add shapes, connect them, lay them out, validate the result and read a compact
summary of the drawing without screenshots.

To host live sessions yourself:

```sh
visiocraft-server --port 7991 --data rooms --room team
```

The server has no TLS of its own: put it behind a reverse proxy when it is reachable from the internet.

## Architecture

| Layer | Crates | Job |
|---|---|---|
| L0 | `geom`, `color`, `units` | geometry, colour and units |
| L1 | `doc`, `text` | document model and text |
| L2 | `cells`, `graph`, `autolayout`, `pathops`, `collab`, `plugin` | formulas, meaning of the diagram, layout, collaboration, plugins |
| L3–L4 | `render`, `formats`, `export` | drawing, file formats, PDF, PNG and SVG |
| L5 | `engine` | session, undo and the 239 commands |
| L6 | `ui-egui`, `mcp`, `ai`, `collab-net` | interface, agents, assistant and network |
| Apps | `visiocraft`, `visiocraft-cli`, `visiocraft-server`, `visiocraft-web` | desktop, command line, server, browser |

`cargo xtask ci` runs formatting, lints, the tests, the layer and asset checks, the WebAssembly build
and a VSDX round trip. See [architecture](docs/architecture.md). Most documents are in Spanish.

## Status

VisioCraft is at version 0.1.0 and has no public release yet. The project tracks 210 commonly used
functions of this kind of application and [covers them all](docs/parity-checklist.md); that list is
the project's own, not everything other products do. What to know before relying on it:

- The Windows installer is built and signed with a self-signed certificate, so Windows warns about it.
  A full install on a clean computer has not been tested yet. The macOS package is untested.
- The web version has no live sessions, and files cannot be dropped onto its window.
- A text has a single format per shape, and simultaneous edits to the same text keep only the last one.

The full list is in [known gaps](docs/gaps.md); the progress, in the [roadmap](ROADMAP.md).

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Reused code is listed in
[ORIGIN.md](ORIGIN.md) and assets in [ATTRIBUTION.md](ATTRIBUTION.md).

VisioCraft is an independent project, not affiliated with or endorsed by Microsoft, draw.io or any
other company named here. Product names are trademarks of their owners and are used only to describe
compatibility.

<p align="right"><a href="#visiocraft">Back to top</a></p>

---

<a id="español"></a>

# Español

<p align="center">
  <img src="docs/images/hero-es.png" alt="VisioCraft con la pestaña Inicio abierta sobre un diagrama de red: nube, cortafuegos, enrutador y cuatro servidores en una zona privada. A la izquierda, el panel Formas; abajo, las pestañas de página." width="100%">
  <br><sub><b>Arquitectura de red.</b> La cinta de opciones, el panel Formas y las pestañas de página.</sub>
</p>

VisioCraft dibuja flujogramas, BPMN, UML, modelos de base de datos, redes y organigramas, y también es
una pizarra con notas adhesivas, votaciones y sesiones en vivo. Abre y guarda archivos `.vsdx` de Visio,
convierte Mermaid, PlantUML y DOT en dibujos editables, y se puede manejar desde la línea de comandos o
con un agente de IA.

[Un recorrido](#un-recorrido) · [Por qué VisioCraft](#por-qué-visiocraft) · [Qué hace](#qué-hace) ·
[Formatos de archivo](#formatos-de-archivo) · [Primeros pasos](#primeros-pasos) ·
[Línea de comandos y agentes](#línea-de-comandos-y-agentes) · [Arquitectura](#arquitectura) ·
[Estado](#estado) · [Licencia](#licencia)

## Un recorrido

Todas las imágenes son del propio VisioCraft. La interfaz está en español y en inglés.

<table>
<tr>
<td width="50%" valign="top"><img src="docs/images/board.png" alt="Tablero Kanban con cuatro columnas de colores y tarjetas, y la pestaña Pizarra de la cinta" width="100%"><p align="center"><sub><b>Pizarra.</b> Notas adhesivas, marcos, tarjetas, etiquetas, votaciones, temporizador y modo presentación.</sub></p></td>
<td width="50%" valign="top"><img src="docs/images/mindmap.png" alt="Mapa mental con un tema central y cuatro ramas de colores" width="100%"><p align="center"><sub><b>Mapas mentales</b> que se ordenan solos al añadir temas.</sub></p></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/images/code.png" alt="Diagrama de clases UML junto a un panel con el mismo diagrama escrito en Mermaid" width="100%"><p align="center"><sub><b>Diagramas como código.</b> Mermaid, PlantUML y DOT, del código al dibujo y de vuelta.</sub></p></td>
<td width="50%" valign="top"><img src="docs/images/bpmn.png" alt="Proceso BPMN con eventos, tareas y una compuerta; el panel Problemas no encuentra ninguno" width="100%"><p align="center"><sub><b>Procesos.</b> BPMN 2.0 con validación, subprocesos y carriles.</sub></p></td>
</tr>
<tr>
<td colspan="2"><img src="docs/images/dark.png" alt="Diagrama de red en modo oscuro, con barras de carga bajo cada servidor y uno resaltado en rojo" width="100%"><p align="center"><sub><b>Datos sobre el dibujo, en modo oscuro.</b> Las barras y los colores salen de los datos vinculados a cada forma.</sub></p></td>
</tr>
</table>

## Por qué VisioCraft

- **Familiar.** Cinta de opciones con las pestañas habituales, panel de formas, menús contextuales y
  atajos, además de un buscador (Alt+Q) que encuentra cualquier comando.
- **Tres herramientas en una.** Los diagramas técnicos, la pizarra colaborativa y los dibujos con datos
  comparten archivo y lienzo.
- **Sus archivos siguen siendo suyos.** Lee y escribe `.vsdx` y conserva las partes del paquete que no
  conoce. Su formato propio, `.vcraft`, es JSON ordenado y se lleva bien con git.
- **Entiende los diagramas.** Los conectores rodean las formas, el diseño automático ordena la página y la
  validación encuentra conectores sueltos y reglas incumplidas.
- **Pensado para automatizar.** Todo es un comando: la cinta, los atajos, la línea de comandos, las macros
  y el servidor MCP usan los mismos 239.
- **Privado.** Sin telemetría. El asistente de IA es opcional, usa su propia clave y también funciona con
  modelos locales. Las sesiones en vivo pueden ir en su propio servidor.
- **Nativo y seguro.** Rust puro, sin código `unsafe` propio ni navegador incrustado.
- **Abierto.** MIT o Apache-2.0. Todas las formas y los iconos se dibujan en código propio.

## Qué hace

| Área | Lo más destacado |
|---|---|
| **Diagramas** | Flujogramas, carriles multifuncionales, BPMN 2.0, UML, entidad-relación, organigramas, mapas mentales, redes, bloques, cronogramas, planos y electricidad (IEC); 15 plantillas |
| **Formas** | 17 galerías incluidas con búsqueda, formas propias e importación de SVG, editor de maestros, grupos, contenedores, capas y operaciones booleanas |
| **Conectores** | Pegado a formas o a puntos exactos, trazado ortogonal que evita obstáculos, saltos de línea, etiquetas y conexión automática |
| **Formato** | Temas y variantes, estilos rápidos, degradados, tramas, sombras, reflejo, resplandor, bordes suaves, formato y giro 3D |
| **Distribución** | Diseños por capas, árbol, radial, por fuerzas y mapa mental; alineación y espaciado automáticos |
| **Datos** | Importación de CSV y XLSX, filas vinculadas a formas, barras, iconos y colores condicionales, actualización; organigrama desde CSV, modelo ER desde SQL y flujograma desde una tabla |
| **Pizarra** | Notas adhesivas, marcos, lápiz y tinta a formas, tarjetas, etiquetas, mapas mentales, votaciones, temporizador, presentación, agrupación de notas y paso de pizarra a diagrama |
| **Colaboración** | Sesiones en vivo con cursores, roles, invitaciones, seguimiento, comentarios con menciones, historial y restauración |
| **Asistente de IA** | 13 proveedores, incluidos modelos locales; propone los cambios en una vista previa que se aplica o se descarta |
| **Ingeniería** | Escala de dibujo y cotas, hoja de formas con fórmulas, acciones de forma, importación y exportación de DXF |
| **Revisión** | Validación de diagramas, ortografía, accesibilidad (contraste, texto alternativo) e informes |
| **Ampliación** | Macros grabadas y complementos WebAssembly aislados ([guía](docs/plugins.md)) |
| **Comodidad** | Modo claro y oscuro, cinta personalizable, autoguardado y recuperación en el escritorio, impresión en mosaico |

## Formatos de archivo

| Formato | Abrir | Guardar |
|---|:-:|:-:|
| `.vcraft` (propio) | ✅ | ✅ |
| Visio `.vsdx` | ✅ | ✅ |
| Visio `.vdx` | ✅ | — |
| draw.io | ✅ | ✅ |
| Mermaid, PlantUML (parcial), DOT | ✅ | ✅ |
| SVG | ✅ | ✅ |
| DXF | ✅ (insertar) | ✅ (contornos) |
| PNG | ✅ (insertar) | ✅ |
| PDF | — | ✅ (vectorial) |

Los `.vsd` binarios antiguos no se admiten: guárdelos antes como `.vsdx`. Más detalles en
[paridad de formatos](docs/file-format-parity.md).

## Primeros pasos

Necesita [Rust](https://rustup.rs/) 1.95 o posterior.

```sh
git clone https://github.com/macastro/VisioCraft.git
cd VisioCraft
cargo run --release -p visiocraft -- --sample        # la aplicación con un flujograma de ejemplo
cargo run --release -p visiocraft -- dibujo.vsdx     # abrir un archivo
```

Para generar los paquetes (quedan en `target/dist/`):

```sh
cargo xtask dist windows    # .zip portable, y .msi si está instalado WiX Toolset
cargo xtask dist linux      # .deb y .tar.gz
cargo xtask dist macos      # .app y .dmg
cargo xtask dist web        # sitio estático; necesita wasm-bindgen
```

Más información en [distribución](docs/distribution.md).

## Línea de comandos y agentes

```sh
visiocraft-cli convert flujo.mmd flujo.vsdx               # entre los formatos de la tabla
visiocraft-cli render dibujo.vsdx pagina.png --dpi 200    # una página como imagen
visiocraft-cli layout dibujo.vcraft --algo layered --out ordenado.vcraft
visiocraft-cli run --cmd 'shape.add={"master":"flow.process","text":"Inicio"}' --save salida.vcraft
visiocraft-cli commands                                   # todos los comandos con su JSON Schema
```

`visiocraft-cli mcp` es un servidor [MCP](https://modelcontextprotocol.io/) por la entrada y la salida
estándar. Un agente puede añadir formas, conectarlas, distribuirlas, validar el resultado y leer un resumen
del dibujo sin capturas de pantalla.

Para alojar las sesiones en vivo:

```sh
visiocraft-server --port 7991 --data salas --room equipo
```

El servidor no incluye TLS: póngalo detrás de un proxy inverso si se accede a él desde internet.

## Arquitectura

| Capa | Crates | Función |
|---|---|---|
| L0 | `geom`, `color`, `units` | geometría, color y unidades |
| L1 | `doc`, `text` | modelo del documento y texto |
| L2 | `cells`, `graph`, `autolayout`, `pathops`, `collab`, `plugin` | fórmulas, significado del diagrama, distribución, colaboración, complementos |
| L3–L4 | `render`, `formats`, `export` | dibujo, formatos de archivo, PDF, PNG y SVG |
| L5 | `engine` | sesión, deshacer y los 239 comandos |
| L6 | `ui-egui`, `mcp`, `ai`, `collab-net` | interfaz, agentes, asistente y red |
| Aplicaciones | `visiocraft`, `visiocraft-cli`, `visiocraft-server`, `visiocraft-web` | escritorio, línea de comandos, servidor, navegador |

`cargo xtask ci` ejecuta el formato, los avisos del compilador, las pruebas, los controles de capas y de
recursos, la compilación WebAssembly y una ida y vuelta por VSDX. Vea [arquitectura](docs/architecture.md).

## Estado

VisioCraft está en la versión 0.1.0 y todavía no tiene una publicación oficial. El proyecto sigue 210
funciones de uso habitual en este tipo de aplicaciones y [las cubre todas](docs/parity-checklist.md); la
lista es propia y no abarca todo lo que hacen otros productos. Conviene saber:

- El instalador de Windows se genera y se firma con un certificado autofirmado, así que Windows avisa al
  abrirlo. Falta probar la instalación completa en un equipo limpio. El paquete de macOS no se ha probado.
- La versión web no tiene sesiones en vivo ni admite soltar archivos en la ventana.
- Cada forma tiene un único formato de texto, y si dos personas editan a la vez el mismo texto queda solo
  el último cambio.

La lista completa está en [brechas conocidas](docs/gaps.md) y el avance, en la [hoja de ruta](ROADMAP.md).

## Licencia

[MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE), a elección. El código reutilizado figura en
[ORIGIN.md](ORIGIN.md) y los recursos, en [ATTRIBUTION.md](ATTRIBUTION.md).

VisioCraft es un proyecto independiente, sin relación con Microsoft, draw.io ni las demás empresas citadas,
que tampoco lo avalan. Los nombres de productos son marcas de sus propietarios y se usan solo para describir la
compatibilidad.

<p align="right"><a href="#visiocraft">Volver arriba</a></p>
