# VisioCraft — hoja de ruta y registro de progreso

Estado: 2026-11-05 · plan: [`plan.md`](plan.md) · decisiones: [`docs/decisions.md`](docs/decisions.md)

## Fases

| Fase | Estado |
|---|---|
| F0 — Arranque | ✅ workspace, reglas, `xtask` (ci, layers, assets, wasm, parity, bench, vsdx-corpus, visual-diff, ai-eval), docs, decisiones |
| F1 — Cimientos | ✅ `geom`/`color` (FigCraft), `units`, `doc`, `text`, `cells` (incremental == completo) |
| F2 — Motor y automatización | ⏳ |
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
