//! What every control does, in one sentence, for the hover cards. Keys: `command:variant` (the
//! variant is the control's first text parameter), then `command`; menus use `menu:Label`.
//! A test fails when a ribbon control has no entry.

use serde_json::Value;

use crate::i18n::l;

const TIPS: &[(&str, &str, &str)] = &[
    // Home
    ("menu:Paste", "Paste what you copied, or duplicate the selection.", "Pega lo que copió o duplica la selección."),
    ("edit.paste", "Adds the copied shapes to the page, with their connections.", "Agrega a la página las formas copiadas, con sus conexiones."),
    ("edit.cut", "Removes the selection and keeps it to paste elsewhere.", "Quita la selección y la guarda para pegarla en otro lugar."),
    ("edit.copy", "Copies the selection to paste it on this or another page.", "Copia la selección para pegarla en esta u otra página."),
    ("shape.delete", "Removes the selected shapes from the page.", "Quita de la página las formas seleccionadas."),
    ("edit.undo", "Takes back the last change.", "Revierte el último cambio."),
    ("edit.redo", "Repeats the change you took back.", "Repite el cambio que revirtió."),
    (
        "format.painter",
        "Copies the look of the selected shape; select others and click again to apply it.",
        "Copia el aspecto de la forma seleccionada; seleccione otras y vuelva a pulsar para aplicarlo.",
    ),
    ("ui.tool:pointer", "Select, move, resize and rotate shapes.", "Selecciona, mueve, cambia de tamaño y gira formas."),
    (
        "ui.tool:connector",
        "Drag from one shape to another to join them; the line follows them when they move. Ctrl+click on an edge adds a connection point.",
        "Arrastre de una forma a otra para unirlas; la línea las sigue cuando se mueven. Ctrl+clic en un borde añade un punto de conexión.",
    ),
    ("ui.tool:text", "Click on the page and type.", "Haga clic en la página y escriba."),
    ("ui.tool:pen", "Draw freehand with the mouse or a pen.", "Dibuja a mano alzada con el ratón o un lápiz."),
    ("ui.tool:highlighter", "Draw wide translucent strokes to highlight.", "Dibuja trazos anchos y translúcidos para resaltar."),
    ("ui.tool:eraser", "Drag over pen strokes to erase them.", "Arrastre sobre los trazos para borrarlos."),
    (
        "ui.tool:sticky",
        "Click on the page to leave a sticky note of the chosen colour.",
        "Haga clic en la página para dejar una nota del color elegido.",
    ),
    (
        "ui.tool:frame",
        "Drag an area: a frame groups its contents and is a slide when presenting.",
        "Arrastre un área: un marco agrupa su contenido y es una diapositiva al presentar.",
    ),
    (
        "view.connectionPoints",
        "Shows the points of each shape where connectors attach.",
        "Muestra los puntos de cada forma donde se pegan los conectores.",
    ),
    ("menu:Size:format.font", "The size of the text of the selected shapes.", "El tamaño del texto de las formas seleccionadas."),
    ("ui.fontStep:2", "Makes the text of the selection two points larger.", "Agranda dos puntos el texto de la selección."),
    ("ui.fontStep:-2", "Makes the text of the selection two points smaller.", "Reduce dos puntos el texto de la selección."),
    ("ui.fontToggle:bold", "Puts the text of the selection in bold, or takes it off.", "Pone en negrita el texto de la selección, o la quita."),
    (
        "ui.fontToggle:italic",
        "Puts the text of the selection in italics, or takes them off.",
        "Pone en cursiva el texto de la selección, o la quita.",
    ),
    (
        "ui.fontToggle:underline",
        "Underlines the text of the selection, or stops doing so.",
        "Subraya el texto de la selección, o quita el subrayado.",
    ),
    ("format.font:left", "Aligns the text to the left of its shape.", "Alinea el texto a la izquierda de su forma."),
    ("format.font:center", "Centres the text in its shape.", "Centra el texto en su forma."),
    ("format.font:right", "Aligns the text to the right of its shape.", "Alinea el texto a la derecha de su forma."),
    ("format.font:top", "Puts the text at the top of its shape.", "Coloca el texto en la parte superior de su forma."),
    ("format.font:bottom", "Puts the text at the bottom of its shape.", "Coloca el texto en la parte inferior de su forma."),
    ("format.font", "The colour of the text; the arrow opens the palette.", "El color del texto; la flecha abre la paleta."),
    (
        "format.shadow",
        "Adds a soft shadow under the selected shapes, or removes it.",
        "Agrega una sombra suave bajo las formas seleccionadas, o la quita.",
    ),
    (
        "menu:Quick Styles",
        "Fill, line and text ready to use, in the colours of the theme and its variants.",
        "Relleno, línea y texto ya combinados, con los colores del tema y de sus variantes.",
    ),
    (
        "format.fill",
        "The colour inside the selected shapes; the arrow opens the palette.",
        "El color interior de las formas seleccionadas; la flecha abre la paleta.",
    ),
    ("format.line", "The colour, thickness and dashes of outlines and connectors.", "El color, el grosor y el trazo de contornos y conectores."),
    (
        "menu:Arrows",
        "The arrowheads at each end of the selected connectors.",
        "Las puntas de flecha de cada extremo de los conectores seleccionados.",
    ),
    (
        "menu:Align",
        "Lines up the shapes by an edge or their centres, or by itself.",
        "Alinea las formas por un borde o por sus centros, o de forma automática.",
    ),
    (
        "menu:Position",
        "Spaces the shapes evenly, keeps them off the page breaks, or turns them or the whole diagram.",
        "Reparte el espacio entre las formas, las aparta de los saltos de página o gira las formas o todo el diagrama.",
    ),
    ("arrange.bringToFront", "Puts the selection above the other shapes.", "Coloca la selección por encima de las demás formas."),
    ("arrange.sendToBack", "Puts the selection below the other shapes.", "Coloca la selección por debajo de las demás formas."),
    (
        "menu:Group",
        "Makes several shapes behave as one, changes what the group holds or separates it.",
        "Hace que varias formas se comporten como una, cambia lo que contiene el grupo o lo separa.",
    ),
    ("ui.find", "Finds text in the drawing and replaces it.", "Busca texto en el dibujo y lo reemplaza."),
    (
        "menu:Select",
        "Selects everything or what you choose by type, by area or by hand.",
        "Selecciona todo, o lo que elija por tipo, por área o con un lazo.",
    ),
    ("ui.pane:layers", "Show, hide and lock the layers of the page.", "Muestra, oculta y bloquea las capas de la página."),
    // Insert
    ("page.add:background", "Adds a page to use as the background of others.", "Agrega una página para usarla como fondo de otras."),
    ("page.add", "Adds an empty page to the drawing.", "Agrega una página vacía al dibujo."),
    ("page.duplicate", "Adds a copy of this page with everything on it.", "Agrega una copia de esta página con todo su contenido."),
    ("ui.insertPicture", "Adds a picture from a PNG file.", "Agrega una imagen desde un archivo PNG."),
    ("insert.text", "Adds a box to write text in, without an outline.", "Agrega un cuadro para escribir texto, sin contorno."),
    ("insert.callout", "Adds a balloon that points to a shape.", "Agrega un globo que señala una forma."),
    (
        "container.add:list",
        "Adds a container that keeps its shapes in order, one after another.",
        "Agrega un contenedor que mantiene sus formas en orden, una tras otra.",
    ),
    (
        "container.add",
        "Surrounds the selection with a titled box; its shapes move with it.",
        "Rodea la selección con un recuadro con título; sus formas se mueven con él.",
    ),
    ("lane.add", "Adds a lane to a cross-functional flowchart.", "Agrega un carril a un flujograma multifuncional."),
    (
        "dimension.add",
        "Measures the selected shape in the drawing scale of the page.",
        "Mide la forma seleccionada en la escala de dibujo de la página.",
    ),
    ("ui.link", "Links the selected shape to a web address or another page.", "Vincula la forma seleccionada a una dirección web o a otra página."),
    ("ui.comment", "Opens the comments to write about the selected shape.", "Abre los comentarios para escribir sobre la forma seleccionada."),
    // Draw
    (
        "ink.toShapes",
        "Turns pen strokes into clean rectangles, ellipses, triangles and lines.",
        "Convierte los trazos en rectángulos, elipses, triángulos y líneas limpias.",
    ),
    // Design
    ("menu:Size", "The paper size of the page, or as large as the drawing.", "El tamaño de papel de la página, o tan grande como el dibujo."),
    ("menu:Orientation", "Turns the page: landscape or portrait.", "Gira la página: horizontal o vertical."),
    ("menu:Drawing Scale", "How much of reality one unit of paper stands for.", "Cuánto de la realidad representa cada unidad de papel."),
    ("design.theme", "Applies these colours and fonts to the whole drawing.", "Aplica estos colores a todo el dibujo."),
    ("menu:Borders & Titles", "Adds a frame with the title of the drawing.", "Agrega un marco con el título del dibujo."),
    ("menu:Background Page", "Shows another page behind this one.", "Muestra otra página detrás de esta."),
    (
        "menu:Re-Layout Page",
        "Arranges the shapes automatically: flowchart, tree, circle and more.",
        "Ordena las formas automáticamente: flujograma, árbol, círculo y más.",
    ),
    ("menu:Connectors", "Draws connectors with right angles, straight or curved.", "Dibuja los conectores en ángulo recto, rectos o curvos."),
    ("view.lineJumps", "Draws a small bridge where two connectors cross.", "Dibuja un pequeño puente donde se cruzan dos conectores."),
    (
        "connector.reroute",
        "Finds a new path for the connectors around the shapes.",
        "Busca un camino nuevo para los conectores alrededor de las formas.",
    ),
    // Data
    ("ui.importData", "Brings in a table (CSV) to join its rows to shapes.", "Trae una tabla (CSV) para unir sus filas a las formas."),
    ("data.refresh", "Reads the data source again and updates the shapes.", "Vuelve a leer el origen de datos y actualiza las formas."),
    ("data.link", "Joins each row to the shape with the same text.", "Une cada fila a la forma que tiene el mismo texto."),
    (
        "ui.pane:data",
        "Shows the data on the shapes with colours, bars and icons.",
        "Muestra los datos sobre las formas con colores, barras e iconos.",
    ),
    (
        "ui.pane:shape",
        "The size, position and data fields of the selected shape.",
        "El tamaño, la posición y los campos de datos de la forma seleccionada.",
    ),
    (
        "ui.orgFromCsv",
        "Draws an organization chart from a list of people and their managers.",
        "Dibuja un organigrama a partir de una lista de personas y sus jefes.",
    ),
    ("ui.erFromSql", "Draws the tables and relations of CREATE TABLE statements.", "Dibuja las tablas y relaciones de instrucciones CREATE TABLE."),
    ("ui.dataToFlowchart", "Draws a flowchart from a table of steps.", "Dibuja un flujograma a partir de una tabla de pasos."),
    // Process
    (
        "ui.pane:issues",
        "Checks the diagram against the rules of its type and lists what to fix.",
        "Comprueba el diagrama con las reglas de su tipo y enumera qué corregir.",
    ),
    (
        "ui.pane:code",
        "Write the diagram as Mermaid, PlantUML or DOT, or get its code.",
        "Escriba el diagrama en Mermaid, PlantUML o DOT, u obtenga su código.",
    ),
    (
        "process.subprocess",
        "Moves the selection to a new page and leaves a linked shape in its place.",
        "Mueve la selección a una página nueva y deja en su lugar una forma vinculada.",
    ),
    // Review
    ("ui.pane:comments", "Read, answer and resolve the comments of the page.", "Lea, responda y resuelva los comentarios de la página."),
    (
        "review.accessibility",
        "Looks for missing descriptions and text that is hard to read.",
        "Busca descripciones que faltan y texto difícil de leer.",
    ),
    ("review.spelling", "Checks the spelling with the dictionaries of the computer.", "Revisa la ortografía con los diccionarios del equipo."),
    (
        "ui.pane:live",
        "Work on the drawing with others at the same time, and go back to earlier versions.",
        "Trabaje en el dibujo con otras personas a la vez y vuelva a versiones anteriores.",
    ),
    // View
    ("view.rulers", "Shows the rulers at the edges of the canvas.", "Muestra las reglas en los bordes del lienzo."),
    ("view.grid", "Shows the grid of the page.", "Muestra la cuadrícula de la página."),
    (
        "view.guides",
        "Shows lines when a shape lines up with others as you move it.",
        "Muestra líneas cuando una forma se alinea con otras al moverla.",
    ),
    ("view.pageBreaks", "Shows where the sheets of paper will be cut.", "Muestra dónde se cortarán las hojas de papel."),
    ("ui.shapesPanel", "Shows or hides the shapes panel at the left.", "Muestra u oculta el panel de formas de la izquierda."),
    ("view.panZoom", "A miniature of the page to move around large drawings.", "Una miniatura de la página para moverse por dibujos grandes."),
    (
        "view.snap",
        "Shapes stop at the grid when you move or resize them.",
        "Las formas se detienen en la cuadrícula al moverlas o cambiar su tamaño.",
    ),
    ("view.glue", "Connectors attach to the shapes they touch.", "Los conectores se pegan a las formas que tocan."),
    ("ui.zoomFit", "Shows the whole page in the window.", "Muestra toda la página en la ventana."),
    ("ui.zoom:1.25", "Brings the drawing closer.", "Acerca el dibujo."),
    ("ui.zoom:0.8", "Moves the drawing away.", "Aleja el dibujo."),
    ("ui.zoom", "Shows the drawing at its real size.", "Muestra el dibujo a su tamaño real."),
    ("ui.dark", "Light or dark colours for the whole window.", "Colores claros u oscuros para toda la ventana."),
    ("menu:Language", "The language of buttons, menus and messages.", "El idioma de los botones, menús y mensajes."),
    // Developer
    ("ui.pane:sheet", "The cells and formulas behind the selected shape.", "Las celdas y fórmulas de la forma seleccionada."),
    (
        "shape.materialize",
        "Turns an imported shape into one you can edit fully.",
        "Convierte una forma importada en una que puede editar por completo.",
    ),
    ("master.fromShape", "Adds the selected shape to the panel, to use it again.", "Agrega la forma seleccionada al panel para volver a usarla."),
    ("master.edit", "Changes the master; every shape made from it follows.", "Cambia el maestro; todas las formas hechas con él lo siguen."),
    ("master.save", "Saves the master and updates the shapes made from it.", "Guarda el maestro y actualiza las formas hechas con él."),
    (
        "ui.pane:commands",
        "Every command of the program, for scripts and automation.",
        "Todos los comandos del programa, para guiones y automatización.",
    ),
    ("menu:Plugins", "Runs or installs WebAssembly plugins.", "Ejecuta o instala complementos WebAssembly."),
    // Board
    ("board.addCard", "Adds a task card with status, person and date.", "Agrega una tarjeta de tarea con estado, persona y fecha."),
    ("mindmap.addTopic", "Adds a branch to the selected topic of a mind map.", "Agrega una rama al tema seleccionado de un mapa mental."),
    (
        "ui.tag",
        "Puts a tag on the selected notes to group and find them.",
        "Pone una etiqueta a las notas seleccionadas para agruparlas y encontrarlas.",
    ),
    ("board.cluster", "Groups the notes that talk about the same thing.", "Agrupa las notas que hablan de lo mismo."),
    ("vote.start", "Everyone votes by clicking the notes they prefer.", "Cada persona vota haciendo clic en las notas que prefiere."),
    ("vote.end", "Closes the vote and keeps the count on the notes.", "Cierra la votación y deja el recuento en las notas."),
    ("menu:Timer", "A countdown everyone sees in the status bar.", "Una cuenta atrás que todos ven en la barra de estado."),
    ("present.start", "Shows the frames one by one, as slides.", "Muestra los marcos uno a uno, como diapositivas."),
    // Help, title bar and tab row
    ("ui.shortcuts", "The keys that do each thing.", "Las teclas que hacen cada cosa."),
    ("ui.about", "The version of VisioCraft and its licence.", "La versión de VisioCraft y su licencia."),
    ("ui.icons", "Every icon of the program, large and small.", "Todos los iconos del programa, en grande y en pequeño."),
    (
        "ui.pane:assistant",
        "Ask about the drawing or describe a change and the assistant prepares it.",
        "Pregunte por el dibujo o describa un cambio y el asistente lo prepara.",
    ),
    ("ui.search", "Type what you want to do and run it from here.", "Escriba qué quiere hacer y ejecútelo desde aquí."),
    (
        "ui.collapseRibbon",
        "Shows only the names of the tabs, for more room; a double click on a tab does the same.",
        "Muestra solo los nombres de las pestañas para tener más espacio; doble clic en una pestaña hace lo mismo.",
    ),
    ("file.new", "Starts a drawing, blank or from a template.", "Empieza un dibujo, en blanco o desde una plantilla."),
    ("file.open", "Opens a drawing: VisioCraft, Visio, draw.io, SVG and more.", "Abre un dibujo: VisioCraft, Visio, draw.io, SVG y más."),
    ("file.save", "Saves the drawing to its file.", "Guarda el dibujo en su archivo."),
    ("file.print", "Prepares the pages for paper as a PDF.", "Prepara las páginas para papel en un PDF."),
    ("file.export", "Saves a copy as PDF, picture, SVG or another format.", "Guarda una copia como PDF, imagen, SVG u otro formato."),
    // The redesigned ribbon
    ("menu:Text Alignment", "Where the text sits in the shape.", "Dónde se coloca el texto dentro de la forma."),
    ("menu:Order", "What is in front and what is behind.", "Qué queda delante y qué queda detrás."),
    ("menu:Aa", "Changes the text to capitals, small letters or a sentence.", "Pasa el texto a mayúsculas, minúsculas o tipo oración."),
    ("format.font:family", "The typeface of the selected text.", "El tipo de letra del texto seleccionado."),
    ("ui.fontToggle:strike", "Draws a line through the text.", "Tacha el texto."),
    ("format.font:middle", "Puts the text at the middle of the shape's height.", "Pone el texto a media altura de la forma."),
    ("format.font:justify", "Spreads the lines from side to side.", "Reparte las líneas de lado a lado."),
    ("text.bullets", "Puts a dot before each paragraph, or removes it.", "Pone un punto delante de cada párrafo o lo quita."),
    ("text.rotate", "Turns the text a quarter turn without turning the shape.", "Gira el texto un cuarto de vuelta sin girar la forma."),
    ("text.indent:1", "Moves the text away from the edge.", "Aleja el texto del borde."),
    ("text.indent:-1", "Moves the text closer to the edge.", "Acerca el texto al borde."),
    ("ui.tool:rectangle", "Drag from corner to corner to draw a rectangle.", "Arrastre de esquina a esquina para dibujar un rectángulo."),
    ("ui.tool:ellipse", "Drag from corner to corner to draw an ellipse.", "Arrastre de esquina a esquina para dibujar una elipse."),
    ("ui.tool:line", "Drag from one end to the other.", "Arrastre de un extremo al otro."),
    ("ui.tool:freeform", "Draw an outline by hand; ending where it began closes it.", "Dibuje un contorno a mano; si acaba donde empezó, se cierra."),
    ("ui.tool:arc", "Drag from one end of the arc to the other.", "Arrastre de un extremo del arco al otro."),
    (
        "ui.tool:connectionPoint",
        "Click the edge of a shape to add a place where connectors join.",
        "Haga clic en el borde de una forma para añadir un sitio donde unir conectores.",
    ),
    (
        "ui.tool:textBlock",
        "Drag the text of a shape to move it without moving the shape.",
        "Arrastre el texto de una forma para moverlo sin mover la forma.",
    ),
    ("ui.tool", "Rectangle, ellipse, line, freeform, arc and pen.", "Rectángulo, elipse, línea, forma libre, arco y lápiz."),
    (
        "menu:Effects",
        "Shadow, reflection, glow, soft edges, bevel and 3-D rotation.",
        "Sombra, reflexión, iluminado, bordes suaves, bisel y giro 3D.",
    ),
    (
        "menu:Change Shape",
        "Replaces the shape by another of the open gallery, keeping its text, data and connectors.",
        "Cambia la forma por otra de la galería abierta; conserva su texto, sus datos y sus conectores.",
    ),
    ("menu:Find", "Finds and replaces text in the drawing.", "Busca y reemplaza texto en el dibujo."),
    ("menu:Layers", "Shows, locks and assigns layers.", "Muestra, bloquea y asigna capas."),
    ("menu:New Page", "Adds a blank, background or repeated page.", "Agrega una página en blanco, de fondo o repetida."),
    ("menu:Pictures", "Puts a picture on the page.", "Pone una imagen en la página."),
    (
        "ui.chart",
        "Draws a chart from a small table, as shapes you can edit.",
        "Dibuja un gráfico a partir de una tabla pequeña, con formas que se pueden editar.",
    ),
    ("ui.insertCad", "Brings in a DXF drawing as lines and texts.", "Trae un dibujo DXF como líneas y textos."),
    ("menu:Container", "Groups shapes in a titled box, a lane or a list.", "Reúne formas en un cuadro con título, un carril o una lista."),
    ("menu:Callout", "A note that points at a shape.", "Una nota que señala una forma."),
    ("menu:Text Box", "Adds text that stands on its own.", "Agrega un texto independiente."),
    ("ui.screenTip", "A text shown when the pointer rests on the shape.", "Un texto que se muestra al detener el puntero sobre la forma."),
    ("ui.insertObject", "Adds a file as a shape that opens it.", "Agrega un archivo como una forma que lo abre."),
    (
        "menu:Field",
        "Text that updates itself: page number, size, a datum of the shape.",
        "Texto que se actualiza solo: número de página, tamaño, un dato de la forma.",
    ),
    ("menu:Symbol", "Adds a character that is not on the keyboard.", "Agrega un carácter que no está en el teclado."),
    ("menu:Color", "The colour of the pen.", "El color de la pluma."),
    ("menu:Thickness", "The thickness of the pen's line.", "El grosor de la línea de la pluma."),
    ("ui.inkClose", "Ends the shape your strokes are making.", "Termina la forma que componen sus trazos."),
    (
        "ui.inkAuto",
        "Each stroke becomes a shape; without it, strokes gather until you close them.",
        "Cada trazo es una forma; sin marcar, los trazos se reúnen hasta que la cierre.",
    ),
    (
        "ui.inkToText",
        "Reads handwritten capitals and digits, and opens the text to correct it.",
        "Lee mayúsculas y cifras a mano, y abre el texto para corregirlo.",
    ),
    ("ui.closePen", "Puts the pen away and closes this tab.", "Guarda la pluma y cierra esta pestaña."),
    ("ui.openPen", "Opens the pen's tab to draw and write by hand.", "Abre la pestaña del lápiz para dibujar y escribir a mano."),
    ("page.autoExpand", "The page grows and shrinks to hold the drawing.", "La página crece y se reduce para contener el dibujo."),
    ("design.variant", "Another look with the colours of the same theme.", "Otro aspecto con los colores del mismo tema."),
    (
        "menu:Backgrounds",
        "A background in the theme's colours, or another page as background.",
        "Un fondo en los colores del tema, u otra página como fondo.",
    ),
    ("ui.quickImport", "Chooses a CSV or XLSX and links it to the shapes in one step.", "Elige un CSV o XLSX y lo vincula a las formas en un paso."),
    ("menu:Refresh All", "Reads the tables again and updates the shapes.", "Vuelve a leer las tablas y actualiza las formas."),
    ("data.graphicStyle", "How linked data shows on the shapes.", "Cómo se ven en las formas los datos vinculados."),
    ("menu:Insert Legend", "Explains what each data graphic means.", "Explica qué significa cada gráfico de datos."),
    ("ui.pane:fields", "Which columns show, how and when.", "Qué columnas se muestran, cómo y cuándo."),
    ("data.autoSpacing", "Moves shapes apart until their data don't overlap.", "Separa las formas hasta que sus datos no se tapen."),
    ("menu:Data Graphics", "Adds or removes data graphics.", "Agrega o quita gráficos de datos."),
    (
        "process.newSubprocess",
        "Adds a step that opens a new page with its own process.",
        "Agrega un paso que abre una página nueva con su propio proceso.",
    ),
    ("menu:Link to Existing", "Links the step to another page of the drawing.", "Vincula el paso a otra página del dibujo."),
    ("menu:Check Diagram", "Looks for loose steps and other problems.", "Busca pasos sueltos y otros problemas."),
    ("ui.ignoreIssue", "Stops reporting the problem chosen in the pane.", "Deja de avisar del problema elegido en el panel."),
    ("ui.workflowImport", "Draws a workflow saved before.", "Dibuja un flujo de trabajo guardado antes."),
    (
        "ui.workflowExport",
        "Saves the steps and links of the page as an open file.",
        "Guarda los pasos y vínculos de la página en un archivo abierto.",
    ),
    ("workflow.stages", "Adds side by side stages to put the steps in.", "Agrega fases contiguas donde poner los pasos."),
    (
        "workflow.create",
        "A new page with a request and approval flow to adapt.",
        "Una página nueva con un flujo de solicitud y aprobación para adaptar.",
    ),
    ("ui.synonyms", "Other words for those of the shape.", "Otras palabras para las de la forma."),
    ("menu:Comments Pane", "The comments of the page and their marks.", "Los comentarios de la página y sus marcas."),
    ("ui.report", "Counts the shapes by kind; it can go on the page or to a CSV.", "Cuenta las formas por tipo; puede ir a la página o a un CSV."),
    ("menu:Task Panes", "Shows or hides each pane.", "Muestra u oculta cada panel."),
    ("menu:Zoom", "Closer, farther or an exact percentage.", "Más cerca, más lejos o un porcentaje exacto."),
    ("ui.zoomWidth", "Shows the page from side to side.", "Muestra la página de lado a lado."),
    ("view.dynamicGrid", "Lines shapes up with their neighbours while you drag them.", "Alinea las formas con sus vecinas mientras las arrastra."),
    ("view.autoConnect", "Shows arrows around a shape to add the next one.", "Muestra flechas alrededor de una forma para agregar la siguiente."),
    ("ui.newWindow", "Another window on this drawing, with its own page and zoom.", "Otra ventana de este dibujo, con su propia página y zoom."),
    ("ui.arrangeWindows", "Places the windows side by side.", "Coloca las ventanas una junto a otra."),
    (
        "ui.cascadeWindows",
        "Places the windows one over another, showing their titles.",
        "Coloca las ventanas escalonadas, con sus títulos a la vista.",
    ),
    ("menu:Switch Windows", "Goes to another window of this drawing.", "Va a otra ventana de este dibujo."),
    ("ui.pane:macros", "Records what you do to repeat it.", "Graba lo que hace para repetirlo."),
    ("ui.macroRecord", "Records the changes you make, to repeat them later.", "Graba los cambios que haga para repetirlos después."),
    ("ui.help", "Short answers on how to do things.", "Respuestas breves sobre cómo hacer las cosas."),
    ("ui.support", "How to report a problem.", "Cómo comunicar un problema."),
    ("ui.feedback", "How to tell us what you think.", "Cómo contarnos lo que piensa."),
    ("ui.learn", "Examples to open and try.", "Ejemplos para abrir y probar."),
    ("ui.undoTimes", "Takes back several changes at once.", "Revierte varios cambios de una vez."),
    ("qat", "Chooses the buttons shown up here.", "Elige los botones que se muestran aquí arriba."),
];

