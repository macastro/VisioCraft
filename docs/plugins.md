# Complementos WASM

Los complementos de VisioCraft son módulos WebAssembly que se ejecutan en un *sandbox*
(`crates/plugin`, intérprete `wasmi`, Rust puro): sin archivos, sin red, sin reloj. Reciben JSON y
responden JSON, normalmente una lista de comandos que el motor ejecuta como **un solo paso de
deshacer**.

## Límites
- Combustible: 200 M instrucciones por ejecución (`OutOfFuel` si se agota).
- Memoria lineal: 64 MiB; módulo: 16 MiB; respuesta: 8 MiB; 10 000 comandos por respuesta.
- Comandos prohibidos: `file.*`, `plugin.*`, `collab.*`, `history.*`, `ai.*`, `prefs.*`,
  `shape.runAction`.

## ABI
| Export | Firma | Uso |
|---|---|---|
| `memory` | memoria | la del módulo |
| `alloc` | `(len: i32) -> i32` | el anfitrión pide espacio para la entrada |
| `run` | `(ptr: i32, len: i32) -> i64` | entrada en `ptr`; devuelve `ptr << 32 \| len` de la respuesta UTF-8 |

Import opcional: `env.log(ptr: i32, len: i32)` escribe una línea en el registro del complemento.

Entrada:
```json
{"params": {}, "page": {"id": 1, "name": "Página-1", "width": 8.5, "height": 11, "scale": 1},
 "selection": [3], "shapes": [{"id": 3, "master": "flow.process", "kind": "shape", "text": "Recibir",
 "x": 4, "y": 6.3, "width": 1, "height": 0.75, "from": null, "to": null, "data": {"Estado": "Hecho"}}]}
```
Respuesta:
```json
{"commands": [{"id": "shape.setText", "params": {"id": 3, "text": "1. Recibir"}}],
 "message": "1 paso numerado", "result": null}
```

## Comandos
`plugin.install {name, path | base64, persist}` (se guarda en la carpeta del usuario:
`VISIOCRAFT_PLUGINS`, `~/.config/visiocraft/plugins`, `%APPDATA%\VisioCraft\plugins` o
`~/Library/Application Support/VisioCraft/plugins`), `plugin.list`, `plugin.run {name, params}`,
`plugin.remove {name}`. En la cinta: Programador → Complementos.

## Ejemplos
- `examples/plugins/hello.wat`: el mínimo en texto WebAssembly (lo usan las pruebas).
- `examples/plugins/numbering/`: en Rust; numera los pasos de un flujograma en orden de lectura.
  ```bash
  cargo build --release --target wasm32-unknown-unknown --manifest-path examples/plugins/numbering/Cargo.toml
  ```
  Los complementos necesitan `unsafe` para el ABI; por eso viven fuera del *workspace* (que lo
  prohíbe).
