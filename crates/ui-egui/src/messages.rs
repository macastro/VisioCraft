//! Errors in the interface's language. Commands answer in English (the CLI, MCP, the assistant
//! and scripts read that text); the window translates them when it shows them. `{}` copies the
//! datum as it is and `{*}` translates it too. A test reads the engine's source and fails when
//! a message has no entry here.

const TABLE: &[(&str, &str)] = &[
    ("unknown command `{}`", "no existe el comando «{}»"),
    ("bad parameters: {*}", "{*}"),
    ("not available: {*}", "No disponible: {*}"),
    ("internal error (the document was restored): {}", "Error interno; el dibujo se restauró ({})"),
    ("{}: missing field `{}`", "{}: falta «{}»"),
    ("{}: unknown field `{}`, {}", "{}: no existe el parámetro «{}»"),
    ("{}: invalid type: {}", "{}: valor de tipo equivocado ({})"),
    ("no page", "No hay página."),
    ("no page {}", "No existe la página {}."),
    ("no shape", "No existe esa forma."),
    ("no such shape", "No existe esa forma."),
    ("no shape {}", "No existe la forma {}."),
    ("no shape {} on this page", "La forma {} no está en esta página."),
    ("no master `{}`", "No existe el maestro «{}»."),
    ("no master `{}`{}", "No existe el maestro «{}»{}"),
    ("the assistant may not run `{}`", "El asistente no puede ejecutar «{}»."),
    ("unknown theme; one of: {}", "No existe ese tema; los que hay: {}."),
    ("no comment {}", "No existe el comentario {}."),
    ("no data source `{}`", "No existe el origen de datos «{}»."),
    ("no column `{}`", "No existe la columna «{}»."),
    ("no layer {}", "No existe la capa {}."),
    ("no row {}", "No existe la fila {}."),
    ("no such row", "No existe esa fila."),
    ("no such section", "No existe esa sección."),
    ("Connector {} is not glued at both ends", "El conector {} no está pegado por los dos extremos"),
    ("“{}” is not connected", "«{}» no está conectada"),
    ("“{}” should have at least two outgoing branches", "«{}» debería tener al menos dos salidas"),
    ("{} branch(es) of “{}” have no label (Yes/No)", "«{1}» tiene {0} salidas sin etiqueta (Sí/No)"),
    ("“{}” has no outgoing flow", "De «{}» no sale ningún flujo"),
    (
        "Sequence flows cannot cross pools; use a message flow",
        "Un flujo de secuencia no puede pasar de un grupo (pool) a otro; use un flujo de mensaje",
    ),
    ("A start event cannot have incoming flows", "A un evento de inicio no pueden llegar flujos"),
    ("An end event cannot have outgoing flows", "De un evento de fin no pueden salir flujos"),
    ("The flow has no start", "El flujo no tiene inicio"),
    ("Message flows connect different pools", "Los flujos de mensaje unen grupos (pools) distintos"),
    ("Inheritance cycle", "La herencia da una vuelta completa"),
    ("Relationship “{}” must connect at least two entities", "La relación «{}» debe unir al menos dos entidades"),
    ("“{}” reports to more than one position", "«{}» depende de más de un puesto"),
    ("the plugin `{}` is turned off", "El complemento «{}» está deshabilitado en Archivo › Opciones › Complementos."),
    ("plugins are turned off in the options", "Los complementos están desactivados en Archivo › Opciones › Avanzadas."),
    ("no plugin `{}`", "No existe el complemento «{}»."),
    ("no plugin `{}` (plugin.list)", "No existe el complemento «{}»."),
    ("no collaborator called {}", "No hay nadie llamado {} en la sesión."),
    ("no action {} on shape {}", "La forma {1} no tiene la acción {0}."),
    ("no sticky notes", "No hay notas adhesivas."),
    ("no proposal", "No hay ninguna propuesta."),
    ("no proposal to apply", "No hay ninguna propuesta que aplicar."),
    ("no pages to print", "No hay páginas que imprimir."),
    ("the numbers must be finite", "Los números deben ser finitos."),
    ("shape: linear, radial or rectangular", "La forma del degradado es lineal, radial o rectangular."),
    ("a gradient needs two colours", "Un degradado necesita dos colores."),
    ("nothing to undo", "No hay nada que deshacer."),
    ("nothing to redo", "No hay nada que rehacer."),
    ("nothing to lay out", "No hay nada que ordenar."),
    ("nothing to delete", "No hay nada que eliminar."),
    ("select shapes first", "Seleccione antes una forma."),
    ("select a group", "Seleccione un grupo."),
    ("select a group and the shapes to add to it", "Seleccione un grupo y las formas que quiere agregarle."),
    ("select a shape inside a group", "Seleccione una forma que esté dentro de un grupo."),
    ("the group has no size", "El grupo no tiene tamaño."),
    ("what was copied has no text", "Lo que copió no tiene texto."),
    ("by must be space, start, center or end", "La distribución es space, start, center o end."),
    ("as must be shapes, unlinked, picture, text or format", "El pegado es shapes, unlinked, picture, text o format."),
    ("the outline needs three or more points", "El contorno necesita tres puntos o más."),
    ("oblique must be topLeft, topRight, bottomLeft or bottomRight", "El giro oblicuo es topLeft, topRight, bottomLeft o bottomRight."),
    ("how must be left, right, horizontal or vertical", "El giro del diagrama es left, right, horizontal o vertical."),
    ("kind must be outer, inner or floor", "La sombra es outer, inner o floor."),
    ("the picture could not be drawn", "No se pudo dibujar la imagen."),
    ("select a shape", "Seleccione una forma."),
    ("select a shape or give `id`", "Seleccione una forma."),
    ("give `id` or select a shape", "Seleccione una forma."),
    ("give `from` or select a shape", "Seleccione una forma."),
    ("select a topic", "Seleccione un tema."),
    ("select two or more shapes", "Seleccione dos o más formas."),
    ("select three or more shapes", "Seleccione tres o más formas."),
    ("select two or more sticky notes", "Seleccione dos o más notas adhesivas."),
    ("select the shapes of the subprocess", "Seleccione las formas del subproceso."),
    ("select the shape whose format to copy", "Seleccione la forma cuyo formato quiere copiar."),
    ("the clipboard is empty", "El portapapeles está vacío."),
    ("the page is empty", "La página está vacía."),
    ("the code has no nodes", "El código no tiene nodos."),
    ("the drawing changed since the proposal{}", "El dibujo cambió después de la propuesta; vuelva a pedirla."),
    ("the master has instances{}", "El maestro tiene formas en uso; elimínelas antes."),
    ("a drawing keeps at least one page", "Un dibujo tiene al menos una página."),
    ("add frames to present", "Agregue marcos (Pizarra › Marco) para presentar."),
    ("auto-connect starts from a shape, not a connector", "La conexión automática empieza en una forma, no en un conector."),
    ("this is not a master editing page", "Esta no es una página de edición de maestro."),
    ("voting is not open", "La votación no está abierta."),
    ("you have used your {} votes", "Ya usó sus {} votos."),
    ("can't vote on {}", "No se puede votar por {}."),
    ("your role can't restore versions", "Su rol no permite restaurar versiones."),
    ("only the owner can invite", "Solo quien es propietario puede invitar."),
    ("not in a live session{}", "No está en una sesión en vivo."),
    ("url must start with ws:// or wss://", "La dirección debe empezar por ws:// o wss://."),
    ("role: editor, commenter or viewer", "El rol es editor, comentarista o lector."),
    ("mode: ask, edit or agent", "El modo es ask, edit o agent."),
    ("{} is not a connector", "{} no es un conector."),
    ("{} is a connector", "{} es un conector."),
    ("{} is not a container", "{} no es un contenedor."),
    ("`{}` is not a connector master", "«{}» no es un maestro de conector."),
    ("`{}` is not a colour", "«{}» no es un color."),
    ("`{}` is not a valid row name", "«{}» no es un nombre de fila válido."),
    ("`{}` can't be an action", "«{}» no puede ser una acción."),
    ("page {} is not a background page", "La página {} no es de fondo."),
    ("can't glue to {}", "No se puede pegar a {}."),
    ("can't write .{} files", "No se pueden guardar archivos .{}."),
    ("plugins can't run `{}`", "Los complementos no pueden ejecutar «{}»."),
    ("actions can't run `{}`", "Las acciones no pueden ejecutar «{}»."),
    ("unknown section `{}`", "No existe la sección «{}»."),
    ("unknown row kind `{}`", "No existe el tipo de fila «{}»."),
    ("unknown operator `{}`", "No existe el operador «{}»."),
    ("unknown container kind `{}`", "No existe el tipo de contenedor «{}»."),
    ("unknown algorithm `{}`", "No existe el diseño «{}»."),
    ("unknown diagram type{}", "No existe ese tipo de diagrama{}"),
    ("unknown template", "No existe esa plantilla."),
    ("{} must be a finite number", "{} debe ser un número."),
    ("points must be finite", "Los puntos deben ser números."),
    ("dx and dy must be finite", "El desplazamiento debe ser un número."),
    ("degrees must be finite", "Los grados deben ser un número."),
    ("axis must be horizontal or vertical, not `{}`", "El eje es horizontal o vertical, no «{}»."),
    ("there is no ink shape open", "No hay ninguna forma de lápiz abierta."),
    ("there is no handwriting to convert", "No hay escritura a mano que convertir."),
    ("the CAD drawing has nothing that can be drawn", "El dibujo de CAD no tiene nada que se pueda dibujar."),
    ("the outline needs two or more different points", "El contorno necesita dos o más puntos distintos."),
    ("kind must be rectangle, ellipse, line, arc or freeform, not `{}`", "El contorno es rectángulo, elipse, línea, arco o forma libre, no «{}»."),
    ("a chart needs a column of names and one of numbers", "Un gráfico necesita una columna de nombres y otra de números."),
    ("kind must be column, bar, line or pie, not `{}`", "El gráfico es de columnas, barras, líneas o circular, no «{}»."),
    ("align must be left, center, right or justify, not `{}`", "La alineación es izquierda, centro, derecha o justificada, no «{}»."),
    ("this graphic needs a column of numbers", "Este gráfico necesita una columna de números."),
    ("there are no data graphics to explain", "No hay gráficos de datos que explicar."),
    ("choose a page that is not a background", "Elija una página que no sea de fondo."),
    ("no such rule", "No existe esa regla."),
    ("style must be text, bar, icon, color, combo or none, not `{}`", "El estilo es texto, barra, icono, color, combinado o ninguno, no «{}»."),
    ("there is no background `{}`", "No existe el fondo «{}»."),
    ("position must be inside, right, left, above or below, not `{}`", "La posición es dentro, derecha, izquierda, encima o debajo, no «{}»."),
    ("import data first", "Importe datos primero."),
    ("a workflow has from 1 to 5000 steps", "Un flujo de trabajo tiene entre 1 y 5000 pasos."),
    ("this is not a workflow: {}", "Esto no es un flujo de trabajo: {}"),
    ("this is not a workflow", "Esto no es un flujo de trabajo."),
    ("the text is too long", "El texto es demasiado largo."),
    ("mode must be sentence, lower, upper, title or toggle, not `{}`", "El modo es oración, minúsculas, mayúsculas, título o alternar, no «{}»."),
    ("there is no field `{}`", "No existe el campo «{}»."),
    ("align must be left, center or right, not `{}`", "La alineación es izquierda, centro o derecha, no «{}»."),
    ("valign must be top, middle or bottom, not `{}`", "La alineación vertical es arriba, medio o abajo, no «{}»."),
    ("how must be left, center, right, top, middle or bottom, not `{}`", "No se puede alinear por «{}»."),
    ("style must be orthogonal, straight or curved, not `{}`", "El estilo es ortogonal, recto o curvo, no «{}»."),
    ("end must be begin or end, not `{}`", "El extremo es inicial o final, no «{}»."),
    ("direction must be up, down, left or right, not `{}`", "La dirección es arriba, abajo, izquierda o derecha, no «{}»."),
    ("kind must be color, text, bar or icon", "El tipo es color, texto, barra o icono."),
    ("minutes must be between 0 and 600", "Los minutos van de 0 a 600."),
    ("page names are 1–200 characters", "El nombre de una página tiene de 1 a 200 caracteres."),
    ("tags are 1–40 characters", "Una etiqueta tiene de 1 a 40 caracteres."),
    ("comments are 1–10 000 characters", "Un comentario tiene de 1 a 10 000 caracteres."),
    ("plugin name: letters, digits, - and _", "El nombre de un complemento lleva letras, cifras, - y _."),
    ("only PNG pictures are supported", "Solo se admiten imágenes PNG."),
    ("pick a 2-D master", "Elija una forma que no sea un conector."),
    ("expected a number or a measurement", "Se esperaba un número o una medida."),
    ("size out of range", "El tamaño está fuera del rango permitido."),
    ("text too long", "El texto es demasiado largo."),
    ("too many fields", "Hay demasiados campos."),
    ("too many rows", "Hay demasiadas filas."),
    ("too many actions", "Hay demasiadas acciones."),
    ("too many geometry sections", "Hay demasiadas secciones de geometría."),
    ("picture too large", "La imagen es demasiado grande."),
    ("file too large", "El archivo es demasiado grande."),
    ("files are opened through the browser", "En la web, los archivos se abren desde el navegador."),
    ("files are saved through the browser", "En la web, los archivos se guardan desde el navegador."),
    ("could not render", "No se pudo dibujar la imagen."),
    ("a stroke needs two or more finite points", "Un trazo necesita dos o más puntos."),
    ("`find` is empty", "Escriba el texto que quiere buscar."),
    ("bad cell name", "El nombre de la celda no es válido."),
    ("bad cell name `{}`", "«{}» no es un nombre de celda válido."),
    ("bad layer name", "El nombre de la capa no es válido."),
    ("bad field name", "El nombre del campo no es válido."),
    ("bad name", "El nombre no es válido."),
    ("bad reaction", "Esa reacción no es válida."),
    ("bad page range `{}`", "«{}» no es un intervalo de páginas válido (por ejemplo, 1-3,5)."),
    ("formula: {}", "Fórmula: {}"),
    ("base64: {}", "Los datos no son base64 válido: {}"),
    ("Geometry1, Geometry2…", "La sección es Geometry1, Geometry2…"),
    ("give `path` (the drawing was never saved)", "El dibujo aún no se ha guardado: use Guardar como."),
    ("give {}", "Falta indicar {}."),
    ("1–500 changes", "Se admiten de 1 a 500 cambios."),
    ("1–2000 nodes, up to 5000 edges", "Se admiten de 1 a 2000 nodos y hasta 5000 conexiones."),
];

