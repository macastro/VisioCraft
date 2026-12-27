# Distribución (F11)

Todo sale de `cargo xtask dist <linux|windows|macos|web>` a `target/dist/`. El icono se dibuja en
código (`visiocraft_export::app_icon_*`, `visiocraft-cli icon out.png|.ico|.icns`): las únicas imágenes del
repositorio son las del README.

| Plataforma | Paquetes | Asociaciones | Probado |
|---|---|---|---|
| Linux | `.deb` (`/usr/bin`, entrada de escritorio, tipo MIME, iconos hicolor, licencias) y `.tar.gz` portable | `.vcraft` (`application/x-visiocraft`, propio) y `.vsdx`, `.vdx`, `.drawio` en *Abrir con* | `cargo xtask dist-test linux`: instala el `.deb` en el contenedor, ejecuta los tres binarios, convierte Mermaid → VSDX con la CLI instalada, comprueba MIME/escritorio/iconos, desinstala y prueba el portable. En el flujo `release`, además dentro de un `debian:stable-slim` limpio con `desktop-file-validate`. |
| Windows | `.msi` (WiX v4+, `packaging/windows/visiocraft.wxs`) y `.zip` portable | `.vcraft` por defecto (`VisioCraft.Drawing`); `.vsdx`/`.vdx` en `OpenWithProgids` (nunca quita la asociación de Visio) | Flujo `release` en `windows-latest`: instalación silenciosa, registro, desinstalación. **No probado en este entorno** (sin Windows). |
| macOS | `VisioCraft.app` (Info.plist con tipos exportados/importados, `.icns`) y `.dmg` | `org.visiocraft.drawing` (`.vcraft`, propietario) y `com.microsoft.visio.vsdx` (alternativo) | Flujo `release` en `macos-latest`: montar, ejecutar, `plutil -lint`. **No probado en este entorno.** |
| Web | `target/dist/web` (`wasm-bindgen --target web`, `index.html`, `favicon.png`) | — | Construido en este entorno; se sirve como archivos estáticos. |

## Abrir archivos
`visiocraft ruta` abre el archivo (lo usan las asociaciones de Linux y Windows). Soltar un archivo en
la ventana lo abre (dibujos), lo inserta (PNG, CSV/XLSX) o instala un complemento (`.wasm`).
En macOS, Finder entrega los documentos con un evento de Apple que `winit` aún no expone: abrir desde
Finder lanza la app pero no carga el documento; arrastrarlo a la ventana sí. Está en `docs/gaps.md`.

## Firma (D-6)
No se publica nada todavía, así que no hay certificados. Los pasos existen y se activan solos:
`VISIOCRAFT_SIGN_WINDOWS` (argumentos de `signtool sign`) y `VISIOCRAFT_SIGN_MACOS` (identidad de
`codesign`). Sin ellas, los paquetes salen sin firmar (SmartScreen y Gatekeeper avisarán).
