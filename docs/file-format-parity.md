# Paridad de formatos de archivo

Estado: 2026-11-05 · verificación: `cargo xtask vsdx-corpus`, pruebas de `formats` y `engine`,
`visiocraft-cli fuzz N`.

| Formato | Lectura | Escritura | Notas |
|---|---|---|---|
| `.vcraft` (nativo) | ✅ | ✅ | JSON ordenado, diferenciable en git; solo guarda los maestros usados |
| VSDX (Visio 2013+) | ✅ | ✅ | OPC + [MS-VSDX]. Maestros materializados al importar (los nuestros se reconocen por `UniqueID` y conservan el vínculo); celdas no evaluables conservadas con su último valor y marcadas; secciones no modeladas (Actions, Hyperlink, Layer, Field…) y partes del paquete no regeneradas (document.xml, temas, docProps, imágenes…) **reescritas byte a byte**; IDs de Visio conservados (las fórmulas `Sheet.N!` siguen válidas); extras de VisioCraft (pizarra, contenedores, capas, vínculos) en celdas `User.vc*` |
| VDX (Visio 2003–2010 XML) | ✅ | — | Celdas por elementos (`XForm`, `Line`, `Fill`, `Char`, `Geom`, `Connection`, `Prop`, `User`), maestros, conexiones |
| `.vsd/.vss/.vst` binarios | ⛔ | ⛔ | Sin especificación pública (D-1): mensaje que pide convertir a VSDX |
| draw.io | ✅ | ✅ | Modelo plano y comprimido (deflate + base64 + URI); estilos → maestros; contenedores; aristas con extremos libres |
| SVG | ✅ (importar) | ✅ (exportar) | Importa rect/circle/ellipse/line/poly*/path/text con transformaciones; también como forma de galería del usuario (`stencil.importSvg`); la exportación conserva el texto como texto |
| PDF | — | ✅ | Vectorial; texto como contornos; impresión en mosaico con solape |
| PNG | ✅ (insertar imagen) | ✅ | Render CPU propio |
| Mermaid | ✅ | ✅ | flowchart (formas, subgrafos, etiquetas), sequence, class, ER, state, mindmap — ida y vuelta |
| PlantUML (subconjunto) | ✅ | ✅ | class, sequence, use case, state, componentes; implementación propia (PlantUML es GPL) |
| DOT (Graphviz) | ✅ | ✅ | Nodos con forma y etiqueta, cadenas `a -> b -> c`, `rankdir`, `subgraph cluster_*` |
| DXF | — | ✅ R12 ASCII (AC1009) | Polilíneas y TEXT por capa (`VC_SHAPES`, `VC_CONNECTORS`, `VC_TEXT` o la capa de VisioCraft); con escala de dibujo, coordenadas reales en su unidad (`$INSUNITS`). Solo exportación. |

## Corpus VSDX sintético (D-3)
Diez escenarios construidos por VisioCraft (flujograma, BPMN, multifuncional, organigrama, grupos
y giros, fórmulas paramétricas y entre hojas, datos/capas/vínculos, páginas de fondo y escala,
Unicode y estilos, pizarra) se escriben en VSDX, se leen y se comparan: **10/10 con la misma
estructura y 0,000 % de píxeles distintos** respecto del render propio del original. No se
versiona ningún archivo producido por Visio.

## Conservación
`vsdx_preserves_the_unknown` inyecta una parte desconocida, una sección `Actions` y una fórmula
`SETATREF(...)`; tras abrir y guardar, la parte vuelve idéntica, la sección intacta y la fórmula con
su valor; la forma queda marcada (`shape.materialize` la convierte en forma de VisioCraft).

## Acciones (F10)
La sección `Actions` se modela: `Menu`, `Checked`, `Disabled` y `Action`. Una acción que cambia
una celda se escribe como `SETF(GetRef(celda),"…")`, que Visio ejecuta igual; al leer, ese patrón
vuelve a ser una acción editable. Las acciones que ejecutan un comando de VisioCraft viajan en filas
`User.vcAct{n}Cmd/Params` (Visio ve una acción vacía). Cualquier otra fórmula de acción
(`GOTOPAGE`, `RUNADDON`…) se conserva tal cual.

## Robustez
Mutaciones deterministas de semillas válidas de cada lector (`formats::fuzz`): ningún pánico en
4 200 entradas por ejecución de la CLI (y 3 300 en `cargo test`).