/// The data of `text` if it fits `pattern`.
fn matches<'a>(pattern: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let unified = pattern.replace("{*}", "{}");
    let mut parts = unified.split("{}");
    let mut rest = text.strip_prefix(parts.next()?)?;
    let parts: Vec<&str> = parts.collect();
    let mut out = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        let at = if last {
            if !rest.ends_with(p) {
                return None;
            }
            rest.len() - p.len()
        } else {
            rest.find(p)?
        };
        out.push(rest.get(..at)?);
        rest = rest.get(at + p.len()..)?;
    }
    rest.is_empty().then_some(out)
}

fn spanish(text: &str, depth: usize) -> Option<String> {
    // The most specific pattern wins: one that starts with fixed text, and the longest of them.
    let (pattern, es, data) = TABLE
        .iter()
        .filter_map(|(p, es)| matches(p, text).map(|d| (*p, *es, d)))
        .max_by_key(|(p, _, _)| (!p.starts_with('{'), p.replace("{*}", "").replace("{}", "").len()))?;
    let deep = pattern.contains("{*}") && depth < 4;
    let mut out = es.to_string();
    for (i, d) in data.iter().enumerate() {
        let shown = if deep { spanish(d, depth + 1).unwrap_or_else(|| d.to_string()) } else { d.to_string() };
        let slot = format!("{{{i}}}");
        if out.contains(&slot) {
            out = out.replacen(&slot, &shown, 1);
        } else if deep {
            out = out.replacen("{*}", &shown, 1);
        } else {
            out = out.replacen("{}", &shown, 1);
        }
    }
    Some(out)
}

