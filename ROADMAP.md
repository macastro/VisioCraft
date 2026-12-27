# VisioCraft — hoja de ruta y registro de progreso

Estado: 2026-12-27 · plan: [`plan.md`](plan.md) · decisiones: [`docs/decisions.md`](docs/decisions.md)

## Fases

| Fase | Estado |
|---|---|
| F0 — Arranque | ✅ workspace, reglas, `xtask` (ci, layers, assets, wasm, parity, bench, vsdx-corpus, visual-diff, ai-eval), docs, decisiones |
| F1 — Cimientos | ✅ `geom`/`color` (FigCraft), `units`, `doc`, `text`, `cells` (incremental == completo) |
| F2 — Motor y automatización | ✅ `engine` (Session, 88 comandos tipados con JSON Schema, deshacer por operaciones inversas, guardia, barrido hostil), `collab` (operaciones, servidor/cliente con convergencia probada), `graph` (derivado + validación), `autolayout`, `.vcraft`, CLI, MCP |
| F3 — UI de diagramas | ✅ `ui-egui` con la cinta de WordCraft (11 pestañas), panel de formas con miniaturas, lienzo por teselas, herramientas, paneles, backstage, canal de control, capturas sin ventana; `render`, `export` (SVG/PDF con mosaico/PNG), `pathops`; apps de escritorio y web (WASM) |
| F4 — Inteligencia de diagramas | ✅ conexión automática (flechas al pasar el ratón), carriles, cambiar forma, subprocesos, diseño dinámico; diseño automático, contenedores, listas, saltos de línea, validación (de F2/F3) |
| F5 — Interoperabilidad | ✅ VSDX lectura/escritura con conservación, VDX, draw.io, SVG, PDF/PNG, Mermaid/PlantUML/DOT de ida y vuelta, corpus 10/10, *fuzzing* |
| F6 — Pizarra | ✅ notas, marcos, lápiz/marcador/borrador y tinta a formas, tarjetas, etiquetas, mapas mentales, votación, temporizador, presentación por marcos, comentarios con menciones/reacciones/respuestas, agrupar notas, pizarra → diagrama, plantillas |
| F7 — Datos | ✅ CSV/XLSX con tipos, vinculación fila↔forma, actualización desde archivo, gráficos de datos y formato condicional, organigrama desde CSV, ER desde SQL DDL, flujograma desde tabla con carriles |
| F8 — Asistente | ✅ 13 proveedores BYOK, 3 formatos, agente con herramientas de grafo, modos con vista previa en rama, 429 reanudable, coste, *streaming*, acciones rápidas, CLI `ai`, banco `ai-eval` de 40 tareas (métricas con modelos reales pendientes de claves) |
| F9 — Colaboración en vivo | ✅ `collab-net` (salas WebSocket, roles propietario/editor/comentarista/lector, enlaces de invitación, presencia con cursores y selecciones, seguir, historial y restauración), `visiocraft-server` autoalojado, panel «Sesión en vivo» en Revisar |
| F10 — Visio avanzado | ✅ hoja de formas por secciones con filas (geometría, User, Prop, controladores, conexiones), acciones con menú y marca, editor de maestros (crear, editar en su página, guardar; las instancias heredan), cotas en escala de dibujo, BPMN/UML completados, DXF, impresión con ajuste/escala/encabezados/rango, plugins WASM en *sandbox*, accesibilidad (AccessKit, Tab por orden de lectura, contraste WCAG, texto alternativo), copiar formato, sombras; catálogo 169/169 |
| F11 — Distribución | ✅ `cargo xtask dist linux|windows|macos|web` (.deb + .tar.gz, .msi WiX + .zip, .app + .dmg, web con wasm-bindgen), asociaciones `.vcraft` (propia) y `.vsdx`/`.vdx` en «Abrir con», icono dibujado en código, firma opcional (D-6); Linux y web probados aquí, Windows/macOS en el flujo `release` |
| F12 — Interfaz renovada | ✅ marco propio con mandala, tarjetas de ayuda en todos los controles, iconos modernos, asistente como chat, vista Archivo con recientes y opciones, barrido de clics de toda la cinta (plan: [`PlanNuevo.md`](PlanNuevo.md)) |
| F13 — Interfaz de los prototipos | ✅ cinta en tarjeta, panel Formas en dos columnas, reglas en mm, márgenes, barras de desplazamiento y de estado nuevas; opciones que faltaban en cada pestaña (plan: [`PlanUXUI.md`](PlanUXUI.md)); catálogo 210/210 |

## Registro de progreso
- **README** en inglés y español, con capturas propias. Corregido al preparar sus ejemplos: cada página se exporta como
  código de su propio tipo (una de clases salía como ER si el dibujo tenía otra ER) y con los nombres de clases y tablas;
  un diagrama abierto desde código empieza dentro de la página, que crece si no cabe.
