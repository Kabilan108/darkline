# Español: the interface translated from en.ftl (crates/i18n).

language-name = Español
open = Abrir…
open-recent = Abrir recientes
close-tab = Cerrar pestaña
cancel = Cancelar
close = Cerrar
copy-as-markdown = Copiar como Markdown
copy = Copiar
select-all = Seleccionar todo
fit-width = Ajustar al ancho
fit-page = Ajustar a la página
zoom-percent = { $percent } %
reveal-finder = Mostrar en Finder
reveal-explorer = Mostrar en el Explorador
reveal-folder = Mostrar en la carpeta
done = Listo
open-a-pdf = Abrir un PDF
tab-opening = Abriendo
tab-failed = No se pudo abrir
tab-edited = Editado
tab-attention = Requiere atención
tabs = Pestañas
main-menu = Menú principal
close-other-tabs = Cerrar otras pestañas
close-tabs-right = Cerrar pestañas a la derecha
duplicate-tab = Duplicar pestaña
mute-tab = Silenciar pestaña
unmute-tab = Activar sonido de pestaña
sidebar = Barra lateral
goto-of = de { $count }
go-to-page-help = Ir a página
zoom-out-help = Alejar
zoom = Zoom
zoom-in-help = Acercar
find = Buscar
find-invalid = Patrón no válido
find-no-matches = Sin coincidencias
find-hit-page = página { $page }
previous-match = Coincidencia anterior
next-match = Coincidencia siguiente
replace-with = Reemplazar por
replace-match = Reemplazar
replace-all = Reemplazar todo
replace-done = Reemplazadas: { $count }
replace-refused = Sin reemplazar: { $count }
replace-failed = No se pudo reemplazar
replace-toggle = Reemplazar
replace-menu = Reemplazar…
replace-skipped-layout = { $count ->
    [one] { $count } coincidencia no se pudo reemplazar sin cambiar el diseño de su línea
   *[other] { $count } coincidencias no se pudieron reemplazar sin cambiar el diseño de sus líneas
}
replace-skipped-lines = { $count ->
    [one] { $count } coincidencia ocupa dos líneas
   *[other] { $count } coincidencias ocupan dos líneas
}
replace-skipped-styles = { $count ->
    [one] { $count } coincidencia mezcla estilos de texto
   *[other] { $count } coincidencias mezclan estilos de texto
}
replace-skipped-text = { $count ->
    [one] { $count } coincidencia está en texto que aún no se puede editar
   *[other] { $count } coincidencias están en texto que aún no se puede editar
}
replace-skipped-other = { $count ->
    [one] { $count } coincidencia no se pudo reemplazar limpiamente
   *[other] { $count } coincidencias no se pudieron reemplazar limpiamente
}
replace-pages = { $count ->
    [one] página { $pages }
   *[other] páginas { $pages }
}
outline = Esquema
add-bookmark = Añadir marcador
generate-outline = Generar esquema
filter = Filtrar
filter-outline-label = Filtrar el esquema
outline-no-matches = Ninguna entrada coincide.
outline-looking = Buscando encabezados…
outline-empty = No hay marcadores. Añade uno para la página visible ({ $keys }) o genera un esquema a partir de los encabezados.
collapse = Contraer
expand = Expandir
outline-row-matches = Coincide
recent = Recientes
start-drop-hint = Suelta archivos aquí o pulsa { $keys }
start-scan = Escanear…
start-new-blank = Documento en blanco
start-try-sample = Probar el ejemplo
start-drop-pdfs = Suelta PDF aquí
start-open-another = Abrir otro
start-or-press = o pulsa { $keys }
start-more-recent = { $count ->
    [one] { $count } más en Abrir recientes
   *[other] { $count } más en Abrir recientes
}
start-recent-detail = { $folder } · { $pages } págs.
start-recent-pages = { $count ->
    [one] { $count } página
   *[other] { $count } páginas
}
cant-open = No se puede abrir { $name }
open-missing = El archivo ya no está. Puede que se haya movido, renombrado o eliminado.
open-denied = No tienes permiso para leer este archivo.
open-folder = Esto es una carpeta, no un PDF.
open-empty = El archivo está vacío.
open-not-pdf = Este archivo no es un PDF.
open-damaged = El archivo está dañado y no se puede reparar.
open-truncated = El archivo está cortado: ninguna de sus páginas está en la parte que queda.
open-unreadable = No se pudo leer el archivo.
open-details = Detalles
open-hide-details = Ocultar detalles
open-in-split-view = Abrir en vista dividida
choose-a-document = Elegir un documento
this-document = Este documento
swap-sides = Intercambiar lados
stack-top-and-bottom = Apilar arriba y abajo
side-by-side = Lado a lado
separate-views = Separar vistas
close-left-pane = Cerrar panel izquierdo
close-right-pane = Cerrar panel derecho
close-top-pane = Cerrar panel superior
close-bottom-pane = Cerrar panel inferior
split-right-ahead = { $count ->
    [one] El panel derecho va { $count } página por delante
    [many] El panel derecho va { $count } de páginas por delante
   *[other] El panel derecho va { $count } páginas por delante
}
split-left-ahead = { $count ->
    [one] El panel izquierdo va { $count } página por delante
    [many] El panel izquierdo va { $count } de páginas por delante
   *[other] El panel izquierdo va { $count } páginas por delante
}
split-bottom-ahead = { $count ->
    [one] El panel inferior va { $count } página por delante
    [many] El panel inferior va { $count } de páginas por delante
   *[other] El panel inferior va { $count } páginas por delante
}
split-top-ahead = { $count ->
    [one] El panel superior va { $count } página por delante
    [many] El panel superior va { $count } de páginas por delante
   *[other] El panel superior va { $count } páginas por delante
}
split-pane-of = { $n } de 2
split-other-pane = Mostrar el otro panel
compare-with = Comparar con…
compare = Comparar
compare-with-current-tab = Comparar con la pestaña actual
stop-comparing = Dejar de comparar
next-change = Cambio siguiente
previous-change = Cambio anterior
change-n-of = { $n } de { $count }
changes-count = { $count ->
    [one] { $count } cambio
    [many] { $count } de cambios
   *[other] { $count } cambios
}
no-differences = Sin diferencias
comparing = Comparando…
comparing-percent = Comparando… { $percent } %
little-in-common = Estos documentos tienen poco en común
changes = Cambios
changes-kinds = Añadidos: { $added } · Eliminados: { $deleted } · Modificados: { $changed } · Movidos: { $moved }
old-side = Antiguo
new-side = Nuevo
synced-by-content = Sincronizado por contenido
only-in-new = Solo en el nuevo
not-in-new = No está en el nuevo
page-moved = Página movida
page-changed = Página modificada
page-only-in-new = Página solo en el nuevo
page-not-in-new = Página no incluida en el nuevo
drawing-changed = Dibujo modificado
field-changed = { $name }: “{ $old }” → “{ $new }”
comment-changed = { $name } ha cambiado
words-replaced = “{ $old }” → “{ $new }”
words-moved = Se movió “{ $text }”
words-added = { $count ->
    [one] { $count } palabra añadida
    [many] { $count } de palabras añadidas
   *[other] { $count } palabras añadidas
}
words-added-text = Se añadió “{ $text }”
words-deleted = { $count ->
    [one] { $count } palabra eliminada
    [many] { $count } de palabras eliminadas
   *[other] { $count } palabras eliminadas
}
words-deleted-text = Se eliminó “{ $text }”
change-map-page = Página { $page } · { $count ->
    [one] { $count } cambio
    [many] { $count } de cambios
   *[other] { $count } cambios
}
settings = Ajustes
troubleshooting = Solución de problemas
debug-logs = Registros de depuración
debug-logs-about = Más detalle en el registro para ayudar a encontrar un problema
log-file = Archivo de registro
log-not-written = No se ha escrito: no hay carpeta de registros
menu-file = Archivo
menu-edit = Edición
menu-view = Visualización
menu-bookmarks = Marcadores
menu-window = Ventana
save = Guardar
save-as = Guardar como…
save-repaired-copy = Guardar copia reparada…
reduce-file-size = Reducir el tamaño del archivo…
encrypt = Cifrar…
properties = Propiedades…
save-as-pdf = Guardar como PDF…
print = Imprimir…
export = Exportar
export-text = Texto…
export-markdown = Markdown…
export-word = Word…
export-excel = Excel…
export-as-text = Exportar como texto
export-as-markdown = Exportar como Markdown
export-as-word = Exportar como Word
export-as-excel = Exportar como Excel
export-pages = Páginas
export-pages-all = Todas
export-pages-current = Página actual
export-pages-range = Intervalo
export-range = Páginas para exportar
export-range-example = 1-5, 8
export-range-invalid = { $count ->
    [one] Escribe páginas como 1-5, 8 (el documento tiene una página).
    [many] Escribe páginas como 1-5, 8 (el documento tiene { $count } de páginas).
   *[other] Escribe páginas como 1-5, 8 (el documento tiene { $count } páginas).
}
export-images = Guardar las imágenes en una carpeta junto a él
export-page-marks = Marcar dónde empiezan las páginas
export-front-matter = Añadir la información del documento al principio
export-layout = Diseño
export-layout-paragraphs = Párrafos
export-layout-lines = Líneas como en la página
export-layout-keep = Mantener el diseño
export-form-feeds = Separar las páginas con saltos de página
export-sheets = Hojas
export-sheets-table = Por tabla
export-sheets-page = Por página
export-sheets-document = Una hoja
export-ocr = Reconocer texto en las páginas escaneadas
export-button = Exportar…
export-working = Exportando…
export-failed = No se pudo exportar: { $error }
settings-menu = Ajustes…
undo = Deshacer
redo = Rehacer
rotate-left = Girar a la izquierda
rotate-right = Girar a la derecha
duplicate-pages = Duplicar páginas
delete-pages = Eliminar páginas
insert-blank-page = Insertar página en blanco
insert-from-file = Insertar desde archivo…
extract-pages = Extraer páginas…
crop = Recortar…
page-size = Tamaño de página…
sign = Firmar…
stamp = Marca de agua…
number-pages = Numerar páginas…
add-image = Añadir imagen…
find-menu = Buscar…
find-next = Buscar siguiente
find-previous = Buscar anterior
zoom-in = Acercar
zoom-out = Alejar
automatic-layout = Diseño automático
single-page = Una página
two-pages = Dos páginas
page-grid = Cuadrícula de páginas
cover-page-alone = Portada independiente
right-to-left = De derecha a izquierda
go-to-page = Ir a página…
back = Atrás
forward = Adelante
toggle-sidebar = Alternar barra lateral
pages = Páginas
customize-toolbar = Personalizar barra de herramientas…
split-view = Vista dividida
toggle-split-view = Alternar vista dividida
close-pane = Cerrar panel
sync-scrolling = Sincronizar desplazamiento
match-pages = Igualar páginas
rename-bookmark = Renombrar marcador
delete-bookmark = Eliminar marcador
delete-bookmarks = { $count ->
    [one] Eliminar { $count } marcador
   *[other] Eliminar { $count } marcadores
}
set-bookmark-to-current-view = Definir marcador en la vista actual
indent-bookmark = Sangrar marcador
outdent-bookmark = Reducir sangría del marcador
expand-all = Expandir todo
collapse-all = Contraer todo
filter-outline = Filtrar esquema
generate-outline-from-contents = Generar esquema a partir del índice
generate-outline-from-headings = Generar esquema a partir de los encabezados
use-generated-outline = Usar esquema generado
discard-generated-outline = Descartar esquema generado
show-next-tab = Mostrar pestaña siguiente
show-previous-tab = Mostrar pestaña anterior
exit = Salir
quit = Salir
tools-add = Añadir { $name }
reset-to-default = Restablecer
page-layout = Diseño de página
pages-per-row = Páginas por fila
pages-per-row-auto = Automático
colour = Color
colour-yellow = Amarillo
colour-green = Verde
colour-blue = Azul
colour-purple = Morado
colour-red = Rojo
colour-black = Negro
colour-white = Blanco
markup-highlight = Resaltar
markup-underline = Subrayar
markup-strike-through = Tachar
markup-note = Nota
markup-rectangle = Rectángulo
markup-ellipse = Elipse
markup-fill = Relleno
markup-fill-none = Ninguno
markup-arrow = Flecha
markup-line = Línea
markup-line-width = Grosor de línea
markup-redact = Redactar
markup-edit-text = Editar texto
markup-text-size = Tamaño
markup-text-font = Fuente
markup-text-box = Cuadro de texto
markup-move-left = Mover a la izquierda
markup-move-right = Mover a la derecha
markup-move-up = Mover arriba
markup-move-down = Mover abajo
markup-delete-note = Eliminar nota
page-n = Página { $n }
page-failed = No se pudo mostrar esta página
page-incomplete = No se pudo dibujar la página completa. Prueba con una resolución más baja.
pages-duplicate = Duplicar
pages-delete = Eliminar
pages-extract = Extraer…
pages-field = Páginas
scope-this-page = Esta página
scope-all = Todas
scope-odd = Impares
scope-even = Pares
scope-range = Intervalo
crop-apply-to = Aplicar a
crop-misses-pages = El recuadro no cubre esas páginas
crop-needs-box = Primero arrastra un recuadro en la página
crop-note = Oculta lo que queda fuera del recuadro. Redactar elimina el contenido.
crop-fit-to-content = Ajustar al contenido
crop-reset = Restablecer recorte
crop-button = Recortar
crop-button-help = Intro. Oculta lo que queda fuera del recuadro; Redactar elimina el contenido
page-size-title = Tamaño de página
page-size-about = Coloca las páginas en otro papel. Al escalar para ajustar, todo se conserva; al mantener el tamaño, se oculta lo que queda más allá del nuevo borde.
page-size-size = Tamaño
paper-letter = Carta
paper-legal = Legal
paper-custom = Personalizado
page-size-width = Ancho
page-size-height = Alto
page-size-unit = Unidad
page-size-content = Contenido
page-size-scale-to-fit = Escalar para ajustar
page-size-keep-centred = Mantener tamaño, centrado
page-size-note = { $count ->
    [one] En { $count } página. Cada página conserva su orientación.
    [many] En { $count } de páginas. Cada página conserva su orientación.
   *[other] En { $count } páginas. Cada página conserva su orientación.
}
page-size-invalid = Escribe un ancho y un alto entre ¼ de pulgada y 200 pulgadas
page-size-change = Cambiar tamaño
save-changes = ¿Guardar los cambios en “{ $name }”?
save-changes-about = Los cambios se perderán si no los guardas.
dont-save = No guardar
file-changed = Otra aplicación ha cambiado “{ $name }”
file-changed-about = Tus cambios sin guardar siguen aquí. Guarda una copia para conservar ambas versiones o guarda de todos modos para reemplazar la versión de la otra aplicación por la tuya.
save-copy = Guardar una copia…
save-anyway = Guardar de todos modos
discard-changes = Descartar cambios
file-missing = “{ $name }” se ha movido o eliminado. Tus cambios sin guardar siguen aquí: guarda una copia para conservarlos.
journal-failed = El almacenamiento está lleno, así que los cambios sin guardar no se pueden conservar de forma segura. Libera espacio.
password-changes-body = “{ $name }” se ha movido o eliminado, pero tus cambios sin guardar se conservan. Introduce su contraseña para recuperarlos.
save-as-title = Guardar como
save-repaired-copy-title = Guardar copia reparada
repaired-copy-name = { $name } (reparado).pdf
repaired-notice = Este archivo estaba dañado. { $app } lo ha reparado para mostrarlo; el archivo en el disco no ha cambiado.
insert-dialog-title = Insertar páginas desde
extract-dialog-title = Extraer páginas en
extract-file-name = { $name } (páginas).pdf
add-image-title = Añadir imagen
images-filter = Imágenes
untitled = Sin título
untitled-n = Sin título { $n }
cant-edit = No se puede editar { $name }: { $error }
cant-show-edit = No se puede mostrar la edición: { $error }
needs-a-page = Un documento necesita al menos una página
cant-insert = No se puede insertar { $name }: { $error }
cant-save = No se puede guardar { $name }: { $error }
save-as-open-elsewhere = está abierto en otra pestaña con cambios sin guardar
not-saved-appended = No se guardó: se habría añadido contenido a { $name } en lugar de reescribirlo
not-saved-doesnt-open = No se guardó: el resultado no se abre ({ $error })
not-saved-page-count = { $got ->
    [one] No se guardó: el resultado tiene una página en lugar de { $want }
    [many] No se guardó: el resultado tiene { $got } de páginas en lugar de { $want }
   *[other] No se guardó: el resultado tiene { $got } páginas en lugar de { $want }
}
not-saved-redactions = { $count ->
    [one] No se guardó: queda { $count } carácter bajo las redacciones (“{ $sample }”)
    [many] No se guardó: quedan { $count } de caracteres bajo las redacciones (“{ $sample }”)
   *[other] No se guardó: quedan { $count } caracteres bajo las redacciones (“{ $sample }”)
}
not-saved-unchecked = No se guardó: no se pudo comprobar el resultado ({ $error })
cant-read = No se puede leer { $name }: { $error }
cant-add = No se puede añadir { $name }: { $error }
cant-add-images = No se pueden añadir las imágenes: { $error }
cant-make-from-images = No se puede crear un documento a partir de las imágenes: { $error }
outline-still-reading = El esquema todavía se está leyendo; inténtalo de nuevo en un momento.
outline-no-contents = No se encontraron páginas de índice con enlaces para crear un esquema.
outline-no-headings = No se encontraron encabezados para crear un esquema.
outline-cant-make = No se puede crear un esquema: { $error }
apply = Aplicar
size-mb = { $size } MB
size-kb = { $size } KB
size-bytes = { $count ->
    [one] { $count } byte
    [many] { $count } de bytes
   *[other] { $count } bytes
}
month-1 = ene
month-2 = feb
month-3 = mar
month-4 = abr
month-5 = may
month-6 = jun
month-7 = jul
month-8 = ago
month-9 = sept
month-10 = oct
month-11 = nov
month-12 = dic
date = { $day } { $month } { $year }
date-time = { $date }, { $time }
reduce-title = Reducir el tamaño del archivo
reduce-about = Una copia más pequeña de “{ $name }”, comprobada para que se abra con todas las páginas.
reduce-lossless = Sin pérdida
reduce-balanced = Equilibrado
reduce-smallest = Mínimo
reduce-compression = Compresión
reduce-lossless-about = Los flujos se empaquetan y se vuelven a comprimir; las páginas se ven exactamente igual.
reduce-balanced-about = Además, las imágenes con más de 150 dpi se reducen de tamaño y se guardan como JPEG, ideal para leer e imprimir.
reduce-smallest-about = Además, las imágenes con más de 72 dpi se reducen de tamaño y se guardan como JPEG con menor calidad, para la pantalla.
reduce-working = Calculando el tamaño…
reduce-cant = No se puede comprimir: { $error }
reduce-no-smaller = Ocupa { $size } ahora; comprimirlo no lo haría más pequeño.
reduce-smaller = { $before } → { $after }, un { $percent } % más pequeño
reduce-target = Por tamaño
reduce-target-about = La copia más fina que cabe por debajo del tamaño elegido: las imágenes se reducen y se guardan como JPEG solo lo necesario, nunca por debajo de 72 ppp.
reduce-target-sizes = Tamaño máximo
reduce-target-other = Otro tamaño
reduce-target-invalid = Escribe un tamaño como 2 MB o 500 KB
reduce-target-met = { $before } → { $after }, un { $percent } % más pequeño, por debajo de { $target }
reduce-target-already = Ocupa { $size } ahora; ya está por debajo de { $target }.
reduce-target-missed = La copia legible más pequeña ocupa { $after }, aún por encima de { $target }
reduce-signed = Reducir elimina la firma digital; “Guardar copia” conserva el archivo firmado.
reduce-unsaved-kept = Tus cambios sin guardar se conservan en ella.
reduce-save-copy = Guardar copia…
reduce-save-title = Guardar copia reducida
reduce-file-name = { $name } (reducido).pdf
result-page-count = { $got ->
    [one] el resultado tiene una página en lugar de { $want }
    [many] el resultado tiene { $got } de páginas en lugar de { $want }
   *[other] el resultado tiene { $got } páginas en lugar de { $want }
}
result-doesnt-open = el resultado no se abre ({ $error })
cant-write = No se puede escribir { $name }: { $error }
not-saved = No guardado: { $error }
encrypt-title = Cifrar “{ $name }”
encrypt-about = Quien lo abra necesitará la contraseña (AES-256). Una contraseña olvidada no se puede recuperar.
encrypt-button = Cifrar
password = Contraseña
password-verify = Verificar
password-dialog-about = “{ $name }” necesita una contraseña para abrirse. Escribe una nueva para cambiarla o elimínala para que cualquiera pueda abrirlo.
password-change = Cambiar contraseña
password-remove = Eliminar contraseña
password-needed = Escribe una contraseña.
passwords-differ = Las contraseñas no coinciden.
password-locked = { $name } está bloqueado
password-agent-waiting = { $agent } está esperando para abrirlo. Tu contraseña se queda en { $app }.
password-didnt-work = Esa contraseña no ha funcionado
password-show = Mostrar contraseña
password-hide = Ocultar contraseña
password-unlock = Desbloquear
password-protected-about = Escribe su contraseña para abrirlo.
properties-title = Propiedades
meta-title = Título
meta-author = Autor
meta-subject = Asunto
meta-keywords = Palabras clave
meta-application = Aplicación
meta-producer = Productor
meta-created = Creado
meta-modified = Modificado
meta-pdf-version = Versión de PDF
meta-size = Tamaño
meta-password-yes = Sí (AES)
meta-password-none = Ninguna
number-pages-title = Numerar páginas
number-pages-about = Números de página, o números Bates para documentos legales, dibujados en las páginas.
stamp-title = Marca de agua
stamp-about = Una marca de agua en todas las páginas, o un sello en un borde.
stamp-add = Añadir marca de agua
stamp-style = Estilo
stamp-format = Formato
stamp-position = Posición
stamp-size = Tamaño
stamp-opacity = Opacidad
stamp-text = Texto
stamp-prefix = Prefijo
stamp-start-at = Empezar en
stamp-digits = Dígitos
stamp-page-numbers = Números de página
stamp-bates = Bates
stamp-watermark = Marca de agua
stamp-stamp = Sello
stamp-format-page = Página { $n }
stamp-format-of = { $n } de { $pages }
stamp-text-help = Se rellenan { $page }, { $pages } y { $file }.
at-top-left = Arriba a la izquierda
at-top = Arriba
at-top-right = Arriba a la derecha
at-left = Izquierda
at-centre = Centro
at-right = Derecha
at-bottom-left = Abajo a la izquierda
at-bottom = Abajo
at-bottom-right = Abajo a la derecha
stamp-all-pages = Todas las páginas
stamp-selected-pages = { $count ->
    [one] Página seleccionada
    [many] { $count } de páginas seleccionadas
   *[other] { $count } páginas seleccionadas
}
stamp-preview = Vista previa
stamp-on-pages = { $count ->
    [one] En { $count } página.
    [many] En { $count } de páginas.
   *[other] En { $count } páginas.
}
stamp-start-invalid = “Empezar en” debe ser un número entero.
stamp-digits-invalid = “Dígitos” debe estar entre 1 y 12.
stamp-text-needed = Escribe el texto del sello.
stamp-source = Origen de la marca de agua
stamp-image-title = Elegir una imagen
stamp-image-needed = Primero elige una imagen.
stamp-rotation = Rotación
stamp-behind = Detrás del contenido de la página
clear = Borrar
sign-help = Firmar
sign-signatures = Firmas
sign-click-where = Haz clic donde debe ir la firma
sign-signature-n = Firma { $n }
sign-place = Colocar en una página
sign-delete = Eliminar firma
sign-create = Crear firma…
sign-new-title = Nueva firma
sign-new-about = Dibújala, escríbela o usa una foto de tu firma. Se coloca en la página tal como la ves aquí.
sign-from = Origen de la firma
sign-draw = Dibujo
sign-type = Texto
sign-image = Imagen
sign-here = Firma aquí
sign-pad = Área de firma
sign-typed-empty = Tu nombre, como firma
sign-image-empty = Una foto o un escaneo de tu firma sobre papel claro
sign-ink = Tinta
sign-name = Nombre
sign-your-name = Tu nombre
sign-image-note = Se quita el papel; solo se coloca la tinta.
sign-choose-image = Elegir imagen…
sign-choose-image-title = Elegir una imagen de firma
sign-kept-here = Se guarda solo en este equipo.
sign-save = Guardar firma
sign-need-drawing = Primero dibuja tu firma en el recuadro.
sign-need-name = Primero escribe tu nombre.
sign-need-image = Primero elige una imagen de tu firma.
sign-no-folder = No hay ninguna carpeta en este equipo donde guardar firmas.
sign-cant-keep = No se puede guardar la firma: { $error }
sign-cant-use = No se puede usar { $name }: { $error }
redact-drag = Arrastra para marcar un área
redact-marked = { $count ->
    [one] { $count } área marcada
    [many] { $count } de áreas marcadas
   *[other] { $count } áreas marcadas
}
redact-mark-hit = Marcar
redact-mark-hit-help = Marcar la coincidencia actual
redact-mark-all = Marcar todas ({ $count })
redact-mark-all-help = Marcar todas las coincidencias
redact-apply-ellipsis = Aplicar redacciones…
redact-confirm = { $count ->
    [one] ¿Aplicar { $count } redacción?
    [many] ¿Aplicar { $count } de redacciones?
   *[other] ¿Aplicar { $count } redacciones?
}
redact-about = El texto, los píxeles de las imágenes y las anotaciones que hay bajo las áreas marcadas se eliminan y se cubren de negro. Cuando guardes, desaparecerán del archivo; hasta entonces, Deshacer los recupera.
redact-apply = Aplicar redacciones
form-certified = Este documento está certificado: rellenar el formulario puede invalidar la certificación
form-certified-locked = Este documento está certificado contra cualquier cambio: rellenar el formulario invalida la certificación
redact-pictures = Donde algo no pueda eliminarse con exactitud, esa parte de la página se convierte en una imagen.
redact-hidden = { $count ->
    [one] Un marcador o una propiedad del documento también contiene el texto marcado.
    [many] { $count } de marcadores o propiedades del documento también contienen el texto marcado.
   *[other] { $count } marcadores o propiedades del documento también contienen el texto marcado.
}
redact-remove-hidden = Eliminarlo también de ellos
redact-not-applied = No se aplicó.
redact-not-applied-because = No se aplicó: { $error }
redact-unchecked = No se aplicó: no se pudo comprobar el resultado ({ $error }).
redact-left = { $count ->
    [one] No se aplicó: no se pudo eliminar { $count } carácter bajo las marcas (“{ $sample }”). Puede que el texto esté dibujado de una forma que la herramienta de redacción aún no puede reescribir.
    [many] No se aplicó: no se pudieron eliminar { $count } de caracteres bajo las marcas (“{ $sample }”). Puede que el texto esté dibujado de una forma que la herramienta de redacción aún no puede reescribir.
   *[other] No se aplicó: no se pudieron eliminar { $count } caracteres bajo las marcas (“{ $sample }”). Puede que el texto esté dibujado de una forma que la herramienta de redacción aún no puede reescribir.
}
text-cant-set = No se puede componer { $chars } ni con { $font } ni con las fuentes estándar
text-box-cant-set = No se puede componer { $chars }: ninguna fuente de este ordenador lo tiene
text-substituted = La fuente incrustada { $font } no tiene { $chars }: se usa { $other } en su lugar
text-embedded = { $font } (incrustada)
text-not-embedded = { $font } (no incrustada: los lectores usan su propia fuente)
text-past-edge = Sobrepasa el borde del texto que lo rodea
text-click-block-mac = Haz clic en un párrafo o una línea para cambiar su texto; con ⌥, solo una línea
text-click-block = Haz clic en un párrafo o una línea para cambiar su texto; con { $alt }, solo una línea
text-line-only = Se cambia línea a línea: { $why }
text-split = Dividir antes de esta línea
text-join = Unir con el siguiente
text-wont-fit = No cabe en el espacio de abajo
text-fit = Ajustar ({ $size } pt)
text-fit-none = Ni una décima parte más pequeño cabe
text-overlap = Dejar que se superponga
text-close-up = Cerrar el espacio
signed-notice = Se detectaron firmas digitales sin verificar. Editar el contenido de las páginas las invalida.
signed-save-about = Guardar estos cambios invalidará las firmas digitales. Guarda una copia para conservar el original firmado.
signed-copy-name = { $name } (copia).pdf
ok = OK
saved-at = Guardado: { $time }
window-title-edited = { $name } — Editado — { $app }
save-failed = No se pudo guardar “{ $name }”
save-failed-about = El archivo está como estaba y tus cambios siguen aquí (y se conservan por si la aplicación se cierra). Vuelve a intentarlo o guarda una copia en otro lugar.
recovery-title = ¿Restaurar los cambios sin guardar?
recovery-about = { $app } se cerró antes de que se guardaran estos cambios. Al restaurarlos, se abren sin guardar para revisarlos, deshacerlos o guardarlos; los archivos no se modifican hasta que guardes.
recovery-changes-from = { $count ->
    [one] { $count } cambio de { $time }
    [many] { $count } de cambios de { $time }
   *[other] { $count } cambios de { $time }
}
recovery-restore = Restaurar
recovery-restore-anyway = Restaurar de todos modos
recovery-discard = Descartar
recovery-file-changed = El archivo ha cambiado desde entonces. Es posible que algunos cambios ya no se ajusten a él.
recovery-file-missing = El archivo se ha movido o eliminado.
recovery-partial-title = No se pudieron restaurar algunos cambios
recovery-failed-title = No se pudieron restaurar los cambios
recovery-reason-page = la página { $page } ya no existe
recovery-reason-gone = una nota, una imagen, un texto o un campo que modifican ya no están en el archivo
recovery-reason-changed = el archivo ha cambiado desde que se hicieron
recovery-reason-unreadable = el archivo no se puede abrir
recovery-own-changes = { $name } tiene sus propios cambios: guárdalos o descártalos y, después, restaura los demás
recovery-cant = No se pueden restaurar los cambios de { $name }: { $error }
recovery-none-apply = Ninguno de los cambios se puede aplicar a { $name } tal como está ahora
recovery-none-apply-because = Ninguno de los cambios se puede aplicar a { $name } tal como está ahora ({ $error })
recovery-some-apply = { $all ->
    [one] Cambio restaurado: { $done } de { $all }; el resto no se puede aplicar al archivo tal como está ahora ({ $error })
    [many] Cambios restaurados: { $done } de { $all }; los demás no se pueden aplicar al archivo tal como está ahora ({ $error })
   *[other] Cambios restaurados: { $done } de { $all }; los demás no se pueden aplicar al archivo tal como está ahora ({ $error })
}
ocr-preparing = Preparando el reconocimiento de texto (primera ejecución)…
ocr-running = Reconociendo texto…
ocr-failed = No se pudo reconocer el texto de esta página
ocr-web-downloading = Descargando el reconocimiento de texto
ocr-web-downloading-size = Descargando el reconocimiento de texto { $loaded } / { $total }
ocr-web-recognising = Reconociendo la página { $done } de { $total }
ocr-web-preparing = Preparando el PDF con búsqueda · { $done } de { $total }
ocr-web-saving = Guardando el PDF con búsqueda
ocr-web-download-failed = No se pudo descargar el reconocimiento de texto
ocr-web-offline = Comprueba tu conexión a internet y vuelve a intentarlo.
ocr-web-damaged = Un archivo llegó dañado.
ocr-web-page-failed = No se pudo leer esta página
ocr-web-save-failed = No se pudo guardar el PDF con búsqueda
ocr-web-find = Reconocer texto
ocr-recognize-all = Reconocer todas las páginas
ocr-recognize-page = Reconocer texto en esta página
ocr-save-searchable = Guardar PDF con búsqueda…
ocr-models-row-title = Modelos de reconocimiento
ocr-models-download = Descargar
ocr-models-try-again = Volver a intentarlo
ocr-models-ready = Descargado
ocr-models-percent = { $percent } %
ocr-models-downloading = Descargando el reconocimiento de texto… { $percent } %
ocr-models-failed = No se pudo descargar el reconocimiento de texto: { $reason }. Vuelve a intentarlo en Ajustes.
ocr-models-row-failed = No se pudo descargar: { $reason }.
ocr-models-offline = no hay conexión a internet
ocr-models-stopped = la descarga se detuvo (curl { $code })
ocr-models-no-curl = curl no está instalado
ocr-models-damaged = un archivo llegó dañado
link-not-opened = { $address } (sin abrir)
open-dialog-title = Abrir PDF
key-ctrl = Ctrl
key-alt = Alt
print-orientation = Elegir la orientación de impresión
print-orientation-about = El modo automático gira cada página para ajustarla al papel. Si cambias la orientación en el diálogo de impresión, se desactiva para este trabajo.
print-auto-orientation = Elegir automáticamente la orientación de impresión
print-preparing = Preparando la impresión…
print-refused = Este documento no permite imprimir
print-unavailable = La impresión aún no está disponible en este sistema; usa Guardar como PDF
print-no-dialog = No hay ningún cuadro de diálogo de impresión en este escritorio: guarda como PDF e imprime ese archivo
print-no-portal = No hay cuadro de diálogo de impresión (portal del escritorio)
print-failed = No se pudo imprimir
print-failed-about = Comprueba la impresora y vuelve a intentarlo, o guárdalo como PDF
cant-print = No se puede imprimir { $name }
print-document = Documento
print-save-title = Guardar como PDF
print-file-name = { $name } (impresión).pdf
print-same-file = Elige otro nombre: es el propio documento
print-cant-save = No se puede guardar { $name } como PDF
print-markups = Comentarios y marcas
print-as-image = Imprimir como imagen
print-on = Activado
print-off = Desactivado
general = General
language = Idioma
language-about = Los menús, botones y mensajes de la app
# Settings > General: saves edits to the file they came from once editing pauses (off by default).
auto-save = Guardar cambios automáticamente
auto-save-about = Unos segundos después de dejar de editar, los cambios se guardan en su archivo. Los documentos nuevos, los PDF firmados y las redacciones siguen esperando a Guardar.
language-system = Predeterminado del sistema
language-system-is = Predeterminado del sistema ({ $name })
cut = Cortar
paste = Pegar
learn-spelling = Aprender ortografía
no-guesses = No hay sugerencias
spellcheck = Revisar ortografía
spellcheck-languages = Idiomas de ortografía
minimize = Minimizar
maximize = Maximizar
restore = Restaurar
window-zoom = Zoom
bring-all-to-front = Traer todo al frente
start-dictation = Iniciar dictado…
emoji-and-symbols = Emoji y símbolos
about-app = Acerca de { $app }
services = Servicios
hide-app = Ocultar { $app }
hide-others = Ocultar otros
show-all = Mostrar todo
quit-app = Salir de { $app }
more-nested-lines = { $count ->
    [one] { $count } línea anidada más
    [many] { $count } de líneas anidadas más
   *[other] { $count } líneas anidadas más
}
open-link = Abrir enlace
copy-link = Copiar enlace
save-image-as = Guardar imagen como…
copy-image = Copiar imagen
copy-image-address = Copiar dirección de imagen
sounds = Sonidos
sounds-play = Reproducir sonidos
sounds-play-about = Sonidos breves y suaves en pocos momentos.
sounds-agent = Un agente toma o devuelve el control
sounds-agent-about = Notas ascendentes cuando un agente empieza a trabajar en una ventana; descendentes cuando termina o se detiene.
sounds-beep = Pitidos de scripts
sounds-beep-about = El sonido de alerta del sistema cuando un script de un documento pide un pitido.
scripts-setting = Ejecutar scripts de documentos
scripts-setting-about = Los formularios pueden comprobar lo que escribes, calcular totales y hacer preguntas. Los scripts se ejecutan aislados: no pueden acceder a tus archivos, y antes de imprimir o abrir un enlace se te pregunta.
scripts-off-notice = Este documento tiene scripts y los scripts de documentos están desactivados, así que puede que algunos de sus campos no respondan.
scripts-stopped-notice = Los scripts de este documento están detenidos, así que puede que algunos de sus campos no respondan.
scripts-failed-notice = Los scripts de este documento se han detenido: uno tardó demasiado o usó demasiada memoria.
scripts-turn-on = Activar
script-alert-title = Mensaje de «{ $file }»
script-response-title = «{ $file }» pregunta
script-from-document = De este documento, no de { $app }
script-password-hint = Tu respuesta va al script de este documento, no a { $app }.
script-continue = Continuar
script-dont-continue = No continuar
scripts-stop = Detener scripts
script-answer = Tu respuesta
scripts-paused = Este documento abrió demasiados diálogos, así que sus scripts están en pausa.
scripts-resume = Reanudar
script-link-title = ¿Abrir { $host }?
script-link-about = Los scripts de este documento quieren abrir { $link }.
# Under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
script-link-leak-warning = Esta dirección incluye texto de su formulario ({ $fields }). Abrirla compartirá esos datos con { $host }.
script-link-refused = Este documento intentó abrir un enlace que no es una dirección web o de correo electrónico. No se abrió.
script-reset-title = ¿Borrar los campos del formulario?
script-reset-about = Los scripts de este documento pidieron borrar lo que se ha rellenado. Puedes deshacerlo.
script-reset = Borrar campos
script-launch-refused = Este documento intentó abrir otro archivo o aplicación. No se abrió.
action-submit-auto-refused = Este documento intentó enviar el formulario a { $host } automáticamente. No se envió nada.
action-submit-http-refused = Este documento intentó enviar el formulario a { $host } sin cifrado. No se envió nada.
action-submit-private-refused = Este documento intentó enviar el formulario a una dirección local o privada ({ $host }). No se envió nada.
action-submit-scheme-refused = Este documento intentó enviar el formulario a una dirección no compatible. No se envió nada.
submit-title = ¿Enviar formulario a { $host }?
submit-about = Este documento quiere enviar datos de formulario a { $url }.
submit-fields-heading = Campos que se enviarán ({ $format })
submit-fields-empty = No hay campos rellenados.
submit-whole-heading = Qué se envía
submit-whole-pdf = Todo el documento (PDF)
submit-format-html = Formulario HTML
submit-format-fdf = FDF
submit-format-xfdf = XFDF
submit-send = Enviar formulario
submit-sending = Enviando formulario a { $host }…
submit-sent = Formulario enviado a { $host } (HTTP { $status }).
submit-http-error = No se pudo enviar el formulario a { $host }. El servidor devolvió HTTP { $status }.
submit-network-error = No se pudo enviar el formulario a { $host }. Revisa tu conexión e inténtalo de nuevo.
submit-private-error = No se envió el formulario a { $host }. Apunta a una dirección de red local o privada.
submit-web-cors-error = No se pudo confirmar si { $host } recibió el formulario. Este sitio no permite enviar formularios desde un navegador web.
field-invalid = Este campo no acepta lo que has escrito. Cámbialo o pulsa Esc para volver.
shortcuts-title = Atajos de teclado
shortcuts-search = Buscar atajos
shortcuts-no-match = Ningún comando coincide.
shortcuts-reset-all = Restablecer todo
shortcuts-reset-one = Restablecer
shortcuts-type = Escribe un atajo
shortcuts-none = Ninguno
shortcuts-row-label = Atajo para { $command }: { $keys }
shortcuts-set-by-macos = Definido por macOS
shortcuts-click-to-change = Haz clic y escribe el nuevo atajo
shortcuts-hint = { $esc } cancela, { $backspace } borra
shortcuts-swap = Intercambiar
shortcuts-bad-key = Usa una letra, un dígito o una tecla de función: esta tecla escribe un carácter que no está en todos los teclados.
shortcuts-add-mods-mac = Añade ⌘, ⌃ o ⌥.
shortcuts-add-mods = Añade { $ctrl } o { $alt }.
shortcuts-taken-system = { $keys } es del sistema ({ $owner }).
shortcuts-taken-command = { $keys } es de { $command }, en { $scope }. ¿Quieres intercambiarlos?
shortcuts-moves-around = { $keys } sirve para moverse por la ventana (Esc, Tab, F6), así que no puede ser un atajo.
previous-shortcut = Atajo anterior
next-shortcut = Atajo siguiente
show-tab-n = Mostrar pestaña { $n }
show-last-tab = Mostrar última pestaña
sys-windows-itself = Windows
sys-the-desktop = el escritorio
sys-hide = Ocultar
sys-minimize-all = Minimizar todo
sys-spotlight = Spotlight
sys-input-sources = Fuentes de entrada
sys-app-switcher = Selector de aplicaciones
sys-window-switcher = Selector de ventanas
sys-force-quit = Forzar salida
sys-screenshot = Captura de pantalla
sys-log-out = Cerrar sesión
sys-lock-screen = Bloquear pantalla
sys-full-screen = Pantalla completa
sys-dock = Dock
sys-voiceover = VoiceOver
sys-task-switcher = Selector de tareas
sys-windows = Windows
sys-close-window = Cerrar ventana
sys-window-menu = Menú Ventana
sys-start = Inicio
sys-task-manager = Administrador de tareas
sys-windows-security = Seguridad de Windows
sys-context-menu = Menú contextual
sys-system-areas = Áreas del sistema
sys-unmaximize = Restaurar
sys-move-window = Mover ventana
sys-resize-window = Cambiar tamaño de ventana
sys-power-off = Apagar equipo
sys-terminal = Terminal
sys-workspaces = Espacios de trabajo
about-tagline = Un lector de PDF rápido, gratuito y nativo.
about-version = Versión { $version }
about-copy-version = Copiar versión
about-copied = Copiado
about-built-on = { $count ->
    [one] Creado con hayro, vello, Rune y otro crate de código abierto.
    [many] Creado con hayro, vello, Rune y otros { $count } de crates de código abierto.
   *[other] Creado con hayro, vello, Rune y otros { $count } crates de código abierto.
}
about-website = Sitio web
about-source = Código fuente
about-licence = Licencia
about-acknowledgements = Agradecimientos
about-icon = Icono de { $app }
about-licence-text = { $app } es software libre, bajo la licencia MIT o Apache 2.0, a tu elección.
about-crates = { $count ->
    [one] Creado con un crate de código abierto, bajo su propia licencia:
    [many] Creado con { $count } de crates de código abierto, cada uno bajo su propia licencia:
   *[other] Creado con { $count } crates de código abierto, cada uno bajo su propia licencia:
}
about-back = Acerca de
check-for-updates = Buscar actualizaciones
restart-to-update = Reiniciar para actualizar
updates = Actualizaciones
updates-app-version = { $app } { $version }
updates-about = Las nuevas versiones se descargan en segundo plano y se instalan al reiniciar.
updates-web-about = Las nuevas versiones se descargan en segundo plano; Actualizar ahora vuelve a cargar la página con la nueva versión y antes pregunta por los cambios sin guardar.
updates-checking = Buscando actualizaciones…
updates-current = { $app } está al día.
updates-downloading = Descargando la versión { $version }…
updates-percent = { $percent } %
updates-ready-title = Una nueva versión de { $app } está lista
updates-out-title = Hay una nueva versión de { $app } disponible
updates-read-only = Ya está disponible la versión { $version }. { $app } no puede reemplazarse en su ubicación actual: descarga la nueva versión y muévela a Aplicaciones.
updates-not-installed = Ya está disponible la versión { $version }. Esta copia no se instaló con el instalador de { $app }, así que no puede reemplazarse: descarga la nueva versión.
updates-switch = La versión { $version } es la más reciente del canal { $channel }. Al cambiar, se descargará y se instalará cuando reinicies.
updates-switch-to = Cambiar a { $channel } { $version }
updates-failed-title = No se pudo comprobar si hay actualizaciones
updates-failed = No se pudo comprobar si hay actualizaciones: { $error }
updates-web-incomplete = la nueva versión no se descargó por completo
updates-try-again = Volver a intentarlo
updates-source = Esta copia se compiló a partir del código fuente, por lo que no busca actualizaciones.
updates-disabled = Las actualizaciones están desactivadas en esta sesión.
updates-managed = Tu organización gestiona las actualizaciones en este ordenador.
update-channel = Canal de actualizaciones
update-channel-about = El canal Estable recibe versiones probadas. El canal Dev recibe cada cambio en cuanto se integra, varias veces al día.
update-channel-stable = Estable
update-channel-dev = Dev
update-now = Actualizar ahora
download-update = Descargar actualización
updates-downloading-short = Descargando la actualización…
updates-downloading-percent = Descargando { $percent } %
updates-available = Ya está disponible la versión { $version }.
updates-ready-quit = La versión { $version } se instalará al salir o reiniciar. Los documentos que tengas abiertos se volverán a abrir.
updates-ready-ask = La versión { $version } está lista. Reinicia para instalarla; los documentos que tengas abiertos se volverán a abrir.
updates-ready-now = La versión { $version } se instalará ahora. Los documentos que tengas abiertos se volverán a abrir.
updates-ready-unsaved = La versión { $version } se instalará cuando hayas guardado los cambios. Los documentos que tengas abiertos se volverán a abrir.
updates-download-auto = Descargar actualizaciones automáticamente
updates-download-auto-about = Si esta opción está desactivada, se te avisará de las nuevas versiones y se descargarán cuando elijas “Actualizar ahora”.
updates-install = Instalar actualizaciones
updates-install-about = Los cambios sin guardar nunca se pierden: primero se te pedirá que los guardes.
updates-install-quit = Al salir o reiniciar
updates-install-ask = Preguntarme
updates-install-now = De inmediato si no hay cambios sin guardar
scan-new = Nuevo desde escáner…
scan-insert = Insertar desde escáner…
scan-row = Escanear
scan-scanner = Escáner
scan-add-address = Añadir por dirección…
scan-source = Origen
scan-feeder = Alimentador
scan-glass = Cristal
scan-two-sided = A doble cara
scan-options = Opciones de escaneo
scan-button = Escanear
scan-next-page = Escanear la siguiente página
scan-stop = Detener
scan-continue = Continuar
scan-try-again = Volver a intentarlo
scan-done = Listo
scan-back-sides = Escanear los reversos
scan-back-sides-hint = ¿Reversos? Da la vuelta a la pila tal como salió.
scan-backs-reversed = Reversos invertidos
scan-rescan-last = Volver a escanear la última página
scan-looking = Buscando escáneres…
scan-connecting = Conectando…
scan-warming-up = Calentando…
scan-paper-loaded = Papel cargado
scan-feeder-empty = Alimentador vacío
scan-on-glass = Coloca la página sobre el cristal
scan-next-on-glass = Coloca la siguiente página sobre el cristal
scan-scanning-page = Escaneando la página { $page }
scan-size = { $count ->
    [one] Una página · { $size }
    [many] { $count } de páginas · { $size }
   *[other] { $count } páginas · { $size }
}
scan-none-found = No se encontró ningún escáner
scan-help = ¿No encuentras tu escáner?
scan-help-title = ¿No encuentras tu escáner?
scan-help-on = ¿Está encendido y en esta red? Si es USB, ¿está conectado?
scan-help-driver = La mayoría de los escáneres de red no necesitan controlador. Los escáneres de documentos (ScanSnap, fi, Canon DR) necesitan el de su fabricante.
scan-help-address = O añádelo con la dirección que aparece en su panel o en la lista de tu router.
scan-help-looking = Seguimos buscando: si aparece un escáner, se seleccionará automáticamente.
scan-address-title = Dirección del escáner
scan-address-hint = Su dirección IP o URL, tal como aparece en su panel o en tu router.
scan-address-add = Añadir
scan-address-failed = No responde ningún escáner en esa dirección.
scan-jam = Atasco de papel. Retíralo, vuelve a colocar el resto y pulsa Continuar.
scan-jam-after = Atasco de papel después de la página { $page }. Retíralo, vuelve a colocar el resto y pulsa Continuar.
scan-double-feed = Puede que se hayan introducido dos hojas a la vez después de la página { $page }.
scan-cover-open = La tapa del escáner está abierta.
scan-no-paper = El alimentador está vacío.
scan-in-use = Otra sesión está usando el escáner ({ $owner }).
scan-busy = El escáner está ocupado.
scan-offline = { $name } no responde.
scan-failed = El escaneo se detuvo: { $reason }
scan-count = { $fronts } anversos, { $backs } reversos: comprueba el orden.
scan-replaces = El siguiente escaneo sustituye la página { $page }.
scan-replaces-pages = El siguiente escaneo sustituye las páginas { $first } y { $last }.
scan-blanks = { $count ->
    [one] Se eliminó una página en blanco
    [many] Se eliminaron { $count } de páginas en blanco
   *[other] Se eliminaron { $count } páginas en blanco
}
scan-restore = Restaurar
scan-untitled = Escaneo { $date } { $time }
scan-saving-waits = { $count ->
    [one] Reconociendo texto antes de guardar · queda una página
    [many] Reconociendo texto antes de guardar · quedan { $count } de páginas
   *[other] Reconociendo texto antes de guardar · quedan { $count } páginas
}
scan-colour = Color
scan-colour-auto = Automático
scan-colour-colour = Color
scan-colour-grey = Gris
scan-colour-bw = B/N
scan-paper = Tamaño del papel
scan-paper-auto = Automático
scan-paper-a4 = A4
scan-paper-letter = Carta
scan-paper-legal = Legal
scan-resolution = Resolución
scan-dpi = { $dpi } dpi
scan-straighten = Enderezar y recortar
scan-upright = Poner las páginas derechas
scan-remove-blank = Eliminar las páginas en blanco
scan-recognize = Reconocer texto
scan-keep-images = Conservar las imágenes del escáner
scan-remembered = Se recuerda para { $name }
rescan-pages = { $count ->
    [one] Volver a escanear la página
    [many] Volver a escanear { $count } de páginas
   *[other] Volver a escanear { $count } páginas
}
insert-after-page = Insertar después de la página { $page }
insert-before-page = Insertar antes de la página { $page }
insert-between = Insertar entre { $before } y { $after }
insert-blank = Página en blanco
insert-file = Desde archivo…
insert-scanner = Desde escáner…
scope-selected = { $count ->
    [one] Seleccionada
   *[other] { $count } seleccionadas
}
pages-interleave = Intercalar
pages-interleave-reversed = Intercalar (reversos invertidos)
pages-deinterleave = Desintercalar
sys-working = Trabajando
sys-needs-attention = Requiere atención
sys-unread = Sin leer
sys-failed = Falló
sys-loading = Cargando
sys-search = Buscar
sys-search-named = Buscar en { $name }
sys-zoom-to-fit = Ajustar a la ventana
key-shift = Mayús
key-super = Super
key-win = Win
key-space = Espacio
key-return = Intro
key-tab = Tab
key-esc = Esc
key-backspace = Retroceso
key-delete = Supr
key-insert = Insert
key-home = Inicio
key-end = Fin
key-page-up = Re Pág
key-page-down = Av Pág
key-left = Izquierda
key-right = Derecha
key-up = Arriba
key-down = Abajo
mobile-open-a-pdf = Abrir un PDF
mobile-nothing-to-read = Aún no hay nada que leer
mobile-nothing-to-read-body-scan = Abre un PDF o escanea un documento en papel. Lo que abras se queda aquí, en la página donde lo dejaste.
mobile-try-sample = Probar un ejemplo
mobile-default-offer = Abre PDF de otras apps con { $app }
mobile-set-up = Configurar
mobile-recent = Recientes
mobile-scans = Escaneos
mobile-password-protected = Protegido con contraseña
mobile-settings = Ajustes
mobile-general = General
mobile-appearance = Apariencia
mobile-appearance-system = Sistema
mobile-appearance-light = Claro
mobile-appearance-dark = Oscuro
mobile-theme-colour = Color del tema
mobile-theme-colour-black-and-white = Blanco y negro
mobile-theme-colour-verdigris = Verdete
mobile-theme-colour-harbor = Puerto
mobile-theme-colour-lagoon = Laguna
mobile-theme-colour-sage = Salvia
mobile-theme-colour-lavender = Lavanda
mobile-theme-colour-rose = Rosa
mobile-theme-colour-clay = Arcilla
mobile-theme-colour-slate = Pizarra
mobile-theme-colour-heather = Brezo
mobile-default-reader = Lector de PDF predeterminado
mobile-default-reader-is = { $app } abre los archivos PDF.
mobile-default-reader-other = Otra app abre los archivos PDF. Abre sus ajustes y borra sus valores predeterminados.
mobile-default-reader-ask = Android pregunta qué app abre los archivos PDF.
mobile-reading = Lectura
mobile-dim-pages-dark = Atenuar páginas en modo oscuro
mobile-dim-pages-about = Reduce el brillo del papel blanco.
mobile-fit = Ajustar
mobile-fit-width-choice = Ancho
mobile-fit-page-choice = Página
mobile-keep-screen-on = Mantener la pantalla encendida
mobile-saved-signatures = Firmas guardadas
mobile-signatures-kept = { $count ->
    [one] { $count } guardada en este dispositivo
    [many] { $count } guardadas en este dispositivo
   *[other] { $count } guardadas en este dispositivo
}
mobile-no-signatures = Aún no hay ninguna. Las firmas que guardes al firmar aparecerán aquí.
mobile-sounds = Sonidos y respuesta háptica
mobile-play-sounds = Reproducir sonidos
mobile-play-sounds-about = Sonidos breves y suaves. El modo silencioso los apaga.
mobile-sound-page-added = Página añadida por la captura automática
mobile-sound-page-added-about = Una nota suave cuando se toma una página sin tocar la pantalla.
mobile-haptics = Respuesta háptica
mobile-haptics-about = Toques que se sienten al escanear o mover una página.
mobile-storage = Almacenamiento
mobile-page-images = Imágenes de páginas y miniaturas
mobile-troubleshooting = Solución de problemas
mobile-debug-logs = Registros de depuración
mobile-debug-logs-about = Más detalle en el registro para ayudar a encontrar un problema
mobile-share-log = Compartir archivo de registro
mobile-log-empty = Aún no hay nada registrado. Activa Registros de depuración y vuelve a intentarlo.
mobile-about = Acerca de
mobile-version = Versión
mobile-licences = Licencias de código abierto
mobile-licence-text = { $app } es software libre, bajo la licencia MIT o Apache 2.0, a tu elección.
mobile-crates = { $count ->
    [one] Creado con un crate de código abierto, bajo su propia licencia:
    [many] Creado con { $count } de crates de código abierto, cada uno bajo su propia licencia:
   *[other] Creado con { $count } crates de código abierto, cada uno bajo su propia licencia:
}
mobile-recent-meta = Página { $page } de { $count }
mobile-page-count = { $count ->
    [one] { $count } página
    [many] { $count } de páginas
   *[other] { $count } páginas
}
mobile-just-now = Ahora mismo
mobile-remove-recent = Quitar de recientes
mobile-removed-recent = Quitado de recientes
mobile-scan-deleted = Escaneo eliminado
mobile-rename = Renombrar…
mobile-rename-title = Renombrar
mobile-file-name = Nombre
mobile-name-empty = Introduce un nombre.
mobile-name-characters = Un nombre no puede contener { $chars }.
mobile-name-taken = Ya hay un archivo llamado «{ $name }».
mobile-name-taken-title = «{ $name }» ya existe
mobile-name-taken-about = ¿Quieres reemplazarlo o conservar ambos?
mobile-replace = Reemplazar
mobile-keep-both = Conservar ambos
mobile-cant-rename = No se puede renombrar este archivo
mobile-cant-rename-about = El lugar donde está guardado no permite renombrarlo. Guarda una copia con otro nombre.
mobile-remove = Quitar
mobile-tab-recents = Recientes
mobile-tab-all-pdfs = Todos los PDF
mobile-scans-empty = Aquí aparecerán los documentos que escanees y guardes como PDF.
mobile-clear-search = Borrar búsqueda
mobile-search-results = { $count ->
    [one] { $count } PDF encontrado
    [many] { $count } de PDF encontrados
   *[other] { $count } PDF encontrados
}
mobile-all-pdfs-about = Consulta todos los PDF de este dispositivo o solo los de una carpeta que elijas.
mobile-all-pdfs-about-ios = iOS solo deja que una app vea las carpetas que elijas. Añade una para ver aquí sus PDF.
mobile-all-pdfs-list-all = Mostrar todos los PDF
mobile-all-pdfs-add-folder = Añadir carpeta
mobile-all-pdfs-folders = Carpetas…
mobile-all-pdfs-folders-title = Carpetas
mobile-all-pdfs-folders-about = Aquí se muestran sus PDF. Quitar una carpeta la elimina de esta lista; sus archivos se quedan donde están.
mobile-all-pdfs-search = Buscar PDF
mobile-all-pdfs-sort = Ordenar
mobile-sort-name = Nombre
mobile-sort-date = Fecha de modificación
mobile-sort-size = Tamaño
mobile-sort-folder = Carpeta
mobile-sort-ascending = Ascendente
mobile-sort-descending = Descendente
mobile-all-pdfs-none = No se han encontrado PDF.
mobile-all-pdfs-no-match = Ningún PDF coincide con «{ $query }».
mobile-more = Más
mobile-back = Atrás
mobile-search = Buscar
mobile-search-hint = Buscar en el documento
mobile-close-search = Cerrar búsqueda
mobile-previous-match = Coincidencia anterior
mobile-next-match = Coincidencia siguiente
mobile-match-count = { $current } de { $count }
mobile-no-matches = Sin coincidencias
mobile-replace-toggle = Reemplazar
mobile-replace-with = Reemplazar por
mobile-replace-match = Reemplazar
mobile-replace-all = Reemplazar todo
mobile-replaced = { $count ->
    [one] Reemplazada: { $count }
   *[other] Reemplazadas: { $count }
}
mobile-not-replaced = { $count ->
   *[other] Sin reemplazar: { $count }
}
mobile-show-details = Mostrar detalles
mobile-replace-skipped-layout = { $count ->
    [one] { $count } coincidencia no se pudo reemplazar sin cambiar el diseño de su línea
   *[other] { $count } coincidencias no se pudieron reemplazar sin cambiar el diseño de sus líneas
}
mobile-replace-skipped-lines = { $count ->
    [one] { $count } coincidencia ocupa dos líneas
   *[other] { $count } coincidencias ocupan dos líneas
}
mobile-replace-skipped-styles = { $count ->
    [one] { $count } coincidencia mezcla estilos de texto
   *[other] { $count } coincidencias mezclan estilos de texto
}
mobile-replace-skipped-text = { $count ->
    [one] { $count } coincidencia está en texto que aún no se puede editar
   *[other] { $count } coincidencias están en texto que aún no se puede editar
}
mobile-replace-skipped-other = { $count ->
    [one] { $count } coincidencia no se pudo reemplazar limpiamente
   *[other] { $count } coincidencias no se pudieron reemplazar limpiamente
}
mobile-replace-pages = { $count ->
    [one] página { $pages }
   *[other] páginas { $pages }
}
mobile-replace-menu = Reemplazar…
mobile-searching = Buscando…
mobile-finding = Buscando…
mobile-contents = Contenido
mobile-pages = Páginas
mobile-outline = Esquema
mobile-page-of = { $page } / { $count }
mobile-page-of-count = Página { $page } de { $count }
mobile-page = Página { $page }
mobile-go-to-page = Ir a página
mobile-go = Ir
mobile-done = Listo
mobile-ok = OK
mobile-page-number = Número de página, de 1 a { $count }
mobile-share = Compartir
mobile-copy = Copiar
mobile-opening = Abriendo “{ $name }”…
mobile-cant-open = No se puede abrir “{ $name }”
mobile-cant-open-body = { $reason }. Vuelve a abrirlo desde donde está guardado o abre otro archivo.
mobile-open-another = Abrir otro archivo
mobile-gone = Puede que se haya movido o eliminado, o que la app de la que procede ya no nos permita leerlo
mobile-document = Documento
mobile-error-encrypted = Está cifrado de una forma que esta app no puede abrir.
mobile-error-io = No se ha podido leer el archivo.
mobile-error-invalid = No es un PDF que esta app pueda leer.
mobile-error-other = Se ha producido un error al leerlo ({ $error }).
mobile-password-title = “{ $name }” está protegido
mobile-password-body = Introduce su contraseña para abrirlo.
mobile-password = Contraseña
mobile-password-empty = Introduce la contraseña
mobile-password-wrong = Esa contraseña no lo abrió. Inténtalo de nuevo.
mobile-open = Abrir
mobile-language = Idioma
mobile-dark-pages = Páginas oscuras
mobile-dark-pages-about = Muestra texto claro sobre papel oscuro sin modificar el archivo.
use-dark-pages = Usar páginas oscuras
dark-pages-default = Páginas oscuras por defecto
mobile-dim-pages = Atenuar páginas
mobile-matches = Coincidencias
mobile-show-matches = Mostrar todas las coincidencias
mobile-from = De { $place }
mobile-open-location = Abrir ubicación
mobile-print = Imprimir
mobile-next-page = Página siguiente
mobile-previous-page = Página anterior
mobile-fit-page = Ajustar a la página
mobile-fit-width = Ajustar al ancho
mobile-choose-again = Elegir el archivo de nuevo
mobile-try-again = Reintentar
mobile-moved = Ya no está donde estaba. Vuelve a abrirlo desde Archivos.
mobile-find = Buscar…
mobile-find-next = Buscar siguiente
mobile-find-previous = Buscar anterior
mobile-zoom-in = Acercar
mobile-zoom-out = Alejar
mobile-show-sidebar = Mostrar barra lateral
mobile-hide-sidebar = Ocultar barra lateral
mobile-resize-sidebar = Cambiar el tamaño de la barra lateral
mobile-open-in-new-window = Abrir en una ventana nueva
mobile-move-to-new-window = Mover a una ventana nueva
mobile-move-tab-left = Mover a la izquierda
mobile-move-tab-right = Mover a la derecha
mobile-look-up = Consultar
mobile-select-all = Seleccionar todo
mobile-link-to-page = Enlace a la página { $page }
mobile-link-to-site = Enlace a { $site }
mobile-print-dialog = Imprimir…
mobile-copy-page-text = Copiar texto de la página
mobile-export-to-word = Exportar a Word
mobile-share-pages = Compartir páginas…
mobile-export-to-excel = Exportar a Excel
mobile-show-in-files = Mostrar en Archivos
mobile-in-folder = En “{ $folder }”
mobile-match-total = { $count ->
    [one] { $count } coincidencia
    [many] { $count } de coincidencias
   *[other] { $count } coincidencias
}
mobile-open-from-files = Abrir desde Archivos…
mobile-no-access = Puede que esta app ya no pueda leerlo ahí. Vuelve a abrirlo desde Archivos.
mobile-damaged = Está dañado o no es un PDF.
mobile-truncated = Está cortado: ninguna de sus páginas está en la parte que queda.
mobile-highlight = Resaltar
mobile-underline = Subrayar
mobile-strike-through = Tachar
mobile-strike = Tachar
mobile-ink = Tinta
mobile-note = Nota
mobile-rectangle = Rectángulo
mobile-arrow = Flecha
mobile-text-box = Cuadro de texto
mobile-text-unsupported = Este texto usa letras que ninguna fuente de este dispositivo puede mostrar.
mobile-colour = Color
mobile-colour-yellow = Amarillo
mobile-colour-green = Verde
mobile-colour-blue = Azul
mobile-colour-purple = Morado
mobile-colour-red = Rojo
mobile-colour-black = Negro
mobile-undo = Deshacer
mobile-redo = Rehacer
mobile-edit-text = Editar texto
mobile-delete = Eliminar
mobile-search-text-and-commands = Buscar texto y comandos
mobile-commands = Comandos
mobile-add-note = Añadir nota
mobile-add-text-box = Añadir cuadro de texto
mobile-add-image = Añadir imagen…
mobile-rotate-left = Girar a la izquierda
mobile-rotate-right = Girar a la derecha
mobile-extract-pages = Extraer páginas…
mobile-delete-pages = Eliminar páginas
mobile-duplicate-pages = Duplicar páginas
mobile-page-no-text = No hay texto en esta página
mobile-text-options = Opciones de texto
mobile-text-size = Tamaño del texto
mobile-size-from-system = El tamaño parte del tamaño de texto del sistema
mobile-serif = Serif
mobile-sans = Sans
mobile-theme-auto = Auto
mobile-sepia = Sepia
mobile-figure-page = Figura, página { $page }
mobile-table-page = Tabla, página { $page }
mobile-as-text = Como texto
mobile-as-on-page = Como en la página
mobile-show-on-page = Mostrar en la página
mobile-footnote = Nota al pie { $n }
mobile-no-headings = No se encontraron encabezados
mobile-reading-mode = Modo de lectura
mobile-page-form = Esta página es un formulario: rellénalo en la página
mobile-insert-blank-page = Insertar página en blanco
mobile-stamp = Sello
mobile-add-stamp = Añadir sello
mobile-watermark = Marca de agua
mobile-stamp-text = Texto
mobile-stamp-text-help = Se rellenan { $number }, { $total } y { $file }.
mobile-stamp-text-needed = Escribe el texto del sello.
mobile-stamp-position = Posición
mobile-at-top-left = Arriba a la izquierda
mobile-at-top = Arriba
mobile-at-top-right = Arriba a la derecha
mobile-at-left = Izquierda
mobile-at-centre = Centro
mobile-at-right = Derecha
mobile-at-bottom-left = Abajo a la izquierda
mobile-at-bottom = Abajo
mobile-at-bottom-right = Abajo a la derecha
mobile-stamp-size = Tamaño
mobile-stamp-opacity = Opacidad
mobile-stamp-all-pages = Todas las páginas
mobile-stamp-selected-pages = { $count ->
    [one] Página seleccionada
    [many] { $count } de páginas seleccionadas
   *[other] { $count } páginas seleccionadas
}
mobile-stamp-cant-set = Algunos de estos caracteres no se pueden estampar: la fuente del sello solo tiene letras de Europa occidental.
mobile-go-to-page-number = Ir a la página { $page }
mobile-repaired-notice = Este archivo estaba dañado. { $app } lo ha reparado para mostrarlo; el archivo en el disco no ha cambiado.
mobile-edited = Editado
mobile-save-failed = No se pudo guardar “{ $name }”
mobile-save-failed-about = El archivo está como estaba y tus cambios siguen aquí (y se conservan por si la aplicación se cierra). Vuelve a intentarlo o guarda una copia en otro lugar.
mobile-discard = Descartar
mobile-text = Texto
mobile-add = Añadir
mobile-save-read-only = No se puede modificar donde está. Guarda una copia para conservar tus cambios; mientras tanto, se mantienen aquí.
mobile-leave-anyway = Salir de todos modos
mobile-sign = Firmar
mobile-signatures = Firmas
mobile-sign-new = Nueva firma
mobile-sign-new-about = Dibújala, escríbela o usa una foto de tu firma. Se coloca en la página tal como la ves aquí.
mobile-sign-draw = Dibujo
mobile-sign-type = Texto
mobile-sign-image = Imagen
mobile-sign-here = Firma aquí
mobile-sign-pad = Área de firma
mobile-sign-ink = Tinta
mobile-sign-your-name = Tu nombre
mobile-sign-image-note = Se quita el papel; solo se coloca la tinta.
mobile-sign-save = Guardar firma
mobile-sign-need-drawing = Primero dibuja tu firma en el recuadro.
mobile-sign-need-name = Primero escribe tu nombre.
mobile-sign-need-image = Primero elige una imagen de tu firma.
mobile-sign-delete = Eliminar firma
mobile-clear = Borrar
mobile-sign-kept = Solo se guardan en este dispositivo.
mobile-sign-from-photos = Desde Fotos
mobile-sign-from-files = Desde Archivos
mobile-signature-n = Firma { $n }
mobile-delete-signature = Eliminar firma
mobile-kept-on-device = Se guarda solo en este dispositivo.
mobile-new-signature = Nueva firma
mobile-signature-from = Origen de la firma
mobile-draw = Dibujar
mobile-type = Texto
mobile-image = Imagen
mobile-sign-name = Nombre
mobile-your-name = Tu nombre
mobile-signature-pad = Área de firma
mobile-typed-empty = Tu nombre, como firma
mobile-image-empty = Una foto o un escaneo de tu firma sobre papel claro
mobile-image-note = Se quita el papel; solo se coloca la tinta.
mobile-choose-image = Elegir imagen…
mobile-save-signature = Guardar firma
mobile-not-a-picture = No se puede leer esa imagen. Prueba con otra.
mobile-form-certified = Este documento está certificado: rellenar su formulario puede invalidar la certificación
mobile-form-certified-locked = Este documento está certificado contra cualquier cambio: rellenar su formulario invalida la certificación
mobile-previous-field = Campo anterior
mobile-next-field = Campo siguiente
mobile-choice-other = Otro
mobile-scan-document = Escanear un documento
mobile-scan-pages = Escanear páginas
mobile-scan-new-pdf = PDF nuevo en Escaneos
mobile-scan-after-page = Tras la página { $page } · { $name }
mobile-close = Cerrar
mobile-torch = Linterna
mobile-capture-page = Capturar página
mobile-auto = Auto
mobile-auto-capture = Captura automática
mobile-on = Activado
mobile-off = Desactivado
mobile-line-up-page = Encuadra la página
mobile-hold-steady = Mantenlo quieto
mobile-page-found = Página detectada
mobile-move-closer = Acércate
mobile-pages-captured = { $count ->
    [one] { $count } página capturada
    [many] { $count } de páginas capturadas
   *[other] { $count } páginas capturadas
}
mobile-keep-scanning = Seguir escaneando
mobile-crop = Recortar
mobile-rotate = Girar
mobile-retake = Repetir
mobile-text-mode = Texto
mobile-colour-mode = Color
mobile-add-pages = { $count ->
    [one] Añadir { $count } página a { $name }
    [many] Añadir { $count } de páginas a { $name }
   *[other] Añadir { $count } páginas a { $name }
}
mobile-save-as-pdf = Guardar como PDF
mobile-scanned-page = Página { $page }, escaneada, { $size }
mobile-reset = Restablecer
mobile-pages-added = { $count ->
    [one] { $count } página añadida
    [many] { $count } de páginas añadidas
   *[other] { $count } páginas añadidas
}
mobile-unfinished-scan = Escaneo sin terminar
mobile-scan-for = { $count ->
    [one] { $count } página para { $name }
    [many] { $count } de páginas para { $name }
   *[other] { $count } páginas para { $name }
}
mobile-resume-scan = Reanudar escaneo
mobile-camera-off = El acceso a la cámara está desactivado. Actívalo en Ajustes.
mobile-open-settings = Abrir ajustes
mobile-camera-failed = No se pudo usar la cámara. Inténtalo de nuevo.
mobile-scan-not-saved = { $count ->
    [one] No se pudo guardar. Se conserva tu página.
    [many] No se pudo guardar. Se conservan tus { $count } de páginas.
   *[other] No se pudo guardar. Se conservan tus { $count } páginas.
}
mobile-getting-ocr = Descargando el reconocimiento de texto · { $percent } %
mobile-scan-untitled = Escaneo { $date } { $time }
mobile-page-not-kept = No se pudo guardar esa página. Libera espacio y vuelve a tomarla.
mobile-camera-usage = Para escanear páginas en PDF. Las fotos se quedan en la app.
mobile-corner-top-left = Esquina superior izquierda
mobile-corner-top-right = Esquina superior derecha
mobile-corner-bottom-right = Esquina inferior derecha
mobile-corner-bottom-left = Esquina inferior izquierda
mobile-scan-write-failed = No se pudo guardar. Comprueba el espacio en este dispositivo e inténtalo de nuevo.

