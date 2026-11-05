# Atribución de assets

Cada archivo de asset del repositorio (imagen, fuente, galería de formas, plantilla, sonido) tiene
aquí una fila. `cargo xtask assets` falla si falta alguna.

Estado actual: **ningún archivo de asset binario**. Todos los iconos de la interfaz y todas las
formas de las galerías se dibujan en código propio a partir de la especificación de cada notación
(`crates/ui-egui/src/icons.rs`, `crates/doc/src/stencils/`). Las plantillas de pizarra son datos
propios en código (`crates/engine/src/templates.rs`).

| Archivo | Autor | Fuente | Licencia |
|---|---|---|---|