- **F13 (sexta entrega)** — Opciones a la medida de la lámina; prueba de trece diagramas típicos de pizarra y de
  diagramas. Corregido: mapa mental que se reordena, compartimentos de clases y tablas, rombos de UML, nombres bajo los
  iconos, etiquetas de tarjetas, colores de notas, radio de esquinas y sitio de lo importado.
- **F11 (Windows)** — `.msi` y `.zip` construidos y firmados aquí con un certificado autofirmado.
- **F13 (quinta entrega)** — Archivo › Opciones como cuadro modal con nueve páginas que funcionan (cinta y acceso
  rápido personalizables, autocorrección, diccionarios, recuperación tras un cierre inesperado, accesibilidad,
  complementos). Corregido: diagramas «desde datos» fuera de la página, conectores y contenedores nuevos sin el tema,
  Escape perdía el texto, restos entre teselas y comprobaciones en inglés.
- **F13 (tercera entrega)** — panel Formato de forma en tres pestañas; degradados, tramas, líneas compuestas, reflejo,
  bordes suaves, formato 3D y giro 3D en pantalla, PNG, SVG, PDF y VSDX; imágenes y transparencia en PDF; vuelve el
  tema «Azul» y los sólidos tienen caras en sombra.
- **F13 (segunda entrega)** — tema «Petróleo» en las formas nuevas con texto legible sobre cualquier relleno, tema
  reconocido al abrir VSDX, barra junto a la selección en dos filas, menú contextual con submenús y teclas de acceso,
  página Archivo con Guardar, Cerrar y Cuenta, y barra de estado en milímetros.
- **F13** — interfaz según los prototipos de `Prototipo/`. Nuevo: herramientas de dibujo, punto de conexión y
  bloque de texto; viñetas, sangría, mayúsculas y giro de texto; resplandor; cambiar forma; gráfico, dibujo DXF,
  objeto, campo, símbolo e información en pantalla; variantes y fondos; importación rápida, galería y campos de
  gráficos de datos, leyenda; subprocesos, omitir problemas y flujo de trabajo; sinónimos e informes; varias
  ventanas, macros, ayuda y aprendizaje; pestaña «Entrada de lápiz» con escritura a texto. Corregido: un arco
  trazado en horizontal salía plano y el editor de texto era negro sobre la página blanca en el tema oscuro.
- **F12** — mejoras de interfaz traídas de ProjectCraft: barra de título propia (acceso rápido,
  mandala dibujada en código, botones y bordes de ventana), «¿Qué desea hacer?» (Alt+Q), pestaña
  Ayuda; ayuda en español e inglés para cada control; errores del motor en el idioma de la interfaz;
  asistente con burbujas, sugerencias, memoria de conversación, texto en vivo y ajustes que se
  guardan; Archivo con plantillas en miniatura, recientes, favoritos, impresión y opciones; aviso de
  cambios sin guardar; menú contextual con iconos y minibarra de formato. Fallos corregidos de paso:
  Ctrl+C/X/V no hacían nada en la ventana; en Windows la sesión en vivo no llegaba a conectar; nadie
  podía unirse a una sala que ya tuviera formas; una edición podía adelantar a la bienvenida; las
  claves y el canal de control iban a la carpeta temporal en Windows (ahora `%APPDATA%\VisioCraft`).
- **F12, selectores del menú Inicio** — menús con galerías y teclas de acceso; colores del tema, variantes y
  estándar; fuentes con sus letras; estilos rápidos que siguen al tema; sombra interior y en perspectiva y giro
  oblicuo; alineación y espaciado automáticos, girar el diagrama, saltos de página; agregar y quitar de un grupo;
  pegado especial; lazo. Corregido: los clics en un grupo y los conectores que se soltaban al agrupar.
- **F12, prueba con un documento real** — cuatro diagramas de arquitectura dibujados en la ventana solo con ratón y teclado, mediante `ui.input` del canal
  de control. Añadido por el camino: color por código y colores del dibujo en las paletas, esquinas
  redondeadas, puntos de conexión con Ctrl+clic, pegado al punto donde se suelta, cambiar el nombre
  de una página en su pestaña. Corregido: el editor de texto heredaba el cursor de la forma anterior,
  el teclado se perdía al terminar un texto, los arrastres lentos empezaban tarde, las flechas de una
  forma vecina robaban el clic, los textos sin relleno solo respondían sobre sus letras, `Rounding` no
  se dibujaba, y el enrutador doblaba junto al destino, hacía zigzag en huecos estrechos y rodeaba
  los fondos.
