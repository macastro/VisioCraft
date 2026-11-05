# Arquitectura de VisioCraft

Estado: 2026-11-05 · ver `plan.md` §3 para el diseño completo y los ADR.

## Capas (verificadas por `cargo xtask layers`)

| Capa | Crate | Qué hace |
|---|---|---|
| L0 | `geom` (FigCraft) | Transformaciones afines, constructores de trazados (kurbo) |
| L0 | `color` (FigCraft) | Colores, pinturas, HSB/LCH, análisis CSS/hex |
| L0 | `units` | Unidades (pulg., mm, pt, grados), escala de dibujo, formato por idioma |
| L1 | `doc` | Documento → páginas → formas con **celdas dispersas**, maestros y galerías propias, conectores y pegado, capas, pizarra, datos, comentarios |
| L1 | `text` | Medición, maquetación y contornos de texto con una fuente abierta (Ubuntu) |
| L2 | `cells` | Gramática de fórmulas con unidades → bytecode; máquina de pila acotada; índice de dependencias; recálculo incremental |
| L2 | `graph` | Grafo semántico derivado (nodos, aristas, contenedores, carriles), tipos de diagrama, validación |
| L2 | `autolayout` | Diseño en capas, árbol, radial, fuerzas, mapa mental; enrutamiento ortogonal con obstáculos |
| L2 | `pathops` | Puntas de flecha, patrones de línea, saltos de línea |
| L2 | `collab` | Operaciones con identidad, orden del servidor, reconciliación |
| L2 | `plugin` | Sandbox de extensiones (fase avanzada) |
| L3 | `render` | Escena (lista de dibujo) única + rasterizado CPU (tiny-skia) con niveles de detalle |
| L3 | `formats` | `.vcraft`, VSDX, VDX, SVG, draw.io, Mermaid, PlantUML, DOT, CSV/XLSX, SQL DDL, DXF |
| L4 | `export` | SVG, PDF (con mosaico), PNG |
| L5 | `engine` | `Session`, registro de comandos tipados, deshacer, operaciones, catálogo de paridad, guardia |
| L6 | `mcp`, `ai`, `collab-net`, `ui-egui` | Servidor MCP, asistente BYOK, red de colaboración, interfaz egui con la cinta de WordCraft |

## Convenciones del modelo
- Unidades internas: **pulgadas** y **radianes**. El eje *y* crece **hacia arriba** (como la hoja de
  formas); `render` invierte el eje al pintar.
- Una forma guarda solo las celdas que difieren de su maestro/estilo/valores por defecto.
- Los resultados de las fórmulas viven en `Shape::computed` (no se guardan; se recalculan al abrir).
- Los conectores son formas 1-D cuya geometría se calcula al enrutar, en coordenadas de página.