/// A command's error as the person reads it.
pub fn shown(text: &str) -> String {
    if crate::i18n::language() == "en" {
        return text.to_string();
    }
    spanish(text, 0).unwrap_or_else(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_read_in_spanish() {
        let es = |t: &str| spanish(t, 0).unwrap_or_default();
        assert_eq!(es("bad parameters: no layer 4"), "No existe la capa 4.");
        assert_eq!(es("no action 2 on shape 7"), "La forma 7 no tiene la acción 2.");
        assert_eq!(es("not available: nothing to undo"), "No disponible: No hay nada que deshacer.");
        assert_eq!(es("bad parameters: connector.add: missing field `to`"), "connector.add: falta «to»");
        assert!(spanish("K:/x.vcraft: access denied", 0).is_none(), "a system error stays as it is");
    }

    fn sources(dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.to_string_lossy().contains("tests") {
                out.push(std::fs::read_to_string(&p).unwrap());
            }
        }
    }

    /// And what the check of the diagram says.
    #[test]
    fn every_rule_of_the_diagram_is_translated() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../graph/src/lib.rs")).unwrap();
        let mut seen = 0;
        for piece in src.split("Severity::").skip(1) {
            let Some(rest) = piece.strip_prefix("Warning,").or_else(|| piece.strip_prefix("Error,")) else { continue };
            let t = rest.trim_start();
            let Some(lit) = t.strip_prefix("format!(").unwrap_or(t).strip_prefix('"') else { continue };
            let text = lit.split('"').next().unwrap().replace("{unlabeled}", "2").replace("{d}", "7").replace("{}", "Paso");
            assert!(spanish(&text, 0).is_some(), "{text}");
            seen += 1;
        }
        assert!(seen >= 9, "{seen}");
    }

    /// Every message the engine's commands can fail with has its Spanish text.
    #[test]
    fn every_engine_error_is_translated() {
        let mut files = Vec::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/src"), &mut files);
        let (mut seen, mut missing) = (0, Vec::new());
        for src in &files {
            for ctor in ["fail(", "Params(", "Failed(", "Disabled("] {
                for piece in src.split(ctor).skip(1) {
                    let t = piece.trim_start();
                    let t = t.strip_prefix("format!(").unwrap_or(t).trim_start();
                    let Some(lit) = t.strip_prefix('"') else { continue };
                    let Some(end) = lit.char_indices().find(|(i, c)| *c == '"' && !lit[..*i].ends_with('\\')).map(|(i, _)| i) else { continue };
                    // Data become a sample word.
                    let (mut sample, mut depth) = (String::new(), 0);
                    for c in lit[..end].chars() {
                        match c {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                sample.push_str("dato");
                            }
                            _ if depth == 0 => sample.push(c),
                            _ => {}
                        }
                    }
                    // "path: cause" has no words of its own.
                    if sample.replace("dato", "").chars().filter(|c| c.is_alphabetic()).count() < 3 {
                        continue;
                    }
                    seen += 1;
                    if spanish(&sample, 0).is_none() {
                        missing.push(sample);
                    }
                }
            }
        }
        assert!(seen > 80, "only {seen} messages found: the scan is broken");
        assert!(missing.is_empty(), "without Spanish text:\n{}", missing.join("\n"));
    }
}