- **F0/F1** — workspace con lints de "nunca fallar"; `xtask` con capas y assets verificados;
  `units` (unidades, escala de dibujo); `doc` (páginas, formas con celdas dispersas, ~85 maestros
  propios en 14 galerías, pegado, capas, pizarra, datos, comentarios); `cells` (gramática con
  unidades, 45 funciones, bytecode, ciclos y límites, recálculo incremental con prueba de
  propiedad); `text` (métricas y contornos con Ubuntu).
- **F2** — motor de comandos: 88 comandos con parámetros tipados (`deny_unknown_fields`, el
  error nombra el campo), deshacer/rehacer aplicando operaciones inversas, guardia de pánicos con
  restauración, `hostile_params_never_panic` sobre todos los comandos; operaciones de colaboración
  desde el primer día (`replay(diario) == instantánea`, convergencia de dos clientes por
  propiedades); grafo semántico derivado con `update == build`; validación por tipo (flujograma,
  BPMN, UML, ER, organigrama); Sugiyama/árbol/radial/fuerzas/mapa mental y enrutamiento ortogonal
  con obstáculos; CLI (`convert`, `run`, `layout`, `commands`, `parity`, `mcp`, `bench`,
  `graph-bench`) y servidor MCP. Banco: 100k notas recalculan en 51 ms (271 MB), un cambio en
  < 0,1 ms, 1000 conectores en ~450 ms, banco de grafos sin cruces ni solapes.
- **F3** — interfaz egui: la **cinta de WordCraft** portada (franja de pestañas, grupos con título,
  botones grandes/pequeños/divididos/de menú, tokens de color e iconos dibujados en código) con
  pestañas de diagramas (Inicio, Insertar, Dibujar, Diseño, Datos, Proceso, Revisar, Vista,
  Programador, Pizarra); panel de formas con búsqueda y miniaturas renderizadas por el motor;
  lienzo con teselas retenidas, puntero/conector/texto/lápiz/nota/marco, mover con ajuste y guías,
  redimensionar, girar, controladores paramétricos, pegado de extremos, selección por recuadro,
  edición de texto en sitio, soltar desde el panel; paneles (tamaño y posición, datos de forma, hoja
  de formas, capas, comentarios, problemas, código, datos, comandos); pestañas de páginas, barra
  de estado y backstage (plantillas, abrir, guardar, exportar, imprimir); i18n es/en; canal de
  control TCP con clave; capturas de la UI completa sin ventana (rasterizador de software).
  Criterio de salida: prueba que dibuja 50 formas con texto y 20 conexiones solo con eventos de
  ratón y teclado; con 100k notas, desplazamiento a 0,7 ms por cuadro (sin contar la GPU).
- **F4** — `connector.autoConnect` (conecta con la forma vecina en esa dirección o crea una nueva) y
  sus flechas en el lienzo; `lane.add` (multifuncional), `shape.change` (conserva texto, datos y
  conexiones), `process.subprocess` (mueve la selección a una página nueva enlazada), diseño
  dinámico. El banco de grafos (`graph-bench`) se mantiene sin cruces ni solapes evitables.
- **F5** — VSDX con conservación byte a byte de lo desconocido (partes, secciones, fórmulas no
  evaluables), maestros materializados o reconocidos, IDs conservados; VDX (lectura), draw.io
  (lectura/escritura, también comprimido), SVG (importar como dibujo o como forma de la galería del
  usuario), imágenes PNG; diagramas como código de ida y vuelta (Mermaid de 6 tipos, PlantUML,
  DOT) con `code.import`/`code.export` y panel de código; corpus VSDX sintético 10/10 con 0 % de
  diferencia visual; *fuzzer* de mutaciones sin pánicos. Detalle: `docs/file-format-parity.md`.
- **F6** — pizarra: `sticky.add`, `frame.add`, `ink.add` + `ink.toShapes` (reconoce elipse,
  rectángulo, triángulo y línea), `board.addCard`/`setCard`, `board.tag`, `mindmap.addTopic`,
  `vote.start/cast/end` (votos por persona), `timer.start/stop`, `present.start/next/prev/stop`,
  `comment.add/reply/react/resolve/delete` con menciones, `board.cluster` (palabras compartidas,
  etiqueta o color), `board.toDiagram`. En la UI: modo presentación, temporizador y votación en la
  barra de estado, votar con un clic, marcadores de comentarios. Criterio de salida: prueba que
  guioniza un taller completo (lluvia de ideas → agrupar → votar → comentar → presentar →
  flujograma → tinta), que además sobrevive a la ida y vuelta por VSDX.
- **F7** — datos: `data.import` (CSV con detección de separador y comillas, XLSX vía calamine,
  inferencia de tipos), `data.link` (por texto o por campo), `data.refresh` (relee el archivo de
  origen), `data.addRule` (color, texto, barra, icono con condiciones), `org.fromCsv`,
  `er.fromSql` (CREATE TABLE, PK, FK en línea, `CONSTRAINT`, `ALTER TABLE`), `data.toFlowchart`
  (Data Visualizer con carriles y etiquetas de rama). Prueba `data_scenarios` cubre todo, con una
  XLSX construida a mano.
