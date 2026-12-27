# Asistente IA BYOK

Estado: 2026-12-26 · código: `crates/ai`, `crates/engine/src/cmd/ai.rs`, `crates/ui-egui/src/assistant.rs`

## Qué es
Un agente que usa herramientas sobre el dibujo, con **tu propia clave** de uno de 13 proveedores
(Alibaba Token Plan, Xiaomi Token Plan, Kimi, MiniMax, GLM, OpenAI, Anthropic, Gemini,
OpenRouter, DeepSeek, Ollama, LM Studio, personalizado) en tres formatos (Chat Completions,
Responses, Anthropic Messages). Con modelos locales nada sale del equipo. Sin telemetría.

## Piensa en grafos (ADR-6)
La herramienta principal es `propose_graph`: el modelo describe nodos (con su tipo: proceso,
decisión, inicio/fin, datos, clase, tabla, estado, tema…), aristas (con etiquetas) y grupos; el
motor elige los maestros, **diseña** y **enruta**. También `import_as_code` (Mermaid, PlantUML, DOT)
y `propose_changes` con comandos tipados (los errores nombran el campo inventado). Lectura
compacta: `diagram_summary`, `graph_view`, `query_shapes` (paginado), `get_shape`, `validate`;
`view_region` envía una imagen ≤ 768 px solo si se activa y el modelo tiene visión. Los resultados
de herramientas se recortan a 6 000 caracteres.

## En la ventana
Chat lateral: Intro envía y Mayús+Intro cambia de línea; Detener corta al momento. La conversación
continúa entre preguntas (los resultados viejos de herramientas se acortan y el dibujo se describe de
nuevo), y cada pregunta tiene su propio límite de pasos y tokens. Los ajustes (proveedor, modelo,
dirección, modo, límites) se guardan en `prefs.json`; la clave, aparte, en `ai-keys.json`, ambos en
la carpeta de perfil (`%APPDATA%\VisioCraft`, `~/.config/visiocraft` o `VISIOCRAFT_PROFILE_DIR`).

## Modos
| Modo | Puede |
|---|---|
| Preguntar | solo leer |
| Comentar | leer y comentar |
| Proponer (por defecto) | los cambios van a una **rama**: el lienzo muestra contornos (verde nuevo, rojo eliminado, naranja cambiado) y el usuario **Aplica** (un paso de deshacer) o **Descarta** |
| Editar | aplica directamente; todo el turno es **un** paso de deshacer |

Comandos vetados para el asistente: archivo, imprimir, complementos, preferencias, deshacer,
sesiones en vivo y aplicar/descartar propuestas. La página y la selección del usuario se
restauran al terminar.

## Robustez
- 429: espera según `Retry-After` (hasta 3 veces); si persiste, el turno queda **reanudable**
  («Continuar»).
- Límite de pasos y presupuesto de tokens: al agotarse, un turno final **sin herramientas** resume.
- Contador de tokens y coste; botón Detener; *streaming* (SSE) en los tres formatos; llamadas a
  herramientas escritas como texto para modelos locales.
- Las claves se guardan en `~/.config/visiocraft/ai-keys.json` (0600) o se leen de
  `VISIOCRAFT_AI_KEY_<ID>`; se muestran enmascaradas; nunca van en el cuerpo de la petición, en los
  dibujos ni por el canal de control (que rechaza parámetros con «key»).

## CLI
```
visiocraft-cli ai providers
visiocraft-cli ai key openai sk-…
visiocraft-cli ai models openai
visiocraft-cli ai run --provider openai --model gpt-5-mini --mode edit "Flujograma de compras" --save compras.vcraft
visiocraft-cli ai eval --provider … --model …     # 40 tareas con verificadores estructurales
```

## Banco `ai-eval`
40 tareas (flujogramas, BPMN, clases, ER desde texto y SQL, organigrama desde CSV, estados,
secuencia, mapa mental, agrupar notas, resumir, corregir diagramas inválidos, conectores sueltos,
renombrar, colorear, insertar/eliminar pasos, comentar, explicar, traducir, rediseñar, vincular
datos y formato condicional, carriles, red, escala de tiempo, notas de reunión, etiquetar ramas,
importar Mermaid/PlantUML, exportar código, kanban, contenedores, conectores curvos, pizarra a
diagrama). Cada una se verifica sobre el **grafo resultante** (conteos, roles, ramas etiquetadas,
pertenencia, validación). Las pruebas comprueban que los verificadores distinguen lo correcto de
lo incorrecto con respuestas guionizadas. **Las metas de §1.2 (≥ 85 % nube, ≥ 60 % local) no se
han medido todavía**: requieren claves o un modelo local en la máquina de evaluación.