## Agents working in the window (OpenCode, and other apps through MCP).

agents-undo-title = Deshacer edición de { $agent }: { $label }
agents-working = { $agent } está trabajando en { $document }
agents-stopped = Has detenido a { $agent }. Se conservan sus cambios.
agents-stop = Detener
agents-resume = Reanudar
agents-undo-changes = Deshacer sus cambios
agents-step-reading = Leyendo
agents-step-marking = Marcando
agents-step-redacting = Aplicando redacciones
agents-step-turning = Girando páginas
agents-step-arranging = Organizando páginas
agents-step-writing = Escribiendo
agents-in-document = Trabajando en { $document }
agents-waiting-password = Esperando la contraseña
agents-stopped-step = Detenido
agents-failed = No se pudo terminar
agents-dismiss = Descartar
agents-said = { $agent }: { $step }
agents-section = Agentes
agents-opencode = OpenCode
agents-beta = Beta
agents-opencode-about = Permite que el agente de OpenCode trabaje en esta ventana: abrir, leer, señalar cosas, resaltar y guardar. Ves lo que hace y puedes detenerlo.
agents-opencode-connected = Conectado. El agente de OpenCode puede trabajar en esta ventana.
agents-opencode-not-running = Conectado. OpenCode no se está ejecutando; su agente podrá trabajar aquí cuando se inicie.
agents-opencode-too-old = Esta versión de OpenCode ({ $version }) aún no puede conectarse a apps. Actualízala a la 2.3.1 o posterior.
agents-opencode-not-installed = OpenCode no está instalado. Con él, su agente puede trabajar con tus PDF en esta ventana.
agents-opencode-not-ours = La dirección que registró OpenCode no pertenece a un OpenCode ejecutado con tu usuario, así que no se le envía nada.
agents-connect = Conectar
agents-disconnect = Desconectar
agents-get-opencode = Obtener OpenCode
agents-update-opencode = Actualizar OpenCode
agents-local = Otras apps
agents-local-switch = Permitir que otras apps controlen { $app } (MCP)
agents-local-about = Permite que otras apps controlen { $app } (MCP): Claude, Cursor, Codex y otras lo inician como servidor. Configúralas con “Copiar configuración”.
agents-local-connected = Apps conectadas: { $count }
agents-copy-setup = Copiar configuración
agents-copy-claude = Para Claude Desktop
agents-copy-cursor = Para Cursor
agents-copy-codex = Para Codex
agents-copy-json = Como JSON
agents-working-now = { $agent } está trabajando ahora.
agents-local-off-error = El servidor MCP de { $app } está desactivado. Activa “Permitir que otras apps controlen { $app }” en Ajustes de { $app }, en Agentes, y vuelve a intentarlo.
agents-local-not-listening = { $app } no inició su servidor MCP a tiempo. Abre { $app }, revisa Ajustes, en Agentes, y vuelve a intentarlo.
agents-offer-title = Usar { $app } con OpenCode
agents-offer-about = OpenCode está en este equipo. Conéctalo y su agente podrá abrir, leer y resaltar tus PDF en esta ventana mientras miras.
agents-connecting = Conectando con OpenCode…
agents-connecting-about = Buscando OpenCode en este equipo.
agents-connected-title = Todo listo
agents-connected-about = Ya puedes hablar con OpenCode y dejar que controle { $app }.
agents-connect-failed = No se pudo conectar con OpenCode
agents-opencode-not-started = OpenCode no se está ejecutando. Inícialo y se conectará solo, o vuelve a intentarlo.
agents-connect-silent = OpenCode no respondió. Comprueba que se esté ejecutando y vuelve a intentarlo.
agents-open-settings = Abrir ajustes
agents-try-again = Volver a intentarlo
agents-stop-menu = Detener el agente
agents-resume-menu = Reanudar el agente
setup-title = Instalación de { $name }
setup-tagline = Un lector de PDF rápido
desktop-generic-name = Lector de PDF
setup-install = Instalar
setup-uninstall = Desinstalar
setup-try-again = Volver a intentarlo
setup-close = Cerrar
setup-closing = Cerrando { $name }…
setup-installing = Instalando… { $percent } %
setup-finishing = Preparando { $name }…
setup-checking = Windows está comprobando { $name } (solo esta vez)…
setup-removing = Eliminando { $name }…
setup-uninstall-note = Tus ajustes y documentos se conservan.
setup-removed = Se ha eliminado { $name }. Tus ajustes se conservan.
setup-still-running = { $name } sigue abierto. Ciérralo y vuelve a intentarlo.
setup-empty = Este instalador no contiene ninguna app. Vuelve a descargarlo.
setup-failed = No se pudo instalar: { $reason }
setup-remove-failed = No se pudo eliminar: { $reason }
default-app = Lector de PDF predeterminado
default-app-is = { $name } abre los archivos PDF.
default-app-other = Otra app abre los archivos PDF.
default-app-other-windows = Otra app abre los archivos PDF. En Windows, solo tú puedes cambiarlo, desde Configuración.
default-app-set = Establecer como predeterminado
default-app-choose = En Aplicaciones predeterminadas, elige { $name } para los archivos .pdf.
default-app-failed = No se pudo establecer { $name } como lector de PDF: { $reason }
default-app-toast = Abrir los PDF con { $name }
default-app-toast-about = Ahora los archivos PDF se abren en otra app.
ocr-models = Reconocimiento de texto
ocr-models-about = Lee mejor los escaneos. 31 MB, se descarga la primera vez que se necesita.
all-commands = Todos los comandos…
mark-up = Marcado
draw = Dibujar
text-box = Añadir texto
add-text-box = Añadir cuadro de texto
add-note = Añadir nota
more = Más
more-add = Añadir
more-document = Documento
tool-options = Opciones de { $name }
pen = Lápiz
show-tool-labels = Mostrar nombres de herramientas
large-toolbar-icons = Iconos grandes
search-commands = Buscar comandos
no-commands = Ningún comando coincide
rotate = Girar
tools-add-help = Arrastra a la barra de herramientas o haz clic para añadir { $name }
tools-customize-note = Arrastra herramientas a la barra o fuera de ella.
pages-selected = { $count ->
    [one] { $count } página
    [many] { $count } de páginas
   *[other] { $count } páginas
}
mobile-manual = Manual
mobile-scan-page-added = Página { $page } añadida
mobile-move-left = Mover a la izquierda
mobile-move-right = Mover a la derecha
mobile-delete-page = Eliminar página
mobile-straightening = Enderezando…
mobile-scan-size = { $size } · con búsqueda
mobile-scan-size-unsearchable = { $size } · sin búsqueda
mobile-scan-unread = No se pudo descargar el reconocimiento de texto, así que este escaneo no tendrá búsqueda. Conéctate a internet e inténtalo de nuevo.
mobile-colour-mode-label = Modo de color
mobile-tip-dark = Más luz ayudará
mobile-tip-dark-action = Encender la luz
mobile-tip-dark-no-torch = Busca más luz
mobile-tip-moving = Mantén el teléfono quieto
mobile-tip-contrast = Prueba una superficie más oscura
mobile-tip-partial = Aléjate un poco
agents-opencode-server-old = OpenCode está actualizado ({ $installed }), pero su servidor en segundo plano aún ejecuta la versión anterior ({ $running }). Reinicia el servidor para conectar; las sesiones abiertas de OpenCode se reconectarán.
agents-restart-server = Reiniciar el servidor de OpenCode
agents-updating-opencode = Actualizando OpenCode…
agents-restarting-server = Reiniciando el servidor de OpenCode…
agents-update-failed = No se pudo actualizar OpenCode: { $reason }
agents-restart-failed = No se pudo reiniciar el servidor de OpenCode: { $reason }

