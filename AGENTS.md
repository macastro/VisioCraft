# VisioCraft — AGENTS.md (mismas reglas que CLAUDE.md)

VisioCraft es la aplicación de la familia ArtCraft (WordCraft, FigCraft, ProjectCraft…) para
**diagramas técnicos**, **pizarra colaborativa** y **diagramas conectados a datos**: reemplaza a
Microsoft Visio y cubre lo más usado de Miro y Lucidchart. Rust puro, nativa (Windows, macOS,
Linux, BSD) y web (WASM). El plan completo está en [`plan.md`](plan.md); el estado, en
[`ROADMAP.md`](ROADMAP.md) y [`docs/roadmap.md`](docs/roadmap.md).

## Empieza cada sesión aquí
1. Lee `ROADMAP.md` (fase actual, cifras) y `docs/gaps.md` (lista priorizada).
2. Trabaja por arcos: cada arco compila, pasa `cargo xtask ci` y se confirma con el id del hito
   (`F3.2: conectores con pegado dinámico`).

## Nunca fallar
- **Sin pánicos en código de producción:** nada de `unwrap()`, `expect()`, `panic!`, `unreachable!`,
  `todo!`, `unimplemented!`; `unsafe_code = "forbid"`.
- **Errores con `Result`** y el tipo de error del crate.
- **Entradas hostiles** (archivos, comandos, parámetros de MCP/control/IA): `get()` en vez de `[i]`,
  aritmética saturada, tamaños acotados, recursión limitada. Fórmulas con límite de profundidad y de
  pasos; XML con límites de tamaño y anidamiento; geometría solo con números finitos.
- **Guardia de último recurso:** `Session::run` convierte un pánico escapado en error y restaura el
  documento. Es una red, no una licencia.
- Cada corrección de fallo llega con su prueba. `hostile_params_never_panic` (engine) ejecuta todos
  los comandos con parámetros basura: mantenlo verde.
- Las raíces de los crates de producción llevan
  `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]`
  y `[lints] workspace = true`.

## Assets: regla absoluta
- **Ninguna** forma, galería de símbolos, plantilla, tema, icono, imagen, fuente o sonido de Visio,
  Office, Miro, Lucidchart ni de ningún otro producto, ni "parecidos" redibujados.
- Las notaciones estándar (BPMN 2.0, UML, ER, flujogramas ANSI/ISO, IEC) se dibujan **desde la
  especificación de la notación**, en código (`crates/doc/src/stencils/`) o en datos propios.
- Los iconos de la interfaz se dibujan en código (`crates/ui-egui/src/icons.rs`).
- Cada archivo de asset tiene su fila en [`ATTRIBUTION.md`](ATTRIBUTION.md); `cargo xtask assets`
  falla si no.
- Fuentes: solo `storytold/craft-fonts` o las del sistema. Calibri/Segoe UI/Aptos de un VSDX se
  sustituyen por equivalentes métricos o del sistema.
- Abrir un VSDX del usuario con maestros de Microsoft es leer **sus** datos; distribuirlos, nunca.

## Sala limpia
- Visio, Miro y Lucidchart solo se **observan** como caja negra con contenido sintético; capturas solo
  de su ventana, en `plan/visio/`, `plan/miro/`, `plan/lucid/` (ignorados por git).
- Nunca leer, desensamblar ni copiar nada de sus paquetes, código web o tráfico. Nunca código
  GPL/LGPL/AGPL. **libvisio (MPL) tampoco se usa como referencia.**
- Formatos solo desde especificaciones públicas: referencia del formato de archivo de Visio y
  [MS-VSDX], OPC (ECMA-376 parte 2), SVG, PDF, sintaxis pública de Mermaid y PlantUML
  (implementación propia; PlantUML es GPL: no se copia código), draw.io (Apache-2.0), DXF publicado.

## Arquitectura (plan §3.2)
| Capa | Crates |
|---|---|
| L0 | `geom`, `color` (copiados de FigCraft, ver `ORIGIN.md`), `units` |
| L1 | `doc`, `text` |
| L2 | `cells`, `graph`, `autolayout`, `pathops`, `collab`, `plugin` |
| L3 | `render`, `formats` |
| L4 | `export` |
| L5 | `engine` |
| L6 | `mcp`, `ai`, `collab-net`, `ui-egui` |
| apps | `visiocraft`, `visiocraft-cli`, `visiocraft-web`, `visiocraft-server` |

- **Todo es un comando** (`crates/engine/src/cmd/*.rs`): id, etiqueta, ubicación en la cinta,
  parámetros tipados con JSON Schema, `run`. La cinta, los atajos, la CLI, el canal de control, MCP y
  el asistente despachan por id. Las llamadas programáticas nunca abren diálogos.
- **Capas verificadas** con `cargo xtask layers`: nada bajo L6 depende de egui/eframe/winit/rfd ni de
  la red. **UI delgada e intercambiable.**
- **La cinta de opciones es la de WordCraft** (`crates/ui-egui/src/ribbon*`, ver `ORIGIN.md`): no se
  reinventa; solo cambian las pestañas y los grupos.
- **Rust únicamente; nunca romper wasm** (`cargo xtask wasm`).

## Puertas de calidad
Antes de cada commit: `cargo xtask ci` (fmt, clippy `-D warnings`, pruebas, `layers`, `assets`,
`wasm`, piso de paridad, banco rápido, subconjunto del corpus VSDX).

## Ejecutar
- `cargo run -p visiocraft -- --sample` (escritorio), `--control 7990` abre el canal de control.
- CLI: `visiocraft-cli convert in.vsdx out.svg`, `visiocraft-cli run --cmd 'shape.add={"master":"process","text":"Inicio"}' --save out.vcraft`,
  `visiocraft-cli commands`, `visiocraft-cli parity`, `visiocraft-cli layout in.vcraft --algo layered`.
- MCP: `visiocraft-cli mcp` (stdio).
- Colaboración: `visiocraft-server --port 7991`.

## Documentos de progreso
`ROADMAP.md`, `docs/target-app-parity.md`, `docs/gaps.md`, `docs/roadmap.md`,
`docs/architecture.md`, `docs/decisions.md`, `docs/parity-checklist.md` (generado),
`docs/file-format-parity.md`. Cuando algo llega, actualiza la brecha, el documento de paridad y el
registro de progreso.
