;; Minimal VisioCraft plugin (WebAssembly text): logs a line and asks for one shape.
;; Build: wat2wasm hello.wat  (or any WAT compiler), then plugin.install.
(module
(import "env" "log" (func $log (param i32 i32)))
(memory (export "memory") 1)
(global $top (mut i32) (i32.const 4096))
(data (i32.const 16) "{\"commands\":[{\"id\":\"shape.add\",\"params\":{\"master\":\"flow.process\",\"text\":\"Desde plugin\"}}],\"message\":\"listo\"}")
(data (i32.const 1024) "hola desde el plugin")
(func (export "alloc") (param $n i32) (result i32)
  (local $p i32)
  (local.set $p (global.get $top))
  (global.set $top (i32.add (global.get $top) (local.get $n)))
  (local.get $p))
(func (export "run") (param $p i32) (param $n i32) (result i64)
  (call $log (i32.const 1024) (i32.const 20))
  (i64.or (i64.shl (i64.const 16) (i64.const 32)) (i64.const 108))))