mobile-pen = Lápiz
mobile-highlight-hint = Arrastra sobre el texto para resaltarlo
mobile-note-hint = Toca donde va la nota
mobile-text-box-hint = Toca donde va el texto
mobile-nothing-to-undo = Nada que deshacer
mobile-text-line-only = Se cambia línea a línea: { $why }
mobile-text-one-line = Editar solo una línea
mobile-text-split = Dividir antes de esta línea
mobile-text-join = Unir con el siguiente
mobile-text-wont-fit = No cabe en el espacio de abajo
mobile-text-fit = Ajustar ({ $size } pt)
mobile-text-fit-none = Ni una décima parte más pequeño cabe
mobile-text-overlap = Dejar que se superponga
mobile-text-close-up = Cerrar el espacio
mobile-text-saved-signed = Guardado como actualización
mobile-text-saved-signed-about = El archivo está firmado, así que el texto reemplazado sigue en su historial.
mobile-text-not-editable = Este texto no se puede editar
mobile-text-substituted = { $count ->
    [one] { $count } carácter no está en { $font }: se compone en { $other }
    [many] { $count } de caracteres no están en { $font }: se componen en { $other }
   *[other] { $count } caracteres no están en { $font }: se componen en { $other }
}
mobile-text-cant-set = { $count ->
    [one] { $count } carácter no se puede componer: ni { $font } ni las fuentes estándar lo tienen
    [many] { $count } de caracteres no se pueden componer: ni { $font } ni las fuentes estándar los tienen
   *[other] { $count } caracteres no se pueden componer: ni { $font } ni las fuentes estándar los tienen
}
mobile-select = Seleccionar
mobile-select-pages = Seleccionar páginas
mobile-insert-after-page = Insertar después de la página { $page }
mobile-blank-page = Página en blanco
mobile-insert-file = Desde archivo…
mobile-select-page-range = Seleccionar páginas { $from }–{ $to }
mobile-select-one-page = Seleccionar la página { $page }
mobile-extract = Extraer
mobile-extract-more = Extraer…
mobile-extracted-name = { $count ->
    [one] { $name }, página { $pages }
    [many] { $name }, páginas { $pages }
   *[other] { $name }, páginas { $pages }
}
mobile-extracted = Se guardó “{ $name }”
mobile-keep-one-page = Un documento necesita al menos una página
mobile-couldnt-change-pages = No se pudieron cambiar las páginas
mobile-couldnt-delete-pages = No se pueden eliminar todas las páginas
mobile-couldnt-add-file = No se pudo añadir “{ $name }”
mobile-couldnt-save-pages = No se pudieron guardar las páginas
mobile-couldnt-share-pages = No se pudieron compartir las páginas
mobile-couldnt-export = No se pudo exportar el documento
mobile-couldnt-keep-text-box = No se pudo conservar el cuadro de texto
mobile-as-it-was = El documento no ha cambiado. Inténtalo de nuevo.
mobile-tool-options = Opciones de { $name }
mobile-restored-first = Se han restaurado los cambios de la última vez. Vuelve a intentarlo.
mobile-insert-failed = No se pudieron añadir páginas de “{ $name }”
mobile-details = Detalles