- **F8** — asistente: crate `ai` (proveedores, claves locales, Chat Completions/Responses/Anthropic,
  SSE, llamadas como texto para modelos locales, agente con límite de pasos, presupuesto, 429
  reanudable y turno final sin herramientas), herramientas compactas que piensan en grafos
  (`propose_graph` → diseño automático), ramas de propuesta (`ai.propose`, `ai.proposeGraph`,
  `ai.apply`, `ai.discard`) con contornos en el lienzo, panel en la UI (hilo de trabajo con copia
  del dibujo), CLI `ai providers|key|models|run|eval`, banco de 40 tareas con verificadores
  estructurales. Ver `docs/assistant.md`.
- **F9** — colaboración: `collab::diff_ops` (de un documento a otro, con prueba de propiedad),
  `Wire` (protocolo JSON), `Role::allows`; crate `collab-net` con `Hub` sin red (salas, tokens por
  rol persistidos, servidor de orden por sala, presencia, historial, restaurar = nueva tanda con el
  *diff*) y transporte `tungstenite` (servidor y `Connection`), `visiocraft-server --room --doc
  --data`. En el motor (sin red): `Session::live`, comandos `collab.join/start/leave/status/
  invite/presence/follow` y `history.list/restore` que solo encolan mensajes; `collab_flush` y
  `collab_receive` reconcilian con `collab::Client`; carriles de ids por colaborador (bloques de
  2²⁴, caben en 32 bits para VSDX) para que las altas concurrentes no choquen. UI: transporte por
  cuadro, «Compartir en vivo» aloja un servidor en el propio proceso, cursores y selecciones
  remotas, seguir a alguien desplaza la vista. Pruebas: hub (roles, presencia, historial,
  restaurar), WebSocket real, tres sesiones del motor que convergen (con lector rechazado,
  restauración, seguir, invitaciones) y dos ventanas por localhost.
- **F10** — `sheet.get/addRow/deleteRow` (secciones de la hoja de formas, filas de geometría con
  corrimiento de celdas), `shape.addAction/actions/runAction` (cambiar celda como `SETF` o ejecutar
  un comando no vetado; marca con fórmula; menú contextual), `master.fromShape/get/setCell/edit/
  save/delete`, `dimension.add/update` (texto en la unidad de la escala), +12 BPMN (compuertas
  inclusiva, por eventos y compleja; eventos de temporizador, mensaje y error; actividad de llamada,
  almacén de datos, anotación, grupo, asociación) y +11 UML (enumeración, objeto, nodo, artefacto,
  acción, decisión, bifurcación, activación, composición, agregación, realización), globo;
  `export::dxf`, `export::pdf_print` (márgenes, escala o ajuste a N×M hojas, centrado, encabezado y
  pie con campos, cuadrícula, rango de páginas, horizontal); crate `plugin` (wasmi con combustible
  y memoria acotados, ABI JSON, `docs/plugins.md`, ejemplos en WAT y en Rust) y
  `plugin.install/list/run/remove` como un paso de deshacer; `review.accessibility` (contraste WCAG
  4.5:1, tamaño, texto alternativo, nombres de página), `review.spelling` (repetidas, espacios y
  diccionarios del sistema), `shape.altText`, `select.next` (Tab/Mayús+Tab en orden de lectura,
  descripción hablada), AccessKit en la app de escritorio, `format.painter`, `format.shadow`,
  `tool.*`, `insert.text`, `insert.callout`, `page.title`, `view.panZoom` (ventana de desplazamiento
  y zoom), `ai.run`. Acciones y sombras de ida y vuelta por VSDX.
- **F11** — icono de la app dibujado con el propio motor (`export::app_icon_png/rgba/ico/icns`,
  `visiocraft-cli icon`), icono de ventana, `--version`, abrir archivos soltados en la ventana;
  `packaging/` (entrada de escritorio y tipo MIME, WiX v4 con `.vcraft` por defecto y `.vsdx`/`.vdx`
  en `OpenWithProgids`, Info.plist con UTI exportado/importado); `cargo xtask dist` y
  `cargo xtask dist-test linux` — en este entorno: `.deb` instalado, los tres binarios ejecutan, la
  CLI instalada convierte Mermaid → VSDX, MIME/escritorio/iconos registrados, desinstalado limpio,
  portable funcionando; la web construida con `wasm-bindgen` 0.2.130 carga en Chromium sin errores.
  `.github/workflows/release.yml` construye y prueba en limpio Debian, Windows (instalación
  silenciosa del MSI, registro, desinstalación) y macOS (DMG, `plutil`). Brechas en `docs/gaps.md`.
