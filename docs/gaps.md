# Brechas conocidas (priorizadas)

Lo que falta o es parcial, con lo que haría falta para cerrarlo. El catálogo de paridad
(`docs/parity-checklist.md`, 169/169) mide **nuestro** catálogo de las funciones más usadas de Visio,
Miro y Lucidchart; no es la lista completa de esos productos.

## Alta
1. **Instaladores de Windows y macOS sin probar aquí.** El `.msi` (WiX) y el `.app`/`.dmg` se
   construyen y prueban en el flujo `release` (`windows-latest`, `macos-latest`); en este entorno
   solo se probó Linux (`cargo xtask dist-test linux`). Primera ejecución del flujo: revisar.
2. **Métricas del asistente con modelos reales.** El banco `ai-eval` (40 tareas) corre con el
   transporte guionizado; falta medir con claves reales por proveedor (D-5/D-6: sin claves aquí).
3. **macOS: abrir desde Finder.** `winit` no entrega el evento de Apple «abrir documento»: la app se
   lanza pero no carga el archivo (arrastrarlo a la ventana sí funciona). Necesita soporte en
   `winit`/`eframe` o un *hook* de `NSApplicationDelegate`.

## Media
4. **Colaboración:** escrituras concurrentes a la misma celda: gana el orden del servidor (sin
   fusión de texto carácter a carácter); `page.add` concurrente puede chocar en id de página;
   carriles de ids para 120 colaboradores simultáneos; sin TLS propio (usar `wss://` tras un proxy
   inverso); tokens de invitación en claro en `--data`; la compilación web no tiene cliente en vivo.
5. **PDF con imágenes:** las imágenes incrustadas se dibujan como un recuadro gris en PDF (sí salen
   en SVG/PNG). Falta un `XObject` de imagen.
6. **DXF solo de exportación.** Importar DXF (entidades LINE/LWPOLYLINE/ARC/TEXT) queda pendiente.
7. **Ortografía:** no se distribuye diccionario; se usan los del sistema (`/usr/share/dict`,
   hunspell, `VISIOCRAFT_DICT`) con flexiones simples; sin sugerencias.
8. **Texto enriquecido:** varias secciones `Character`/`Paragraph` de un VSDX se conservan y se
   escriben de vuelta, pero se dibujan con el formato de la primera.
9. **Accesibilidad:** AccessKit en escritorio; el lienzo anuncia la selección y Tab recorre las
   formas en orden de lectura, pero las formas no son nodos propios del árbol de accesibilidad.
10. **Web:** soltar archivos en la ventana no está disponible (lectura asíncrona del navegador);
    se abre desde Archivo.

## Baja
11. **VSD binario** (D-1: fuera de alcance).
12. **Complementos:** API solo JSON (+ `log`); sin interfaz para parámetros ni permisos por
    complemento.
13. **Acciones de Visio que no son `SETF`** (`GOTOPAGE`, `RUNADDON`…) se conservan pero no se
    ejecutan.