reading-mode = Modo lectura
reading-bigger = Texto más grande
reading-smaller = Texto más pequeño
reading-read = Leer
reading-text-and-theme = Tamaño del texto y tema
reading-points = { $size } pt
reading-serif = Con serifa
reading-sans = Sin serifa
reading-face = Tipo de letra
reading-theme = Tema
reading-theme-auto = Automático
reading-theme-light = Claro
reading-theme-sepia = Sepia
reading-theme-dark = Oscuro
theme-colour = Color del tema
theme-colour-about = Los botones principales, interruptores y casillas, y también el foco, la selección, la página actual y la herramienta activa, en este color.
theme-colour-named = Color del tema: { $colour }
theme-colour-black-and-white = Blanco y negro
theme-colour-verdigris = Verdete
theme-colour-harbor = Puerto
theme-colour-lagoon = Laguna
theme-colour-sage = Salvia
theme-colour-lavender = Lavanda
theme-colour-rose = Rosa
theme-colour-clay = Arcilla
theme-colour-slate = Pizarra
theme-colour-heather = Brezo
reading-figure-page = Figura, página { $page }
reading-table-page = Tabla, página { $page }
reading-footnote = Nota { $mark }
reading-show-on-page = Mostrar en la página
reading-page-form = Esta página es un formulario: rellénalo en la página
reading-page-no-text = No hay texto en esta página
reading-as-text = Como texto
reading-as-on-page = Como en la página
reading-contents = Contenido
reading-no-headings = No se encontraron títulos
reading-finding-headings = Buscando los títulos
mobile-export = Exportar
mobile-export-menu = Exportar…
mobile-export-word = Word
mobile-export-word-about = Títulos, listas, tablas y figuras, listos para editar.
mobile-export-excel = Excel
mobile-export-excel-about = Cada tabla en su propia hoja.
mobile-save-to-files = Guardar en Archivos…
mobile-exporting = Exportando…
mobile-export-failed = No se pudo exportar: { $error }
mobile-export-cant-write = No se pudo exportar: no se pudo escribir el archivo.
mobile-export-no-tables = No se encontraron tablas en este documento.
mobile-open-image = Abrir imagen
mobile-image-position = Imagen { $n } de { $count } · página { $page }
mobile-image-next = Imagen siguiente
mobile-image-previous = Imagen anterior
mobile-image-save = Guardar imagen…
mobile-image-copy = Copiar imagen
mobile-image-file-name = { $name } imagen { $n }
mobile-image-copied = Copiada
mobile-image-save-failed = No se pudo guardar la imagen

