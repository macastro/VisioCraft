# Brechas conocidas (priorizadas)

Lo que falta o es parcial, con lo que haría falta para cerrarlo. El catálogo de paridad
(`docs/parity-checklist.md`, 210/210) mide **nuestro** catálogo de las funciones más usadas de Visio,
Miro y Lucidchart; no es la lista completa de esos productos.

## Alta
1. **Instalador de macOS sin probar y el de Windows sin instalar.** El `.msi` y el `.zip` se construyen y firman en
   Windows con un certificado autofirmado, y lo extraído del `.msi` funciona; falta instalarlo y desinstalarlo en un
   equipo limpio, y un certificado de una entidad reconocida para que Windows no avise. El `.app`/`.dmg` solo se
   construye en el flujo `release`.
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
5. **Efectos de forma:** con perspectiva, el texto se inclina pero no converge; DXF exporta solo el contorno;
   los degradados con más de dos paradas se dibujan y se conservan, pero el panel edita la primera y la última.
6. **CAD solo en DXF.** Insertar › Dibujo de CAD lee líneas, polilíneas, arcos, círculos, elipses, splines,
   bloques y textos; faltan DWG, sombreados y cotas del original.
7. **Ortografía:** no se distribuye diccionario; se usan los del sistema (`/usr/share/dict`,
   hunspell, `VISIOCRAFT_DICT`) con flexiones simples, y los `.dic` que se
   añadan en Opciones › Revisión.
8. **Texto enriquecido:** varias secciones `Character`/`Paragraph` de un VSDX se conservan y se
   escriben de vuelta, pero se dibujan con el formato de la primera.
9. **Accesibilidad:** AccessKit en escritorio; el lienzo anuncia la selección y Tab recorre las
   formas en orden de lectura, pero las formas no son nodos propios del árbol de accesibilidad.
10. **Web:** soltar archivos en la ventana no está disponible (lectura asíncrona del navegador);
    se abre desde Archivo.

11. **Interfaz:** solo en español e inglés; los grupos propios de la cinta se ocultan y renombran, pero no se
    reordenan; en la web no hay recuperación tras un cierre inesperado; los paneles de datos y código aún tienen textos solo
    en español. El texto no tiene interlineado propio y su editor no admite trozos con distinto
    formato (un título en negrita y un subtítulo gris son dos formas). El codo de un conector no se
    puede arrastrar: lo decide el enrutador.

## Baja
12. **VSD binario** (D-1: fuera de alcance).
13. **Complementos:** API solo JSON (+ `log`); sin interfaz para parámetros ni permisos por
    complemento.
14. **Acciones de Visio que no son `SETF`** (`GOTOPAGE`, `RUNADDON`…) se conservan pero no se
    ejecutan.
- **Escritura a mano:** solo mayúsculas y cifras sueltas; sin minúsculas, tildes ni letra ligada.
- **Sinónimos:** lista propia corta en español e inglés.
- **Macros:** repiten comandos con sus parámetros; sin condiciones ni bucles.
