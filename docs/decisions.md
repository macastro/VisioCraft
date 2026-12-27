# Decisiones del dueño (plan §9) — resolución provisional

Estado: 2026-11-05. Las decisiones D-1…D-6 son del dueño; para no bloquear la ejecución del plan se
tomaron las **recomendaciones del propio plan** como valor por defecto. Cualquiera puede revertirse.

| Id | Decisión tomada | Motivo | Cómo revertir |
|---|---|---|---|
| D-1 `.vsd`/`.vss` binarios | **Fuera del MVP**. Los lectores rechazan `.vsd` con un mensaje que pide convertir a VSDX | Sin especificación pública (sala limpia) | — |
| D-2 Reutilización | **(b) copiar con origen anotado** (`ORIGIN.md`): `geom` y `color` de FigCraft; la cinta de WordCraft. El resto (`render`, `text`, `pathops`, `collab`) se escribió para VisioCraft porque los de FigCraft dependen de `figcraft-doc` | `storytold/craft-libs` no es accesible desde el entorno de desarrollo | Extraer a `craft-libs` y cambiar los `path` por `git` + `rev` |
| D-3 Oráculos | **Sin Visio, Miro ni Lucidchart en la máquina**: la fidelidad VSDX se limita a lo documentado en [MS-VSDX]; el corpus es sintético (`crates/formats/src/corpus.rs`) y se verifica por ida y vuelta | No hay licencia disponible | Añadir escenarios observados en `plan/visio/` |
| D-4 Nombre | **"VisioCraft" solo como nombre interno**. Antes de publicar debe elegirse otro (propuesta: *DiagramCraft*). Extensión `.vcraft` | "Visio" es marca registrada de Microsoft | Renombrar paquetes `visiocraft-*` |
| D-5 Iconos de nube | **Solo importación por el usuario** (SVG a galería) | Licencias de iconos de AWS/Azure/GCP | — |
| D-6 Publicación | **Nada publicado**: firma autofirmada en Windows para pruebas (`VISIOCRAFT_SIGN_WINDOWS`), sin servidor público; `visiocraft-server` es autoalojable | Es decisión del dueño | — |