settings-file = Archivo de ajustes
settings-file-about = Tus ajustes y atajos, en un archivo que puedes editar, respaldar o copiar a otro ordenador.
settings-file-import = Importar…
settings-file-export = Exportar…
settings-file-import-title = Importar ajustes
settings-file-export-title = Exportar ajustes
settings-file-import-failed = { $file } no se puede leer ({ $why }), así que no se importó nada.
settings-file-export-failed = No se pueden exportar los ajustes: { $why }
settings-file-no-folder = Este ordenador no tiene carpeta para ajustes.
settings-storage-unavailable = Los ajustes no se guardarán
settings-storage-unavailable-about = El almacenamiento del navegador está lleno o desactivado. Los cambios se mantienen hasta cerrar esta pestaña; exporta los ajustes para guardar una copia.
settings-file-broken = { $file } no se puede leer ({ $why }). Hasta que se corrija, se usan los valores predeterminados y los cambios no se guardan.
settings-file-version = { $file } indica la versión { $version }; esta versión de la app lee la versión 1.
settings-file-unknown = { $key } no es un ajuste; se deja como está.
settings-file-not-number = { $key } debe ser un número entero; se ignora.
settings-file-not-text = { $key } debe ser texto entre comillas; se ignora.
settings-file-not-switch = { $key } debe ser true o false; se ignora.
settings-file-not-list = { $key } debe ser una lista de textos entre comillas; se ignora.
settings-file-not-shortcut = { $key }: «{ $keys }» no es un atajo; se ignora.
settings-file-not-command = { $key } no es un comando; se deja como está.

scope-field = Campos de texto
scope-menu = Menús y ventanas emergentes
scope-modal = Diálogos y Ajustes
scope-selection = Selección y barra lateral
scope-tool = Herramientas
scope-document = Documento
scope-global = General
sys-help = Ayuda
sys-spaces = Escritorios
sys-mission-control = Mission Control
sys-keyboard-access = Navegación con teclado
sys-unicode-input = Entrada Unicode
scroll-up = Desplazar arriba
scroll-down = Desplazar abajo
scroll-left = Desplazar a la izquierda
scroll-right = Desplazar a la derecha
previous-screen = Pantalla anterior
next-screen = Pantalla siguiente
next-screen-or-pan = Pantalla siguiente, o mover al mantener
first-page = Primera página
last-page = Última página
page-above = Página de arriba
page-below = Página de abajo
page-left = Página a la izquierda
page-right = Página a la derecha
open-the-page = Ir a la página
select-page-before = Seleccionar la página anterior
select-page-after = Seleccionar la página siguiente
add-page-before = Añadir la página anterior
add-page-after = Añadir la página siguiente
select-all-pages = Seleccionar todas las páginas
fold-or-parent = Contraer, o ir al superior
unfold-or-child = Expandir, o ir al primer hijo
fold-all-inside = Contraer todo lo de dentro
unfold-all-inside = Expandir todo lo de dentro
add-entry-above = Añadir la entrada anterior
add-entry-below = Añadir la entrada siguiente
delete-selected = Eliminar la selección
remove-last-mark = Quitar la última marca
previous-choice = Opción anterior
next-choice = Opción siguiente
choose = Elegir
first-match = Ir a la primera coincidencia
finish-editing = Terminar de editar
next-field = Campo siguiente
previous-field = Campo anterior
press-field = Pulsar el campo
previous-command = Comando anterior
next-command = Comando siguiente
run-command = Ejecutar el comando
previous-settings-page = Página de Ajustes anterior
next-settings-page = Página de Ajustes siguiente
remove-tool = Quitar la herramienta
move-tool-left = Mover la herramienta a la izquierda
move-tool-right = Mover la herramienta a la derecha
stop-scanning = Detener el escaneo
close-about = Cerrar Acerca de
previous-page = Página anterior
next-page = Página siguiente
rescan-selected-pages = Volver a escanear las páginas seleccionadas

scope-image-viewer = Visor de imágenes
reading-open-image = Abrir imagen
image-left = Imagen de la izquierda
image-right = Imagen de la derecha
image-next = Imagen siguiente
image-previous = Imagen anterior
image-first = Primera imagen
image-last = Última imagen
image-fit = Ajustar imagen
image-save = Guardar imagen…
image-copy = Copiar imagen
image-position = Imagen { $n } de { $count } · página { $page }
image-file-name = { $name } imagen { $n }
image-saved = Guardada
image-copied = Copiada
image-save-failed = No se pudo guardar la imagen
shortcuts-or = o
shortcuts-altgr = Ctrl+Alt escribe caracteres en muchos teclados (AltGr): usa Ctrl+Mayús, o Alt solo.
shortcuts-option-types = ⌥ solo escribe un carácter: añade ⌘ o ⌃.
shortcuts-set-by-windows = Lo define Windows
swap-shortcuts = Intercambiar atajos
selection-menu = Mostrar el menú de la selección

suggested-outline = Esquema sugerido
suggested-outline-entries = { $count ->
    [one] { $count } entrada
   *[other] { $count } entradas
}
suggested-outline-kept = { $count ->
    [one] { $kept } de { $count } entrada
   *[other] { $kept } de { $count } entradas
}
outline-source = Creado a partir de
outline-source-headings = Encabezados
outline-source-contents = Índice
outline-replaces = Sustituye el esquema actual ({ $count })
use-outline = Usar esquema
outline-none-kept = No hay entradas marcadas.
keep-all-entries = Marcar todas las entradas
outline-replaced = Esquema sustituido.
outline-added = Esquema añadido.
notes = Notas
next-note = Nota siguiente
previous-note = Nota anterior
show-notes = Mostrar notas
search-notes = Buscar en las notas
notes-empty = Las notas que añadas aparecen aquí.
notes-no-match = Ninguna nota coincide con «{ $query }».
clear-search = Borrar búsqueda
note-replies = { $count ->
    [one] { $count } respuesta
   *[other] { $count } respuestas
}
note-marker = Nota: { $text }
comment-marker = Comentario sobre «{ $quote }»: { $text }
mobile-notes = Notas
mobile-show-notes = Mostrar notas
mobile-search-notes = Buscar en las notas
mobile-notes-empty = Las notas que añadas aparecen aquí.
mobile-notes-no-match = Ninguna nota coincide con «{ $query }».
mobile-note-replies = { $count ->
    [one] { $count } respuesta
   *[other] { $count } respuestas
}
mobile-note-marker = Nota: { $text }
mobile-comment-marker = Comentario sobre «{ $quote }»: { $text }
stamps = Sello
stamps-help = Poner un sello en la página
stamps-library = Sellos
stamps-standard = Estándar
stamps-mine = Míos
stamps-new = Nuevo sello…
stamps-click-where = Haz clic donde debe ir el sello o pulsa Intro para ponerlo en el centro de la página
stamps-named = Sello: { $words }
stamps-place = Colocar en una página
stamp-approved = Aprobado
stamp-rejected = Rechazado
stamp-draft = Borrador
stamp-final = Final
stamp-confidential = Confidencial
stamp-received = Recibido
stamp-reviewed = Revisado
stamp-for-comment = Para comentarios
stamps-new-title = Nuevo sello
stamps-new-about = Un texto con la fecha, tu nombre o la página, que se completan al colocarlo, o una imagen como el sello de una empresa.
stamps-from = Origen del sello
stamps-text = Texto
stamps-image = Imagen
stamps-words = Leyenda
stamps-words-empty = Pagado
stamps-add = Añadir
stamps-field-date = Fecha
stamps-field-name = Nombre
stamps-field-page = Página
stamps-border = Borde
stamps-border-none = Ninguno
stamps-border-box = Recuadro
stamps-border-double = Doble
stamps-choose-file = Elegir archivo…
stamps-choose-title = Elegir una imagen de sello
stamps-background = Fondo
stamps-background-remove = Quitar
stamps-background-keep = Conservar
stamps-opacity = Opacidad
stamps-name = Nombre
stamps-image-empty = Una imagen PNG o JPEG, una página PDF o una imagen que hayas copiado
stamps-save = Guardar sello
stamps-need-words = Primero escribe la leyenda del sello.
stamps-need-image = Primero elige o pega una imagen.
stamps-no-image = No hay ninguna imagen en el portapapeles.
stamps-cant-use = No se puede usar { $name }: { $error }
stamps-cant-keep = No se puede guardar el sello: { $error }
stamps-turn = Girar 90°
stamps-opacity-menu = Opacidad…
stamps-save-mine = Guardar en mis sellos
stamps-repeat-all = Repetir en todas las páginas
stamps-apply-all = Aplicar a todas las páginas…
stamps-saved = Se guardó en tus sellos.
stamps-settings = Sellos
stamps-your-name = Tu nombre
stamps-your-name-about = Los sellos estándar lo muestran junto con la fecha.
stamps-file = Tus sellos
stamps-file-about = Guárdalos en un archivo para usarlos en otro equipo o teléfono.
stamps-export = Exportar…
stamps-import = Importar…
stamps-export-title = Exportar tus sellos
stamps-import-title = Importar sellos
stamps-file-filter = Sellos
stamps-exported = Tus sellos están en { $name }.
stamps-imported = { $count ->
    [one] Se importó un sello.
    [many] Se importaron { $count } de sellos.
   *[other] Se importaron { $count } sellos.
}
stamps-cant-file = No se puede hacer: { $error }
picked-grow = Agrandar el sello seleccionado
picked-shrink = Reducir el sello seleccionado
stamps-turn-right = Girar el sello 15° en sentido horario
stamps-turn-left = Girar el sello 15° en sentido antihorario
stamps-place-middle = Poner el sello en el centro de la página
mobile-stamps = Sello
mobile-stamps-title = Sellos
mobile-stamps-mine = Tus sellos
mobile-stamps-standard = Estándar
mobile-stamps-new = Nuevo
mobile-stamps-new-from = Nuevo sello desde
mobile-stamps-photos = Fotos
mobile-stamps-camera = Cámara
mobile-stamps-files = Archivos
mobile-stamps-paste = Pegar
mobile-stamps-text = Texto
mobile-stamps-new-title = Nuevo sello
mobile-stamps-words = Texto del sello
mobile-stamps-words-empty = Pagado
mobile-stamps-add = Añadir
mobile-stamps-field-date = Fecha
mobile-stamps-field-name = Nombre
mobile-stamps-field-page = Página
mobile-stamps-border = Borde
mobile-stamps-border-none = Ninguno
mobile-stamps-border-box = Recuadro
mobile-stamps-border-double = Doble
mobile-stamps-name = Nombre
mobile-stamps-save = Guardar sello
mobile-stamps-need-words = Escribe primero el texto del sello.
mobile-stamps-no-image = No hay ninguna imagen para pegar.
mobile-stamps-cant-use = No se puede usar esta imagen: { $error }
mobile-stamps-delete = Eliminar sello
mobile-stamp-approved = Aprobado
mobile-stamp-rejected = Rechazado
mobile-stamp-draft = Borrador
mobile-stamp-final = Final
mobile-stamp-confidential = Confidencial
mobile-stamp-received = Recibido
mobile-stamp-reviewed = Revisado
mobile-stamp-for-comment = Para comentarios
mobile-stamps-named = Sello: { $words }
mobile-stamps-turn = Girar 90°
mobile-stamps-turn-right = Girar a la derecha
mobile-stamps-turn-left = Girar a la izquierda
mobile-stamps-opacity = Opacidad
mobile-stamps-save-mine = Guardar en mis sellos
mobile-stamps-saved = Guardado en tus sellos
mobile-stamps-move-up = Subir
mobile-stamps-move-down = Bajar
mobile-stamps-bigger = Agrandar
mobile-stamps-smaller = Reducir
mobile-stamps-settings = Sellos
mobile-stamps-your-name-about = Los sellos estándar lo incluyen junto con la fecha.
mobile-stamps-export = Exportar sellos
mobile-stamps-import = Importar sellos
mobile-stamps-imported = { $count ->
    [one] Se importó un sello.
   *[other] Se importaron { $count } sellos.
}
mobile-stamps-cant-file = No se puede hacer: { $error }
mobile-clean-margin = Limpiar margen
mobile-thumb-over-text = El pulgar puede cubrir el texto
mobile-brush = Pincel
mobile-apply = Aplicar
mobile-text-protected = Texto protegido · 0 píxeles de tinta tocados
mobile-reduce-file-size = Reducir el tamaño del archivo…
mobile-reduce-title = Reducir el tamaño del archivo
mobile-reduce-lossless = Sin pérdida
mobile-reduce-balanced = Equilibrado
mobile-reduce-smallest = Mínimo
mobile-reduce-compression = Compresión
mobile-reduce-lossless-about = Los flujos se empaquetan y se vuelven a comprimir; las páginas se ven exactamente igual.
mobile-reduce-balanced-about = Además, las imágenes con más de 150 dpi se reducen de tamaño y se guardan como JPEG, ideal para leer e imprimir.
mobile-reduce-smallest-about = Además, las imágenes con más de 72 dpi se reducen de tamaño y se guardan como JPEG con menor calidad, para la pantalla.
mobile-reduce-working = Calculando el tamaño…
mobile-reduce-cant = No se puede comprimir: { $error }
mobile-reduce-no-smaller = Ocupa { $size } ahora; comprimirlo no lo haría más pequeño.
mobile-reduce-smaller = { $before } → { $after }, un { $percent } % más pequeño
mobile-reduce-target = Por tamaño
mobile-reduce-target-about = La copia más fina que cabe por debajo del tamaño elegido: las imágenes se reducen y se guardan como JPEG solo lo necesario, nunca por debajo de 72 ppp.
mobile-reduce-target-sizes = Tamaño máximo
mobile-reduce-target-other = Otro tamaño
mobile-reduce-target-invalid = Escribe un tamaño como 2 MB o 500 KB
mobile-reduce-target-met = { $before } → { $after }, un { $percent } % más pequeño, por debajo de { $target }
mobile-reduce-target-already = Ocupa { $size } ahora; ya está por debajo de { $target }.
mobile-reduce-target-missed = La copia legible más pequeña ocupa { $after }, aún por encima de { $target }
mobile-reduce-signed = Reducir elimina la firma digital; “Guardar copia” conserva el archivo firmado.
mobile-reduce-unsaved-kept = Tus cambios sin guardar se conservan en ella.
mobile-reduce-save-copy = Guardar copia…
mobile-reduce-file-name = { $name } (reducido).pdf
mobile-reduce-replace = Reemplazar el original…
mobile-reduce-replace-question = ¿Reemplazar “{ $name }” por la copia más pequeña?
mobile-reduce-replace-button = Reemplazar “{ $name }”
mobile-reduce-size-mb = { $size } MB
mobile-reduce-size-kb = { $size } KB
mobile-media-play = Reproducir
mobile-media-pause = Pausar
mobile-media-play-again = Volver a reproducir
mobile-media-mute = Silenciar
mobile-media-unmute = Activar sonido
mobile-media-fullscreen = Pantalla completa
mobile-media-exit-fullscreen = Salir de pantalla completa
mobile-media-close = Cerrar
mobile-media-video = Vídeo
mobile-media-audio = Audio
mobile-media-share = Guardar contenido multimedia…
mobile-media-unsupported = No se pudo reproducir este contenido multimedia
mobile-media-unsupported-detail = Este formato no es compatible con este dispositivo.
mobile-media-flash = Este contenido multimedia usa Flash, que no es compatible
mobile-media-external-title = ¿Abrir contenido multimedia remoto?
mobile-media-external-body = Este documento enlaza a contenido multimedia en { $host }.
mobile-media-external-open = Abrir en el navegador
mobile-media-external-file = Este contenido multimedia está guardado fuera del documento

scope-media = Vídeo y sonido
media-play = Reproducir
media-pause = Pausar
media-play-again = Volver a reproducir
media-play-named = Reproducir { $title }
media-video = Vídeo
media-sound = Sonido
media-video-named = Vídeo: { $title }
media-sound-named = Sonido: { $title }
media-mute = Silenciar
media-unmute = Activar sonido
media-position = Posición de reproducción
media-time = { $time } / { $length }
media-time-said = { $time } de { $length }
media-enter-full-screen = Activar pantalla completa
media-leave-full-screen = Salir de pantalla completa
media-open-floating = Abrir en una ventana flotante
media-put-back = Devolver a la página
media-close-player = Cerrar el reproductor
media-cant-play = No se pudo reproducir este vídeo
media-cant-play-sound = No se pudo reproducir este sonido
media-cant-play-about = Este sistema no tiene un reproductor para este tipo de archivo.
media-unsupported = Este tipo de contenido multimedia no es compatible
media-flash = Este vídeo usa Flash, que no es compatible
media-flash-about = Flash dejó de reproducirse en 2020. Pide una versión de este archivo sin él.
media-file-outside = Este contenido multimedia está guardado fuera del documento
media-file-outside-about = El documento solo nombra su archivo, y esta aplicación no abre archivos que nombra un documento.
media-refused = Este contenido multimedia apunta a un lugar que esta aplicación no abre
media-save = Guardar contenido multimedia…
media-save-failed = No se pudo guardar el contenido multimedia
media-file-name = multimedia
media-ask-title = ¿Abrir contenido multimedia remoto?
media-ask-body = Este documento enlaza a contenido multimedia en { $host }.
media-ask-unencrypted = El enlace no está cifrado: otras personas de la red podrían ver o cambiar lo que abre.
media-open-in-browser = Abrir en el navegador
media-play-or-pause = Reproducir o pausar
media-seek-back = Retroceder 5 segundos
media-seek-forward = Avanzar 5 segundos
media-mute-or-unmute = Silenciar o activar sonido
media-play-full-screen = Reproducir en pantalla completa