/// The variant of a control: its first text parameter, or the step of a zoom or font button.
fn variant(params: &Value) -> Option<String> {
    let o = params.as_object()?;
    if o.get("background").and_then(Value::as_bool) == Some(true) {
        return Some("background".into());
    }
    ["tool", "pane", "what", "align", "valign", "kind"]
        .iter()
        .find_map(|k| o.get(*k).and_then(Value::as_str).map(str::to_string))
        .or_else(|| o.get("by").and_then(Value::as_f64).map(|v| v.to_string()))
}

/// The key prefix of a command's control.
pub fn key(id: &str, params: &Value) -> String {
    match variant(params) {
        Some(v) => format!("{id}:{v}"),
        None => id.to_string(),
    }
}

/// The sentence for a key, trying the general one when the variant has none.
pub fn about(key: &str) -> Option<&'static str> {
    let find = |k: &str| TIPS.iter().find(|t| t.0 == k).map(|t| l(t.1, t.2));
    find(key).or_else(|| key.rsplit_once(':').and_then(|(general, _)| find(general)))
}

#[cfg(test)]
thread_local! {
    /// Controls drawn without a description (the ribbon test expects none).
    pub(crate) static MISSING: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

#[cfg(test)]
pub(crate) fn note_missing(key: &str) {
    MISSING.with(|m| m.borrow_mut().insert(key.to_string()));
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn variants_fall_back_to_the_command() {
        assert_eq!(super::key("ui.tool", &json!({"tool": "pen"})), "ui.tool:pen");
        assert!(super::about("ui.tool:pen").is_some());
        assert_eq!(super::about("format.font:nothing"), super::about("format.font"));
        assert!(super::about("no.such").is_none());
        let mut keys: Vec<&str> = super::TIPS.iter().map(|t| t.0).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len(), "a key is listed twice");
    }
}
