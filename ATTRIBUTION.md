# Atribución de assets

Cada archivo de asset del repositorio (imagen, fuente, galería de formas, plantilla, sonido) tiene
aquí una fila. `cargo xtask assets` falla si falta alguna.

Estado actual: las únicas imágenes son las del README (capturas propias y el icono). Todos los iconos de la interfaz y todas las
formas de las galerías se dibujan en código propio a partir de la especificación de cada notación
(`crates/ui-egui/src/icons.rs`, `crates/doc/src/stencils/`). Las plantillas de pizarra son datos
propios en código (`crates/engine/src/templates.rs`).

| Archivo | Autor | Fuente | Licencia |
|---|---|---|---|
| `docs/images/hero-en.png` | VisioCraft | Captura de la propia aplicación con un dibujo de ejemplo propio (`ui.screenshot`) | MIT OR Apache-2.0 |
| `docs/images/hero-es.png` | VisioCraft | Captura de la propia aplicación con un dibujo de ejemplo propio (`ui.screenshot`) | MIT OR Apache-2.0 |
| `docs/images/board.png` | VisioCraft | Captura de la propia aplicación con un dibujo de ejemplo propio (`ui.screenshot`) | MIT OR Apache-2.0 |
| `docs/images/mindmap.png` | VisioCraft | Captura de la propia aplicación con un dibujo de ejemplo propio (`ui.screenshot`) | MIT OR Apache-2.0 |
| `docs/images/code.png` | VisioCraft | Captura de la propia aplicación con un dibujo de ejemplo propio (`ui.screenshot`) | MIT OR Apache-2.0 |
| `docs/images/bpmn.png` | VisioCraft | Captura de la propia aplicación con un dibujo de ejemplo propio (`ui.screenshot`) | MIT OR Apache-2.0 |
| `docs/images/dark.png` | VisioCraft | Captura de la propia aplicación con un dibujo de ejemplo propio (`ui.screenshot`) | MIT OR Apache-2.0 |
| `docs/images/icon.png` | VisioCraft | Dibujado en código (`visiocraft-cli icon`) | MIT OR Apache-2.0 |