mobile-media-share = Save media…
mobile-media-unsupported = Couldn’t play this media
mobile-media-unsupported-detail = This format isn’t supported on this device.
mobile-media-flash = This media uses Flash, which isn’t supported
mobile-media-external-title = Open remote media?
mobile-media-external-body = This document links to media at { $host }.
mobile-media-external-open = Open in browser
mobile-media-external-file = This media is stored outside the document
mobile-scene3d-badge = 3D
mobile-scene3d-open = Abrir modelo 3D
mobile-scene3d-model = Modelo 3D
mobile-scene3d-loading = Preparando modelo 3D…
mobile-scene3d-error = No se pudo abrir el modelo 3D
mobile-scene3d-reset = Restablecer vista
mobile-scene3d-views = Vistas
mobile-scene3d-default-view = Vista predeterminada
mobile-scene3d-render-mode = Modo de renderizado
mobile-scene3d-lighting = Iluminación
mobile-scene3d-parts = Piezas
mobile-scene3d-hide-part = Ocultar { $name }
mobile-scene3d-show-part = Mostrar { $name }
mobile-scene3d-show-all = Mostrar todas
mobile-scene3d-section = Sección transversal
mobile-scene3d-expand = Expandir
mobile-scene3d-restore = Mostrar en la página
mobile-scene3d-solid = Sólido
mobile-scene3d-solid-wireframe = Sólido con estructura alámbrica
mobile-scene3d-solid-outline = Sólido con contorno
mobile-scene3d-transparent = Transparente
mobile-scene3d-transparent-wireframe = Estructura alámbrica transparente
mobile-scene3d-illustration = Ilustración
mobile-scene3d-shaded-illustration = Ilustración sombreada
mobile-scene3d-wireframe = Estructura alámbrica
mobile-scene3d-shaded-wireframe = Estructura alámbrica sombreada
mobile-scene3d-hidden-wireframe = Estructura alámbrica oculta
mobile-scene3d-vertices = Vértices
mobile-scene3d-shaded-vertices = Vértices sombreados
mobile-scene3d-bounding-box = Cuadro delimitador
mobile-scene3d-transparent-bounding-box = Cuadro delimitador transparente
mobile-scene3d-transparent-bounding-box-outline = Contorno del cuadro delimitador transparente
mobile-scene3d-light-artwork = Del archivo
mobile-scene3d-light-cad = CAD
mobile-scene3d-light-white = Blanca
mobile-scene3d-light-day = Día
mobile-scene3d-light-night = Noche
mobile-scene3d-light-hard = Dura
mobile-scene3d-light-primary = Colores primarios
mobile-scene3d-light-blue = Azul
mobile-scene3d-light-red = Roja
mobile-scene3d-light-cube = Cubo
mobile-scene3d-light-headlamp = Linterna frontal
mobile-scene3d-light-none = Ninguna
mobile-scene3d-section-off = Desactivada
mobile-scene3d-axis-x = X
mobile-scene3d-axis-y = Y
mobile-scene3d-axis-z = Z
mobile-scene3d-section-position = Posición
mobile-scene3d-view-n = Vista { $n }
mobile-scene3d-part-n = Pieza { $n }
scope-scene3d = Modelo 3D
scene3d-badge = 3D
scene3d-open = Abrir modelo 3D
scene3d-model = Modelo 3D
scene3d-loading = Preparando modelo 3D…
scene3d-error = No se pudo abrir el modelo 3D
scene3d-reset = Restablecer vista
scene3d-views = Vistas
scene3d-default-view = Vista predeterminada
scene3d-view-n = Vista { $n }
scene3d-render-mode = Modo de renderizado
scene3d-solid = Sólido
scene3d-solid-wireframe = Sólido con estructura alámbrica
scene3d-transparent = Transparente
scene3d-illustration = Ilustración
scene3d-shaded-illustration = Ilustración sombreada
scene3d-wireframe = Estructura alámbrica
scene3d-hidden-wireframe = Estructura alámbrica oculta
scene3d-vertices = Vértices
scene3d-bounding-box = Cuadro delimitador
scene3d-lighting = Iluminación
scene3d-light-cad = CAD
scene3d-light-white = Blanca
scene3d-light-day = Día
scene3d-light-night = Noche
scene3d-light-headlamp = Linterna frontal
scene3d-light-artwork = Del archivo
scene3d-light-primary = Colores primarios
scene3d-light-cube = Cubo
scene3d-light-none = Ninguna
scene3d-parts = Piezas
scene3d-part-n = Pieza { $n }
scene3d-hide-part = Ocultar { $name }
scene3d-show-part = Mostrar { $name }
scene3d-isolate-part = Mostrar solo { $name }
scene3d-show-all = Mostrar todas
scene3d-section = Sección transversal
scene3d-section-off = Desactivada
scene3d-axis-x = X
scene3d-axis-y = Y
scene3d-axis-z = Z
scene3d-section-position = Posición
scene3d-percent = { $n } %
scene3d-expand = Expandir
scene3d-restore = Mostrar en la página
scene3d-orbit-left = Girar modelo a la izquierda
scene3d-orbit-right = Girar modelo a la derecha
scene3d-orbit-up = Girar modelo hacia arriba
scene3d-orbit-down = Girar modelo hacia abajo
scene3d-zoom-in = Acercarse al modelo
scene3d-zoom-out = Alejarse del modelo
settings-3d-open = Abrir modelos 3D automáticamente
settings-3d-open-about = Los modelos que un documento marca para abrirse con su página se abren solos poco después de abrirla. Si está desactivado, esperan a que se haga clic.
settings-reopen = Volver a abrir los documentos al iniciar
settings-reopen-about = Recupera los documentos que quedaron abiertos la última vez. Si está desactivado, solo aparecen los archivos que abras; los cambios sin guardar se siguen ofreciendo para restaurarlos.
settings-recent-files = Recordar archivos recientes
settings-recent-files-about = Muestra los últimos archivos cerrados cuando no hay ningún documento abierto y en Abrir recientes. Si está desactivado, no se guarda ninguno y la lista se borra.

mobile-scripts-setting = Ejecutar scripts de documentos
mobile-scripts-setting-about = Los formularios pueden comprobar lo que escribes, calcular totales y hacer preguntas. Los scripts se ejecutan aislados: no pueden acceder a tus archivos, y antes de imprimir o abrir un enlace se te pregunta.
mobile-sounds-beep = Pitidos de scripts
mobile-sounds-beep-about = El sonido de alerta del sistema cuando un script de un documento pide un pitido.
mobile-scripts-off-notice = Este documento tiene scripts y los scripts de documentos están desactivados, así que puede que algunos de sus campos no respondan.
mobile-scripts-stopped-notice = Los scripts de este documento están detenidos, así que puede que algunos de sus campos no respondan.
mobile-scripts-failed-notice = Los scripts de este documento se han detenido: uno tardó demasiado o usó demasiada memoria.
mobile-scripts-turn-on = Activar
mobile-script-alert-title = Mensaje de «{ $file }»
mobile-script-response-title = «{ $file }» pregunta
mobile-script-from-document = De este documento, no de { $app }
mobile-script-password-hint = Tu respuesta va al script de este documento, no a { $app }.
mobile-script-continue = Continuar
mobile-script-dont-continue = No continuar
mobile-scripts-stop = Detener scripts
mobile-script-answer = Tu respuesta
mobile-scripts-paused = Este documento abrió demasiados diálogos, así que sus scripts están en pausa.
mobile-scripts-resume = Reanudar
mobile-script-link-title = ¿Abrir { $host }?
mobile-script-link-about = Los scripts de este documento quieren abrir { $link }.
# Both apps, under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
mobile-script-link-leak-warning = Esta dirección incluye texto de su formulario ({ $fields }). Abrirla compartirá esos datos con { $host }.
mobile-script-open-link = Abrir enlace
mobile-script-link-refused = Este documento intentó abrir un enlace que no es una dirección web o de correo electrónico. No se abrió.
mobile-script-reset-title = ¿Borrar los campos del formulario?
mobile-script-reset-about = Los scripts de este documento pidieron borrar lo que se ha rellenado. Puedes deshacerlo.
mobile-script-reset = Borrar campos
mobile-script-launch-refused = Este documento intentó abrir otro archivo o aplicación. No se abrió.
mobile-action-submit-auto-refused = Este documento intentó enviar el formulario a { $host } automáticamente. No se envió nada.
mobile-action-submit-http-refused = Este documento intentó enviar el formulario a { $host } sin cifrado. No se envió nada.
mobile-action-submit-private-refused = Este documento intentó enviar el formulario a una dirección local o privada ({ $host }). No se envió nada.
mobile-action-submit-scheme-refused = Este documento intentó enviar el formulario a una dirección no compatible. No se envió nada.
mobile-submit-title = ¿Enviar formulario a { $host }?
mobile-submit-about = Este documento quiere enviar datos de formulario a { $url }.
mobile-submit-fields-heading = Campos que se enviarán ({ $format })
mobile-submit-fields-empty = No hay campos rellenados.
mobile-submit-whole-heading = Qué se envía
mobile-submit-whole-pdf = Todo el documento (PDF)
mobile-submit-format-html = Formulario HTML
mobile-submit-format-fdf = FDF
mobile-submit-format-xfdf = XFDF
mobile-submit-send = Enviar formulario
mobile-submit-sending = Enviando formulario a { $host }…
mobile-submit-sent = Formulario enviado a { $host } (HTTP { $status }).
mobile-submit-http-error = No se pudo enviar el formulario a { $host }. El servidor devolvió HTTP { $status }.
mobile-submit-network-error = No se pudo enviar el formulario a { $host }. Revisa tu conexión e inténtalo de nuevo.
mobile-submit-private-error = No se envió el formulario a { $host }. Apunta a una dirección de red local o privada.
mobile-field-invalid = Este campo no acepta lo que se escribió. Cámbialo o toca Cancelar para dejarlo como estaba.

layers = Capas
layers-help = Mostrar u ocultar las capas del documento
layers-reset = Restablecer capas
layers-reset-help = Restaurar la visibilidad predeterminada de las capas del documento
layer-show = Mostrar { $name }
layer-hide = Ocultar { $name }
layer-locked = Bloqueada por el documento
layer-locked-help = El documento bloquea { $name } y no se puede cambiar
layer-unnamed = Capa { $n }
layer-radio-help = Solo puede mostrarse una capa de este grupo a la vez
layer-expand = Expandir { $name }
layer-collapse = Contraer { $name }
layers-empty = Este documento no tiene capas.
mobile-layers = Capas
mobile-layers-reset = Restablecer capas
mobile-layer-show = Mostrar { $name }
mobile-layer-hide = Ocultar { $name }
mobile-layer-locked = Bloqueada por el documento
mobile-layer-unnamed = Capa { $n }
mobile-layer-radio-group = Solo puede mostrarse una capa de este grupo a la vez

## Presentar: a pantalla completa, una página a la vez.

present = Presentar
exit-presentation = Salir de la presentación
previous-slide = Diapositiva anterior
next-slide = Diapositiva siguiente
pause-auto-advance = Pausar el avance automático
resume-auto-advance = Reanudar el avance automático
scope-presentation = Presentación
fullscreen-notice = Este documento está pensado para abrirse como presentación a pantalla completa.
fullscreen-notice-action = Presentar
gotor-confirm-title = ¿Abrir { $name }?
gotor-confirm-body-parent = { $name } está fuera de la carpeta de este documento.
gotor-confirm-body-absolute = { $name } está en otro lugar de este equipo.
gotor-confirm-body-symlink = { $name } enlaza con un archivo fuera de la carpeta de este documento.
gotor-confirm-open = Abrir archivo
gotor-sandboxed-title = Buscar { $name }
gotor-sandboxed-body = Este documento enlaza con otro PDF que no está abierto. Elige el archivo para abrirlo.
gotor-sandboxed-body-hint = Se llama { $name }.
gotor-sandboxed-pick = Elegir archivo…
gotor-not-found = No se encontró { $name }.
gotor-blocked = No se pudo abrir { $name }.
gotor-open-failed = No se pudo abrir { $name }.
mobile-present = Presentar
mobile-exit-presentation = Salir de la presentación
mobile-previous-slide = Diapositiva anterior
mobile-next-slide = Diapositiva siguiente
mobile-pause-auto-advance = Pausar el avance automático
mobile-resume-auto-advance = Reanudar el avance automático
mobile-fullscreen-notice = La presentación está en marcha. Pulsa Listo para salir.
mobile-gotor-sandboxed-title = Buscar { $name }
mobile-gotor-sandboxed-body = Este documento enlaza con otro PDF que no está abierto. Elige el archivo para abrirlo.
mobile-gotor-sandboxed-pick = Elegir archivo…
mobile-gotor-blocked = No se pudo abrir { $name }.

settings-active-content = Contenido activo
settings-media = Audio y vídeo
settings-media-about = Reproducir audio y vídeo incrustados en un PDF.
settings-3d = Modelos 3D
settings-3d-about = Abrir modelos 3D interactivos incrustados en un PDF.
mobile-settings-active-content = Contenido activo
mobile-settings-media = Audio y vídeo
mobile-settings-media-about = Reproducir audio y vídeo incrustados en un PDF.
mobile-settings-3d = Modelos 3D
mobile-settings-3d-about = Abrir modelos 3D interactivos incrustados en un PDF.

mobile-tabs = Pestañas
mobile-new-tab = Nueva pestaña
mobile-close-tab = Cerrar pestaña
mobile-close-other-tabs = Cerrar otras pestañas
mobile-mute-tab = Silenciar pestaña
mobile-unmute-tab = Activar sonido de pestaña
mobile-all-tabs = Todas las pestañas
mobile-recently-closed = Cerradas recientemente
mobile-reopen-closed-tab = Reabrir pestaña cerrada
mobile-show-next-tab = Mostrar pestaña siguiente
mobile-show-previous-tab = Mostrar pestaña anterior
mobile-show-tab-n = Mostrar pestaña { $n }
mobile-show-last-tab = Mostrar última pestaña
mobile-tab-of = Pestaña { $current } de { $count }
mobile-tab-playing = Reproduciendo
mobile-tab-muted = Silenciada

## Google Drive
drive-open-title = ¿Abrir este PDF desde Google Drive?
drive-open-about = Inicia sesión con Google para abrirlo. { $app } solo ve los archivos que abres o creas con él.
drive-save-title = ¿Guardar “{ $name }” en Google Drive?
drive-save-about = Inicia sesión con Google para guardarlo. Tus cambios se quedan aquí hasta entonces.
drive-sign-in = Iniciar sesión con Google
drive-opening = Abriendo desde Google Drive…
drive-saving = Guardando “{ $name }” en Google Drive…
drive-saved = Guardado en Google Drive
drive-read-only = “{ $name }” es de solo lectura en Google Drive
drive-read-only-about = Guardar crea tu propia copia en Google Drive; Descargar guarda una en este dispositivo.
drive-open-failed = No se pudo abrir el archivo desde Google Drive
drive-save-failed = No se pudo guardar “{ $name }” en Google Drive
drive-not-pdf = “{ $name }” no es un PDF.
drive-unreachable = No se pudo conectar con Google Drive
drive-try-again = Volver a intentarlo
drive-menu-save = Guardar (Drive)
drive-menu-save-as = Guardar como (Drive)…
drive-menu-download = Descargar…
drive-save-as-title = Guardar como archivo nuevo en Google Drive
drive-save-as-about = El PDF nuevo va a tu Google Drive, y esta pestaña trabaja con él a partir de ahora.
drive-save-as-name = Nombre del archivo
drive-disconnect = Desconectar Google Drive
drive-disconnected = Google Drive desconectado

web-files-stay-local = Tus archivos permanecen en este dispositivo.
web-open-from-drive = Abrir desde Google Drive
web-save-to-drive = Guardar en Google Drive
web-privacy = Privacidad
web-privacy-about = Los PDF que abres y tu posición de lectura se guardan solo en este dispositivo, en el almacenamiento del navegador, para volver a abrirlos rápidamente, hasta que los elimines o el navegador los borre para liberar espacio. Puedes borrarlos en Ajustes. Solo los archivos que eliges compartir o enviar a Google Drive salen de tu navegador.
web-markup-and-edit = Marcar y editar
web-save-copy = Guardar una copia
web-arrange-pages = Organizar páginas
web-export-reduce = Exportar o reducir el tamaño del archivo
web-no-outline = Este documento no tiene esquema.
web-return-to-pdf = Volver al PDF
web-clear-recents = Borrar archivos recientes
web-move-earlier = Mover antes
web-move-later = Mover después
web-export-plain-text = Texto sin formato
web-export-markdown = Markdown
web-ocr-about = Descarga los modelos de reconocimiento si es necesario y reconoce las páginas escaneadas en este dispositivo.
web-redact-about-properties = También se elimina el texto coincidente en las propiedades del documento, los marcadores y las anotaciones.
web-previous = Anterior
web-next = Siguiente
web-recent-files = Archivos recientes
web-remove-recent = Quitar { $name } de los archivos recientes
web-release-scope = Novedades de todas las aplicaciones. Las funciones varían según el dispositivo.

## What's new
whats-new = Novedades
whats-new-in = Novedades en la versión { $version }
now-using = Ahora estás usando la versión { $version }
see-whats-new = Ver novedades

## P0 engine tools: properties inspector, permissions, flatten, image export, split/merge, trim margins, snapshot

merge-pdfs = Combinar PDF…
create-pdf-from-images = Crear PDF a partir de imágenes…
start-drop-hint-media = Suelta PDF o imágenes aquí, o pulsa { $keys }
export-page-images = Imágenes…
export-as-images = Exportar páginas como imágenes
page-export-as-images = Exportar como imágenes…
export-embedded-images = Imágenes incrustadas…
export-as-embedded-images = Exportar imágenes incrustadas
select-odd-pages = Seleccionar páginas impares
select-even-pages = Seleccionar páginas pares
reverse-pages = Invertir páginas
page-reverse = Invertir
split-pdf = Dividir…
split-pdf-long = Dividir PDF
flatten-forms-and-markup = Aplanar formularios y marcas…
take-snapshot = Tomar instantánea
remove-metadata-cmd = Eliminar todos los metadatos…
restrict-permissions-cmd = Restringir permisos…
crop-trim-margins = Recortar márgenes
crop-trim-margins-help = Recorta cada página a lo que dibuja
show-security = Mostrar seguridad
show-fonts = Mostrar fuentes
show-attachments = Mostrar adjuntos
show-page-boxes = Mostrar cajas de página

# Properties inspector tabs.
props-tab-info = Información
props-tab-security = Seguridad
props-tab-fonts = Fuentes
props-tab-attachments = Adjuntos
props-tab-boxes = Cajas de página
props-strip-metadata = Eliminar todos los metadatos, XMP incluido
props-strip-metadata-note = Vacía los campos de arriba (escribe los que quieras conservar) y elimina la aplicación, el productor, las fechas y el paquete XMP.
props-remove-metadata-btn = Eliminar metadatos
meta-words = Palabras
meta-characters = Caracteres
meta-counting = Contando…
meta-tagged = Etiquetado
meta-language = Idioma
meta-pdfa = PDF/A
meta-fast-web-view = Vista web rápida
meta-yes = Sí
meta-no = No
props-metadata-removed = Metadatos eliminados

# Properties -> Security tab.
sec-not-protected = Sin protección
sec-not-protected-about = Cualquiera puede abrirlo, imprimirlo, copiarlo y modificarlo.
sec-encryption = Cifrado
sec-password-to-open = Contraseña para abrir
sec-encrypted-metadata = Metadatos cifrados
sec-what-people-can-do = Qué se puede hacer
sec-honour-note = Las aplicaciones deciden si respetan estas restricciones.
sec-change-protection = Cambiar protección…

# Properties -> Fonts tab.
fonts-summary = { $total ->
    [one] { $total } fuente
   *[other] { $total } fuentes
}
fonts-summary-unembedded = { $total ->
    [one] { $total } fuente · { $unembedded } sin incrustar
   *[other] { $total } fuentes · { $unembedded } sin incrustar
}
fonts-embedded-subset = Subconjunto incrustado
fonts-embedded = Incrustada
fonts-not-embedded = No incrustada
fonts-pages = Páginas { $pages }
fonts-page = Página { $page }
fonts-empty-title = No hay fuentes
fonts-empty-about = Sus páginas no tienen texto o solo tienen imágenes.

# Properties -> Attachments tab.
attach-empty-title = Aún no hay adjuntos
attach-empty-about = Los archivos adjuntos aquí viajan dentro del PDF.
attach-add = Añadir adjunto…
attach-save = Guardar adjunto…
attach-remove = Quitar adjunto
attach-on-page = En la página { $page }
attach-added-date = Añadido el { $date }
attach-removed-hint = Se quitó “{ $name }”
attach-saved-hint = Se guardó “{ $name }”
attach-save-failed = No se pudo guardar “{ $name }”
attach-add-failed = No se pudo adjuntar “{ $name }”

# Properties -> Page boxes tab.
boxes-page = Página
boxes-of = de { $total }
boxes-prev-page = Página anterior
boxes-next-page = Página siguiente
boxes-size = Tamaño
boxes-orientation = Orientación
boxes-portrait = Vertical
boxes-landscape = Horizontal
boxes-square = Cuadrado
boxes-rotation = Rotación
boxes-media = Caja de medios
boxes-crop = Caja de recorte
boxes-trim = Caja de recorte final
boxes-bleed = Caja de sangrado
boxes-art = Caja de ilustración
boxes-at = en { $x }, { $y }
boxes-same-as-crop = Igual que la caja de recorte
boxes-same-as-media = Igual que la caja de medios
boxes-sizes-heading = Tamaños en este documento
boxes-pages-range = Páginas { $range } · { $desc }
boxes-page-single = Página { $page } · { $desc }

