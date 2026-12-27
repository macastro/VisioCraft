# Origen del código reutilizado (ADR-4, D-2 = opción b)

`storytold/craft-libs` no es accesible desde este entorno, así que D-2 se resolvió con la opción
(b): copiar los bloques genéricos con su origen anotado y divergir.

| Destino | Origen | Revisión | Licencia | Cambios |
|---|---|---|---|---|
| `crates/geom` | `storytold/figcraft` `crates/geom` | `f05e5684987ce2501dbfada35afff41283505229` | MIT OR Apache-2.0 | Renombrado del paquete |
| `crates/color` | `storytold/figcraft` `crates/color` | misma | MIT OR Apache-2.0 | Renombrado del paquete |
| `crates/ui-egui/src/ribbon.rs`, `widgets.rs`, `theme.rs` (tokens), `icons.rs` (pintor) | `storytold/wordcraft` `crates/ui-egui/src/{ribbon.rs,ribbon/tabs.rs,widgets/*.rs,theme.rs,icons.rs}` | `6f552abf8e8d9f8861706b3cd8313d4328fdb7b5` | MIT OR Apache-2.0 | Estructura de la cinta (franja de pestañas, panel, grupos con título y lanzador, botones grandes/pequeños/divididos/de menú, tokens de color) conservada; quitadas las dependencias de WordCraft (keytips, RTL, ajuste por ancho, QAT); pestañas y grupos propios de diagramas |
| `crates/ui-egui/src/{titlebar,prefs,tips,messages,assistant,backstage,dialogs}.rs` y el estilo de `icons.rs` | ProjectCraft (repositorio hermano, `crates/ui-egui`), copia de trabajo de 2026-12-26 | sin confirmar | MIT OR Apache-2.0 | Se siguieron sus ideas y estructura (marco propio, tarjetas de ayuda, chat, preferencias), reescritas sobre `VisioApp`; la mandala, los textos y las pruebas son propios |

Sincronización: al actualizar, comparar con la revisión anotada y registrar la nueva aquí.
