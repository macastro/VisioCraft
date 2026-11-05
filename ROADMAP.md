# VisioCraft — hoja de ruta y registro de progreso

Estado: 2026-11-05 · plan: [`plan.md`](plan.md) · decisiones: [`docs/decisions.md`](docs/decisions.md)

## Fases

| Fase | Estado |
|---|---|
| F0 — Arranque | ✅ workspace, reglas, `xtask` (ci, layers, assets, wasm, parity, bench, vsdx-corpus, visual-diff, ai-eval), docs, decisiones |
| F1 — Cimientos | ✅ `geom`/`color` (FigCraft), `units`, `doc`, `text`, `cells` (incremental == completo) |
| F2 — Motor y automatización | ✅ `engine` (Session, 88 comandos tipados con JSON Schema, deshacer por operaciones inversas, guardia, barrido hostil), `collab` (operaciones, servidor/cliente con convergencia probada), `graph` (derivado + validación), `autolayout`, `.vcraft`, CLI, MCP |
| F3 — UI de diagramas | ⏳ |
| F4 — Inteligencia de diagramas | ⏳ |
| F5 — Interoperabilidad | ⏳ |
| F6 — Pizarra | ⏳ |
| F7 — Datos | ⏳ |
| F8 — Asistente | ⏳ |
| F9 — Colaboración en vivo | ⏳ |
| F10 — Visio avanzado | ⏳ |
| F11 — Distribución | ⏳ |

## Registro de progreso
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