# Encrypt dialog: modes and granular permissions.
enc-protection = Protección
enc-mode-open = Contraseña para abrir
enc-mode-restrict = Solo restricciones
enc-restrict-about = Cualquiera puede abrirlo. Cambiar lo que permite requiere la contraseña de permisos.
enc-restrict-toggle = Restringir lo que se puede hacer
enc-owner-password = Contraseña de permisos
enc-owner-verify = Verificar contraseña de permisos
enc-allow-heading = Permitir
enc-perm-print = Imprimir
enc-perm-print-hq = Imprimir en alta calidad
enc-perm-copy = Copiar texto e imágenes
enc-perm-modify = Cambiar contenido
enc-perm-annotate = Añadir comentarios
enc-perm-fill = Rellenar formularios
enc-perm-assemble = Insertar, girar y eliminar páginas
enc-perm-accessibility = Leer con lectores de pantalla
enc-encrypt-metadata = Cifrar también los metadatos
enc-restrict-button = Restringir permisos
enc-err-same-password = Usa una contraseña distinta de la que se usa para abrirlo.
enc-err-nothing-restricted = No hay nada restringido. Desmarca lo que no se puede hacer.

# Flatten forms and markup dialog.
flatten-title = ¿Aplanar formularios y marcas en “{ $name }”?
flatten-about = Pasan a formar parte de la página: ya no se pueden rellenar ni editar. Deshacer funciona hasta que guardes.
flatten-forms-check = { $count ->
    [one] Aplanar campo de formulario ({ $count })
   *[other] Aplanar campos de formulario ({ $count })
}
flatten-markup-check = { $count ->
    [one] Aplanar comentario y marca ({ $count })
   *[other] Aplanar comentarios y marcas ({ $count })
}
flatten-scripts-warn = Este formulario ejecuta scripts (cálculos, comprobaciones). Los campos aplanados dejan de ejecutarlos.
flatten-signed-warn = Sus firmas digitales dejarán de ser válidas.
flatten-btn-both = Aplanar formularios y marcas
flatten-btn-forms = Aplanar campos de formulario
flatten-btn-markup = Aplanar marcas
flatten-choose-one = Elige qué aplanar.
flatten-done-both = Se aplanaron { $forms } campos y { $markup } comentarios
flatten-done-forms = { $count ->
    [one] Se aplanó { $count } campo de formulario
   *[other] Se aplanaron { $count } campos de formulario
}
flatten-done-markup = { $count ->
    [one] Se aplanó { $count } comentario
   *[other] Se aplanaron { $count } comentarios
}

# Export pages as images & embedded images dialogs.
img-export-format = Formato
img-export-resolution = Resolución
img-export-quality = Calidad
img-export-webp-note = Las imágenes WebP se guardan sin pérdida.
img-export-summary-each = { $count ->
    [one] { $count } imagen · { $w } × { $h } px
   *[other] { $count } imágenes · { $w } × { $h } px cada una
}
img-export-summary-first = { $count } imágenes · { $w } × { $h } px para la página { $page }
img-export-size-warn = La página { $page } mide { $w } × { $h } px; puede tardar un poco.
img-export-btn-one = Exportar imagen…
img-export-btn-many = Exportar { $count } imágenes…
img-export-folder-title = Elige una carpeta para las imágenes
img-export-progress = Exportando la página { $current } de { $total }…
img-export-replace-title = { $count ->
    [one] ¿Reemplazar { $count } imagen en “{ $folder }”?
   *[other] ¿Reemplazar { $count } imágenes en “{ $folder }”?
}
img-export-replace-about = Los archivos existentes con el mismo nombre se sobrescribirán.
img-export-replace-btn = Reemplazar imágenes
img-export-done = { $count ->
    [one] Se exportó { $count } imagen
   *[other] Se exportaron { $count } imágenes
}
img-export-show-folder = Mostrar en la carpeta
img-export-failed = No se pudieron exportar las imágenes
img-export-try-again = Volver a intentarlo

embed-format-original = Original
embed-skip-small = Omitir imágenes de menos de 32 × 32 px
embed-counting = Contando imágenes…
embed-summary = { $images ->
    [one] { $images } imagen en { $pages } páginas
   *[other] { $images } imágenes en { $pages } páginas
}
embed-summary-one-page = { $images ->
    [one] { $images } imagen en 1 página
   *[other] { $images } imágenes en 1 página
}
embed-empty = No hay imágenes en estas páginas
embed-all-pages-btn = Exportar desde todas las páginas
embed-export-failed = No se pudieron exportar las imágenes incrustadas

# Split PDF dialog.
split-title = Dividir “{ $name }”
split-mode = Dividir
split-mode-count = Por número de páginas
split-mode-at = En páginas
split-mode-bookmarks = Por marcadores
split-pages-per-file = Páginas por archivo
split-start-at = Empezar un archivo nuevo en
split-start-at-placeholder = 5, 9, 14
split-err-count = Escribe un número del 1 al { $max }
split-err-pages = Escribe números de página del 2 al { $max }
split-err-bookmarks = Este documento no tiene marcadores de primer nivel.
split-unsaved-note = Incluye tus cambios sin guardar.
split-btn = { $count ->
    [one] Dividir en { $count } archivo…
   *[other] Dividir en { $count } archivos…
}
split-folder-title = Elige una carpeta para los PDF divididos
split-replace-title = { $count ->
    [one] ¿Reemplazar { $count } archivo en “{ $folder }”?
   *[other] ¿Reemplazar { $count } archivos en “{ $folder }”?
}
split-replace-btn = Reemplazar archivos
split-done = { $count ->
    [one] Se dividió en { $count } archivo
   *[other] Se dividió en { $count } archivos
}
split-failed = No se pudo dividir el documento

# Merge PDFs dialog & Create PDF from images.
merge-title = Combinar PDF
merge-this-document = { $name } (este documento)
merge-pages-count = { $count ->
    [one] { $count } página
   *[other] { $count } páginas
}
merge-remove-file = Quitar de la lista
merge-add-files = Añadir archivos…
merge-total = { $files } archivos · { $pages } páginas
merge-btn = Combinar { $count } archivos
merge-err-need-two = Añade otro archivo para combinar.
merge-failed = No se pudieron combinar los PDF
merge-picker-title = Elige los PDF que quieres combinar
images-to-pdf-picker-title = Elige imágenes para un PDF nuevo
images-to-pdf-done = { $count ->
    [one] Se creó un PDF a partir de { $count } imagen
   *[other] Se creó un PDF a partir de { $count } imágenes
}

# Trim margins (auto-crop).
trim-done = { $count ->
    [one] Se recortó { $count } página
   *[other] Se recortaron { $count } páginas
}
trim-done-skipped = { $count ->
    [one] Se recortó { $count } página · { $skipped } sin nada que recortar
   *[other] Se recortaron { $count } páginas · { $skipped } sin nada que recortar
}
trim-nothing = No hay nada que recortar en estas páginas

# Snapshot (region screenshot capture).
snapshot-prompt = Arrastra para capturar un área
snapshot-save = Guardar…
snapshot-copy = Copiar
snapshot-close = Cerrar
snapshot-copied = Imagen de { $w } × { $h } px copiada
snapshot-saved = Instantánea guardada
snapshot-copy-failed = No se pudo copiar la imagen
snapshot-save-failed = No se pudo guardar la instantánea
snapshot-dpi-72 = 72 ppp
snapshot-dpi-144 = 144 ppp
snapshot-dpi-288 = 288 ppp

flatten-title-forms = ¿Aplanar campos de formulario en “{ $name }”?
flatten-title-markup = ¿Aplanar marcas en “{ $name }”?
embed-empty-all = Este PDF no tiene imágenes incrustadas.

## Herramientas de PDF vectoriales y de objetos de P1: imposición, márgenes, analizador de tamaño, marcas de agua, encabezado y pie, espacios de color, escala de grises, PDF/A, linealización

# Menú Archivo: exportar una copia archivística PDF/A-2b.
save-as-pdfa = Guardar como PDF/A…
# Menú Editar: organizar varias páginas por hoja o crear un folleto grapado a caballo.
arrange-on-sheets = Organizar en hojas…
# Menú Editar: inspeccionar y eliminar marcas de agua o sellos.
remove-watermarks = Eliminar marcas de agua…
# Menú Editar y menú Páginas: añadir encabezados y pies de página en 6 posiciones.
header-footer = Añadir encabezado y pie de página…
# Menú Editar: convertir páginas a escala de grises vectorial real y de imágenes.
convert-to-greyscale = Convertir a escala de grises…
# Paleta de comandos: abrir Organizar en hojas en modo Folleto.
make-booklet-cmd = Crear un folleto…
# Paleta de comandos: abrir Tamaño de página en modo Márgenes.
add-margins-cmd = Añadir márgenes…
# Paleta de comandos: abrir Reducir el tamaño del archivo mostrando el desglose.
show-size-breakdown = Mostrar desglose del tamaño del archivo
# Paleta de comandos: abrir Reducir el tamaño del archivo con Vista web rápida marcada.
save-fast-web-view-copy = Guardar una copia de vista web rápida…
# Paleta de comandos: abrir Propiedades -> Páginas desplazado hasta los espacios de color.
show-colour-spaces = Mostrar espacios de color
# Paleta de comandos: abrir Propiedades -> Páginas desplazado hasta el recuento de anotaciones.
show-annotation-counts = Mostrar recuento de anotaciones

# Palabras clave de búsqueda de la paleta de comandos (no se muestran como títulos; sinónimos separados por comas).
kw-arrange = n-up, 2-up, 4-up, páginas por hoja, imposición, folleto, encuadernación a caballo
kw-margins = ampliar página, sangrado, caja de página
kw-greyscale = escala de grises, grayscale, blanco y negro, monocromo
kw-fast-web = linealizar, optimizar para la web
kw-pdfa = archivo, archivístico, PDF/A-2b, a largo plazo
kw-watermarks = eliminar marca de agua, sello, texto de fondo
kw-header-footer = encabezado, pie de página, fecha, número de página
kw-size = analizar, por qué ocupa tanto, espacio usado

# Cuadro de diálogo Organizar en hojas (N-up y folleto).
impose-title = Organizar en hojas
impose-mode = Diseño
impose-mode-nup = Páginas por hoja
impose-mode-booklet = Folleto
impose-per-sheet = Páginas por hoja
impose-binding = Encuadernación
impose-binding-left = Borde izquierdo
impose-binding-right = Borde derecho
impose-sheet = Hoja
impose-orientation = Orientación
impose-orient-portrait = Vertical
impose-orient-landscape = Horizontal
impose-booklet-orient-note = Hojas horizontales, dos páginas una al lado de la otra.
impose-order = Orden
impose-order-row-ltr = De izquierda a derecha y luego hacia abajo
impose-order-col-ltr = De arriba abajo y luego a la derecha
impose-order-row-rtl = De derecha a izquierda y luego hacia abajo
impose-booklet-padding = { $blanks ->
    [one] { $pages } páginas necesitan { $sheets } hojas. { $blanks } página en blanco va al final.
   *[other] { $pages } páginas necesitan { $sheets } hojas. { $blanks } páginas en blanco van al final.
}
impose-gutter = Medianil
impose-margin = Margen
impose-auto-rotate = Girar las páginas para que quepan
impose-pages = Páginas
impose-scope-all = Todas las páginas
impose-scope-selected = { $count ->
    [one] Página seleccionada ({ $count })
   *[other] Páginas seleccionadas ({ $count })
}
impose-scope-range = Páginas…
impose-sheet-of = Hoja { $current } de { $total }
impose-prev-sheet = Hoja anterior
impose-next-sheet = Hoja siguiente
impose-foot-nup = { $sheets ->
    [one] { $pages } páginas en 1 hoja ({ $paper }, { $orient }). Deshacer las devuelve a su sitio.
   *[other] { $pages } páginas en { $sheets } hojas ({ $paper }, { $orient }). Deshacer las devuelve a su sitio.
}
impose-foot-booklet = { $sheets ->
    [one] { $pages } páginas en 1 hoja, impresas por ambas caras. Voltear en el borde corto.
   *[other] { $pages } páginas en { $sheets } hojas, impresas por ambas caras. Voltear en el borde corto.
}
impose-btn-nup = Organizar páginas
impose-btn-booklet = Crear folleto
impose-err-number = Escribe un número, 0 o más.
impose-err-tight = Los márgenes no dejan sitio para las páginas. Redúcelos.
impose-done-nup = Se organizaron { $pages } páginas en { $sheets } hojas
impose-done-booklet = Se creó un folleto en { $sheets } hojas
impose-failed = No se pudieron organizar las páginas

# Cuadro de diálogo Tamaño de página: modo Añadir márgenes.
size-mode-paper = Tamaño del papel
size-mode-margins = Márgenes
margin-top = Superior
margin-bottom = Inferior
margin-left = Izquierdo
margin-right = Derecho
margin-link = Igual en todos los lados
margin-content = Contenido
margin-keep = Mantener en su sitio
margin-centre = Centrar en la página
margin-foot-same = { $count ->
    [one] 1 página va de { $from } a { $to }.
   *[other] { $count } páginas van de { $from } a { $to }.
}
margin-foot-mixed = Añade márgenes a { $count } páginas.
margin-btn = Añadir márgenes
margin-err-number = Escribe un número para cada lado, 0 o más.
margin-err-too-large = Las páginas no pueden ser mayores de 5.080 × 5.080 mm.
margin-err-zero = Escribe un margen para al menos un lado.
margin-done = { $count ->
    [one] Se añadieron márgenes a { $count } página
   *[other] Se añadieron márgenes a { $count } páginas
}

# Reducir el tamaño del archivo: desglose del tamaño y Vista web rápida.
size-heading = Qué hay en este archivo
size-readout = { $category }: { $size }, { $share } % del archivo
size-bar-now = Ahora
size-bar-copy = Copia
size-col-category = Categoría
size-col-size = Tamaño
size-col-share = Porcentaje
size-col-copy = Copia
size-cat-images = Imágenes
size-cat-fonts = Fuentes
size-cat-content = Flujos de contenido
size-cat-metadata = Metadatos y XMP
size-cat-attachments = Adjuntos
size-cat-annots = Anotaciones y formularios
size-cat-structure = Estructura
size-none = Ninguno
size-bytes-tip = { $bytes } bytes
size-superseded = Incluye { $size } de { $updates } guardados anteriores, que se eliminan en todos los niveles.
size-reading = Leyendo el archivo…
size-failed = No se pudo leer qué contiene este archivo.
reduce-linearize = Vista web rápida
reduce-linearize-help = La primera página se muestra antes de que llegue el resto del archivo.

# Cuadro de diálogo Eliminar marcas de agua.
wm-title = Eliminar marcas de agua
wm-select-all = Seleccionar todo
wm-selected-count = { $selected } de { $total }
wm-kind-annotation = Anotación de marca de agua
wm-kind-marked = Marca de agua marcada
wm-kind-layer = Capa de marca de agua
wm-kind-stamp = Anotación de sello
wm-kind-artwork = Ilustración repetida
wm-places = { $count ->
    [one] { $count } sitio
   *[other] { $count } sitios
}
wm-scanning = Buscando marcas de agua · página { $current } de { $total }
wm-empty-title = No se encontraron marcas de agua
wm-empty-about = Se buscaron en todas las { $pages } páginas anotaciones de marca de agua y de sello, marcas de agua marcadas, capas de marca de agua e ilustraciones tenues repetidas.
wm-empty-add = Añadir marca de agua…
wm-scan-failed = No se pudieron buscar marcas de agua
wm-foot = { $count ->
    [one] Elimina { $count } marca de agua de { $pages } páginas. Deshacer la recupera.
   *[other] Elimina { $count } marcas de agua de { $pages } páginas. Deshacer las recupera.
}
wm-foot-none = Selecciona las marcas de agua que quieres eliminar.
wm-btn = { $count ->
    [one] Eliminar { $count } marca de agua
   *[other] Eliminar { $count } marcas de agua
}
wm-done = { $count ->
    [one] Se eliminó { $count } marca de agua
   *[other] Se eliminaron { $count } marcas de agua
}
wm-failed = No se pudieron eliminar las marcas de agua

# Añadir encabezado y pie de página (modo de 6 posiciones en el cuadro de diálogo Sellos).
hf-title = Añadir encabezado y pie de página
hf-about = Texto en la parte superior e inferior de cada página.
hf-position = Posición
hf-words-at = Texto en { $slot }
hf-chip-date = Fecha
hf-chip-page = Página
hf-chip-pages = Páginas
hf-chip-title = Título
hf-chip-filename = Nombre del archivo
hf-chip-tip = Inserta { $token }: { $example }
hf-font = Fuente
hf-font-sans = Sans
hf-font-serif = Serif
hf-font-mono = Mono
hf-font-other = Otra fuente…
hf-size = Tamaño
hf-date-style = Estilo de fecha
hf-from-edge = Desde el borde
hf-skip-first = Omitir la primera página
hf-err-unknown-macro = “{ $token }” no se puede rellenar. Usa uno de los botones de abajo.
hf-err-empty = Escribe texto en al menos un sitio.
hf-foot = { $count ->
    [one] En { $count } página.
   *[other] En { $count } páginas.
}
hf-btn = Añadir encabezado y pie
hf-done = { $count ->
    [one] Se añadió encabezado y pie a { $count } página
   *[other] Se añadió encabezado y pie a { $count } páginas
}

# Propiedades -> pestaña Páginas: espacios de color y recuento de anotaciones.
props-tab-pages = Páginas
props-colour-label = Color
props-annots-label = Anotaciones
props-colour-heading = Color en este documento
props-colour-convert = Convertir a escala de grises…
props-colour-col-space = Espacio de color
props-colour-col-pages = Páginas
props-colour-col-used = Se usa para
props-colour-output-intent = Intención de salida
props-colour-none = Ninguno
props-colour-images = { $count ->
    [one] Imágenes ({ $count })
   *[other] Imágenes ({ $count })
}
props-colour-text-drawings = texto, dibujos
props-annots-heading = Anotaciones en este documento
props-annots-col-type = Tipo
props-annots-col-count = Cantidad
props-annots-empty = No hay anotaciones

# Cuadro de diálogo Guardar como PDF/A.
pdfa-title = Guardar como PDF/A
pdfa-about = Una copia archivística de “{ $name }”.
pdfa-standard = Estándar
pdfa-standard-value = PDF/A-2b
pdfa-fonts-ok = { $count ->
    [one] { $count } fuente está incrustada
   *[other] Todas las { $count } fuentes están incrustadas
}
pdfa-fonts-none = No hay fuentes que incrustar
pdfa-fonts-missing = { $count ->
    [one] “{ $font }” no está incrustada ni está en este ordenador. Instálala y vuelve a comprobar.
   *[other] { $count } fuentes no están incrustadas ni están en este ordenador ({ $font }). Instálalas y vuelve a comprobar.
}
pdfa-check-again = Volver a comprobar
pdfa-colour = Añade una intención de salida sRGB
pdfa-colour-kept = Conserva la intención de salida existente
pdfa-transparency = La transparencia se conserva (permitida en PDF/A-2)
pdfa-scripts-remove = { $count ->
    [one] Se elimina 1 script
   *[other] Se eliminan { $count } scripts
}
pdfa-scripts-none = No hay scripts
pdfa-attachments-remove = { $count ->
    [one] Se elimina 1 adjunto no compatible con PDF/A
   *[other] Se eliminan { $count } adjuntos no compatibles con PDF/A
}
pdfa-attachments-none = No hay adjuntos que eliminar
pdfa-password = La copia no tiene contraseña
pdfa-metadata = Se escribirá XMP
pdfa-signed-warn = Las firmas digitales no seguirán siendo válidas en la copia archivística.
pdfa-btn = Guardar copia PDF/A…
pdfa-saved = Se guardó “{ $name }”
pdfa-failed = No se pudo guardar la copia PDF/A

# Cuadro de diálogo Convertir a escala de grises.
grey-title = Convertir a escala de grises
grey-include-markup = Marcas y campos de formulario también
grey-summary = { $pages ->
    [one] Cambia { $images } imágenes y { $spaces } espacios de color en 1 página. El texto sigue siendo texto seleccionable.
   *[other] Cambia { $images } imágenes y { $spaces } espacios de color en { $pages } páginas. El texto sigue siendo texto seleccionable.
}
grey-btn = Convertir a escala de grises
grey-done = { $count ->
    [one] Se convirtió { $count } página a escala de grises
   *[other] Se convirtieron { $count } páginas a escala de grises
}
grey-failed = No se pudo convertir a escala de grises
grey-already = Estas páginas ya están en escala de grises.

## Standards and accessibility inspector & guided repair (#417)

