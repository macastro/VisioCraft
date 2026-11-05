# Plan: VisioCraft — diagramas que superan a Visio, con lo más usado de Miro y Lucidchart

Estado: plan v2 (aprobado con condiciones por la revisión adversarial) · 2026-11-04
Método: dos rondas entre dos roles — **Arquitecto de software** (propone) y **Crítico adversarial**
(ataca supuestos, riesgos y estimaciones). El cuerpo es la versión final (v2); las críticas de cada
ronda y su resolución están en los [Anexos A y B](#anexo-a--ronda-1).

VisioCraft es la aplicación de la familia ArtCraft (WordCraft, FigCraft, ProjectCraft…) para
**diagramas técnicos** (flujogramas, BPMN, UML, ER, redes, organigramas, planos), **pizarra
colaborativa** (notas adhesivas, mapas mentales, marcos, votación) y **diagramas conectados a
datos**. Reemplaza a Microsoft Visio (escritorio y web), cubre lo más usado de Miro y Lucidchart, e
incluye el **Asistente IA BYOK** de WordCraft y FigCraft, rediseñado para que la IA **piense en
grafos, no en píxeles**.
No vuelvas a inventar el menú de cinta de opciones, usa el menú de cinta de opciones de https://github.com/storytold/wordcraft
---

## 0. Resumen ejecutivo

- **Qué:** app nativa (Windows, macOS, Linux, BSD) y web (WASM), Rust puro, con lienzo infinito y
  páginas, formas inteligentes con **celdas y fórmulas** (al estilo de la hoja de formas de Visio),
  conectores con pegado dinámico y enrutamiento, diseño automático de grafos, contenedores y
  carriles, datos vinculados, pizarra y colaboración en tiempo real; interoperable con Visio por
  **VSDX** (formato documentado públicamente) y con Lucidchart/draw.io/Mermaid.
- **Por qué:** Visio sigue siendo de pago y centrado en Windows (la versión web es reducida); Miro y
  Lucidchart son solo nube con suscripción por usuario. Ninguno es abierto, rápido sin conexión y
  controlable por agentes. Sus funciones de IA generan diagramas, pero no se pueden auditar ni
  usar con el proveedor que uno elija.
- **"Superar" se mide** (§1.2): fidelidad de ida y vuelta VSDX, rendimiento con lienzos de
  100 000 objetos, calidad de enrutamiento, multiplataforma + web + sin conexión, formato abierto,
  control por CLI/MCP, diagramas como código de ida y vuelta, y una IA que genera diagramas
  correctos y editables.
- **Arquitectura:** las reglas de WordCraft y FigCraft (todo es un comando, capas verificadas,
  UI delgada, nunca fallar, sala limpia, sin assets ajenos) **más seis mejoras** (§3.1). Las
  principales son un **motor de celdas reactivo** para toda propiedad de forma, una **capa
  semántica de grafo** derivada de las formas, **colaboración diseñada desde el modelo** y los
  bloques de lienzo de FigCraft **reutilizados en lugar de reescritos** (D-2).
- **Esfuerzo:** beta (F0–F8) **≈ 900–1 350 h** con agentes; amplitud Visio avanzada y
  colaboración en vivo, **≈ +330–500 h** (§6).

---

## 1. Alcance y objetivos

### 1.1 Referencias

| Producto | Qué se toma | Qué no |
|---|---|---|
| **Microsoft Visio** (Plan 2 escritorio + web) | Formas inteligentes, plantillas por tipo de diagrama (flujograma, multifuncional, BPMN 2.0, UML, ER, red, organigrama, planos, escala de tiempo), conectores, diseño y alineación automáticos, contenedores, listas, capas, páginas de fondo, datos de forma, gráficos de datos, organigrama desde datos, Data Visualizer, comprobación de diagramas, escala de dibujo, impresión en mosaico, VSDX | VBA, complementos COM, integración SharePoint/Power BI propietaria, galerías de símbolos de Microsoft |
| **Miro** (lo más usado) | Lienzo infinito, notas adhesivas, marcos, mapas mentales, lápiz a mano alzada, plantillas propias, votación, temporizador, presentar por marcos, comentarios y reacciones, cursores y "seguir", etiquetas, tarjetas/Kanban, agrupar notas con IA | Integraciones de terceros, apps del marketplace |
| **Lucidchart** (lo más usado) | Vinculación de datos (CSV/XLSX), formato condicional, contenedores inteligentes, diagramas como código (Mermaid/PlantUML), ER desde SQL, organigrama desde CSV, capas, historial de revisiones, IA de texto a diagrama | Importación desde nubes AWS/Azure/GCP en el MVP (D-5: licencias de iconos) |

### 1.2 Qué significa "superar" (criterios medibles)

| Dimensión | Meta verificable | Medición |
|---|---|---|
| Interoperabilidad con Visio | VSDX abrir → guardar → reabrir en Visio sin pérdida de las partes soportadas; partes no soportadas **conservadas byte a byte**; ≥ 95 % del corpus sintético con render equivalente (diferencia visual ≤ umbral) | `cargo xtask vsdx-corpus` + `visual-diff` |
| Rendimiento | 100 000 objetos a 60 fps al desplazar (con niveles de detalle); abrir VSDX de 5 000 formas < 1,5 s; enrutar 1 000 conectores < 200 ms | `cargo xtask bench` en CI |
| Calidad de diseño | Diseño en capas (flujograma/árbol) sin cruces evitables en el banco de grafos; conectores ortogonales que no atraviesan formas | Métricas automáticas (cruces, longitud, solapes) |
| Paridad funcional | Catálogo de la cinta de Visio + funciones Miro/Lucid con id; piso que solo sube | `cargo xtask parity` |
| Diagramas como código | Mermaid (flowchart, sequence, class, ER, state, mindmap) y PlantUML (subconjunto) de ida y vuelta | Pruebas de ida y vuelta |
| Control por agentes | 100 % de las acciones por CLI, canal de control y MCP | Prueba sobre el registro |
| IA | ≥ 85 % del banco `ai-eval` de diagramas correctos (estructura verificada, no solo "se ve bien") con un modelo de nube; ≥ 60 % con uno local | `cargo xtask ai-eval` |
| Robustez | 0 *panics* en el barrido hostil y en el *fuzzing* de lectores | CI |

### 1.3 Fuera de alcance (por ahora)

- `.vsd` binario (Visio 2003-2010) y `.vss/.vst` binarios: no se encontró especificación pública (D-1).
- DWG (sin especificación pública); DXF sí, en la fase avanzada.
- Hojas de forma con complementos/macros (`RUNADDON`, VBA): se conservan en el archivo y no se
  ejecutan.

---

## 2. Principios heredados (no negociables)

Iguales a WordCraft, FigCraft y `storytold/craftrules`; el primer commit crea `CLAUDE.md` y
`AGENTS.md` con ellos:

1. **Sala limpia.** Comportamiento desde documentación pública y observación de Visio, Miro y
   Lucidchart como caja negra con contenido sintético; capturas solo de su ventana, en
   `plan/visio/`, `plan/miro/` y `plan/lucid/` (ignorados por git). Nunca leer, desensamblar ni
   copiar nada de sus paquetes, código web o tráfico. Nunca código GPL/LGPL/AGPL. **libvisio
   (MPL) y librerías de terceros sobre VSD tampoco se usan como referencia.** Formatos solo desde
   especificaciones públicas: referencia del formato de archivo de Visio y [MS-VSDX], OPC (ECMA-376
   parte 2), SVG 1.1/2, PDF, documentación pública de la sintaxis de Mermaid y PlantUML
   (implementación propia; **PlantUML es GPL: no se copia código**), formato de archivo de draw.io
   (Apache-2.0) y referencia DXF publicada.
2. **Assets — regla absoluta:** **ninguna forma, galería de símbolos, plantilla, tema, icono,
   imagen, fuente o sonido de Visio, Office, Miro, Lucidchart ni de otro producto**, ni "parecidos"
   redibujados. Las notaciones estándar (BPMN 2.0, UML, ER, ANSI/ISO de flujogramas, IEC
   eléctrico) se dibujan **desde la especificación de la notación**, como formas propias en código
   o en datos propios. Cada archivo de asset tiene su fila en `ATTRIBUTION.md` (`cargo xtask
   assets`). Fuentes en `storytold/craft-fonts`; las fuentes propietarias que piden los VSDX
   (Calibri, Segoe UI, Aptos) se sustituyen por equivalentes métricos o por las del sistema.
   Abrir un VSDX del usuario con maestros de Microsoft es leer **sus** datos; distribuir esos
   maestros, nunca.
3. **Nunca fallar:** lints `deny` de `unwrap/expect/panic!/…`, `unsafe_code = "forbid"`, `Result`,
   entradas hostiles acotadas (fórmulas con límite de profundidad y pasos, XML con límites de
   tamaño y anidamiento, geometría con números finitos), guardia en `Session::run`, prueba de
   regresión por fallo y barrido `hostile_params_never_panic`.
4. **Todo es un comando**, programáticamente sin diálogos.
5. **Capas verificadas** (`cargo xtask layers`): nada bajo L6 depende de egui/eframe/winit/rfd y
   la red solo existe en L6. **UI delgada e intercambiable.**
6. **Rust únicamente; nunca romper wasm.**
7. `cargo xtask ci` antes de cada commit; un commit por arco con id de hito.
8. Documentos de progreso de craftrules (`ROADMAP.md`, `docs/target-app-parity.md`,
   `docs/gaps.md`, `docs/roadmap.md`, `docs/architecture.md`, `docs/*-parity.md`).
9. Edición 2024, `rust-version = "1.95"`, MIT OR Apache-2.0, `contributors/`.

---

## 3. Arquitectura

### 3.1 Decisiones (ADR) — qué mejora respecto a WordCraft y FigCraft

| # | Decisión | Por qué | Coste / salvaguarda |
|---|---|---|---|
| ADR-1 | **Motor de celdas reactivo** (`cells`, L2): toda propiedad de forma (posición, tamaño, geometría, línea, relleno, texto, puntos de conexión, controladores, protección, comportamiento, datos) es una **celda** con valor o fórmula; grafo de dependencias entre celdas y formas; recálculo incremental; herencia forma ← maestro ← estilo ← tema | Es lo que hace "inteligentes" las formas de Visio (hoja de formas), lo que Lucidchart llama formato condicional y lo que necesita un VSDX para abrirse bien. FigCraft guarda propiedades planas: sirve para diseño, no para formas paramétricas | Celdas **dispersas**: solo se guardan las que difieren de la herencia; fórmulas compiladas a bytecode; límites de pasos; ciclos con mensaje (Anexo B, C2-1) |
| ADR-2 | **Capa semántica de grafo derivada**: nodos, aristas (conectores pegados), contenedores, carriles y listas, **calculados a partir de las formas** (pegado y pertenencia), no guardados aparte; tipos de diagrama (flujograma, BPMN, UML, ER, organigrama, mapa mental) aportan reglas y validación | Diseño automático, validación (comprobar diagrama), datos, diagramas como código y la IA trabajan sobre el grafo. Una sola verdad (las formas) evita la desincronización | El grafo se invalida por operaciones; prueba de propiedad: `grafo(formas)` estable tras cualquier secuencia de comandos |
| ADR-3 | **Colaboración diseñada desde el modelo**: identificadores estables, **operaciones** con identidad (cambiar celda, crear forma, pegar conector, mover en el orden Z con posición fraccional), ordenadas por el servidor; deshacer por usuario. Se reutiliza el diseño de `collab`/`collab-net` de FigCraft | Miro y Lucidchart sin tiempo real no son Miro ni Lucidchart. FigCraft tuvo que adaptar la colaboración a un modelo hecho sin ella | La red llega en F9, pero las operaciones existen desde F2 (cada comando las emite: también sirven para el diario, el historial de revisiones y la vista previa de la IA) |
| ADR-4 | **Reutilizar los bloques de lienzo de FigCraft** (geometría, color, texto, operaciones de trazado, render CPU con tiles retenidos y niveles de detalle, SVG/PDF, núcleo de colaboración, sandbox de plugins WASM) **en lugar de reescribirlos** | Son ~25 k líneas probadas y el problema es el mismo. Reescribirlos es la forma más cara de empezar | **Decisión del dueño** (D-2): (a) extraerlos a `storytold/craft-libs` (precedente: `craft-docpath`) — recomendado; (b) copiarlos con su origen anotado y divergir, como se hizo con el crate de IA |
| ADR-5 | **Comandos con parámetros tipados** (struct serde por comando + JSON Schema con `schemars`) que alimentan MCP, el asistente y la CLI | En la prueba real de FigCraft el modelo inventó parámetros (`bottom` por `bottomCenter`) y usó operadores no soportados | Se mantiene el barrido de parámetros hostiles |
| ADR-6 | **IA que piensa en grafos** (§4): el asistente produce un **grafo semántico** (o diagrama como código) y el motor aplica estilos, maestros y **diseño automático**; la colocación manual por coordenadas queda como último recurso | En la prueba de FigCraft el agente gastó hasta 4 M tokens por paso y dejó capas mal posicionadas (absolutas, superpuestas) que solo se vieron al presentar. En diagramas, el motor coloca mejor que el modelo | Conjuntos de cambios validados con vista previa; banco `ai-eval` con verificación estructural |

### 3.2 Capas y crates

Paquetes `visiocraft-*` (nombre sujeto a D-4). `cargo xtask layers` hace cumplir:

| Capa | Crate | Responsabilidad |
|---|---|---|
| L0 | `geom` ⟵ (D-2) | Transformaciones afines, curvas (kurbo), NURBS y arcos elípticos de la geometría de Visio, intersecciones |
| L0 | `color` ⟵ (D-2) | Colores, pinturas, degradados, transparencias, temas de color |
| L0 | `units` | Unidades de dibujo y de página (pulg., mm, pt, grados), **escala de dibujo** (1:100, 1/4" = 1'), análisis/formato por idioma |
| L1 | `doc` | Documento: páginas (primer plano/fondo), formas (grupos, maestros/instancias, conectores), galerías de símbolos propias, capas, datos de forma, comentarios, objetos de pizarra (nota adhesiva, marco, trazo a mano, tarjeta, temporizador/votación como estado de sesión), temas, estilos; mapas persistentes `imbl` |
| L1 | `text` ⟵ (D-2) | Fuentes (craft-fonts opcional + sistema), conformado (harfrust), bidi, maquetación de bloques de texto en formas (márgenes, rotación, campos de texto) |
| L2 | `cells` | Motor de celdas: gramática de fórmulas (funciones documentadas de la hoja de formas + extensiones propias), tipos con unidades, referencias entre formas y páginas, recálculo incremental, `GUARD`, eventos (doble clic, acciones) como datos |
| L2 | `graph` | Capa semántica: grafo derivado (pegado, contenedores, carriles, listas), tipos de diagrama, validación (reglas por tipo: BPMN, flujograma, UML, ER) |
| L2 | `autolayout` | Diseño de grafos: en capas (Sugiyama), árbol, árbol compacto, radial, circular, dirigido por fuerzas, mapa mental; **enrutamiento de conectores** ortogonal/recto/curvo con evitación de obstáculos, saltos de línea, separación de conectores paralelos |
| L2 | `pathops` ⟵ (D-2) | Booleanas, contorno de trazo, puntas de flecha |
| L2 | `collab` ⟵ (D-2) | Núcleo de colaboración sin red (cambios, orden del servidor, reconciliación) |
| L2 | `plugin` ⟵ (D-2) | Sandbox WASM medido para extensiones y galerías de terceros (fase avanzada) |
| L3 | `render` ⟵ (D-2) | Escena → píxeles en CPU, tiles retenidos, niveles de detalle, banda paralela; única fuente de píxeles (lienzo, exportación, web) |
| L3 | `formats` | `.vcraft` nativo, **VSDX** (OPC + XML, con conservación de partes desconocidas), VDX (XML 2003-2010, lectura), SVG (lectura/escritura), draw.io (lectura), Mermaid/PlantUML/DOT (diagramas como código), CSV/XLSX (datos), SQL DDL (ER), DXF (avanzado) |
| L4 | `export` | SVG y PDF (krilla) con mosaico de impresión, capas y vínculos; PNG/JPG/WebP vía `render` |
| L5 | `engine` | `Session` (documento, selección, página, deshacer, operaciones, caché de celdas/grafo), **registro de comandos tipados**, catálogo (cinta de Visio + Miro/Lucid), herramientas de puntero (conector, lápiz, nota adhesiva, texto), pegado y ajuste a la cuadrícula, guías, contenedores, ramas para la vista previa de la IA, ejemplos, despacho de E/S, guardia |
| L6 | `mcp` | Servidor MCP con esquemas exactos |
| L6 | `ai` | Asistente BYOK (proveedores, formatos, transporte, agente, herramientas de diagrama, imágenes para modelos con visión) |
| L6 | `collab-net` ⟵ (D-2) | WebSocket, hub, presencia, cliente web; única red además de `ai` |
| L6 | `ui-egui` | Interfaz: cinta tipo Visio + barra de pizarra tipo Miro, panel de formas con búsqueda, lienzo, ventana de datos, hoja de formas (editor de celdas), capas, comentarios, presentación por marcos, panel del asistente, canal de control, i18n, temas, AccessKit |
| apps | `visiocraft`, `visiocraft-cli`, `visiocraft-web`, `visiocraft-server` | Escritorio, CLI (`convert`, `render`, `layout`, `run`, `commands`, `parity`, `mcp`, `ai`), navegador, servidor de colaboración |
| tools | `xtask` | `ci`, `layers`, `assets`, `parity`, `vsdx-corpus`, `visual-diff`, `bench`, `ai-eval`, `wasm`, `version`, `icon` |

Dependencias previstas (licencias permisivas, compatibles con wasm salvo red): `kurbo`, `imbl`,
`serde`, `serde_json`, `schemars`, `quick-xml`, `zip`, `tiny-skia`, `usvg`, `krilla`, `skrifa`,
`harfrust`, `calamine`, `rust_xlsxwriter`, `wasmi` (plugins), `egui`/`eframe` 0.36, `rfd`,
`arboard`, `tungstenite` y `ureq` 3 + rustls (solo en L6, nativo), `proptest`, `egui_kittest`.
`cargo deny` en CI rechaza el copyleft.

### 3.3 Flujo de datos

1. **Abrir:** lector por extensión → `doc::Document` (los VSDX conservan las partes y celdas no
   soportadas para reescribirlas tal cual).
2. **Editar:** `Session::run(id, params_tipados)` → instantánea para deshacer + **operaciones**
   (diario, colaboración, vista previa de la IA) + invalidación de celdas y grafo + guardia.
3. **Recalcular:** `cells` reevalúa solo las celdas afectadas → geometría y texto finales; `graph`
   reconstruye solo los nodos tocados; `autolayout` se ejecuta solo cuando se pide (o con
   "diseño dinámico" activado en un contenedor/página).
4. **Pintar:** `render` (tiles retenidos, niveles de detalle) + superposiciones de egui (selección,
   controladores, puntos de conexión, cursores remotos).
5. **Guardar/exportar:** escritores por formato; SVG/PDF/PNG desde la misma escena.
6. **Automatizar:** CLI, control, MCP y asistente → mismos comandos; la IA además usa grafo,
   diseño y ramas.

### 3.4 Modelo de formas (resumen)

- **Forma** = identificador estable + secciones de celdas (Transformación, Geometría 1…n,
  Línea, Relleno, Texto, Párrafo/Carácter, Puntos de conexión, Controladores, Protección,
  Comportamiento, Pegado, Acciones, Datos de forma, Campos de usuario, Hipervínculos, Capas) +
  texto enriquecido + hijos (grupos) + referencia a maestro.
- **Maestro** = forma plantilla en una **galería de símbolos propia** (`.vcstencil`, datos
  versionables); las instancias heredan celdas y solo guardan diferencias.
- **Conector** = forma 1-D con extremos pegados a puntos de conexión o a la forma (pegado
  dinámico), estilo de enrutamiento, saltos de línea y texto.
- **Contenedor/carril/lista** = forma con reglas de pertenencia y diseño de sus miembros.
- **Pizarra:** nota adhesiva (color, autor, votos, etiquetas), marco (orden de presentación),
  trazo a mano (puntos con presión), tarjeta (campos tipo Kanban), mapa mental (rama = conector
  con estilo, diseño radial/derecha).
- **Datos:** fuentes (CSV, XLSX y en el futuro SQL/REST vía plugin) con columnas tipadas,
  vinculación fila ↔ forma por clave, actualización, gráficos de datos (barras, iconos, color por
  valor, texto) como reglas sobre celdas.

### 3.5 Galerías de formas propias (contenido original)

Flujograma básico, multifuncional (carriles), BPMN 2.0, UML (clases, secuencia, estados,
actividades, casos de uso, componentes), ER (Chen y pata de gallo), organigrama, mapa mental,
redes genéricas, bloques, escala de tiempo, planos básicos (muros, puertas, ventanas, mobiliario
simple), eléctrico básico (IEC), formas y flechas geométricas, pizarra. Todas **dibujadas por el
proyecto desde la notación estándar**; ninguna calcada de Visio, Lucid ni Miro.
Las galerías de iconos de nubes (AWS/Azure/GCP) quedan como **paquetes que el usuario importa**
(SVG) hasta resolver D-5.

---

## 4. El complemento: Asistente IA BYOK para diagramas y pizarras

Mismo producto que en WordCraft y FigCraft (13 proveedores, clave propia, modelos locales sin
envío de datos, sin telemetría), con las lecciones de sus pruebas reales y un diseño propio
para diagramas.

### 4.1 Lo que se conserva

- Proveedores: Alibaba Token Plan, Xiaomi Token Plan, Kimi, MiniMax, GLM (`/api/v1/responses`,
  modelos en `/api/paas/v4/models`), OpenAI, Anthropic, Gemini, OpenRouter, DeepSeek, Ollama, LM
  Studio, personalizado. Formatos: Chat Completions, Responses, Anthropic Messages.
- Claves locales enmascaradas (solo propietario en Unix), nunca en archivos ni registros; variables
  `VISIOCRAFT_AI_KEY_<ID>` o las habituales; `VISIOCRAFT_PROFILE_DIR` para perfiles aislados; el
  canal de control nunca acepta claves.
- Sin acceso a archivos, comandos vetados (archivo, imprimir, plugins, preferencias, deshacer,
  sesiones en vivo), un paso de Deshacer por tramo, selección y página del usuario restauradas,
  Detener, pasos visibles, llamadas escritas como texto (modelos locales), 600 s de espera,
  `visiocraft-cli ai providers | models | run`, `ui.assistant.*` en el canal de control.

### 4.2 Lo que mejora (lecciones de las pruebas con GLM 5.3 y modelos locales)

| Problema observado | Solución en VisioCraft |
|---|---|
| El agente colocaba capas por coordenadas y las dejaba superpuestas o fuera del flujo (prueba de FigCraft, lógica bien y maquetación rota) | El agente describe **grafo + tipo de diagrama** (o Mermaid); `autolayout` y los maestros hacen el resto; la colocación manual existe, pero el motor la valida (solapes, fuera de contenedor) |
| 0,3–4 M tokens de entrada por paso releyendo el árbol entero | Herramientas compactas: resumen del grafo (nodos/aristas/etiquetas), consultas paginadas por región, tipo o texto; respuestas con tope; compactación del historial; *prompt caching* donde exista |
| "El modelo ve el árbol, no los píxeles" | `view_region` envía una **imagen reducida** de la región a los modelos con visión (opcional; con aviso de coste) |
| Cuota agotada (429) a mitad de una tarea larga | Espera según `Retry-After`/hora de reinicio, **turno reanudable**, contador de tokens y coste, presupuesto máximo |
| Respuestas finales cortadas por el límite de pasos | Turno final sin herramientas para resumir; botón "Continuar" |
| Parámetros inventados y operadores inexistentes en expresiones | Esquemas exactos (ADR-5); la gramática de `cells` documentada a la IA con ejemplos; errores con la ruta del campo |
| Verificación manual costosa | `xtask ai-eval`: 40 tareas (flujograma desde un proceso, BPMN desde texto, ER desde SQL, organigrama desde CSV, agrupar notas, resumir un tablero, corregir un diagrama inválido…) con **verificadores estructurales** sobre el grafo resultante |

### 4.3 Modos

- **Preguntar:** solo lectura (explicar un diagrama, resumir una pizarra, encontrar errores).
- **Comentar:** solo comentarios anclados a formas (revisión de proceso, accesibilidad, notación).
- **Proponer** (por defecto): conjuntos de cambios con **vista previa superpuesta en el lienzo**
  (formas nuevas en contorno, eliminadas tachadas, movidas con flecha fantasma) y Aplicar/Descartar.
- **Editar:** aplica directamente.

### 4.4 Herramientas del modelo

`diagram_summary` (páginas, tipos, conteos, validación), `query_shapes` (por tipo, texto, datos,
región, capa; paginado), `get_shape` (celdas relevantes, texto, datos, conexiones),
`graph_view` (nodos y aristas de una página o contenedor), `view_region` (imagen, opcional),
`propose_graph` (nodos/aristas/contenedores/carriles con tipo de diagrama y opciones de diseño →
vista previa), `propose_changes` (operaciones tipadas: crear/borrar/conectar/estilo/datos/
celdas), `apply_changes`, `import_as_code` (Mermaid/PlantUML/DOT → diagrama), `layout`
(algoritmo + opciones, con vista previa), `cluster_notes` (agrupa notas adhesivas por tema),
`validate` (reglas del tipo de diagrama), `add_comment`, y como último recurso `list_commands` /
`run_command`.

### 4.5 Acciones rápidas

Diagrama desde texto · Desde notas de reunión · Flujograma desde un proceso · BPMN desde una
descripción · ER desde SQL · Organigrama desde CSV · Agrupar y resumir notas · Convertir pizarra en
diagrama · Ordenar con diseño automático · Comprobar el diagrama · Explicar el diagrama ·
Traducir textos.

---

## 5. Más allá de Visio, Miro y Lucidchart

1. **Diagramas como código de ida y vuelta**: editar Mermaid y ver el diagrama, o mover formas y
   ver el código actualizado (Lucid y Miro solo importan).
2. **IA auditable y con cualquier proveedor**, local incluido, con vista previa estructural.
3. **Formato abierto** (`.vcraft`: JSON ordenado, diferenciable en git) y VSDX de ida y vuelta
   sin perder lo que no se entiende.
4. **Sin conexión primero**, colaboración opcional y **autoalojable** (`visiocraft-server`).
5. **Rendimiento** con 100 000 objetos, también en el navegador.
6. **Celdas con fórmulas en cualquier forma** (potencia de Visio) con la facilidad de pizarra de
   Miro en la misma app.
7. **Control total por agentes** (CLI, control, MCP con esquemas).
8. **Validación de diagramas por tipo** (BPMN, UML, ER, flujograma) con correcciones sugeridas.

---

## 6. Fases e hitos

Rangos en horas de trabajo con agentes, calibrados con WordCraft (~86 k líneas) y FigCraft
(~109 k líneas). Los rangos asumen **D-2 = reutilizar** los bloques de FigCraft; sin
reutilización, F1 suma +250–400 h. Cada fase cierra con `cargo xtask ci` verde, docs de progreso y
capturas revisadas.

| Fase | Contenido | Criterio de salida | Horas |
|---|---|---|---|
| **F0 — Arranque** | Workspace, `CLAUDE.md`/`AGENTS.md`, lints, `xtask` (ci, layers, assets, wasm, parity, bench, vsdx-corpus vacío), `ATTRIBUTION.md`, docs de progreso, catálogo inicial, CI; **resolver D-1…D-5** | CI verde Windows/Linux/wasm | 25–35 |
| **F1 — Cimientos** | Integrar `geom/color/text/pathops/render` (D-2); `units`; `doc` (formas, páginas, maestros, capas, pizarra); `cells` núcleo (gramática, unidades, dependencias, herencia, `GUARD`) | Formas paramétricas (p. ej., flecha con controlador de grosor) recalculan en < 1 ms; prueba de propiedad: incremental == completo | 110–160 |
| **F2 — Motor y automatización** | `engine` (sesión, comandos tipados, deshacer, operaciones, guardia, barrido hostil), `.vcraft`, `graph` derivado, CLI, MCP | Construir un flujograma de 30 nodos solo por CLI/MCP; `replay(operaciones) == instantánea` | 70–100 |
| **F3 — UI de diagramas** | Lienzo infinito + páginas, panel de formas con búsqueda, galerías básicas (flujograma, formas), seleccionar/mover/escalar/rotar, edición de texto en formas, conectores con pegado y enrutamiento ortogonal, cuadrícula/ajuste/guías, temas y estilos, cinta, i18n es/en, canal de control, capturas sin foco | Dibujar un flujograma de 50 formas solo con ratón y teclado; 60 fps con 100 k objetos | 150–220 |
| **F4 — Inteligencia de diagramas** | Conexión automática (flechas al pasar el ratón), contenedores, carriles (multifuncional), listas, `autolayout` (capas, árbol, radial, fuerzas, mapa mental), evitación de obstáculos, saltos de línea, alinear/distribuir, capas, páginas de fondo, validación por tipo | Banco de grafos sin cruces evitables; validación BPMN/flujograma | 130–190 |
| **F5 — Interoperabilidad** | VSDX lectura/escritura con conservación, VDX lectura, SVG, PDF con mosaico, PNG/JPG/WebP, draw.io lectura, Mermaid/PlantUML (subconjunto)/DOT de ida y vuelta; *fuzzing*; corpus VSDX sintético | §1.2 interoperabilidad ≥ 95 % del corpus | 140–200 |
| **F6 — Pizarra (Miro)** | Notas adhesivas, marcos, lápiz/marcador/borrador, mapas mentales, tarjetas/Kanban, etiquetas, votación, temporizador, presentar por marcos, comentarios con menciones y reacciones, plantillas propias (retrospectiva, lluvia de ideas, mapa de viaje, matriz 2×2) | Taller completo de 30 min hecho solo en VisioCraft | 100–150 |
| **F7 — Datos (Visio + Lucid)** | Datos de forma, vinculación con CSV/XLSX, actualización, gráficos de datos, formato condicional, organigrama desde CSV, ER desde SQL DDL, tabla → flujograma (Data Visualizer) | Escenarios de datos del banco | 90–130 |
| **F8 — Asistente** | `ai` (D-2: `craft-ai` o copia), herramientas de grafo, modos con vista previa en el lienzo, visión opcional, streaming, 429 reanudable, coste, acciones rápidas, CLI `ai`, `ai-eval` | Metas de §1.2 (IA) | 70–110 |
| **= Beta** | F0–F8 | Un usuario de Visio y uno de Miro trabajan una semana sin ellos (salvo colaboración) | **≈ 900–1 350** (incluye ~10 % de margen de integración) |
| **F9 — Colaboración en vivo** | `collab-net` + `visiocraft-server`: presencia, cursores, "seguir", comentarios en vivo, permisos, enlaces de invitación, historial de revisiones | Dos personas editan el mismo diagrama sin conflictos perdidos | 120–180 |
| **F10 — Visio avanzado** | Editor de hoja de formas, editor de maestros/galerías, acciones y controladores avanzados, escala de dibujo y planos, UML/BPMN completos, DXF, impresión avanzada, plugins WASM, accesibilidad | Paridad del catálogo ≥ 85 % | 180–280 |
| **F11 — Distribución** | MSI y portátil (WiX), macOS, Linux, web, firma (D-6), asociaciones (`.vcraft`, abrir `.vsdx`) | Instaladores probados en limpio | 20–30 |

Dependencias: F0 → F1 → F2 → F3 → (F4 ∥ F6) → F5 → F7 → F8 → F9 → F10 → F11. F8 puede empezar tras
F4 con un asistente solo de CLI; F9 puede adelantarse si D-3 lo prioriza.

---

## 7. Calidad y verificación

- **Puertas** (`cargo xtask ci`): fmt · clippy `-D warnings` · pruebas · `layers` · `assets` ·
  `wasm` · `cargo deny` · presupuesto de rendimiento rápido · subconjunto del corpus VSDX.
- **Pruebas:** unitarias y de propiedad (celdas: incremental == completo; grafo estable; pegado
  coherente tras mover), barrido hostil, *fuzzing* de VSDX/VDX/SVG/Mermaid/fórmulas, ida y vuelta,
  `replay(operaciones) == instantánea`, interfaz con `egui_kittest`, comparación visual
  (`visual-diff`) contra renders de referencia **propios**.
- **Corpus VSDX:** archivos **sintéticos** creados para el proyecto observando Visio como caja
  negra (D-3); se versiona solo lo que el proyecto produce (descripciones de escenario, renders
  propios y valores esperados), nunca archivos generados por Visio.
- **Banco de grafos** para `autolayout` con métricas (cruces, longitud de aristas, solapes,
  respeto de carriles).
- **Paridad:** `catalog.rs` (cinta de Visio + funciones Miro/Lucid) → `docs/parity-checklist.md`
  con piso que solo sube; `docs/target-app-parity.md` califica por comportamiento, a la baja.

---

## 8. Riesgos y mitigaciones

| Riesgo | Prob. | Impacto | Mitigación |
|---|---|---|---|
| Alcance de tres productos | Alta | Muy alto | Beta acotada (F0–F8); lo más usado según la tabla de §1.1; el resto en `docs/gaps.md` |
| Fidelidad de la hoja de formas (fórmulas de maestros complejos) | Alta | Alto | Celdas no soportadas se conservan con su último valor calculado y se marcan; corpus y cobertura de funciones medidos |
| Calidad del enrutamiento de conectores (lo que más juzgan los usuarios de Visio) | Media | Alto | Banco con métricas desde F3; enrutamiento incremental solo de conectores afectados |
| Marca: "Visio" es una marca registrada de Microsoft | Media | Alto | **D-4**: elegir un nombre sin "Visio" antes de publicar |
| Licencias de iconos de nube y notaciones | Media | Medio | Galerías propias desde especificaciones; paquetes de nube importados por el usuario (D-5) |
| Sin `.vsd` binario | Media | Medio | Visio guarda como VSDX; guía de conversión masiva; D-1 |
| Explosión de tokens y errores de la IA | Media | Alto | IA en grafos, herramientas compactas, vista previa, presupuesto |
| Rendimiento en la web | Media | Medio | Render por tiles en CPU heredado (FigCraft ya funciona en wasm), niveles de detalle, presupuestos en CI |
| Divergencia entre copias de FigCraft (si D-2 = copiar) | Alta | Medio | Registro de origen por archivo y sincronización periódica documentada |

---

## 9. Decisiones pendientes del dueño

- **D-1 `.vsd`/`.vss` binarios:** sin especificación pública encontrada. Recomendación: fuera del
  MVP; los usuarios convierten a VSDX con Visio.
- **D-2 Reutilización:** (a) extraer `geom`, `color`, `text`, `pathops`, `render`, `collab`,
  `collab-net`, `plugin` y `ai` a `storytold/craft-libs` y usarlos en FigCraft, VisioCraft y
  ProjectCraft; (b) copiarlos y divergir. **Recomendado: (a)** (craftrules dice que los repos no
  comparten código, pero `craft-docpath` ya es la excepción).
- **D-3 Oráculos:** ¿hay Visio de escritorio con licencia en la máquina de desarrollo para
  observar? ¿Cuentas de prueba de Miro y Lucidchart? Sin Visio, la meta de fidelidad VSDX se
  limita a lo documentado.
- **D-4 Nombre:** "VisioCraft" incluye la marca **Visio**. Recomendación: usar el nombre en
  interno y elegir otro público (p. ej., *DiagramCraft* o *FlowCraft*) antes de publicar.
  Extensión propuesta `.vcraft` (según el nombre).
- **D-5 Iconos de nube:** ¿se gestionan permisos de AWS/Azure/GCP para incluir sus iconos, o solo
  importación por el usuario? Recomendado: solo importación.
- **D-6 Publicación:** firma, repositorio público, `push`, servidor de colaboración público o
  solo autoalojado.

---

## 10. Primeros pasos (F0)

1. Resolver D-2 y D-4 (condicionan nombres de crates y repositorios).
2. Crear el workspace, lints y `xtask` con las capas de §3.2.
3. `CLAUDE.md`, `AGENTS.md`, `ATTRIBUTION.md`, `ROADMAP.md` y `docs/*` con §2.
4. Catálogo inicial: cinta de Visio (Archivo, Inicio, Insertar, Dibujo, Diseño, Datos, Proceso,
   Revisar, Vista, Desarrollador) y funciones de Miro/Lucid con ids (`shape.*`, `connector.*`,
   `layout.*`, `container.*`, `page.*`, `layer.*`, `data.*`, `sticky.*`, `frame.*`, `mindmap.*`,
   `vote.*`, `timer.*`, `comment.*`, `code.*`, `view.*`, `file.*`).
5. Primeros escenarios del corpus VSDX y del banco de grafos, y los arneses de `xtask`.

---

## Anexo A — Ronda 1

### A.1 Propuesta del Arquitecto (v1, resumida)

Copiar FigCraft completo y adaptarlo: el mismo modelo de nodos con propiedades planas, conectores
como un tipo de nodo más con puntos calculados en el motor, Mermaid generado por la IA y pegado
como imagen SVG, galerías de formas "inspiradas" en las de Visio, `.vsd` y `.vsdx` en `formats`,
colaboración "más adelante", asistente portado tal cual de FigCraft, beta en ~600 h.

### A.2 Críticas del Crítico adversarial

| # | Crítica | Severidad |
|---|---|---|
| C1-1 | Copiar FigCraft entero arrastra lo específico de Figma (variables de diseño, prototipos, modo desarrollador, componentes con variantes) y deja fuera lo esencial de Visio: **formas paramétricas con fórmulas**. Sin celdas, un VSDX no se abre bien | Crítica |
| C1-2 | "Galerías inspiradas en Visio" es exactamente lo que la regla de assets prohíbe | Crítica |
| C1-3 | `.vsd` binario sin especificación pública: viola la sala limpia si se hace a partir de librerías de terceros (libvisio es MPL) o de desensamblar | Alta |
| C1-4 | Miro y Lucidchart sin tiempo real no son lo que el usuario pide; dejarlo "para después" sin diseñarlo obliga a reescribir el modelo | Alta |
| C1-5 | Mermaid pegado como SVG no es editable: no supera a nadie | Alta |
| C1-6 | El asistente portado tal cual repetirá lo visto en FigCraft: maquetación rota y millones de tokens. En diagramas, la IA no debe colocar coordenadas | Crítica |
| C1-7 | Conectores como "un nodo más": sin pegado dinámico, enrutamiento con obstáculos ni saltos de línea, no es Visio | Alta |
| C1-8 | Sin métricas de "superar" ni de calidad del diseño automático | Alta |
| C1-9 | 600 h para tres productos es irreal | Alta |
| C1-10 | "VisioCraft" usa una marca registrada | Media |
| C1-11 | Si se copia FigCraft, ¿por qué no extraer lo común? Tres copias del render y del texto | Media |

### A.3 Respuesta del Arquitecto (cambios para v2)

- C1-1 → ADR-1 (`cells`) y modelo de formas por secciones (§3.4); solo se reutilizan los bloques
  genéricos de FigCraft (ADR-4), no su modelo de documento.
- C1-2 → §2.2 y §3.5: galerías propias desde la notación estándar, con revisión de assets.
- C1-3 → `.vsd` fuera del MVP; D-1.
- C1-4 → ADR-3: operaciones colaborativas desde F2; red en F9.
- C1-5 → diagramas como código **de ida y vuelta** (`formats` + `graph`), §5.1.
- C1-6 → ADR-6 y §4.2: grafo + diseño automático, herramientas compactas, vista previa, banco
  estructural.
- C1-7 → `autolayout` con enrutamiento y saltos; conectores como formas 1-D con celdas de pegado.
- C1-8 → §1.2 y banco de grafos (§7).
- C1-9 → fases con rangos; beta ≈ 900–1 350 h, explicitando el supuesto de reutilización.
- C1-10 → D-4.
- C1-11 → ADR-4 + D-2 (extraer a `craft-libs`).

---

## Anexo B — Ronda 2

### B.1 Críticas del Crítico adversarial sobre v2

| # | Crítica | Severidad |
|---|---|---|
| C2-1 | Celdas para todo: 100 000 formas × ~200 celdas = 20 M celdas; memoria y tiempo de recálculo inaceptables | Alta |
| C2-2 | El grafo "derivado" se reconstruye en cada cambio: coste en lienzos grandes | Media |
| C2-3 | Colaboración + fórmulas: si dos usuarios cambian celdas que se referencian, ¿los resultados divergen entre clientes? | Alta |
| C2-4 | Imágenes para modelos con visión: tokens caros y riesgo de privacidad | Media |
| C2-5 | VSDX "conservar lo desconocido": al editar una forma cuyas celdas desconocidas dependen de las conocidas, el archivo queda incoherente | Media |
| C2-6 | Extraer a `craft-libs` frena a FigCraft (cada cambio de render afecta a tres apps) | Media |
| C2-7 | Pizarra (F6) antes que datos (F7) e IA (F8): ¿coincide con lo que más se usa? | Baja |

### B.2 Respuesta del Arquitecto

- C2-1 → celdas **dispersas** (solo diferencias respecto del maestro/estilo/tema); las celdas
  heredadas se leen por referencia; los objetos de pizarra usan un perfil mínimo de celdas
  (posición, tamaño, color, texto); fórmulas compiladas; presupuesto en `bench` (100 k notas
  < 300 MB, recálculo de un cambio < 1 ms).
- C2-2 → el grafo se actualiza **por operaciones** (solo nodos/aristas tocados); prueba de
  propiedad: incremental == reconstrucción completa.
- C2-3 → las operaciones transportan **valores de entrada** (fórmulas y constantes), nunca
  resultados; cada cliente recalcula de forma determinista (mismo motor, sin flotantes no
  deterministas en el orden de evaluación), así que todos convergen; prueba con dos clientes
  simulados y operaciones aleatorias.
- C2-4 → `view_region` está apagada por defecto, con imagen reducida (≤ 768 px), aviso de coste y
  nunca con modelos que no declaran visión; con modelos locales no sale nada del equipo.
- C2-5 → una forma con celdas desconocidas queda **bloqueada para edición de geometría** (se
  avisa) salvo que el usuario acepte "convertir a forma de VisioCraft", que materializa los
  valores; el resto del archivo no se toca.
- C2-6 → `craft-libs` con versiones fijadas por commit (como `craft-docpath`): cada app actualiza
  cuando quiere; las pruebas de cada app protegen su uso.
- C2-7 → se mantiene el orden por dependencias técnicas (la pizarra usa el lienzo de F3 y no
  depende de VSDX); las encuestas de uso entran en `docs/gaps.md` y pueden reordenar F6/F7 sin
  cambiar la arquitectura.

### B.3 Veredicto final del Crítico

**Aprobado con condiciones.** La v2 corrige los riesgos críticos de la v1 (formas sin fórmulas,
assets "inspirados", IA colocando coordenadas, colaboración sin diseñar) y hace medible el
objetivo. Condiciones antes de F1: (1) D-2 y D-4 resueltas, (2) arnés de `cells` con prueba de
propiedad incremental == completo y presupuesto de memoria, (3) 10 escenarios del corpus VSDX con
render de referencia propio. Riesgos residuales: la cobertura de fórmulas de maestros complejos
y la calidad del enrutamiento; ambos medidos desde el inicio y sin bloquear la beta.

---

## Fuentes

- Formato VSDX público: [Visio file format reference (Microsoft Learn)](https://learn.microsoft.com/en-us/office/client-developer/visio/visio-file-format-reference),
  [Library of Congress: VSDX format description](https://loc.gov/preservation/digital/formats/fdd/fdd000021.shtml).
- Visio en Microsoft 365 y su versión web: [Microsoft 365 now includes the core functionalities of Visio](https://m365admin.handsontek.net/?p=2576),
  [Microsoft adds free version of Visio to its Microsoft 365 offering (Techzine)](https://www.techzine.eu/news/workplace/61179/microsoft-adds-free-version-of-visio-to-its-ms-365-offering/),
  [Visio pricing change, February 2026](https://costbench.com/changelog/visio-plan-added-2026-02/).
- Miro y Lucidchart (funciones y IA): [Miro vs Lucidchart (Miro)](https://miro.com/compare/miro-vs-lucidchart/diagramming),
  [Lucidchart vs Miro (Lucid)](https://www.lucidchart.com/pages/lucidchart-vs-miro),
  [Lucidchart vs Miro 2026 (CPO Club)](https://cpoclub.com/es/tools/lucidchart-vs-miro-3/),
  [Lucidchart alternatives 2026 (TechnologyAdvice)](https://technologyadvice.com/blog/information-technology/lucidchart-alternatives/).
- Lineamientos: `WordCraft/CLAUDE.md`, `WordCraft/AGENTS.md`, `WordCraft/docs/architecture.md`,
  `FigCraft/CLAUDE.md`, `FigCraft/docs/architecture.md`, `FigCraft/Plan.md`,
  `FigCraft/docs/assistant.md`, `WordCraft/docs/assistant.md`; plan hermano
  `ProjectCraft/plan.md`.