check-accessibility = Comprobar normas y accesibilidad…
repair-accessibility = Reparar accesibilidad…
check-accessibility-words = accesibilidad, accessibility, a11y, pdf/ua, pdf/a, wcag, etiquetado, tagged, etiquetas, tags, estructura, structure, normas, standards, conformidad, conformance, verapdf, lector de pantalla, screen reader, inspector
repair-accessibility-words = texto alternativo, alt text, alternate text, corregir etiquetas, fix tags, etiquetar pdf, tag pdf, idioma, language, título, title, decorativo, decorative, artefacto, artifact, wcag, pdf/ua, accesibilidad, accessibility
a11y-title = Comprobar normas y accesibilidad
a11y-pane-findings = Hallazgos
a11y-pane-repair = Reparación
a11y-sec-claims = Declaraciones
a11y-sec-doc = Documento y metadatos
a11y-sec-fonts = Fuentes y texto
a11y-sec-structure = Estructura
a11y-sec-person = Requiere una persona
a11y-sec-fails = { $fail } de { $total } fallan
a11y-sec-all-pass = Las { $total } pasan
a11y-checking-pages = Comprobando { $pages } páginas…
a11y-head-fails = { $fail ->
    [one] 1 comprobación falla · { $review } necesitan una persona
   *[other] { $fail } comprobaciones fallan · { $review } necesitan una persona
}
a11y-head-claim-fails = { $fail ->
    [one] Declara { $claim }, pero 1 comprobación falla
   *[other] Declara { $claim }, pero { $fail } comprobaciones fallan
}
a11y-head-all-pass = Supera las { $pass } comprobaciones · { $review } necesitan una persona
a11y-head-repaired = Se corrigieron { $fixed } de { $before } comprobaciones fallidas. { $remaining } siguen fallando.
a11y-head-repaired-all = Se corrigieron las { $fixed } comprobaciones fallidas.
a11y-head-undone = Se deshizo la reparación.
a11y-claims-note = Lo que el archivo dice cumplir. Una declaración no es una prueba: las comprobaciones siguientes comprueban lo que se puede comprobar aquí.
a11y-not-claimed = No declarado
a11y-claimed = Se declara { $standard }
a11y-checking = Comprobando…
a11y-fixed-now = Corregido ahora
a11y-needs-person = Revisar
a11y-go-to-page = Ir a la página { $page }
a11y-show-all = Mostrar todo ({ $count })
a11y-back-to-check = Volver a la comprobación
a11y-jump-pill = Página { $page }, { $item }
a11y-repair-head = { $auto ->
    [one] Corrige 1 comprobación fallida. { $guided } requieren tu intervención.
   *[other] Corrige { $auto } comprobaciones fallidas. { $guided } requieren tu intervención.
}
a11y-repair-signed-warn = Reparar modifica el documento firmado: las firmas mostrarán que se ha modificado.
a11y-auto = Corregir estructura y metadatos
a11y-auto-note = No cambia el aspecto de las páginas ni escribe nunca texto alternativo.
a11y-what-changes = Qué cambia ({ $count })
a11y-chg-mark-tagged = Marcar el documento como etiquetado
a11y-chg-display-title = Mostrar el título en lugar del nombre del archivo
a11y-chg-tabs = { $count ->
    [one] Establecer el orden de tabulación según la estructura en 1 página
   *[other] Establecer el orden de tabulación según la estructura en { $count } páginas
}
a11y-chg-xmp = Copiar el título y el idioma en los metadatos XMP
a11y-chg-build-tree = Crear el árbol de estructura a partir del diseño de las páginas
a11y-chg-repair-tree = Reparar el árbol de padres de la estructura
a11y-chg-tag-text = { $count ->
    [one] Etiquetar 1 fragmento de texto sin etiquetar en el orden de lectura
   *[other] Etiquetar { $count } fragmentos de texto sin etiquetar en el orden de lectura
}
a11y-chg-artifacts = { $count ->
    [one] Marcar 1 gráfico sin etiquetar como decoración
   *[other] Marcar { $count } gráficos sin etiquetar como decoración
}
a11y-chg-link-annots = Vincular { $links } enlaces y { $forms } campos de formulario en la estructura
a11y-chg-headings = { $count ->
    [one] Renumerar 1 nivel de encabezado omitido
   *[other] Renumerar { $count } niveles de encabezado omitidos
}
a11y-guided-title = Título del documento
a11y-use-heading = Usar “{ $text }”
a11y-title-empty-err = Escribe un título o deja el campo en blanco.
a11y-guided-lang = Idioma del documento
a11y-lang-placeholder = p. ej. en-US
a11y-lang-invalid = “{ $tag }” no es una etiqueta de idioma. Las etiquetas usan guiones, como en-US.
a11y-lang-unknown = No es una etiqueta de idioma habitual. Se escribirá tal como se indique.
a11y-figures-heading = Figuras sin texto alternativo ({ $count })
a11y-figure-label = Página { $page } · figura { $index }
a11y-figure-placeholder = Describe qué muestra esta figura
a11y-decorative = Decorativa
a11y-decorative-note = Los lectores de pantalla la omitirán.
a11y-alt-weak = Di qué muestra la figura, no que es una imagen.
a11y-apply = { $count ->
    [one] Aplicar 1 corrección
   *[other] Aplicar { $count } correcciones
}
a11y-apply-step = Marca una corrección o describe una figura para aplicarla.
a11y-repaired = { $count ->
    [one] Accesibilidad reparada: 1 comprobación corregida
   *[other] Accesibilidad reparada: { $count } comprobaciones corregidas
}
a11y-repair-failed = No se pudo reparar la accesibilidad
a11y-nothing-title = Nada que reparar
a11y-nothing-about = Todas las comprobaciones que se pueden corregir aquí se cumplen.
a11y-show-findings = Mostrar hallazgos
a11y-perms-blocked = Los permisos de este archivo no permiten cambios.
a11y-check-failed-title = No se pudo comprobar este archivo
a11y-check-failed-about = No se pudo leer su estructura.
a11y-check-again = Comprobar de nuevo
props-standards = Normas
props-standards-check = Comprobar…
props-standards-summary-fails = { $fail ->
    [one] { $claim } · { $tagged } · 1 comprobación falla
   *[other] { $claim } · { $tagged } · { $fail } comprobaciones fallan
}
props-standards-summary-pass = { $claim } · { $tagged } · supera las { $pass } comprobaciones
props-standards-none-claimed = Ninguna declarada
props-standards-tagged = etiquetado
props-standards-not-tagged = no etiquetado
a11y-title-placeholder = Añade un título al documento

switch-vertical-tabs = Cambiar a pestañas verticales
switch-horizontal-tabs = Cambiar a pestañas horizontales
collapse-tab-rail = Contraer barra de pestañas vertical
expand-tab-rail = Expandir barra de pestañas vertical
tabs-on-top = Pestañas arriba
tabs-on-side = Pestañas a un lado
tab-position = Posición de las pestañas
new-tab-group = Nuevo grupo de pestañas
add-new-tab-group = Añadir a nuevo grupo
add-to-group = Añadir al grupo
remove-from-group = Quitar del grupo
collapse-tab-group = Contraer grupo
expand-tab-group = Expandir grupo
rename-tab-group = Renombrar grupo…
change-group-color = Cambiar color
ungroup-tabs = Desagrupar
close-tab-group = Cerrar grupo
open-in-group = Abrir en el grupo
# Desktop: the + on a tab group's chip, a new tab (the start screen) in that group.
new-tab-in-group = Nueva pestaña en el grupo
tab-group-name = Nombre del grupo
resize-tab-rail = Cambiar el tamaño de la barra de pestañas vertical
group-teal = Turquesa
group-blue = Azul
group-purple = Morado
group-pink = Rosa
group-red = Rojo
group-orange = Naranja
group-yellow = Amarillo
group-green = Verde
plugins-title = Plugins
plugins-about = Los plugins se ejecutan localmente. Al activar un plugin se conceden los permisos que se indican abajo.
plugins-import = Importar plugin…
plugins-invalid = No se pudo importar este plugin. Comprueba su formato, tamaño e identificador.
plugins-fault = Este plugin se detuvo. Revisa sus permisos antes de intentarlo de nuevo.
plugins-disabled = Desactivado
plugins-enabled = Activado
plugins-running = En ejecución
plugins-reload = Recargar plugin
plugins-remove = Quitar plugin
plugins-run = Ejecutar comando
plugins-read = Leer los detalles del documento y la selección
plugins-edit = Proponer ediciones para que las confirmes
plugins-ui = Mostrar controles
plugins-shader = Renderizar una superficie de tinta
plugins-gpu = Usar gráficos fuera de pantalla
plugins-storage = Conservar ajustes locales
plugins-preview = Dibujar una vista previa
plugins-busy = La vista previa aún se está renderizando. Inténtalo de nuevo en un momento.
plugins-style = Estilo de firma
plugins-standard = Estándar
plugins-output = Genera texto para que lo copies o guardes
plugins-save-text = Guardar texto…
plugins-save-failed = No se pudo guardar este texto. Elige otro archivo e inténtalo de nuevo.
plugins-import-hint = Elige un único paquete TOML o selecciona plugin.toml, main.js y un shade.wgsl opcional juntos.
plugins-result = Resultado del plugin
plugins-truncated = Solo se incluye la primera parte de la selección.
plugins-apply = Aplicar cambios
plugins-ocr = Reconocer texto
plugins-image = Guardar imagen…
plugins-go = Ir a la página
plugins-cancel = Cancelar
plugins-stale = La página ha cambiado. Vuelve a ejecutar el plugin.
plugins-failed = No se pudieron aplicar los cambios. Comprueba la página e inténtalo de nuevo.
plugins-replay = Repetir
plugins-hand = Escritura a mano
plugins-material = Tinta
plugins-color = Color
plugins-annotations-read = Leer anotaciones
plugins-outline-read = Leer el esquema
plugins-page-text = Leer el texto de la página
plugins-links-resolve = Resolver enlaces
plugins-page-preview = Leer una vista previa de la página
plugins-export-text = Genera texto para que lo copies o guardes
plugins-export-image = Exportar una imagen
plugins-metadata-propose = Proponer cambios de metadatos para que los confirmes
plugins-ocr-request = Solicitar reconocimiento de texto
plugins-page-shader = Aplicar un sombreado a la página
plugins-pdf-query = Consultar los detalles de la página del PDF
plugins-page-overlay = Dibujar superposiciones en la página
plugins-vector-recipe = Proponer gráficos vectoriales para que los confirmes
plugins-table-compute = Calcular tablas a partir del contenido de la página
plugins-image-failed = No se pudo guardar la imagen. Elige otro archivo e inténtalo de nuevo.
plugins-ocr-failed = No se pudo reconocer el texto de esta página. Inténtalo de nuevo.
sign-material = Tipo de tinta
sign-plain = Sencillo
sign-blood = Sangre líquida
sign-watercolor = Acuarela
sign-fountain = Estilográfica
sign-ballpoint = Bolígrafo
sign-handwriting = Escritura
sign-slash = Plumazo
sign-cursive = Ejecutivo
sign-print = Cursiva
sign-loose = Suelto
sign-vintage = Vintage
sign-replay = Repetir
sign-ink-error = No se pudo generar el efecto de tinta. Elige “Estándar” en su lugar.

cert-command = Firmar con un certificado…
cert-title = Firmar con un certificado
cert-about = Firma una copia de «{ $name }». El original se conserva sin cambios.
cert-source = Origen del certificado
cert-file = Archivo PKCS#12
cert-card = Tarjeta o token
cert-private = Desbloquear certificados privados
cert-token-hint = Elige un token para desbloquear sus certificados. Es posible que tengas que volver a introducir el PIN al firmar.
cert-pin-needed = Introduce el PIN del token.
cert-bad-url = Introduce una URL HTTP o HTTPS sin usuario ni contraseña.
cert-open-failed = No se pudo abrir el certificado de firma. Comprueba el archivo y la contraseña.
cert-module = Elige una biblioteca PKCS#11 de confianza del proveedor de tu tarjeta o token. Se ejecutará en este equipo.
cert-pick = Certificado
cert-issuer = Emitido por { $issuer } · Caduca el { $date }
cert-pin = PIN del token
cert-field = Campo de firma
cert-new = Crear un campo
cert-root = Elegir una raíz de confianza para el sello de tiempo…
cert-save = Firmar y guardar…
cert-filename = { $name } firmado.pdf
cert-failure = No se pudo firmar la copia. { $error }
cert-reason = Motivo (opcional)
cert-location = Lugar (opcional)
cert-details = Mostrar los datos del firmante en la página
cert-artwork = Imagen de firma
cert-no-art = Ninguna
cert-add-time = Añadir un sello de tiempo de confianza
cert-server = Servidor de sellado de tiempo
cert-custom = Servidor personalizado…
cert-url = URL del servidor de sellado de tiempo
cert-no-eligible = No se encontraron certificados de firma adecuados. Elige un certificado válido que permita firmar documentos.
cert-store-empty = No se encontraron certificados de firma
cert-keychain-hint = Crea o importa un certificado de firma en Acceso a Llaveros y vuelve a comprobarlo.
cert-windows-hint = Importa un certificado de firma con su clave privada en el almacén Personal y vuelve a comprobarlo.
cert-open-keychain = Abrir Acceso a Llaveros
cert-open-windows = Abrir el Administrador de certificados
cert-check-again = Volver a comprobar
cert-store-failed = No se pudo abrir el administrador de certificados. Intenta abrirlo manualmente.
cert-changed = El documento ha cambiado. Vuelve a abrir el cuadro de diálogo de firma para revisarlo.
cert-encrypted = No se puede firmar un PDF protegido con contraseña. Elimina su contraseña y luego firma una copia.
cert-about-field = Firma el campo «{ $field }» en una copia de «{ $name }».
cert-time-privacy = El servidor recibe un resumen de la firma y, para un sello de archivo, otro del documento. El PDF se queda en este dispositivo.

signatures-title = Firmas
signature-details = Detalles de la firma
signature-view-cert = Ver certificado
signature-view-version = Ver versión firmada
signature-version = Versión firmada
signature-checking = Verificando firmas…
signature-empty = Este documento no contiene firmas.
signature-read-failed = No se pudieron verificar las firmas. Vuelve a abrir el PDF guardado e inténtalo de nuevo.
signature-changed = El documento tiene cambios sin guardar. Vuelve a abrir una copia guardada para verificar sus firmas.
signature-preview-failed = No se pudo mostrar la versión firmada.
signature-intact = El contenido firmado está intacto
signature-tampered = El contenido firmado ha cambiado
signature-invalid = Falló la verificación de la firma
signature-unsupported = Firma no compatible
signature-later = Hay revisiones posteriores
signature-latest = No hay revisiones posteriores
signature-coverage-unknown = Se desconoce qué revisiones cubre la firma
signature-signer = Firmante
signature-pdf-time = Hora indicada en el PDF
signature-cms-time = Hora declarada por el firmante
signature-time = Hora de la firma
signature-timestamp = Sello de tiempo
signature-provider = Proveedor del sello de tiempo
signature-verified-time = Hora verificada
signature-absent = Sin sello de tiempo
signature-verified = Verificado
signature-failed = Error de verificación
signature-unknown = Desconocido
signature-unchecked = Sin comprobar
signature-not-supported = No compatible
signature-valid-at-timestamp = Válido a la hora del sello de tiempo
signature-valid-at-signing = Válido a la hora declarada
signature-valid-now = Válido actualmente
signature-permitted = Permite firmar documentos
signature-trust = Confianza en el firmante
signature-trusted = De confianza
signature-untrusted = No es de confianza
signature-root = Elegir certificado raíz de confianza…
signature-root-hint = Elige un certificado raíz de confianza en formato PEM solo para esta verificación. La configuración de confianza del sistema no cambiará.
signature-root-failed = No se pudo leer el certificado raíz. Elige un certificado en formato PEM.
signature-revocation = Revocación
signature-issuer = Emisor
signature-serial = Número de serie
signature-start = Válido desde
signature-end = Caduca el
signature-fingerprint = Huella digital SHA-256
signature-embedded = Certificados incrustados
signature-yes = Sí
signature-no = No
signature-reason = Motivo
signature-location = Lugar
signature-contact = Contacto

sig-panel-view = Ver firmas
sig-panel-compare = Comparar versiones
sig-panel-current = Versión actual
sig-panel-missing = Esta página no existe en esta versión
sig-panel-bytes = Rangos de bytes
sig-panel-changes = Cambios permitidos
sig-panel-none = Ninguno
sig-panel-forms = Rellenar formularios y firmar
sig-panel-notes = Rellenar formularios, firmar y anotar
sig-panel-system = Verificado con una raíz del sistema.
sig-panel-explicit = Verificado con la raíz seleccionada.
sig-panel-usage = El certificado no permite firmar documentos.
sig-panel-expired = Ha caducado un certificado de la cadena.
sig-panel-future = Un certificado de la cadena aún no es válido.
sig-panel-self = El certificado es autofirmado.
sig-panel-roots = No hay raíces del sistema disponibles.
sig-panel-invalid = No se pudo verificar la cadena de certificados.
sig-panel-root = El certificado raíz no es de confianza.
sig-panel-intermediate = Falta un certificado intermedio.
sig-panel-issuer = El emisor es desconocido.

web-sign-verify = Verificar firmas
web-sign-save = Firmar y descargar…
web-sign-key = Elegir clave privada…
web-sign-pem = Si el archivo PEM no contiene la clave privada, elige un archivo de clave aparte.
web-sign-invisible = Firmar sin marca visible
web-sign-local = La firma se realiza en este navegador. El PDF y la clave privada permanecen en este dispositivo.

cert-sign-new-local = Local
cert-sign-new-signer = Firmante local
cert-sign-new-local-hint = Crea un certificado de prueba autofirmado solo para esta copia. Los demás no confiarán en él automáticamente.
cert-sign-new-local-cert = Certificado local autofirmado
cert-sign-new-generate = Crear certificado
cert-sign-new-formats = Elige un archivo PKCS#12, PEM o DER. Para PEM o DER puedes elegir una clave privada aparte.
cert-sign-new-key = Elegir una clave privada aparte…
cert-sign-new-kind = Tipo de firma
cert-sign-new-approve = Aprobar el documento
cert-sign-new-lock = Certificar: sin cambios (P1)
cert-sign-new-forms = Certificar: permitir formularios y firmas (P2)
cert-sign-new-notes = Certificar: permitir formularios, firmas y comentarios (P3)
cert-sign-new-crls = Añadir listas de revocación…
cert-sign-new-lt = Para la validación a largo plazo, añade listas DER vigentes de las cadenas del firmante y de la autoridad de sellado de tiempo.
cert-sign-new-archive = Añadir un sello de tiempo de archivo
cert-sign-new-name-limit = Escribe un nombre de hasta 45 caracteres.
cert-sign-new-crl-limit = Elige hasta 64 listas de revocación con un máximo de 32 MiB en total.

sig-panel-trailing = Hay datos sin verificar tras la versión firmada
sig-panel-forbidden = Los cambios posteriores no están permitidos
sig-panel-permitted = Los cambios posteriores están permitidos
sig-panel-unclear = No se pudo confirmar si se permiten los cambios posteriores
sig-panel-good = No revocado
sig-panel-revoked = Revocado
sig-panel-ltv = Validación a largo plazo
sig-panel-root-hint = Elige una raíz PEM o DER de confianza solo para esta comprobación. La configuración del sistema no cambiará.

web-sign-format = Archivo PEM o DER

sig-diff-revisions = Revisiones posteriores
sig-diff-fields = Campos modificados
sig-diff-locked = Campos bloqueados modificados
sig-diff-content = Contenido de página
sig-diff-evidence = Datos de validación
sig-diff-other = Otros cambios

synctex-section = SyncTeX
synctex-enabled = Integración con SyncTeX
synctex-enabled-about = Permite a los editores de LaTeX saltar a líneas en este PDF y volver al código fuente.
synctex-editor = Editor de TeX
synctex-editor-about = Abre la línea de código fuente detrás de un punto de la página.
synctex-editor-args = Argumentos del editor
synctex-editor-args-about = %file, %line y %column representan el código fuente; %file debe ser un argumento propio.
synctex-jump-to-source = Ir al código fuente TeX
synctex-no-editor = No se pudo abrir el código fuente: no hay ningún editor de TeX elegido.
synctex-editor-failed = No se pudo abrir el código fuente en tu editor de TeX.
synctex-no-match = Ningún código fuente TeX coincide con ese punto de la página.
synctex-editor-choose = Elegir…
synctex-editor-other = Otro…
synctex-editor-program = Programa del editor
synctex-editor-program-about = Su nombre o la ruta hasta él.
synctex-choose-editor = Elegir editor
synctex-confirm-title = ¿Abrir { $name } en tu editor de TeX?
synctex-confirm-body = { $name } está fuera de la carpeta de este documento.
synctex-confirm-open = Abrir en el editor
