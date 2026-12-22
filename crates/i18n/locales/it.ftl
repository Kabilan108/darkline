# Italiano: the interface translated from en.ftl (crates/i18n).

language-name = Italiano
open = Apri…
open-recent = Apri recenti
close-tab = Chiudi scheda
cancel = Annulla
close = Chiudi
copy-as-markdown = Copia come Markdown
copy = Copia
select-all = Seleziona tutto
fit-width = Adatta alla larghezza
fit-page = Adatta alla pagina
zoom-percent = { $percent }%
reveal-finder = Mostra nel Finder
reveal-explorer = Mostra in Esplora file
reveal-folder = Mostra nella cartella
done = Fine
open-a-pdf = Apri un PDF
tab-opening = Apertura
tab-failed = Impossibile aprire
tab-edited = Modificato
tab-attention = Richiede attenzione
tabs = Schede
main-menu = Menu principale
close-other-tabs = Chiudi altre schede
close-tabs-right = Chiudi schede a destra
duplicate-tab = Duplica scheda
mute-tab = Disattiva audio scheda
unmute-tab = Riattiva audio scheda
sidebar = Barra laterale
goto-of = di { $count }
go-to-page-help = Vai alla pagina
zoom-out-help = Zoom indietro
zoom = Zoom
zoom-in-help = Zoom avanti
find = Trova
find-invalid = Espressione errata
find-no-matches = Nessun risultato
find-hit-page = pagina { $page }
previous-match = Risultato precedente
next-match = Risultato successivo
replace-with = Sostituisci con
replace-match = Sostituisci
replace-all = Sostituisci tutto
replace-done = Sostituite: { $count }
replace-refused = Non sostituite: { $count }
replace-failed = Impossibile sostituire
replace-toggle = Sostituisci
replace-menu = Sostituisci…
replace-skipped-layout = { $count ->
    [one] { $count } occorrenza non si è potuta sostituire senza cambiare l’impaginazione della sua riga
   *[other] { $count } occorrenze non si sono potute sostituire senza cambiare l’impaginazione delle loro righe
}
replace-skipped-lines = { $count ->
    [one] { $count } occorrenza occupa due righe
   *[other] { $count } occorrenze occupano due righe
}
replace-skipped-styles = { $count ->
    [one] { $count } occorrenza mescola stili di testo
   *[other] { $count } occorrenze mescolano stili di testo
}
replace-skipped-text = { $count ->
    [one] { $count } occorrenza è in un testo che non si può ancora modificare
   *[other] { $count } occorrenze sono in un testo che non si può ancora modificare
}
replace-skipped-other = { $count ->
    [one] { $count } occorrenza non si è potuta sostituire in modo pulito
   *[other] { $count } occorrenze non si sono potute sostituire in modo pulito
}
replace-pages = { $count ->
    [one] pagina { $pages }
   *[other] pagine { $pages }
}
outline = Indice
add-bookmark = Aggiungi segnalibro
generate-outline = Genera indice
filter = Filtra
filter-outline-label = Filtra l’indice
outline-no-matches = Nessuna voce corrisponde.
outline-looking = Ricerca dei titoli…
outline-empty = Nessun segnalibro. Aggiungine uno per la pagina visualizzata ({ $keys }) oppure genera un indice dai titoli.
collapse = Comprimi
expand = Espandi
outline-row-matches = Corrisponde
recent = Recenti
start-drop-hint = Trascina i file qui oppure premi { $keys }
start-scan = Scansiona…
start-new-blank = Documento vuoto
start-try-sample = Prova l’esempio
start-drop-pdfs = Trascina qui i PDF
start-open-another = Apri un altro
start-or-press = oppure premi { $keys }
start-more-recent = { $count ->
    [one] { $count } altro in Apri recenti
   *[other] Altri { $count } in Apri recenti
}
start-recent-detail = { $folder } · { $pages } pp.
start-recent-pages = { $count ->
    [one] { $count } pagina
   *[other] { $count } pagine
}
cant-open = Impossibile aprire { $name }
open-missing = Il file non c’è più. Potrebbe essere stato spostato, rinominato o eliminato.
open-denied = Non hai l’autorizzazione per leggere questo file.
open-folder = Questa è una cartella, non un PDF.
open-empty = Il file è vuoto.
open-not-pdf = Questo file non è un PDF.
open-damaged = Il file è danneggiato e non può essere riparato.
open-truncated = Il file è troncato: nessuna delle sue pagine si trova nella parte presente.
open-unreadable = Impossibile leggere il file.
open-details = Dettagli
open-hide-details = Nascondi dettagli
open-in-split-view = Apri in Split view
choose-a-document = Scegli un documento
this-document = Questo documento
swap-sides = Scambia i lati
stack-top-and-bottom = Disponi sopra e sotto
side-by-side = Disponi affiancati
separate-views = Viste separate
close-left-pane = Chiudi riquadro sinistro
close-right-pane = Chiudi riquadro destro
close-top-pane = Chiudi riquadro superiore
close-bottom-pane = Chiudi riquadro inferiore
split-right-ahead = { $count ->
    [one] Il riquadro a destra è { $count } pagina più avanti
    [many] Il riquadro a destra è { $count } di pagine più avanti
   *[other] Il riquadro a destra è { $count } pagine più avanti
}
split-left-ahead = { $count ->
    [one] Il riquadro a sinistra è { $count } pagina più avanti
    [many] Il riquadro a sinistra è { $count } di pagine più avanti
   *[other] Il riquadro a sinistra è { $count } pagine più avanti
}
split-bottom-ahead = { $count ->
    [one] Il riquadro in basso è { $count } pagina più avanti
    [many] Il riquadro in basso è { $count } di pagine più avanti
   *[other] Il riquadro in basso è { $count } pagine più avanti
}
split-top-ahead = { $count ->
    [one] Il riquadro in alto è { $count } pagina più avanti
    [many] Il riquadro in alto è { $count } di pagine più avanti
   *[other] Il riquadro in alto è { $count } pagine più avanti
}
split-pane-of = { $n } di 2
split-other-pane = Mostra l'altro riquadro
compare-with = Confronta con…
compare = Confronta
compare-with-current-tab = Confronta con la scheda corrente
stop-comparing = Interrompi confronto
next-change = Modifica successiva
previous-change = Modifica precedente
change-n-of = { $n } di { $count }
changes-count = { $count ->
    [one] { $count } modifica
    [many] { $count } di modifiche
   *[other] { $count } modifiche
}
no-differences = Nessuna differenza
comparing = Confronto in corso…
comparing-percent = Confronto in corso… { $percent }%
little-in-common = Questi documenti hanno poco in comune
changes = Modifiche
changes-kinds = Aggiunte: { $added } · Eliminate: { $deleted } · Modificate: { $changed } · Spostate: { $moved }
old-side = Vecchio
new-side = Nuovo
synced-by-content = Sincronizzato in base al contenuto
only-in-new = Solo nel nuovo
not-in-new = Assente nel nuovo
page-moved = Pagina spostata
page-changed = Pagina modificata
page-only-in-new = Pagina solo nel nuovo
page-not-in-new = Pagina assente nel nuovo
drawing-changed = Disegno modificato
field-changed = { $name }: “{ $old }” → “{ $new }”
comment-changed = Commento modificato: { $name }
words-replaced = “{ $old }” → “{ $new }”
words-moved = “{ $text }” spostato
words-added = { $count ->
    [one] { $count } parola aggiunta
    [many] { $count } di parole aggiunte
   *[other] { $count } parole aggiunte
}
words-added-text = “{ $text }” aggiunto
words-deleted = { $count ->
    [one] { $count } parola eliminata
    [many] { $count } di parole eliminate
   *[other] { $count } parole eliminate
}
words-deleted-text = “{ $text }” eliminato
change-map-page = Pagina { $page } · { $count ->
    [one] { $count } modifica
    [many] { $count } di modifiche
   *[other] { $count } modifiche
}
settings = Impostazioni
troubleshooting = Risoluzione dei problemi
debug-logs = Log di debug
debug-logs-about = Più dettagli nel log per individuare un problema
log-file = File di log
log-not-written = Non scritto: non c’è una cartella per i log
menu-file = File
menu-edit = Modifica
menu-view = Vista
menu-bookmarks = Segnalibri
menu-window = Finestra
save = Salva
save-as = Salva con nome…
save-repaired-copy = Salva copia riparata…
reduce-file-size = Riduci dimensione file…
encrypt = Crittografa…
properties = Proprietà…
save-as-pdf = Salva come PDF…
print = Stampa…
export = Esporta
export-text = Testo…
export-markdown = Markdown…
export-word = Word…
export-excel = Excel…
export-as-text = Esporta come testo
export-as-markdown = Esporta come Markdown
export-as-word = Esporta come Word
export-as-excel = Esporta come Excel
export-pages = Pagine
export-pages-all = Tutte
export-pages-current = Pagina corrente
export-pages-range = Intervallo
export-range = Pagine da esportare
export-range-example = 1-5, 8
export-range-invalid = { $count ->
    [one] Digita le pagine, ad esempio 1-5, 8 (il documento ha una pagina).
    [many] Digita le pagine, ad esempio 1-5, 8 (il documento ha { $count } di pagine).
   *[other] Digita le pagine, ad esempio 1-5, 8 (il documento ha { $count } pagine).
}
export-images = Salva le immagini in una cartella accanto al file
export-page-marks = Contrassegna dove iniziano le pagine
export-front-matter = Aggiungi in alto le informazioni del documento
export-layout = Layout
export-layout-paragraphs = Paragrafi
export-layout-lines = Righe come sulla pagina
export-layout-keep = Mantieni layout
export-form-feeds = Separa le pagine con avanzamento modulo
export-sheets = Fogli
export-sheets-table = Per tabella
export-sheets-page = Per pagina
export-sheets-document = Un foglio
export-ocr = Riconosci il testo nelle pagine scansionate
export-button = Esporta…
export-working = Esportazione…
export-failed = Impossibile esportare: { $error }
settings-menu = Impostazioni…
undo = Annulla
redo = Ripeti
rotate-left = Ruota a sinistra
rotate-right = Ruota a destra
duplicate-pages = Duplica pagine
delete-pages = Elimina pagine
insert-blank-page = Inserisci pagina vuota
insert-from-file = Inserisci da file…
extract-pages = Estrai pagine…
crop = Ritaglia…
page-size = Dimensione pagina…
sign = Firma…
stamp = Filigrana…
number-pages = Numera pagine…
add-image = Aggiungi immagine…
find-menu = Trova…
find-next = Trova successivo
find-previous = Trova precedente
zoom-in = Zoom avanti
zoom-out = Zoom indietro
automatic-layout = Layout automatico
single-page = Pagina singola
two-pages = Due pagine
page-grid = Griglia di pagine
cover-page-alone = Copertina separata
right-to-left = Da destra a sinistra
go-to-page = Vai alla pagina…
back = Indietro
forward = Avanti
toggle-sidebar = Mostra/Nascondi barra laterale
pages = Pagine
customize-toolbar = Personalizza barra degli strumenti…
split-view = Split view
toggle-split-view = Mostra/Nascondi Split view
close-pane = Chiudi riquadro
sync-scrolling = Sincronizza scorrimento
match-pages = Abbina pagine
rename-bookmark = Rinomina segnalibro
delete-bookmark = Elimina segnalibro
delete-bookmarks = { $count ->
    [one] Elimina { $count } segnalibro
   *[other] Elimina { $count } segnalibri
}
set-bookmark-to-current-view = Imposta segnalibro sulla vista corrente
indent-bookmark = Aumenta rientro
outdent-bookmark = Riduci rientro
expand-all = Espandi tutto
collapse-all = Comprimi tutto
filter-outline = Filtra indice
generate-outline-from-contents = Genera indice dal sommario
generate-outline-from-headings = Genera indice dai titoli
use-generated-outline = Usa indice generato
discard-generated-outline = Ignora indice generato
show-next-tab = Mostra scheda successiva
show-previous-tab = Mostra scheda precedente
exit = Esci
quit = Esci
tools-add = Aggiungi { $name }
reset-to-default = Ripristina predefiniti
page-layout = Layout pagina
pages-per-row = Pagine per riga
pages-per-row-auto = Automatico
colour = Colore
colour-yellow = Giallo
colour-green = Verde
colour-blue = Blu
colour-purple = Viola
colour-red = Rosso
colour-black = Nero
colour-white = Bianco
markup-highlight = Evidenzia
markup-underline = Sottolinea
markup-strike-through = Barrato
markup-note = Nota
markup-rectangle = Rettangolo
markup-ellipse = Ellisse
markup-fill = Riempimento
markup-fill-none = Nessuno
markup-arrow = Freccia
markup-line = Linea
markup-line-width = Spessore linea
markup-redact = Oscura
markup-edit-text = Modifica testo
markup-text-size = Dimensione
markup-text-font = Font
markup-text-box = Casella di testo
markup-move-left = Sposta a sinistra
markup-move-right = Sposta a destra
markup-move-up = Sposta in alto
markup-move-down = Sposta in basso
markup-delete-note = Elimina nota
page-n = Pagina { $n }
page-failed = Impossibile mostrare questa pagina
page-incomplete = Impossibile disegnare l’intera pagina. Prova una risoluzione più bassa.
pages-duplicate = Duplica
pages-delete = Elimina
pages-extract = Estrai…
pages-field = Pagine
scope-this-page = Questa pagina
scope-all = Tutte
scope-odd = Dispari
scope-even = Pari
scope-range = Intervallo
crop-apply-to = Applica a
crop-misses-pages = Il riquadro non copre quelle pagine
crop-needs-box = Prima trascina un riquadro sulla pagina
crop-note = Nasconde ciò che sta fuori dal riquadro. Oscura rimuove il contenuto.
crop-fit-to-content = Adatta al contenuto
crop-reset = Reimposta ritaglio
crop-button = Ritaglia
crop-button-help = Invio. Nasconde ciò che sta fuori dal riquadro; Oscura rimuove il contenuto
page-size-title = Dimensione pagina
page-size-about = Mette le pagine su un'altra carta. Se il contenuto viene adattato, resta per intero; se mantiene la sua dimensione, ciò che supera il nuovo bordo viene nascosto.
page-size-size = Formato
paper-letter = Letter
paper-legal = Legal
paper-custom = Personalizzato
page-size-width = Larghezza
page-size-height = Altezza
page-size-unit = Unità
page-size-content = Contenuto
page-size-scale-to-fit = Adatta al formato
page-size-keep-centred = Mantieni dimensione, centrato
page-size-note = { $count ->
    [one] Su { $count } pagina. Ogni pagina mantiene il proprio orientamento.
    [many] Su { $count } di pagine. Ogni pagina mantiene il proprio orientamento.
   *[other] Su { $count } pagine. Ogni pagina mantiene il proprio orientamento.
}
page-size-invalid = Inserisci una larghezza e un'altezza comprese tra ¼ di pollice e 200 pollici
page-size-change = Cambia formato
save-changes = Salvare le modifiche apportate a “{ $name }”?
save-changes-about = Se non le salvi, le modifiche andranno perse.
dont-save = Non salvare
file-changed = Un'altra app ha modificato “{ $name }”
file-changed-about = Le modifiche non salvate sono ancora qui. Salva una copia per mantenere entrambe le versioni, oppure salva comunque per sostituire la versione dell'altra app con la tua.
save-copy = Salva una copia…
save-anyway = Salva comunque
discard-changes = Ignora modifiche
file-missing = “{ $name }” è stato spostato o eliminato. Le modifiche non salvate sono ancora qui: salva una copia per mantenerle.
journal-failed = Spazio di archiviazione pieno: le modifiche non salvate non possono essere protette. Libera un po' di spazio.
password-changes-body = “{ $name }” è stato spostato o eliminato, ma le modifiche non salvate sono conservate. Inserisci la password per recuperarle.
save-as-title = Salva con nome
save-repaired-copy-title = Salva copia riparata
repaired-copy-name = { $name } (riparato).pdf
repaired-notice = Questo file era danneggiato. { $app } l'ha riparato per la visualizzazione; il file sul disco non è stato modificato.
insert-dialog-title = Inserisci pagine da
extract-dialog-title = Estrai pagine in
extract-file-name = { $name } (pagine).pdf
add-image-title = Aggiungi immagine
images-filter = Immagini
untitled = Senza titolo
untitled-n = Senza titolo { $n }
cant-edit = Impossibile modificare { $name }: { $error }
cant-show-edit = Impossibile mostrare la modifica: { $error }
needs-a-page = Un documento deve avere almeno una pagina
cant-insert = Impossibile inserire { $name }: { $error }
cant-save = Impossibile salvare { $name }: { $error }
save-as-open-elsewhere = è aperto in un'altra scheda con modifiche non salvate
not-saved-appended = Non salvato: { $name } sarebbe stato aggiornato in modo incrementale, non riscritto
not-saved-doesnt-open = Non salvato: il risultato non si apre ({ $error })
not-saved-page-count = { $got ->
    [one] Non salvato: il risultato ha una pagina invece di { $want }
    [many] Non salvato: il risultato ha { $got } di pagine invece di { $want }
   *[other] Non salvato: il risultato ha { $got } pagine invece di { $want }
}
not-saved-redactions = { $count ->
    [one] Non salvato: rimane { $count } carattere nelle aree oscurate (“{ $sample }”)
    [many] Non salvato: rimangono { $count } di caratteri nelle aree oscurate (“{ $sample }”)
   *[other] Non salvato: rimangono { $count } caratteri nelle aree oscurate (“{ $sample }”)
}
not-saved-unchecked = Non salvato: impossibile verificare il risultato ({ $error })
cant-read = Impossibile leggere { $name }: { $error }
cant-add = Impossibile aggiungere { $name }: { $error }
cant-add-images = Impossibile aggiungere le immagini: { $error }
cant-make-from-images = Impossibile creare un documento dalle immagini: { $error }
outline-still-reading = L'indice è ancora in lettura; riprova tra un momento.
outline-no-contents = Non è stato trovato un sommario con link da cui creare un indice.
outline-no-headings = Non sono stati trovati titoli da cui creare un indice.
outline-cant-make = Impossibile creare un indice: { $error }
apply = Applica
size-mb = { $size } MB
size-kb = { $size } KB
size-bytes = { $count ->
    [one] { $count } byte
    [many] { $count } di byte
   *[other] { $count } byte
}
month-1 = gen
month-2 = feb
month-3 = mar
month-4 = apr
month-5 = mag
month-6 = giu
month-7 = lug
month-8 = ago
month-9 = set
month-10 = ott
month-11 = nov
month-12 = dic
date = { $day } { $month } { $year }
date-time = { $date }, { $time }
reduce-title = Riduci dimensione file
reduce-about = Una copia più piccola di “{ $name }”, di cui è stato verificato che si apra con tutte le pagine.
reduce-lossless = Senza perdita
reduce-balanced = Bilanciata
reduce-smallest = Minima
reduce-compression = Compressione
reduce-lossless-about = I flussi vengono compattati e ricompressi; le pagine restano identiche.
reduce-balanced-about = Inoltre: le immagini con risoluzione superiore a 150 dpi vengono ridimensionate e salvate in JPEG, adatte alla lettura e alla stampa.
reduce-smallest-about = Inoltre: le immagini con risoluzione superiore a 72 dpi vengono ridimensionate e salvate in JPEG a qualità inferiore, per lo schermo.
reduce-working = Calcolo della dimensione…
reduce-cant = Impossibile comprimere: { $error }
reduce-no-smaller = Ora { $size }; comprimerlo non lo renderebbe più piccolo.
reduce-smaller = { $before } → { $after }, { $percent }% in meno
reduce-target = Peso max
reduce-target-about = La copia più fine che sta sotto la dimensione scelta: le immagini sono ridotte e salvate come JPEG solo quanto serve, mai sotto i 72 dpi.
reduce-target-sizes = Dimensione massima
reduce-target-other = Altra
reduce-target-invalid = Inserisci una dimensione come 2 MB o 500 KB
reduce-target-met = { $before } → { $after }, { $percent }% in meno, sotto { $target }
reduce-target-already = Ora { $size }; già sotto { $target }.
reduce-target-missed = La copia leggibile più piccola è di { $after }, ancora sopra { $target }
reduce-signed = La riduzione rimuove la firma digitale; “Salva copia” mantiene il file firmato.
reduce-unsaved-kept = Le modifiche non salvate vengono incluse nella copia.
reduce-save-copy = Salva copia…
reduce-save-title = Salva copia ridotta
reduce-file-name = { $name } (ridotta).pdf
result-page-count = { $got ->
    [one] il risultato ha una pagina invece di { $want }
    [many] il risultato ha { $got } di pagine invece di { $want }
   *[other] il risultato ha { $got } pagine invece di { $want }
}
result-doesnt-open = il risultato non si apre ({ $error })
cant-write = Impossibile scrivere { $name }: { $error }
not-saved = Non salvato: { $error }
encrypt-title = Crittografa “{ $name }”
encrypt-about = Chiunque lo apra dovrà digitare la password (AES-256). Una password dimenticata non può essere recuperata.
encrypt-button = Crittografa
password = Password
password-verify = Verifica
password-dialog-about = Per aprire “{ $name }” serve una password. Digitane una nuova per cambiarla o rimuovila per consentire a chiunque di aprirlo.
password-change = Cambia password
password-remove = Rimuovi password
password-needed = Digita una password.
passwords-differ = Le password non coincidono.
password-locked = { $name } è bloccato
password-agent-waiting = { $agent } aspetta di aprirlo. La tua password resta in { $app }.
password-didnt-work = Quella password non ha funzionato
password-show = Mostra password
password-hide = Nascondi password
password-unlock = Sblocca
password-protected-about = Digita la sua password per aprirlo.
properties-title = Proprietà
meta-title = Titolo
meta-author = Autore
meta-subject = Oggetto
meta-keywords = Parole chiave
meta-application = Applicazione
meta-producer = Produttore
meta-created = Data creazione
meta-modified = Data modifica
meta-pdf-version = Versione PDF
meta-size = Dimensione
meta-password-yes = Sì (AES)
meta-password-none = Nessuna
number-pages-title = Numera pagine
number-pages-about = Numeri di pagina o numeri Bates per la produzione documentale, apposti sulle pagine.
stamp-title = Filigrana
stamp-about = Una filigrana su tutte le pagine o un timbro su un bordo.
stamp-add = Aggiungi filigrana
stamp-style = Stile
stamp-format = Formato
stamp-position = Posizione
stamp-size = Dimensione
stamp-opacity = Opacità
stamp-text = Testo
stamp-prefix = Prefisso
stamp-start-at = Inizia da
stamp-digits = Cifre
stamp-page-numbers = Numeri di pagina
stamp-bates = Bates
stamp-watermark = Filigrana
stamp-stamp = Timbro
stamp-format-page = Pagina { $n }
stamp-format-of = { $n } di { $pages }
stamp-text-help = I codici { $page }, { $pages } e { $file } vengono sostituiti automaticamente.
at-top-left = In alto a sinistra
at-top = In alto
at-top-right = In alto a destra
at-left = A sinistra
at-centre = Al centro
at-right = A destra
at-bottom-left = In basso a sinistra
at-bottom = In basso
at-bottom-right = In basso a destra
stamp-all-pages = Tutte le pagine
stamp-selected-pages = { $count ->
    [one] Pagina selezionata
    [many] { $count } di pagine selezionate
   *[other] { $count } pagine selezionate
}
stamp-preview = Anteprima
stamp-on-pages = { $count ->
    [one] Su { $count } pagina.
    [many] Su { $count } di pagine.
   *[other] Su { $count } pagine.
}
stamp-start-invalid = “Inizia da” accetta un numero intero.
stamp-digits-invalid = “Cifre” accetta un valore da 1 a 12.
stamp-text-needed = Digita il testo del timbro.
stamp-source = Origine filigrana
stamp-image-title = Scegli un'immagine
stamp-image-needed = Prima scegli un'immagine.
stamp-rotation = Rotazione
stamp-behind = Dietro il contenuto della pagina
clear = Cancella
sign-help = Firma
sign-signatures = Firme
sign-click-where = Fai clic dove va la firma
sign-signature-n = Firma { $n }
sign-place = Posiziona sulla pagina
sign-delete = Elimina firma
sign-create = Crea firma…
sign-new-title = Nuova firma
sign-new-about = Disegnala, digitane il testo o usa una sua immagine. Viene inserita nella pagina come la vedi qui.
sign-from = Origine firma
sign-draw = Disegna
sign-type = Digita
sign-image = Immagine
sign-here = Firma qui
sign-pad = Area firma
sign-typed-empty = Il tuo nome, come firma
sign-image-empty = Una foto o una scansione della tua firma su carta chiara
sign-ink = Inchiostro
sign-name = Nome
sign-your-name = Il tuo nome
sign-image-note = La carta viene tolta: viene inserito solo l'inchiostro.
sign-choose-image = Scegli immagine…
sign-choose-image-title = Scegli un'immagine della firma
sign-kept-here = Conservata solo su questo computer.
sign-save = Salva firma
sign-need-drawing = Prima disegna la tua firma nel riquadro.
sign-need-name = Prima digita il tuo nome.
sign-need-image = Prima scegli un'immagine della tua firma.
sign-no-folder = Su questo computer non c'è una cartella in cui conservare le firme.
sign-cant-keep = Impossibile conservare la firma: { $error }
sign-cant-use = Impossibile usare { $name }: { $error }
redact-drag = Trascina per contrassegnare un'area
redact-marked = { $count ->
    [one] { $count } area contrassegnata
    [many] { $count } di aree contrassegnate
   *[other] { $count } aree contrassegnate
}
redact-mark-hit = Contrassegna risultato
redact-mark-hit-help = Contrassegna il risultato di ricerca corrente
redact-mark-all = Contrassegna tutti ({ $count })
redact-mark-all-help = Contrassegna tutti i risultati di ricerca
redact-apply-ellipsis = Applica oscuramenti…
redact-confirm = { $count ->
    [one] Applicare { $count } oscuramento?
    [many] Applicare { $count } di oscuramenti?
   *[other] Applicare { $count } oscuramenti?
}
redact-about = Il testo, i pixel delle immagini e le annotazioni sotto le aree contrassegnate vengono rimossi e coperti di nero. Dopo il salvataggio non saranno più nel file; fino ad allora, Annulla li ripristina.
redact-apply = Applica oscuramenti
form-certified = Questo documento è certificato: compilare il modulo potrebbe invalidare la certificazione
form-certified-locked = Questo documento è certificato contro qualsiasi modifica: compilare il modulo invalida la certificazione
redact-pictures = Dove qualcosa non può essere rimosso con precisione, quella parte della pagina diventa un'immagine.
redact-hidden = { $count ->
    [one] Anche un segnalibro o una proprietà del documento contiene il testo contrassegnato.
    [many] Anche { $count } di segnalibri o proprietà del documento contengono il testo contrassegnato.
   *[other] Anche { $count } segnalibri o proprietà del documento contengono il testo contrassegnato.
}
redact-remove-hidden = Rimuovilo anche da lì
redact-not-applied = Non applicato.
redact-not-applied-because = Non applicato: { $error }
redact-unchecked = Non applicato: non è stato possibile verificare il risultato ({ $error }).
redact-left = { $count ->
    [one] Non applicato: { $count } carattere sotto i contrassegni non è stato rimosso (“{ $sample }”). Il testo potrebbe essere disegnato in un modo che l'oscuramento non è ancora in grado di riscrivere.
    [many] Non applicato: { $count } di caratteri sotto i contrassegni non sono stati rimossi (“{ $sample }”). Il testo potrebbe essere disegnato in un modo che l'oscuramento non è ancora in grado di riscrivere.
   *[other] Non applicato: { $count } caratteri sotto i contrassegni non sono stati rimossi (“{ $sample }”). Il testo potrebbe essere disegnato in un modo che l'oscuramento non è ancora in grado di riscrivere.
}
text-cant-set = Impossibile comporre { $chars }: non è presente né in { $font } né nei font standard
text-box-cant-set = Impossibile comporre { $chars }: nessun font su questo computer lo contiene
text-substituted = Il font { $font } incorporato non contiene { $chars }: si usa invece { $other }
text-embedded = { $font } (incorporato)
text-not-embedded = { $font } (non incorporato: i lettori usano i propri font)
text-past-edge = Supera il bordo del testo circostante
text-click-block-mac = Fai clic su un paragrafo o una riga per cambiarne il testo; con ⌥, una sola riga
text-click-block = Fai clic su un paragrafo o una riga per cambiarne il testo; con { $alt }, una sola riga
text-line-only = Si modifica una riga alla volta: { $why }
text-split = Dividi prima di questa riga
text-join = Unisci al successivo
text-wont-fit = Non entra nello spazio sotto
text-fit = Adatta ({ $size } pt)
text-fit-none = Nemmeno un decimo più piccolo entra
text-overlap = Lascia sovrapporre
text-close-up = Chiudi lo spazio
signed-notice = Firme digitali rilevate, non verificate. Modificare il contenuto delle pagine le invalida.
signed-save-about = Salvando queste modifiche invaliderai le firme digitali. Salva una copia per conservare l’originale firmato.
signed-copy-name = { $name } (copia).pdf
ok = OK
saved-at = Salvato alle { $time }
window-title-edited = { $name } — Modificato — { $app }
save-failed = Impossibile salvare “{ $name }”
save-failed-about = Il file è com'era e le tue modifiche sono ancora qui (e vengono conservate nel caso l'app si chiuda). Riprova o salva una copia altrove.
recovery-title = Ripristinare le modifiche non salvate?
recovery-about = { $app } si è chiusa prima che queste modifiche fossero salvate. Ripristinandole, si aprono come non salvate, per rivederle, annullarle o salvarle; i file non vengono toccati finché non salvi.
recovery-changes-from = { $count ->
    [one] { $count } modifica risalente a { $time }
    [many] { $count } di modifiche risalenti a { $time }
   *[other] { $count } modifiche risalenti a { $time }
}
recovery-restore = Ripristina
recovery-restore-anyway = Ripristina comunque
recovery-discard = Ignora
recovery-file-changed = Nel frattempo il file è stato modificato. Alcune modifiche potrebbero non essere più compatibili.
recovery-file-missing = Il file è stato spostato o eliminato.
recovery-partial-title = Impossibile ripristinare alcune modifiche
recovery-failed-title = Impossibile ripristinare le modifiche
recovery-reason-page = la pagina { $page } non esiste più
recovery-reason-gone = una nota, un’immagine, un testo o un campo a cui si riferiscono non è più nel file
recovery-reason-changed = il file è cambiato da quando sono state apportate le modifiche
recovery-reason-unreadable = il file non si apre
recovery-own-changes = { $name } ha modifiche proprie: salvale o ignorale, poi ripristina le altre
recovery-cant = Impossibile ripristinare le modifiche di { $name }: { $error }
recovery-none-apply = Nessuna delle modifiche si applica a { $name } così com'è ora
recovery-none-apply-because = Nessuna delle modifiche si applica a { $name } così com'è ora ({ $error })
recovery-some-apply = { $all ->
    [one] Modifiche ripristinate: { $done } su { $all }; la restante non si applica al file così com'è ora ({ $error })
    [many] Modifiche ripristinate: { $done } su { $all }; le restanti non si applicano al file così com'è ora ({ $error })
   *[other] Modifiche ripristinate: { $done } su { $all }; le restanti non si applicano al file così com'è ora ({ $error })
}
ocr-preparing = Preparazione del riconoscimento del testo (prima esecuzione)…
ocr-running = Riconoscimento del testo…
ocr-failed = Impossibile riconoscere il testo in questa pagina
ocr-web-downloading = Download del riconoscimento del testo
ocr-web-downloading-size = Download del riconoscimento del testo { $loaded } / { $total }
ocr-web-recognising = Riconoscimento della pagina { $done } di { $total }
ocr-web-preparing = Preparazione del PDF ricercabile · { $done } di { $total }
ocr-web-saving = Salvataggio del PDF ricercabile
ocr-web-download-failed = Impossibile scaricare il riconoscimento del testo
ocr-web-offline = Controlla la connessione a Internet e riprova.
ocr-web-damaged = Un file è arrivato danneggiato.
ocr-web-page-failed = Impossibile leggere questa pagina
ocr-web-save-failed = Impossibile salvare il PDF ricercabile
ocr-web-find = Riconosci testo
ocr-recognize-all = Riconosci tutte le pagine
ocr-recognize-page = Riconosci il testo in questa pagina
ocr-save-searchable = Salva PDF ricercabile…
ocr-models-row-title = Modelli di riconoscimento
ocr-models-download = Scarica
ocr-models-try-again = Riprova
ocr-models-ready = Scaricati
ocr-models-percent = { $percent }%
ocr-models-downloading = Download del riconoscimento del testo… { $percent }%
ocr-models-failed = Impossibile scaricare il riconoscimento del testo: { $reason }. Riprova nelle Impostazioni.
ocr-models-row-failed = Impossibile scaricare: { $reason }.
ocr-models-offline = nessuna connessione a Internet
ocr-models-stopped = il download si è interrotto (curl { $code })
ocr-models-no-curl = curl non è installato
ocr-models-damaged = un file è arrivato danneggiato
link-not-opened = { $address } (non aperto)
open-dialog-title = Apri PDF
key-ctrl = Ctrl
key-alt = Alt
print-orientation = Scegli l’orientamento di stampa
print-orientation-about = La modalità automatica ruota ogni pagina per adattarla al foglio. Se cambi l’orientamento nella finestra di stampa, la modalità automatica si disattiva per questa stampa.
print-auto-orientation = Scegli automaticamente l’orientamento di stampa
print-preparing = Preparazione alla stampa…
print-refused = Questo documento non consente la stampa
print-unavailable = La stampa non è ancora disponibile su questo sistema; usa Salva come PDF
print-no-dialog = Nessuna finestra di stampa su questo desktop: salva come PDF e stampa quel file
print-no-portal = Nessuna finestra di stampa (portale desktop)
print-failed = Stampa non riuscita
print-failed-about = Controlla la stampante e riprova, oppure salva come PDF
cant-print = Impossibile stampare { $name }
print-document = Documento
print-save-title = Salva come PDF
print-file-name = { $name } (stampa).pdf
print-same-file = Scegli un altro nome: è il documento stesso
print-cant-save = Impossibile salvare { $name } come PDF
print-markups = Commenti e annotazioni
print-as-image = Stampa come immagine
print-on = Sì
print-off = No
general = Generali
language = Lingua
language-about = I menu, i pulsanti e i messaggi dell'app
# Settings > General: saves edits to the file they came from once editing pauses (off by default).
auto-save = Salva le modifiche automaticamente
auto-save-about = Pochi secondi dopo l'ultima modifica, le modifiche vengono salvate nel loro file. I nuovi documenti, i PDF firmati e gli oscuramenti aspettano comunque Salva.
language-system = Predefinito di sistema
language-system-is = Predefinito di sistema ({ $name })
cut = Taglia
paste = Incolla
learn-spelling = Impara ortografia
no-guesses = Nessun suggerimento
spellcheck = Controllo ortografia
spellcheck-languages = Lingue del correttore
minimize = Riduci
maximize = Ingrandisci
restore = Ripristina
window-zoom = Zoom
bring-all-to-front = Porta tutto in primo piano
start-dictation = Avvia dettatura…
emoji-and-symbols = Emoji e simboli
about-app = Informazioni su { $app }
services = Servizi
hide-app = Nascondi { $app }
hide-others = Nascondi altri
show-all = Mostra tutto
quit-app = Esci da { $app }
more-nested-lines = { $count ->
    [one] { $count } riga nidificata in più
    [many] { $count } di righe nidificate in più
   *[other] { $count } righe nidificate in più
}
open-link = Apri link
copy-link = Copia link
save-image-as = Salva immagine con nome…
copy-image = Copia immagine
copy-image-address = Copia indirizzo immagine
sounds = Suoni
sounds-play = Riproduci suoni
sounds-play-about = Suoni brevi e discreti in pochi momenti.
sounds-agent = Un agente prende o restituisce il controllo
sounds-agent-about = Note ascendenti quando un agente inizia a lavorare in una finestra; discendenti quando finisce o viene fermato.
sounds-beep = Bip degli script
sounds-beep-about = Il suono di avviso del sistema quando uno script di un documento chiede un bip.
scripts-setting = Esegui gli script dei documenti
scripts-setting-about = I moduli possono controllare ciò che scrivi, calcolare totali e fare domande. Gli script girano isolati: non possono raggiungere i tuoi file, e prima di una stampa o di un link ti viene sempre chiesto.
scripts-off-notice = Questo documento contiene script e gli script dei documenti sono disattivati, quindi alcuni suoi campi potrebbero non rispondere.
scripts-stopped-notice = Gli script di questo documento sono fermi, quindi alcuni suoi campi potrebbero non rispondere.
scripts-failed-notice = Gli script di questo documento si sono fermati: uno ha richiesto troppo tempo o troppa memoria.
scripts-turn-on = Attiva
script-alert-title = Messaggio da «{ $file }»
script-response-title = «{ $file }» chiede
script-from-document = Da questo documento — non da { $app }
script-password-hint = La tua risposta va allo script di questo documento, non a { $app }.
script-continue = Continua
script-dont-continue = Non continuare
scripts-stop = Ferma gli script
script-answer = La tua risposta
scripts-paused = Questo documento ha aperto troppe finestre di dialogo, quindi i suoi script sono in pausa.
scripts-resume = Riprendi
script-link-title = Aprire { $host }?
script-link-about = Gli script di questo documento vogliono aprire { $link }.
# Under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
script-link-leak-warning = Questo indirizzo contiene testo del tuo modulo ({ $fields }). Aprirlo condividerà quei dati con { $host }.
script-link-refused = Questo documento ha provato ad aprire un link che non è un indirizzo web o email. Non è stato aperto.
script-reset-title = Svuotare i campi del modulo?
script-reset-about = Gli script di questo documento chiedono di svuotare ciò che è stato compilato. Puoi annullare.
script-reset = Svuota i campi
script-launch-refused = Questo documento ha provato ad aprire un altro file o app. Non è stato aperto.
action-submit-auto-refused = Questo documento ha provato a inviare automaticamente il modulo a { $host }. Non è stato inviato nulla.
action-submit-http-refused = Questo documento ha provato a inviare il modulo a { $host } senza crittografia. Non è stato inviato nulla.
action-submit-private-refused = Questo documento ha provato a inviare il modulo a un indirizzo locale o privato ({ $host }). Non è stato inviato nulla.
action-submit-scheme-refused = Questo documento ha provato a inviare il modulo a un indirizzo non supportato. Non è stato inviato nulla.
submit-title = Inviare il modulo a { $host }?
submit-about = Questo documento vuole inviare i dati del modulo a { $url }.
submit-fields-heading = Campi da inviare ({ $format })
submit-fields-empty = Nessun campo compilato.
submit-whole-heading = Cosa viene inviato
submit-whole-pdf = L’intero documento (PDF)
submit-format-html = Modulo HTML
submit-format-fdf = FDF
submit-format-xfdf = XFDF
submit-send = Invia modulo
submit-sending = Invio del modulo a { $host }…
submit-sent = Modulo inviato a { $host } (HTTP { $status }).
submit-http-error = Impossibile inviare il modulo a { $host }. Il server ha restituito HTTP { $status }.
submit-network-error = Impossibile inviare il modulo a { $host }. Controlla la connessione e riprova.
submit-private-error = Il modulo non è stato inviato a { $host }. L’indirizzo punta a una rete locale o privata.
submit-web-cors-error = Impossibile verificare se { $host } ha ricevuto il modulo. Questo sito non consente l’invio di moduli da un browser web.
field-invalid = Questo campo non accetta ciò che hai scritto. Modificalo, oppure premi Esc per tornare indietro.
shortcuts-title = Scorciatoie da tastiera
shortcuts-search = Cerca scorciatoie
shortcuts-no-match = Nessun comando corrisponde.
shortcuts-reset-all = Ripristina tutto
shortcuts-reset-one = Ripristina predefiniti
shortcuts-type = Digita una scorciatoia
shortcuts-none = Nessuna
shortcuts-row-label = Scorciatoia per { $command }: { $keys }
shortcuts-set-by-macos = Impostata da macOS
shortcuts-click-to-change = Fai clic, poi digita la nuova scorciatoia
shortcuts-hint = { $esc } annulla, { $backspace } cancella
shortcuts-swap = Scambia
shortcuts-bad-key = Usa una lettera, una cifra o un tasto funzione: questo tasto digita un carattere presente solo su alcune tastiere.
shortcuts-add-mods-mac = Aggiungi ⌘, ⌃ o ⌥.
shortcuts-add-mods = Aggiungi { $ctrl } o { $alt }.
shortcuts-taken-system = { $keys } è già usata dal sistema ({ $owner }).
shortcuts-taken-command = { $keys } è già usata da { $command }, in { $scope }. Scambiarle?
shortcuts-moves-around = { $keys } serve a muoversi nella finestra (Esc, Tab, F6), quindi non può essere una scorciatoia.
previous-shortcut = Scorciatoia precedente
next-shortcut = Scorciatoia successiva
show-tab-n = Mostra scheda { $n }
show-last-tab = Mostra ultima scheda
sys-windows-itself = Windows
sys-the-desktop = il desktop
sys-hide = Nascondi
sys-minimize-all = Riduci tutto
sys-spotlight = Spotlight
sys-input-sources = Sorgenti di input
sys-app-switcher = Selettore app
sys-window-switcher = Selettore finestre
sys-force-quit = Forza chiusura
sys-screenshot = Istantanea schermo
sys-log-out = Termina sessione
sys-lock-screen = Blocca schermo
sys-full-screen = Schermo intero
sys-dock = Dock
sys-voiceover = VoiceOver
sys-task-switcher = Selettore attività
sys-windows = Windows
sys-close-window = Chiudi finestra
sys-window-menu = Menu Finestra
sys-start = Start
sys-task-manager = Gestione attività
sys-windows-security = Sicurezza di Windows
sys-context-menu = Menu contestuale
sys-system-areas = Aree di sistema
sys-unmaximize = Ripristina
sys-move-window = Sposta finestra
sys-resize-window = Ridimensiona finestra
sys-power-off = Spegni
sys-terminal = Terminale
sys-workspaces = Aree di lavoro
about-tagline = Un lettore PDF nativo, veloce e gratuito.
about-version = Versione { $version }
about-copy-version = Copia versione
about-copied = Copiato
about-built-on = { $count ->
    [one] Basato su hayro, vello, Rune e un altro crate open source.
    [many] Basato su hayro, vello, Rune e altri { $count } di crate open source.
   *[other] Basato su hayro, vello, Rune e altri { $count } crate open source.
}
about-website = Sito web
about-source = Codice sorgente
about-licence = Licenza
about-acknowledgements = Ringraziamenti
about-icon = Icona di { $app }
about-licence-text = { $app } è software libero, con licenza MIT o Apache 2.0, a tua scelta.
about-crates = { $count ->
    [one] Realizzato con un crate open source, con la sua licenza:
    [many] Realizzato con { $count } di crate open source, ciascuno con la propria licenza:
   *[other] Realizzato con { $count } crate open source, ciascuno con la propria licenza:
}
about-back = Informazioni
check-for-updates = Controlla aggiornamenti
restart-to-update = Riavvia per aggiornare
updates = Aggiornamenti
updates-app-version = { $app } { $version }
updates-about = Le nuove versioni si scaricano in background e si installano al riavvio.
updates-web-about = Le nuove versioni si scaricano in background; Aggiorna ora ricarica la pagina con la nuova versione e prima chiede cosa fare delle modifiche non salvate.
updates-checking = Ricerca aggiornamenti…
updates-current = { $app } è aggiornata.
updates-downloading = Download della versione { $version }…
updates-percent = { $percent }%
updates-ready-title = È pronta una nuova versione di { $app }
updates-out-title = È disponibile una nuova versione di { $app }
updates-read-only = È disponibile la versione { $version }. { $app } non può sostituirsi nella posizione in cui si trova: scaricala e spostala in Applicazioni.
updates-not-installed = È disponibile la versione { $version }. Questa copia non è stata installata dal programma di installazione di { $app }, quindi non può sostituirsi: scarica la nuova versione.
updates-switch = La versione { $version } è la più recente del canale { $channel }. Se passi a questo canale, viene scaricata e si installa al riavvio.
updates-switch-to = Passa a { $channel } { $version }
updates-failed-title = Impossibile controllare gli aggiornamenti
updates-failed = Impossibile controllare gli aggiornamenti: { $error }
updates-web-incomplete = la nuova versione non è stata scaricata completamente
updates-try-again = Riprova
updates-source = Questa copia è stata compilata dal codice sorgente, quindi non controlla gli aggiornamenti.
updates-disabled = Gli aggiornamenti sono disattivati per questa sessione.
updates-managed = Gli aggiornamenti su questo computer sono gestiti dalla tua organizzazione.
update-channel = Canale di aggiornamento
update-channel-about = Stabile riceve le versioni testate. Dev riceve ogni modifica appena viene integrata, più volte al giorno.
update-channel-stable = Stabile
update-channel-dev = Dev
update-now = Aggiorna ora
download-update = Scarica aggiornamento
updates-downloading-short = Download dell'aggiornamento…
updates-downloading-percent = Download al { $percent }%
updates-available = È disponibile la versione { $version }.
updates-ready-quit = La versione { $version } si installa quando esci o riavvii. Ritroverai i documenti che avevi aperto.
updates-ready-ask = La versione { $version } è pronta. Riavvia per installarla; ritroverai i documenti che avevi aperto.
updates-ready-now = La versione { $version } viene installata ora. Ritroverai i documenti che avevi aperto.
updates-ready-unsaved = La versione { $version } si installa non appena salvi le modifiche. Ritroverai i documenti che avevi aperto.
updates-download-auto = Scarica automaticamente gli aggiornamenti
updates-download-auto-about = Se l'opzione è disattivata, ricevi un avviso quando è disponibile una nuova versione, che viene scaricata quando scegli “Aggiorna ora”.
updates-install = Installa aggiornamenti
updates-install-about = Le modifiche non salvate non vanno mai perse: ti verrà chiesto di salvarle prima.
updates-install-quit = Quando esco o riavvio
updates-install-ask = Chiedimelo
updates-install-now = Subito, se non c'è nulla da salvare
scan-new = Nuovo da scanner…
scan-insert = Inserisci da scanner…
scan-row = Scansione
scan-scanner = Scanner
scan-add-address = Aggiungi tramite indirizzo…
scan-source = Origine
scan-feeder = Alimentatore
scan-glass = Piano
scan-two-sided = Fronte-retro
scan-options = Opzioni di scansione
scan-button = Scansiona
scan-next-page = Scansiona pagina successiva
scan-stop = Interrompi
scan-continue = Continua
scan-try-again = Riprova
scan-done = Fine
scan-back-sides = Scansiona i retri
scan-back-sides-hint = Retri? Capovolgi la pila così com'è uscita.
scan-backs-reversed = Retri in ordine inverso
scan-rescan-last = Riscansiona ultima pagina
scan-looking = Ricerca degli scanner…
scan-connecting = Connessione…
scan-warming-up = Riscaldamento…
scan-paper-loaded = Carta caricata
scan-feeder-empty = Alimentatore vuoto
scan-on-glass = Metti la pagina sul piano
scan-next-on-glass = Metti la pagina successiva sul piano
scan-scanning-page = Scansione della pagina { $page }
scan-size = { $count ->
    [one] Una pagina · { $size }
    [many] { $count } di pagine · { $size }
   *[other] { $count } pagine · { $size }
}
scan-none-found = Nessuno scanner trovato
scan-help = Non trovi lo scanner?
scan-help-title = Non trovi lo scanner?
scan-help-on = È acceso e connesso a questa rete? Se è uno scanner USB, è collegato?
scan-help-driver = La maggior parte degli scanner di rete non richiede driver. Gli scanner documentali (ScanSnap, fi, Canon DR) richiedono quello del produttore.
scan-help-address = Oppure aggiungilo tramite l'indirizzo indicato sul suo pannello o nell'elenco del router.
scan-help-looking = Ricerca in corso: uno scanner che compare viene selezionato automaticamente.
scan-address-title = Indirizzo dello scanner
scan-address-hint = Il suo indirizzo IP o URL, come indicato sul pannello o dal router.
scan-address-add = Aggiungi
scan-address-failed = Nessuno scanner risponde a quell'indirizzo.
scan-jam = Carta inceppata. Rimuovila, rimetti i fogli rimanenti e premi Continua.
scan-jam-after = Carta inceppata dopo la pagina { $page }. Rimuovila, rimetti i fogli rimanenti e premi Continua.
scan-double-feed = Dopo la pagina { $page } potrebbero essere passati due fogli insieme.
scan-cover-open = Il coperchio dello scanner è aperto.
scan-no-paper = L'alimentatore è vuoto.
scan-in-use = Scanner in uso da un'altra sessione ({ $owner }).
scan-busy = Lo scanner è occupato.
scan-offline = { $name } non risponde.
scan-failed = Scansione interrotta: { $reason }
scan-count = { $fronts } fronti, { $backs } retri: controlla l'ordine.
scan-replaces = La prossima scansione sostituisce la pagina { $page }.
scan-replaces-pages = La prossima scansione sostituisce le pagine { $first } e { $last }.
scan-blanks = { $count ->
    [one] Una pagina vuota rimossa
    [many] { $count } di pagine vuote rimosse
   *[other] { $count } pagine vuote rimosse
}
scan-restore = Ripristina
scan-untitled = Scansione { $date } { $time }
scan-saving-waits = { $count ->
    [one] Riconoscimento del testo prima del salvataggio · manca una pagina
    [many] Riconoscimento del testo prima del salvataggio · mancano { $count } di pagine
   *[other] Riconoscimento del testo prima del salvataggio · mancano { $count } pagine
}
scan-colour = Colore
scan-colour-auto = Automatico
scan-colour-colour = Colori
scan-colour-grey = Grigio
scan-colour-bw = B/N
scan-paper = Formato carta
scan-paper-auto = Automatico
scan-paper-a4 = A4
scan-paper-letter = Letter
scan-paper-legal = Legal
scan-resolution = Risoluzione
scan-dpi = { $dpi } dpi
scan-straighten = Raddrizza e ritaglia
scan-upright = Ruota le pagine nel verso giusto
scan-remove-blank = Rimuovi pagine vuote
scan-recognize = Riconosci il testo
scan-keep-images = Conserva le immagini dello scanner
scan-remembered = Memorizzate per { $name }
rescan-pages = { $count ->
    [one] Riscansiona pagina
    [many] Riscansiona { $count } di pagine
   *[other] Riscansiona { $count } pagine
}
insert-after-page = Inserisci dopo la pagina { $page }
insert-before-page = Inserisci prima della pagina { $page }
insert-between = Inserisci tra { $before } e { $after }
insert-blank = Pagina vuota
insert-file = Da file…
insert-scanner = Da scanner…
scope-selected = { $count ->
    [one] Selezionata
   *[other] { $count } selezionate
}
pages-interleave = Intercala
pages-interleave-reversed = Intercala (retri in ordine inverso)
pages-deinterleave = Annulla intercalazione
sys-working = In corso
sys-needs-attention = Richiede attenzione
sys-unread = Non letto
sys-failed = Non riuscito
sys-loading = Caricamento
sys-search = Cerca
sys-search-named = Cerca { $name }
sys-zoom-to-fit = Adatta l'immagine
key-shift = Maiusc
key-super = Super
key-win = Win
key-space = Spazio
key-return = Invio
key-tab = Tabulatore
key-esc = Esc
key-backspace = Backspace
key-delete = Canc
key-insert = Ins
key-home = Home
key-end = Fine
key-page-up = Pag su
key-page-down = Pag giù
key-left = Freccia sinistra
key-right = Freccia destra
key-up = Freccia su
key-down = Freccia giù
mobile-open-a-pdf = Apri un PDF
mobile-nothing-to-read = Ancora niente da leggere
mobile-nothing-to-read-body-scan = Apri un PDF o scansiona un documento cartaceo. Ciò che apri resta qui, alla pagina in cui l’hai lasciato.
mobile-try-sample = Prova un esempio
mobile-default-offer = Apri i PDF da altre app con { $app }
mobile-set-up = Configura
mobile-recent = Recenti
mobile-scans = Scansioni
mobile-password-protected = Protetto da password
mobile-settings = Impostazioni
mobile-general = Generali
mobile-appearance = Aspetto
mobile-appearance-system = Sistema
mobile-appearance-light = Chiaro
mobile-appearance-dark = Scuro
mobile-theme-colour = Colore del tema
mobile-theme-colour-black-and-white = Bianco e nero
mobile-theme-colour-verdigris = Verderame
mobile-theme-colour-harbor = Porto
mobile-theme-colour-lagoon = Laguna
mobile-theme-colour-sage = Salvia
mobile-theme-colour-lavender = Lavanda
mobile-theme-colour-rose = Rosa
mobile-theme-colour-clay = Argilla
mobile-theme-colour-slate = Ardesia
mobile-theme-colour-heather = Erica
mobile-default-reader = Lettore PDF predefinito
mobile-default-reader-is = { $app } apre i file PDF.
mobile-default-reader-other = Un’altra app apre i file PDF. Apri le sue impostazioni e cancella i valori predefiniti.
mobile-default-reader-ask = Android chiede ogni volta quale app usare per i file PDF.
mobile-reading = Lettura
mobile-dim-pages-dark = Attenua pagine in modalità scura
mobile-dim-pages-about = Riduce la luminosità della carta bianca.
mobile-fit = Adatta
mobile-fit-width-choice = Larghezza
mobile-fit-page-choice = Pagina
mobile-keep-screen-on = Mantieni lo schermo acceso
mobile-saved-signatures = Firme salvate
mobile-signatures-kept = { $count ->
    [one] { $count } salvata su questo dispositivo
    [many] { $count } salvate su questo dispositivo
   *[other] { $count } salvate su questo dispositivo
}
mobile-no-signatures = Ancora nessuna. Le firme che salvi durante la firma compaiono qui.
mobile-sounds = Suoni e feedback aptico
mobile-play-sounds = Riproduci suoni
mobile-play-sounds-about = Suoni brevi e discreti. La modalità silenziosa li disattiva.
mobile-sound-page-added = Pagina aggiunta dall’acquisizione automatica
mobile-sound-page-added-about = Una nota morbida quando una pagina viene acquisita senza toccare lo schermo.
mobile-haptics = Feedback aptico
mobile-haptics-about = Leggeri tocchi percepibili quando una pagina viene scansionata o spostata.
mobile-storage = Spazio di archiviazione
mobile-page-images = Immagini delle pagine e miniature
mobile-troubleshooting = Risoluzione dei problemi
mobile-debug-logs = Log di debug
mobile-debug-logs-about = Più dettagli nel log per individuare un problema
mobile-share-log = Condividi file di log
mobile-log-empty = Ancora niente nel log. Attiva Log di debug e riprova.
mobile-about = Informazioni
mobile-version = Versione
mobile-licences = Licenze open source
mobile-licence-text = { $app } è software libero, con licenza MIT o Apache 2.0, a tua scelta.
mobile-crates = { $count ->
    [one] Realizzato con un crate open source, con la sua licenza:
    [many] Realizzato con { $count } di crate open source, ciascuno con la propria licenza:
   *[other] Realizzato con { $count } crate open source, ciascuno con la propria licenza:
}
mobile-recent-meta = Pagina { $page } di { $count }
mobile-page-count = { $count ->
    [one] { $count } pagina
    [many] { $count } di pagine
   *[other] { $count } pagine
}
mobile-just-now = Proprio ora
mobile-remove-recent = Rimuovi dai recenti
mobile-removed-recent = Rimosso dai recenti
mobile-scan-deleted = Scansione eliminata
mobile-rename = Rinomina…
mobile-rename-title = Rinomina
mobile-file-name = Nome
mobile-name-empty = Inserisci un nome.
mobile-name-characters = Un nome non può contenere { $chars }.
mobile-name-taken = Esiste già un file denominato “{ $name }”.
mobile-name-taken-title = “{ $name }” esiste già
mobile-name-taken-about = Sostituirlo o mantenere entrambi?
mobile-replace = Sostituisci
mobile-keep-both = Mantieni entrambi
mobile-cant-rename = Impossibile rinominare questo file
mobile-cant-rename-about = La posizione in cui è archiviato non consente di rinominarlo. Salva invece una copia con un nuovo nome.
mobile-remove = Rimuovi
mobile-tab-recents = Recenti
mobile-tab-all-pdfs = Tutti i PDF
mobile-scans-empty = I documenti che scansioni e salvi come PDF vengono elencati qui.
mobile-clear-search = Cancella ricerca
mobile-search-results = { $count ->
    [one] { $count } PDF trovato
    [many] { $count } di PDF trovati
   *[other] { $count } PDF trovati
}
mobile-all-pdfs-about = Visualizza tutti i PDF su questo dispositivo o solo quelli in una cartella a tua scelta.
mobile-all-pdfs-about-ios = iOS consente a un’app di vedere solo le cartelle che scegli. Aggiungine una per elencarne qui i PDF.
mobile-all-pdfs-list-all = Mostra tutti i PDF
mobile-all-pdfs-add-folder = Aggiungi cartella
mobile-all-pdfs-folders = Cartelle…
mobile-all-pdfs-folders-title = Cartelle
mobile-all-pdfs-folders-about = I loro PDF sono elencati qui. Rimuovendo una cartella la togli da questo elenco; i suoi file restano dove sono.
mobile-all-pdfs-search = Cerca PDF
mobile-all-pdfs-sort = Ordina
mobile-sort-name = Nome
mobile-sort-date = Data di modifica
mobile-sort-size = Dimensioni
mobile-sort-folder = Cartella
mobile-sort-ascending = Crescente
mobile-sort-descending = Decrescente
mobile-all-pdfs-none = Nessun PDF trovato.
mobile-all-pdfs-no-match = Nessun PDF corrisponde a “{ $query }”.
mobile-more = Altro
mobile-back = Indietro
mobile-search = Cerca
mobile-search-hint = Cerca nel documento
mobile-close-search = Chiudi ricerca
mobile-previous-match = Risultato precedente
mobile-next-match = Risultato successivo
mobile-match-count = { $current } di { $count }
mobile-no-matches = Nessun risultato
mobile-replace-toggle = Sostituisci
mobile-replace-with = Sostituisci con
mobile-replace-match = Sostituisci
mobile-replace-all = Sostituisci tutto
mobile-replaced = { $count ->
    [one] Sostituita: { $count }
   *[other] Sostituite: { $count }
}
mobile-not-replaced = { $count ->
    [one] Non sostituita: { $count }
   *[other] Non sostituite: { $count }
}
mobile-show-details = Mostra dettagli
mobile-replace-skipped-layout = { $count ->
    [one] { $count } occorrenza non si è potuta sostituire senza cambiare l’impaginazione della sua riga
   *[other] { $count } occorrenze non si sono potute sostituire senza cambiare l’impaginazione delle loro righe
}
mobile-replace-skipped-lines = { $count ->
    [one] { $count } occorrenza occupa due righe
   *[other] { $count } occorrenze occupano due righe
}
mobile-replace-skipped-styles = { $count ->
    [one] { $count } occorrenza mescola stili di testo
   *[other] { $count } occorrenze mescolano stili di testo
}
mobile-replace-skipped-text = { $count ->
    [one] { $count } occorrenza è in un testo che non si può ancora modificare
   *[other] { $count } occorrenze sono in un testo che non si può ancora modificare
}
mobile-replace-skipped-other = { $count ->
    [one] { $count } occorrenza non si è potuta sostituire in modo pulito
   *[other] { $count } occorrenze non si sono potute sostituire in modo pulito
}
mobile-replace-pages = { $count ->
    [one] pagina { $pages }
   *[other] pagine { $pages }
}
mobile-replace-menu = Sostituisci…
mobile-searching = Ricerca in corso…
mobile-finding = Ricerca in corso…
mobile-contents = Contenuti
mobile-pages = Pagine
mobile-outline = Indice
mobile-page-of = { $page } / { $count }
mobile-page-of-count = Pagina { $page } di { $count }
mobile-page = Pagina { $page }
mobile-go-to-page = Vai alla pagina
mobile-go = Vai
mobile-done = Fine
mobile-ok = OK
mobile-page-number = Numero di pagina, da 1 a { $count }
mobile-share = Condividi
mobile-copy = Copia
mobile-opening = Apertura di “{ $name }”…
mobile-cant-open = Impossibile aprire “{ $name }”
mobile-cant-open-body = { $reason }. Riaprilo dalla posizione in cui è salvato oppure apri un altro file.
mobile-open-another = Apri un altro file
mobile-gone = Potrebbe essere stato spostato o eliminato, oppure l’app da cui proviene non ci consente più di leggerlo
mobile-document = Documento
mobile-error-encrypted = È crittografato in un modo che questa app non può aprire.
mobile-error-io = Impossibile leggere il file.
mobile-error-invalid = Non è un PDF che questa app può leggere.
mobile-error-other = Si è verificato un errore durante la lettura ({ $error }).
mobile-password-title = “{ $name }” è protetto
mobile-password-body = Inserisci la password per aprirlo.
mobile-password = Password
mobile-password-empty = Inserisci la password
mobile-password-wrong = Quella password non lo ha aperto. Riprova.
mobile-open = Apri
mobile-language = Lingua
mobile-dark-pages = Pagine scure
mobile-dark-pages-about = Mostra il testo chiaro su carta scura senza modificare il file.
use-dark-pages = Usa pagine scure
dark-pages-default = Pagine scure per impostazione predefinita
mobile-dim-pages = Attenua pagine
mobile-matches = Risultati
mobile-show-matches = Mostra tutti i risultati
mobile-from = Da { $place }
mobile-open-location = Apri posizione
mobile-print = Stampa
mobile-next-page = Pagina successiva
mobile-previous-page = Pagina precedente
mobile-fit-page = Adatta alla pagina
mobile-fit-width = Adatta alla larghezza
mobile-choose-again = Scegli di nuovo il file
mobile-try-again = Riprova
mobile-moved = Non si trova più nella posizione originale. Riaprilo da File.
mobile-find = Trova…
mobile-find-next = Trova successivo
mobile-find-previous = Trova precedente
mobile-zoom-in = Zoom avanti
mobile-zoom-out = Zoom indietro
mobile-show-sidebar = Mostra barra laterale
mobile-hide-sidebar = Nascondi barra laterale
mobile-resize-sidebar = Ridimensiona barra laterale
mobile-open-in-new-window = Apri in una nuova finestra
mobile-move-to-new-window = Sposta in una nuova finestra
mobile-move-tab-left = Sposta a sinistra
mobile-move-tab-right = Sposta a destra
mobile-look-up = Cerca
mobile-select-all = Seleziona tutto
mobile-link-to-page = Link alla pagina { $page }
mobile-link-to-site = Link a { $site }
mobile-print-dialog = Stampa…
mobile-copy-page-text = Copia testo della pagina
mobile-export-to-word = Esporta in Word
mobile-share-pages = Condividi pagine…
mobile-export-to-excel = Esporta in Excel
mobile-show-in-files = Mostra in File
mobile-in-folder = In “{ $folder }”
mobile-match-total = { $count ->
    [one] { $count } risultato
    [many] { $count } di risultati
   *[other] { $count } risultati
}
mobile-open-from-files = Apri da File…
mobile-no-access = Questa app potrebbe non poterlo più leggere in quella posizione. Riaprilo da File.
mobile-damaged = È danneggiato oppure non è un PDF.
mobile-truncated = È troncato: nessuna delle sue pagine si trova nella parte presente.
mobile-highlight = Evidenzia
mobile-underline = Sottolinea
mobile-strike-through = Barrato
mobile-strike = Barrato
mobile-ink = Inchiostro
mobile-note = Nota
mobile-rectangle = Rettangolo
mobile-arrow = Freccia
mobile-text-box = Casella di testo
mobile-text-unsupported = Questo testo usa lettere che nessun font su questo dispositivo può mostrare.
mobile-colour = Colore
mobile-colour-yellow = Giallo
mobile-colour-green = Verde
mobile-colour-blue = Blu
mobile-colour-purple = Viola
mobile-colour-red = Rosso
mobile-colour-black = Nero
mobile-undo = Annulla
mobile-redo = Ripeti
mobile-edit-text = Modifica testo
mobile-delete = Elimina
mobile-search-text-and-commands = Cerca testo e comandi
mobile-commands = Comandi
mobile-add-note = Aggiungi nota
mobile-add-text-box = Aggiungi casella di testo
mobile-add-image = Aggiungi immagine…
mobile-rotate-left = Ruota a sinistra
mobile-rotate-right = Ruota a destra
mobile-extract-pages = Estrai pagine…
mobile-delete-pages = Elimina pagine
mobile-duplicate-pages = Duplica pagine
mobile-page-no-text = Nessun testo in questa pagina
mobile-text-options = Opzioni testo
mobile-text-size = Dimensione testo
mobile-size-from-system = La dimensione parte da quella del testo di sistema
mobile-serif = Serif
mobile-sans = Sans
mobile-theme-auto = Auto
mobile-sepia = Seppia
mobile-figure-page = Figura, pagina { $page }
mobile-table-page = Tabella, pagina { $page }
mobile-as-text = Come testo
mobile-as-on-page = Come nella pagina
mobile-show-on-page = Mostra nella pagina
mobile-footnote = Nota a piè di pagina { $n }
mobile-no-headings = Nessun titolo trovato
mobile-reading-mode = Modalità lettura
mobile-page-form = Questa pagina è un modulo: compilalo nella pagina
mobile-insert-blank-page = Inserisci pagina vuota
mobile-stamp = Timbro
mobile-add-stamp = Aggiungi timbro
mobile-watermark = Filigrana
mobile-stamp-text = Testo
mobile-stamp-text-help = I codici { $number }, { $total } e { $file } vengono sostituiti automaticamente.
mobile-stamp-text-needed = Digita il testo del timbro.
mobile-stamp-position = Posizione
mobile-at-top-left = In alto a sinistra
mobile-at-top = In alto
mobile-at-top-right = In alto a destra
mobile-at-left = A sinistra
mobile-at-centre = Al centro
mobile-at-right = A destra
mobile-at-bottom-left = In basso a sinistra
mobile-at-bottom = In basso
mobile-at-bottom-right = In basso a destra
mobile-stamp-size = Dimensione
mobile-stamp-opacity = Opacità
mobile-stamp-all-pages = Tutte le pagine
mobile-stamp-selected-pages = { $count ->
    [one] Pagina selezionata
    [many] { $count } di pagine selezionate
   *[other] { $count } pagine selezionate
}
mobile-stamp-cant-set = Alcuni di questi caratteri non possono essere timbrati: il font del timbro ha solo lettere dell’Europa occidentale.
mobile-go-to-page-number = Vai alla pagina { $page }
mobile-repaired-notice = Questo file era danneggiato. { $app } l'ha riparato per la visualizzazione; il file sul disco non è stato modificato.
mobile-edited = Modificato
mobile-save-failed = Impossibile salvare “{ $name }”
mobile-save-failed-about = Il file è com'era e le tue modifiche sono ancora qui (e vengono conservate nel caso l'app si chiuda). Riprova o salva una copia altrove.
mobile-discard = Ignora
mobile-text = Testo
mobile-add = Aggiungi
mobile-save-read-only = Non può essere modificato dove si trova. Salva una copia per mantenere le modifiche; nel frattempo vengono conservate qui.
mobile-leave-anyway = Esci comunque
mobile-sign = Firma
mobile-signatures = Firme
mobile-sign-new = Nuova firma
mobile-sign-new-about = Disegnala, digitane il testo o usa una sua immagine. Viene inserita nella pagina come la vedi qui.
mobile-sign-draw = Disegna
mobile-sign-type = Digita
mobile-sign-image = Immagine
mobile-sign-here = Firma qui
mobile-sign-pad = Area firma
mobile-sign-ink = Inchiostro
mobile-sign-your-name = Il tuo nome
mobile-sign-image-note = La carta viene tolta: viene inserito solo l'inchiostro.
mobile-sign-save = Salva firma
mobile-sign-need-drawing = Prima disegna la tua firma nel riquadro.
mobile-sign-need-name = Prima digita il tuo nome.
mobile-sign-need-image = Prima scegli un’immagine della tua firma.
mobile-sign-delete = Elimina firma
mobile-clear = Cancella
mobile-sign-kept = Conservate solo su questo dispositivo.
mobile-sign-from-photos = Da Foto
mobile-sign-from-files = Da File
mobile-form-certified = Questo documento è certificato: compilare il modulo può invalidare la certificazione
mobile-form-certified-locked = Questo documento è certificato contro ogni modifica: compilare il modulo invalida la certificazione
mobile-previous-field = Campo precedente
mobile-next-field = Campo successivo
mobile-choice-other = Altro
mobile-signature-n = Firma { $n }
mobile-delete-signature = Elimina firma
mobile-kept-on-device = Conservate solo su questo dispositivo.
mobile-new-signature = Nuova firma
mobile-signature-from = Origine firma
mobile-draw = Disegna
mobile-type = Digita
mobile-image = Immagine
mobile-sign-name = Nome
mobile-your-name = Il tuo nome
mobile-signature-pad = Area firma
mobile-typed-empty = Il tuo nome, come firma
mobile-image-empty = Una foto o una scansione della tua firma su carta chiara
mobile-image-note = La carta viene tolta: viene inserito solo l'inchiostro.
mobile-choose-image = Scegli immagine…
mobile-save-signature = Salva firma
mobile-not-a-picture = Impossibile leggere l’immagine. Provane un’altra.
mobile-scan-document = Scansiona un documento
mobile-scan-pages = Scansiona pagine
mobile-scan-new-pdf = Nuovo PDF in Scansioni
mobile-scan-after-page = Dopo la pagina { $page } · { $name }
mobile-close = Chiudi
mobile-torch = Torcia
mobile-capture-page = Acquisisci pagina
mobile-auto = Auto
mobile-auto-capture = Acquisizione automatica
mobile-on = Attivata
mobile-off = Disattivata
mobile-line-up-page = Inquadra la pagina
mobile-hold-steady = Tieni fermo
mobile-page-found = Pagina trovata
mobile-move-closer = Avvicinati
mobile-pages-captured = { $count ->
    [one] { $count } pagina acquisita
    [many] { $count } di pagine acquisite
   *[other] { $count } pagine acquisite
}
mobile-keep-scanning = Continua a scansionare
mobile-crop = Ritaglia
mobile-rotate = Ruota
mobile-retake = Ripeti
mobile-text-mode = Testo
mobile-colour-mode = Colore
mobile-add-pages = { $count ->
    [one] Aggiungi { $count } pagina a { $name }
    [many] Aggiungi { $count } di pagine a { $name }
   *[other] Aggiungi { $count } pagine a { $name }
}
mobile-save-as-pdf = Salva come PDF
mobile-scanned-page = Pagina { $page }, scansionata, { $size }
mobile-reset = Ripristina
mobile-pages-added = { $count ->
    [one] { $count } pagina aggiunta
    [many] { $count } di pagine aggiunte
   *[other] { $count } pagine aggiunte
}
mobile-unfinished-scan = Scansione non completata
mobile-scan-for = { $count ->
    [one] { $count } pagina per { $name }
    [many] { $count } di pagine per { $name }
   *[other] { $count } pagine per { $name }
}
mobile-resume-scan = Riprendi scansione
mobile-camera-off = L’accesso alla fotocamera è disattivato. Attivalo nelle Impostazioni.
mobile-open-settings = Apri impostazioni
mobile-camera-failed = Impossibile usare la fotocamera. Riprova.
mobile-scan-not-saved = { $count ->
    [one] Impossibile salvare. La pagina è stata conservata.
    [many] Impossibile salvare. Le { $count } di pagine sono state conservate.
   *[other] Impossibile salvare. Le { $count } pagine sono state conservate.
}
mobile-getting-ocr = Download del riconoscimento del testo · { $percent }%
mobile-scan-untitled = Scansione { $date } { $time }
mobile-page-not-kept = Impossibile tenere quella pagina. Libera spazio, poi scattala di nuovo.
mobile-camera-usage = Per scansionare pagine in PDF. Le foto restano nell’app.
mobile-corner-top-left = Angolo in alto a sinistra
mobile-corner-top-right = Angolo in alto a destra
mobile-corner-bottom-right = Angolo in basso a destra
mobile-corner-bottom-left = Angolo in basso a sinistra
mobile-scan-write-failed = Impossibile salvare. Controlla lo spazio disponibile sul dispositivo e riprova.

## Agents working in the window (OpenCode, and other apps through MCP).

agents-undo-title = Annulla modifica di { $agent }: { $label }
agents-working = { $agent } sta lavorando in { $document }
agents-stopped = Hai interrotto { $agent }. Le sue modifiche sono state mantenute.
agents-stop = Interrompi
agents-resume = Riprendi
agents-undo-changes = Annulla le sue modifiche
agents-step-reading = Lettura
agents-step-marking = Annotazione
agents-step-redacting = Oscuramento
agents-step-turning = Rotazione delle pagine
agents-step-arranging = Riordino delle pagine
agents-step-writing = Scrittura
agents-in-document = Al lavoro in { $document }
agents-waiting-password = In attesa della password
agents-stopped-step = Interrotto
agents-failed = Non completato
agents-dismiss = Ignora
agents-said = { $agent }: { $step }
agents-section = Agenti
agents-opencode = OpenCode
agents-beta = Beta
agents-opencode-about = Consenti all’agente di OpenCode di lavorare in questa finestra: aprire, leggere, indicare elementi, evidenziare e salvare. Vedi cosa fa e puoi interromperlo.
agents-opencode-connected = Connesso. L’agente di OpenCode può lavorare in questa finestra.
agents-opencode-not-running = Connesso. OpenCode non è in esecuzione; il suo agente potrà lavorare qui non appena verrà avviato.
agents-opencode-too-old = Questa versione di OpenCode ({ $version }) non può ancora connettersi alle app. Aggiornala alla 2.3.1 o successiva.
agents-opencode-not-installed = OpenCode non è installato. Con OpenCode, il suo agente può lavorare con i tuoi PDF in questa finestra.
agents-opencode-not-ours = L’indirizzo registrato da OpenCode non appartiene a un’istanza di OpenCode eseguita con il tuo account, quindi non gli viene inviato nulla.
agents-connect = Connetti
agents-disconnect = Disconnetti
agents-get-opencode = Scarica OpenCode
agents-update-opencode = Aggiorna OpenCode
agents-local = Altre app
agents-local-switch = Consenti ad altre app di controllare { $app } (MCP)
agents-local-about = Consenti ad altre app di controllare { $app } (MCP): Claude, Cursor, Codex e altre lo avviano come server tramite Copia configurazione.
agents-local-connected = App connesse: { $count }
agents-copy-setup = Copia configurazione
agents-copy-claude = Per Claude Desktop
agents-copy-cursor = Per Cursor
agents-copy-codex = Per Codex
agents-copy-json = Come JSON
agents-working-now = { $agent } sta lavorando ora.
agents-local-off-error = Il server MCP di { $app } è disattivato. Attiva “Consenti ad altre app di controllare { $app }” nelle Impostazioni di { $app }, sezione Agenti, quindi riprova.
agents-local-not-listening = { $app } non ha avviato il server MCP in tempo. Apri { $app }, controlla le Impostazioni, sezione Agenti, quindi riprova.
agents-offer-title = Usa { $app } con OpenCode
agents-offer-about = OpenCode è presente su questo computer. Connettilo e il suo agente potrà aprire, leggere ed evidenziare i tuoi PDF in questa finestra mentre guardi.
agents-connecting = Connessione a OpenCode…
agents-connecting-about = Ricerca di OpenCode su questo computer.
agents-connected-title = Tutto pronto
agents-connected-about = Ora puoi parlare con OpenCode e lasciargli controllare { $app }.
agents-connect-failed = Impossibile connettersi a OpenCode
agents-opencode-not-started = OpenCode non è in esecuzione. Avvialo e si connetterà da solo, oppure riprova.
agents-connect-silent = OpenCode non ha risposto. Verifica che sia in esecuzione, poi riprova.
agents-open-settings = Apri impostazioni
agents-try-again = Riprova
agents-stop-menu = Interrompi l'agente
agents-resume-menu = Riprendi l'agente
setup-title = Installazione di { $name }
setup-tagline = Un lettore PDF veloce
desktop-generic-name = Lettore PDF
setup-install = Installa
setup-uninstall = Disinstalla
setup-try-again = Riprova
setup-close = Chiudi
setup-closing = Chiusura di { $name }…
setup-installing = Installazione… { $percent }%
setup-finishing = Preparazione di { $name }…
setup-checking = Windows sta controllando { $name } (solo questa volta)…
setup-removing = Rimozione di { $name }…
setup-uninstall-note = Le tue impostazioni e i tuoi documenti restano.
setup-removed = { $name } è stato rimosso. Le tue impostazioni restano.
setup-still-running = { $name } è ancora aperto. Chiudilo e riprova.
setup-empty = Questo programma di installazione non contiene l'app. Scaricalo di nuovo.
setup-failed = Impossibile installare: { $reason }
setup-remove-failed = Impossibile rimuoverlo: { $reason }
default-app = Lettore PDF predefinito
default-app-is = { $name } apre i file PDF.
default-app-other = I file PDF vengono aperti da un'altra app.
default-app-other-windows = I file PDF vengono aperti da un'altra app. Windows non consente alle app di cambiarlo: si cambia solo nelle sue impostazioni.
default-app-set = Imposta come predefinito
default-app-choose = In App predefinite, scegli { $name } per i file .pdf.
default-app-failed = Impossibile impostare { $name } come lettore PDF: { $reason }
default-app-toast = Apri i PDF con { $name }
default-app-toast-about = Ora i file PDF si aprono in un'altra app.
ocr-models = Riconoscimento del testo
ocr-models-about = Legge meglio le scansioni. 31 MB, scaricati al primo utilizzo.
all-commands = Tutti i comandi…
mark-up = Annota
draw = Disegna
text-box = Aggiungi testo
add-text-box = Aggiungi casella di testo
add-note = Aggiungi nota
more = Altro
more-add = Aggiungi
more-document = Documento
tool-options = Opzioni di { $name }
pen = Penna
show-tool-labels = Mostra i nomi degli strumenti
large-toolbar-icons = Icone grandi
search-commands = Cerca comandi
no-commands = Nessun comando corrisponde
rotate = Ruota
tools-add-help = Trascina nella barra degli strumenti o fai clic per aggiungere { $name }
tools-customize-note = Trascina gli strumenti nella barra o fuori da essa.
pages-selected = { $count ->
    [one] { $count } pagina
    [many] { $count } di pagine
   *[other] { $count } pagine
}
mobile-manual = Manuale
mobile-scan-page-added = Pagina { $page } aggiunta
mobile-move-left = Sposta a sinistra
mobile-move-right = Sposta a destra
mobile-delete-page = Elimina pagina
mobile-straightening = Raddrizzamento…
mobile-scan-size = { $size } · ricercabile
mobile-scan-size-unsearchable = { $size } · non ricercabile
mobile-scan-unread = Impossibile scaricare il riconoscimento del testo, quindi questa scansione non sarà ricercabile. Connettiti a Internet e riprova.
mobile-colour-mode-label = Modalità colore
mobile-tip-dark = Più luce aiuta
mobile-tip-dark-action = Accendi la torcia
mobile-tip-dark-no-torch = Cerca più luce
mobile-tip-moving = Tieni fermo il telefono
mobile-tip-contrast = Prova una superficie più scura
mobile-tip-partial = Allontanati un po'
agents-opencode-server-old = OpenCode è aggiornato ({ $installed }), ma il suo server in background esegue ancora la versione precedente ({ $running }). Riavvia il server per connetterti; le sessioni di OpenCode aperte si riconnetteranno.
agents-restart-server = Riavvia il server di OpenCode
agents-updating-opencode = Aggiornamento di OpenCode…
agents-restarting-server = Riavvio del server di OpenCode…
agents-update-failed = Impossibile aggiornare OpenCode: { $reason }
agents-restart-failed = Impossibile riavviare il server di OpenCode: { $reason }

mobile-pen = Penna
mobile-highlight-hint = Trascina sul testo per evidenziarlo
mobile-note-hint = Tocca dove va la nota
mobile-text-box-hint = Tocca dove va il testo
mobile-nothing-to-undo = Niente da annullare
mobile-text-line-only = Si modifica una riga alla volta: { $why }
mobile-text-one-line = Modifica una sola riga
mobile-text-split = Dividi prima di questa riga
mobile-text-join = Unisci al successivo
mobile-text-wont-fit = Non entra nello spazio sotto
mobile-text-fit = Adatta ({ $size } pt)
mobile-text-fit-none = Nemmeno un decimo più piccolo entra
mobile-text-overlap = Lascia sovrapporre
mobile-text-close-up = Chiudi lo spazio
mobile-text-saved-signed = Salvato come aggiornamento
mobile-text-saved-signed-about = Il file è firmato, quindi il testo sostituito resta nella sua cronologia.
mobile-text-not-editable = Questo testo non può essere modificato
mobile-text-substituted = { $count ->
    [one] { $count } carattere non è in { $font }: viene composto in { $other }
    [many] { $count } di caratteri non sono in { $font }: vengono composti in { $other }
   *[other] { $count } caratteri non sono in { $font }: vengono composti in { $other }
}
mobile-text-cant-set = { $count ->
    [one] { $count } carattere non può essere composto: né { $font } né i font standard lo contengono
    [many] { $count } di caratteri non possono essere composti: né { $font } né i font standard li contengono
   *[other] { $count } caratteri non possono essere composti: né { $font } né i font standard li contengono
}
mobile-select = Seleziona
mobile-select-pages = Seleziona pagine
mobile-insert-after-page = Inserisci dopo la pagina { $page }
mobile-blank-page = Pagina vuota
mobile-insert-file = Da file…
mobile-select-page-range = Seleziona le pagine { $from }–{ $to }
mobile-select-one-page = Seleziona la pagina { $page }
mobile-extract = Estrai
mobile-extract-more = Estrai…
mobile-extracted-name = { $count ->
    [one] { $name }, pagina { $pages }
    [many] { $name }, pagine { $pages }
   *[other] { $name }, pagine { $pages }
}
mobile-extracted = “{ $name }” salvato
mobile-keep-one-page = Un documento deve avere almeno una pagina
mobile-couldnt-change-pages = Impossibile modificare le pagine
mobile-couldnt-delete-pages = Impossibile eliminare tutte le pagine
mobile-couldnt-add-file = Impossibile aggiungere “{ $name }”
mobile-couldnt-save-pages = Impossibile salvare le pagine
mobile-couldnt-share-pages = Impossibile condividere le pagine
mobile-couldnt-export = Impossibile esportare il documento
mobile-couldnt-keep-text-box = Impossibile mantenere la casella di testo
mobile-as-it-was = Il documento è rimasto com’era. Riprova.
mobile-tool-options = Opzioni di { $name }
mobile-restored-first = Le modifiche dell’ultima volta sono state ripristinate. Riprova.
mobile-insert-failed = Impossibile aggiungere pagine da “{ $name }”
mobile-details = Dettagli

reading-mode = Modalità lettura
reading-bigger = Testo più grande
reading-smaller = Testo più piccolo
reading-read = Leggi
reading-text-and-theme = Dimensione del testo e tema
reading-points = { $size } pt
reading-serif = Con grazie
reading-sans = Senza grazie
reading-face = Carattere
reading-theme = Tema
reading-theme-auto = Automatico
reading-theme-light = Chiaro
reading-theme-sepia = Seppia
reading-theme-dark = Scuro
theme-colour = Colore del tema
theme-colour-about = Pulsanti principali, interruttori e caselle di controllo, oltre a focus, selezione, pagina corrente e strumento attivo, in questo colore.
theme-colour-named = Colore del tema: { $colour }
theme-colour-black-and-white = Bianco e nero
theme-colour-verdigris = Verderame
theme-colour-harbor = Porto
theme-colour-lagoon = Laguna
theme-colour-sage = Salvia
theme-colour-lavender = Lavanda
theme-colour-rose = Rosa
theme-colour-clay = Argilla
theme-colour-slate = Ardesia
theme-colour-heather = Erica
reading-figure-page = Figura, pagina { $page }
reading-table-page = Tabella, pagina { $page }
reading-footnote = Nota { $mark }
reading-show-on-page = Mostra nella pagina
reading-page-form = Questa pagina è un modulo: compilalo nella pagina
reading-page-no-text = Nessun testo in questa pagina
reading-as-text = Come testo
reading-as-on-page = Come nella pagina
reading-contents = Indice
reading-no-headings = Nessun titolo trovato
reading-finding-headings = Ricerca dei titoli
mobile-export = Esporta
mobile-export-menu = Esporta…
mobile-export-word = Word
mobile-export-word-about = Titoli, elenchi, tabelle e figure, pronti da modificare.
mobile-export-excel = Excel
mobile-export-excel-about = Ogni tabella su un foglio a sé.
mobile-save-to-files = Salva su File…
mobile-exporting = Esportazione…
mobile-export-failed = Impossibile esportare: { $error }
mobile-export-cant-write = Impossibile esportare: non è stato possibile scrivere il file.
mobile-export-no-tables = Nessuna tabella trovata in questo documento.
mobile-open-image = Apri immagine
mobile-image-position = Immagine { $n } di { $count } · pagina { $page }
mobile-image-next = Immagine successiva
mobile-image-previous = Immagine precedente
mobile-image-save = Salva immagine…
mobile-image-copy = Copia immagine
mobile-image-file-name = { $name } immagine { $n }
mobile-image-copied = Copiata
mobile-image-save-failed = Impossibile salvare l’immagine

settings-file = File delle impostazioni
settings-file-about = Le tue impostazioni e scorciatoie, in un file che puoi modificare, salvare come backup o copiare su un altro computer.
settings-file-import = Importa…
settings-file-export = Esporta…
settings-file-import-title = Importa impostazioni
settings-file-export-title = Esporta impostazioni
settings-file-import-failed = { $file } non è leggibile ({ $why }), quindi non è stato importato nulla.
settings-file-export-failed = Impossibile esportare le impostazioni: { $why }
settings-file-no-folder = Questo computer non ha una cartella per le impostazioni.
settings-storage-unavailable = Le impostazioni non verranno conservate
settings-storage-unavailable-about = Lo spazio di archiviazione del browser è pieno o disattivato. Le modifiche restano finché non chiudi questa scheda; esporta le impostazioni per tenerne una copia.
settings-file-broken = { $file } non è leggibile ({ $why }). Finché non viene corretto, valgono le impostazioni predefinite e le modifiche non vengono salvate.
settings-file-version = { $file } indica la versione { $version }; questa versione dell’app legge la versione 1.
settings-file-unknown = { $key } non è un’impostazione; resta com’è.
settings-file-not-number = { $key } deve essere un numero intero; viene ignorato.
settings-file-not-text = { $key } deve essere testo tra virgolette; viene ignorato.
settings-file-not-switch = { $key } deve essere true o false; viene ignorato.
settings-file-not-list = { $key } deve essere un elenco di testi tra virgolette; viene ignorato.
settings-file-not-shortcut = { $key }: «{ $keys }» non è una scorciatoia; viene ignorato.
settings-file-not-command = { $key } non è un comando; resta com’è.

scope-field = Campi di testo
scope-menu = Menu e popover
scope-modal = Finestre di dialogo e Impostazioni
scope-selection = Selezione e barra laterale
scope-tool = Strumenti
scope-document = Documento
scope-global = Generale
sys-help = Aiuto
sys-spaces = Scrivanie
sys-mission-control = Mission Control
sys-keyboard-access = Navigazione da tastiera
sys-unicode-input = Inserimento Unicode
scroll-up = Scorri su
scroll-down = Scorri giù
scroll-left = Scorri a sinistra
scroll-right = Scorri a destra
previous-screen = Schermata precedente
next-screen = Schermata successiva
next-screen-or-pan = Schermata successiva, o sposta tenendo premuto
first-page = Prima pagina
last-page = Ultima pagina
page-above = Pagina sopra
page-below = Pagina sotto
page-left = Pagina a sinistra
page-right = Pagina a destra
open-the-page = Vai alla pagina
select-page-before = Seleziona la pagina precedente
select-page-after = Seleziona la pagina successiva
add-page-before = Aggiungi la pagina precedente
add-page-after = Aggiungi la pagina successiva
select-all-pages = Seleziona tutte le pagine
fold-or-parent = Comprimi, o vai al livello superiore
unfold-or-child = Espandi, o vai al primo figlio
fold-all-inside = Comprimi tutto all’interno
unfold-all-inside = Espandi tutto all’interno
add-entry-above = Aggiungi la voce precedente
add-entry-below = Aggiungi la voce successiva
delete-selected = Elimina la selezione
remove-last-mark = Rimuovi l’ultimo segno
previous-choice = Scelta precedente
next-choice = Scelta successiva
choose = Scegli
first-match = Vai alla prima corrispondenza
finish-editing = Termina la modifica
next-field = Campo successivo
previous-field = Campo precedente
press-field = Premi il campo
previous-command = Comando precedente
next-command = Comando successivo
run-command = Esegui il comando
previous-settings-page = Pagina delle impostazioni precedente
next-settings-page = Pagina delle impostazioni successiva
remove-tool = Rimuovi lo strumento
move-tool-left = Sposta lo strumento a sinistra
move-tool-right = Sposta lo strumento a destra
stop-scanning = Interrompi la scansione
close-about = Chiudi Informazioni
previous-page = Pagina precedente
next-page = Pagina successiva
rescan-selected-pages = Scansiona di nuovo le pagine selezionate

scope-image-viewer = Visualizzatore di immagini
reading-open-image = Apri immagine
image-left = Immagine a sinistra
image-right = Immagine a destra
image-next = Immagine successiva
image-previous = Immagine precedente
image-first = Prima immagine
image-last = Ultima immagine
image-fit = Adatta immagine
image-save = Salva immagine…
image-copy = Copia immagine
image-position = Immagine { $n } di { $count } · pagina { $page }
image-file-name = { $name } immagine { $n }
image-saved = Salvata
image-copied = Copiata
image-save-failed = Impossibile salvare l’immagine
shortcuts-or = o
shortcuts-altgr = Ctrl+Alt digita caratteri su molte tastiere (AltGr): usa Ctrl+Maiusc, o Alt da solo.
shortcuts-option-types = ⌥ da solo digita un carattere: aggiungi ⌘ o ⌃.
shortcuts-set-by-windows = Impostata da Windows
swap-shortcuts = Scambia scorciatoie
selection-menu = Mostra il menu della selezione

suggested-outline = Struttura suggerita
suggested-outline-entries = { $count ->
    [one] { $count } voce
   *[other] { $count } voci
}
suggested-outline-kept = { $count ->
    [one] { $kept } di { $count } voce
   *[other] { $kept } di { $count } voci
}
outline-source = Creata da
outline-source-headings = Titoli
outline-source-contents = Indice
outline-replaces = Sostituisce la struttura attuale ({ $count })
use-outline = Usa struttura
outline-none-kept = Nessuna voce selezionata.
keep-all-entries = Seleziona tutte le voci
outline-replaced = Struttura sostituita.
outline-added = Struttura aggiunta.
notes = Note
next-note = Nota successiva
previous-note = Nota precedente
show-notes = Mostra note
search-notes = Cerca nelle note
notes-empty = Le note che aggiungi compaiono qui.
notes-no-match = Nessuna nota corrisponde a «{ $query }».
clear-search = Cancella ricerca
note-replies = { $count ->
    [one] { $count } risposta
   *[other] { $count } risposte
}
note-marker = Nota: { $text }
comment-marker = Commento su «{ $quote }»: { $text }
mobile-notes = Note
mobile-show-notes = Mostra note
mobile-search-notes = Cerca nelle note
mobile-notes-empty = Le note che aggiungi compaiono qui.
mobile-notes-no-match = Nessuna nota corrisponde a «{ $query }».
mobile-note-replies = { $count ->
    [one] { $count } risposta
   *[other] { $count } risposte
}
mobile-note-marker = Nota: { $text }
mobile-comment-marker = Commento su «{ $quote }»: { $text }
stamps = Timbro
stamps-help = Metti un timbro sulla pagina
stamps-library = Timbri
stamps-standard = Standard
stamps-mine = Miei
stamps-new = Nuovo timbro…
stamps-click-where = Fai clic dove va il timbro o premi Invio per il centro della pagina
stamps-named = Timbro: { $words }
stamps-place = Posiziona su una pagina
stamp-approved = Approvato
stamp-rejected = Respinto
stamp-draft = Bozza
stamp-final = Definitivo
stamp-confidential = Riservato
stamp-received = Ricevuto
stamp-reviewed = Revisionato
stamp-for-comment = Per commenti
stamps-new-title = Nuovo timbro
stamps-new-about = Parole con la data, il tuo nome o la pagina inseriti al posizionamento, oppure un'immagine come un sigillo aziendale.
stamps-from = Origine timbro
stamps-text = Testo
stamps-image = Immagine
stamps-words = Parole
stamps-words-empty = Pagato
stamps-add = Aggiungi
stamps-field-date = Data
stamps-field-name = Nome
stamps-field-page = Pagina
stamps-border = Bordo
stamps-border-none = Nessuno
stamps-border-box = Riquadro
stamps-border-double = Doppio
stamps-choose-file = Scegli file…
stamps-choose-title = Scegli un'immagine del timbro
stamps-background = Sfondo
stamps-background-remove = Rimuovi
stamps-background-keep = Mantieni
stamps-opacity = Opacità
stamps-name = Nome
stamps-image-empty = Un PNG, un JPEG o una pagina PDF, oppure un'immagine che hai copiato
stamps-save = Salva timbro
stamps-need-words = Prima digita le parole del timbro.
stamps-need-image = Prima scegli un'immagine o incollane una.
stamps-no-image = Negli appunti non c'è nessuna immagine.
stamps-cant-use = Impossibile usare { $name }: { $error }
stamps-cant-keep = Impossibile conservare il timbro: { $error }
stamps-turn = Ruota di 90°
stamps-opacity-menu = Opacità…
stamps-save-mine = Salva nei miei timbri
stamps-repeat-all = Ripeti su tutte le pagine
stamps-apply-all = Applica a tutte le pagine…
stamps-saved = Salvato nei tuoi timbri.
stamps-settings = Timbri
stamps-your-name = Il tuo nome
stamps-your-name-about = I timbri standard lo riportano insieme alla data.
stamps-file = I tuoi timbri
stamps-file-about = Conservali in un unico file per usarli su un altro computer o telefono.
stamps-export = Esporta…
stamps-import = Importa…
stamps-export-title = Esporta i tuoi timbri
stamps-import-title = Importa timbri
stamps-file-filter = Timbri
stamps-exported = I tuoi timbri sono in { $name }.
stamps-imported = { $count ->
    [one] Un timbro importato.
    [many] { $count } di timbri importati.
   *[other] { $count } timbri importati.
}
stamps-cant-file = Impossibile eseguire l'operazione: { $error }
picked-grow = Ingrandisci il timbro selezionato
picked-shrink = Rimpicciolisci il timbro selezionato
stamps-turn-right = Ruota il timbro di 15° in senso orario
stamps-turn-left = Ruota il timbro di 15° in senso antiorario
stamps-place-middle = Metti il timbro al centro della pagina
mobile-stamps = Timbro
mobile-stamps-title = Timbri
mobile-stamps-mine = I tuoi timbri
mobile-stamps-standard = Standard
mobile-stamps-new = Nuovo
mobile-stamps-new-from = Nuovo timbro da
mobile-stamps-photos = Foto
mobile-stamps-camera = Fotocamera
mobile-stamps-files = File
mobile-stamps-paste = Incolla
mobile-stamps-text = Testo
mobile-stamps-new-title = Nuovo timbro
mobile-stamps-words = Parole
mobile-stamps-words-empty = Pagato
mobile-stamps-add = Aggiungi
mobile-stamps-field-date = Data
mobile-stamps-field-name = Nome
mobile-stamps-field-page = Pagina
mobile-stamps-border = Bordo
mobile-stamps-border-none = Nessuno
mobile-stamps-border-box = Riquadro
mobile-stamps-border-double = Doppio
mobile-stamps-name = Nome
mobile-stamps-save = Salva timbro
mobile-stamps-need-words = Prima digita le parole del timbro.
mobile-stamps-no-image = Non c’è nessuna immagine da incollare.
mobile-stamps-cant-use = Impossibile usare questa immagine: { $error }
mobile-stamps-delete = Elimina timbro
mobile-stamp-approved = Approvato
mobile-stamp-rejected = Respinto
mobile-stamp-draft = Bozza
mobile-stamp-final = Definitivo
mobile-stamp-confidential = Riservato
mobile-stamp-received = Ricevuto
mobile-stamp-reviewed = Revisionato
mobile-stamp-for-comment = Per commenti
mobile-stamps-named = Timbro: { $words }
mobile-stamps-turn = Ruota di 90°
mobile-stamps-turn-right = Ruota in senso orario
mobile-stamps-turn-left = Ruota in senso antiorario
mobile-stamps-opacity = Opacità
mobile-stamps-save-mine = Salva nei miei timbri
mobile-stamps-saved = Salvato nei tuoi timbri
mobile-stamps-move-up = Sposta su
mobile-stamps-move-down = Sposta giù
mobile-stamps-bigger = Ingrandisci
mobile-stamps-smaller = Rimpicciolisci
mobile-stamps-settings = Timbri
mobile-stamps-your-name-about = I timbri standard lo riportano insieme alla data.
mobile-stamps-export = Esporta timbri
mobile-stamps-import = Importa timbri
mobile-stamps-imported = { $count ->
    [one] Un timbro importato.
    [many] { $count } timbri importati.
   *[other] { $count } timbri importati.
}
mobile-stamps-cant-file = Impossibile eseguire l’operazione: { $error }
mobile-clean-margin = Pulisci margine
mobile-thumb-over-text = Il pollice potrebbe coprire il testo
mobile-brush = Pennello
mobile-apply = Applica
mobile-text-protected = Testo protetto · 0 pixel di inchiostro toccati
mobile-reduce-file-size = Riduci dimensione file…
mobile-reduce-title = Riduci dimensione file
mobile-reduce-lossless = Senza perdita
mobile-reduce-balanced = Bilanciata
mobile-reduce-smallest = Minima
mobile-reduce-compression = Compressione
mobile-reduce-lossless-about = I flussi vengono compattati e ricompressi; le pagine restano identiche.
mobile-reduce-balanced-about = Inoltre: le immagini con risoluzione superiore a 150 dpi vengono ridimensionate e salvate in JPEG, adatte alla lettura e alla stampa.
mobile-reduce-smallest-about = Inoltre: le immagini con risoluzione superiore a 72 dpi vengono ridimensionate e salvate in JPEG a qualità inferiore, per lo schermo.
mobile-reduce-working = Calcolo della dimensione…
mobile-reduce-cant = Impossibile comprimere: { $error }
mobile-reduce-no-smaller = Ora { $size }; comprimerlo non lo renderebbe più piccolo.
mobile-reduce-smaller = { $before } → { $after }, { $percent }% in meno
mobile-reduce-target = Peso max
mobile-reduce-target-about = La copia più fine che sta sotto la dimensione scelta: le immagini sono ridotte e salvate come JPEG solo quanto serve, mai sotto i 72 dpi.
mobile-reduce-target-sizes = Dimensione massima
mobile-reduce-target-other = Altra
mobile-reduce-target-invalid = Inserisci una dimensione come 2 MB o 500 KB
mobile-reduce-target-met = { $before } → { $after }, { $percent }% in meno, sotto { $target }
mobile-reduce-target-already = Ora { $size }; già sotto { $target }.
mobile-reduce-target-missed = La copia leggibile più piccola è di { $after }, ancora sopra { $target }
mobile-reduce-signed = La riduzione rimuove la firma digitale; “Salva copia” mantiene il file firmato.
mobile-reduce-unsaved-kept = Le modifiche non salvate vengono incluse nella copia.
mobile-reduce-save-copy = Salva copia…
mobile-reduce-file-name = { $name } (ridotta).pdf
mobile-reduce-replace = Sostituisci l’originale…
mobile-reduce-replace-question = Sostituire “{ $name }” con la copia più piccola?
mobile-reduce-replace-button = Sostituisci “{ $name }”
mobile-reduce-size-mb = { $size } MB
mobile-reduce-size-kb = { $size } KB
mobile-media-play = Riproduci
mobile-media-pause = Metti in pausa
mobile-media-play-again = Riproduci di nuovo
mobile-media-mute = Disattiva audio
mobile-media-unmute = Riattiva audio
mobile-media-fullscreen = Schermo intero
mobile-media-exit-fullscreen = Esci da schermo intero
mobile-media-close = Chiudi
mobile-media-video = Video
mobile-media-audio = Audio
mobile-media-share = Salva contenuto multimediale…
mobile-media-unsupported = Impossibile riprodurre questo contenuto multimediale
mobile-media-unsupported-detail = Questo formato non è supportato su questo dispositivo.
mobile-media-flash = Questo contenuto multimediale usa Flash, che non è supportato
mobile-media-external-title = Aprire il contenuto multimediale remoto?
mobile-media-external-body = Questo documento rimanda a contenuti multimediali su { $host }.
mobile-media-external-open = Apri nel browser
mobile-media-external-file = Questo contenuto multimediale è archiviato fuori dal documento

scope-media = Video e audio
media-play = Riproduci
media-pause = Metti in pausa
media-play-again = Riproduci di nuovo
media-play-named = Riproduci { $title }
media-video = Video
media-sound = Audio
media-video-named = Video: { $title }
media-sound-named = Audio: { $title }
media-mute = Disattiva audio
media-unmute = Riattiva audio
media-position = Posizione di riproduzione
media-time = { $time } / { $length }
media-time-said = { $time } di { $length }
media-enter-full-screen = Attiva schermo intero
media-leave-full-screen = Esci da schermo intero
media-open-floating = Apri in una finestra mobile
media-put-back = Rimetti nella pagina
media-close-player = Chiudi il lettore
media-cant-play = Impossibile riprodurre questo video
media-cant-play-sound = Impossibile riprodurre questo audio
media-cant-play-about = Questo sistema non ha un lettore per questo tipo di file.
media-unsupported = Questo tipo di contenuto multimediale non è supportato
media-flash = Questo video usa Flash, che non è supportato
media-flash-about = Flash non viene più riprodotto dal 2020. Chiedi una versione di questo file senza Flash.
media-file-outside = Questo contenuto multimediale è archiviato fuori dal documento
media-file-outside-about = Il documento nomina solo il suo file, e questa app non apre i file nominati da un documento.
media-refused = Questo contenuto multimediale rimanda a una destinazione che questa app non apre
media-save = Salva contenuto multimediale…
media-save-failed = Impossibile salvare il contenuto multimediale
media-file-name = media
media-ask-title = Aprire il contenuto multimediale remoto?
media-ask-body = Questo documento rimanda a contenuti multimediali su { $host }.
media-ask-unencrypted = Il link non è crittografato: altri sulla rete potrebbero vedere o modificare ciò che apre.
media-open-in-browser = Apri nel browser
media-play-or-pause = Riproduci o metti in pausa
media-seek-back = Indietro di 5 secondi
media-seek-forward = Avanti di 5 secondi
media-mute-or-unmute = Disattiva o riattiva audio
media-play-full-screen = Riproduci a schermo intero

mobile-media-share = Save media…
mobile-media-unsupported = Couldn’t play this media
mobile-media-unsupported-detail = This format isn’t supported on this device.
mobile-media-flash = This media uses Flash, which isn’t supported
mobile-media-external-title = Open remote media?
mobile-media-external-body = This document links to media at { $host }.
mobile-media-external-open = Open in browser
mobile-media-external-file = This media is stored outside the document
mobile-scene3d-badge = 3D
mobile-scene3d-open = Apri modello 3D
mobile-scene3d-model = Modello 3D
mobile-scene3d-loading = Preparazione del modello 3D…
mobile-scene3d-error = Impossibile aprire il modello 3D
mobile-scene3d-reset = Ripristina vista
mobile-scene3d-views = Viste
mobile-scene3d-default-view = Vista predefinita
mobile-scene3d-render-mode = Modalità di rendering
mobile-scene3d-lighting = Illuminazione
mobile-scene3d-parts = Parti
mobile-scene3d-hide-part = Nascondi { $name }
mobile-scene3d-show-part = Mostra { $name }
mobile-scene3d-show-all = Mostra tutte
mobile-scene3d-section = Sezione
mobile-scene3d-expand = Espandi
mobile-scene3d-restore = Mostra nella pagina
mobile-scene3d-solid = Solido
mobile-scene3d-solid-wireframe = Solido con wireframe
mobile-scene3d-solid-outline = Solido con contorno
mobile-scene3d-transparent = Trasparente
mobile-scene3d-transparent-wireframe = Wireframe trasparente
mobile-scene3d-illustration = Illustrazione
mobile-scene3d-shaded-illustration = Illustrazione ombreggiata
mobile-scene3d-wireframe = Wireframe
mobile-scene3d-shaded-wireframe = Wireframe ombreggiato
mobile-scene3d-hidden-wireframe = Wireframe nascosto
mobile-scene3d-vertices = Vertici
mobile-scene3d-shaded-vertices = Vertici ombreggiati
mobile-scene3d-bounding-box = Riquadro di delimitazione
mobile-scene3d-transparent-bounding-box = Riquadro di delimitazione trasparente
mobile-scene3d-transparent-bounding-box-outline = Contorno del riquadro di delimitazione trasparente
mobile-scene3d-light-artwork = Dal file
mobile-scene3d-light-cad = CAD
mobile-scene3d-light-white = Bianca
mobile-scene3d-light-day = Giorno
mobile-scene3d-light-night = Notte
mobile-scene3d-light-hard = Dura
mobile-scene3d-light-primary = Colori primari
mobile-scene3d-light-blue = Blu
mobile-scene3d-light-red = Rossa
mobile-scene3d-light-cube = Cubo
mobile-scene3d-light-headlamp = Luce frontale
mobile-scene3d-light-none = Nessuna
mobile-scene3d-section-off = Disattivata
mobile-scene3d-axis-x = X
mobile-scene3d-axis-y = Y
mobile-scene3d-axis-z = Z
mobile-scene3d-section-position = Posizione
mobile-scene3d-view-n = Vista { $n }
mobile-scene3d-part-n = Parte { $n }
scope-scene3d = Modello 3D
scene3d-badge = 3D
scene3d-open = Apri modello 3D
scene3d-model = Modello 3D
scene3d-loading = Preparazione del modello 3D…
scene3d-error = Impossibile aprire il modello 3D
scene3d-reset = Ripristina vista
scene3d-views = Viste
scene3d-default-view = Vista predefinita
scene3d-view-n = Vista { $n }
scene3d-render-mode = Modalità di rendering
scene3d-solid = Solido
scene3d-solid-wireframe = Solido con wireframe
scene3d-transparent = Trasparente
scene3d-illustration = Illustrazione
scene3d-shaded-illustration = Illustrazione ombreggiata
scene3d-wireframe = Wireframe
scene3d-hidden-wireframe = Wireframe nascosto
scene3d-vertices = Vertici
scene3d-bounding-box = Riquadro di delimitazione
scene3d-lighting = Illuminazione
scene3d-light-cad = CAD
scene3d-light-white = Bianca
scene3d-light-day = Giorno
scene3d-light-night = Notte
scene3d-light-headlamp = Luce frontale
scene3d-light-artwork = Dal file
scene3d-light-primary = Colori primari
scene3d-light-cube = Cubo
scene3d-light-none = Nessuna
scene3d-parts = Parti
scene3d-part-n = Parte { $n }
scene3d-hide-part = Nascondi { $name }
scene3d-show-part = Mostra { $name }
scene3d-isolate-part = Mostra solo { $name }
scene3d-show-all = Mostra tutte
scene3d-section = Sezione
scene3d-section-off = Disattivata
scene3d-axis-x = X
scene3d-axis-y = Y
scene3d-axis-z = Z
scene3d-section-position = Posizione
scene3d-percent = { $n }%
scene3d-expand = Espandi
scene3d-restore = Mostra nella pagina
scene3d-orbit-left = Ruota modello a sinistra
scene3d-orbit-right = Ruota modello a destra
scene3d-orbit-up = Ruota modello verso l’alto
scene3d-orbit-down = Ruota modello verso il basso
scene3d-zoom-in = Avvicinati al modello
scene3d-zoom-out = Allontanati dal modello
settings-3d-open = Apri automaticamente i modelli 3D
settings-3d-open-about = I modelli che il documento imposta per aprirsi con la pagina si aprono da soli, poco dopo l’apertura. Se l’opzione è disattivata, attendono un clic.
settings-reopen = Riapri i documenti all’avvio
settings-reopen-about = Riapre i documenti rimasti aperti l’ultima volta. Se l’opzione è disattivata, compaiono solo i file che apri; le modifiche non salvate vengono comunque proposte per il ripristino.
settings-recent-files = Ricorda i file recenti
settings-recent-files-about = Mostra gli ultimi file chiusi quando non c’è nessun documento aperto e in Apri recenti. Se l’opzione è disattivata, non ne viene ricordato nessuno e l’elenco viene svuotato.

mobile-scripts-setting = Esegui gli script dei documenti
mobile-scripts-setting-about = I moduli possono controllare ciò che scrivi, calcolare totali e fare domande. Gli script girano isolati: non possono raggiungere i tuoi file, e prima di una stampa o di un link ti viene sempre chiesto.
mobile-sounds-beep = Bip degli script
mobile-sounds-beep-about = Il suono di avviso del sistema quando uno script di un documento chiede un bip.
mobile-scripts-off-notice = Questo documento contiene script e gli script dei documenti sono disattivati, quindi alcuni suoi campi potrebbero non rispondere.
mobile-scripts-stopped-notice = Gli script di questo documento sono fermi, quindi alcuni suoi campi potrebbero non rispondere.
mobile-scripts-failed-notice = Gli script di questo documento si sono fermati: uno ha richiesto troppo tempo o troppa memoria.
mobile-scripts-turn-on = Attiva
mobile-script-alert-title = Messaggio da «{ $file }»
mobile-script-response-title = «{ $file }» chiede
mobile-script-from-document = Da questo documento — non da { $app }
mobile-script-password-hint = La tua risposta va allo script di questo documento, non a { $app }.
mobile-script-continue = Continua
mobile-script-dont-continue = Non continuare
mobile-scripts-stop = Ferma gli script
mobile-script-answer = La tua risposta
mobile-scripts-paused = Questo documento ha aperto troppe finestre di dialogo, quindi i suoi script sono in pausa.
mobile-scripts-resume = Riprendi
mobile-script-link-title = Aprire { $host }?
mobile-script-link-about = Gli script di questo documento vogliono aprire { $link }.
# Both apps, under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
mobile-script-link-leak-warning = Questo indirizzo contiene testo del tuo modulo ({ $fields }). Aprirlo condividerà quei dati con { $host }.
mobile-script-open-link = Apri link
mobile-script-link-refused = Questo documento ha provato ad aprire un link che non è un indirizzo web o email. Non è stato aperto.
mobile-script-reset-title = Svuotare i campi del modulo?
mobile-script-reset-about = Gli script di questo documento chiedono di svuotare ciò che è stato compilato. Puoi annullare.
mobile-script-reset = Svuota i campi
mobile-script-launch-refused = Questo documento ha provato ad aprire un altro file o app. Non è stato aperto.
mobile-action-submit-auto-refused = Questo documento ha provato a inviare automaticamente il modulo a { $host }. Non è stato inviato nulla.
mobile-action-submit-http-refused = Questo documento ha provato a inviare il modulo a { $host } senza crittografia. Non è stato inviato nulla.
mobile-action-submit-private-refused = Questo documento ha provato a inviare il modulo a un indirizzo locale o privato ({ $host }). Non è stato inviato nulla.
mobile-action-submit-scheme-refused = Questo documento ha provato a inviare il modulo a un indirizzo non supportato. Non è stato inviato nulla.
mobile-submit-title = Inviare il modulo a { $host }?
mobile-submit-about = Questo documento vuole inviare i dati del modulo a { $url }.
mobile-submit-fields-heading = Campi da inviare ({ $format })
mobile-submit-fields-empty = Nessun campo compilato.
mobile-submit-whole-heading = Cosa viene inviato
mobile-submit-whole-pdf = L’intero documento (PDF)
mobile-submit-format-html = Modulo HTML
mobile-submit-format-fdf = FDF
mobile-submit-format-xfdf = XFDF
mobile-submit-send = Invia modulo
mobile-submit-sending = Invio del modulo a { $host }…
mobile-submit-sent = Modulo inviato a { $host } (HTTP { $status }).
mobile-submit-http-error = Impossibile inviare il modulo a { $host }. Il server ha restituito HTTP { $status }.
mobile-submit-network-error = Impossibile inviare il modulo a { $host }. Controlla la connessione e riprova.
mobile-submit-private-error = Il modulo non è stato inviato a { $host }. L’indirizzo punta a una rete locale o privata.
mobile-field-invalid = Questo campo non accetta ciò che è stato digitato. Modificalo o tocca Annulla per ripristinarlo.

layers = Livelli
layers-help = Mostra o nascondi i livelli del documento
layers-reset = Reimposta livelli
layers-reset-help = Ripristina la visibilità predefinita dei livelli del documento
layer-show = Mostra { $name }
layer-hide = Nascondi { $name }
layer-locked = Bloccato dal documento
layer-locked-help = { $name } è bloccato dal documento e non può essere attivato o disattivato
layer-unnamed = Livello { $n }
layer-radio-help = In questo gruppo può essere mostrato un solo livello alla volta
layer-expand = Espandi { $name }
layer-collapse = Comprimi { $name }
layers-empty = Questo documento non ha livelli.
mobile-layers = Livelli
mobile-layers-reset = Reimposta livelli
mobile-layer-show = Mostra { $name }
mobile-layer-hide = Nascondi { $name }
mobile-layer-locked = Bloccato dal documento
mobile-layer-unnamed = Livello { $n }
mobile-layer-radio-group = In questo gruppo può essere mostrato un solo livello alla volta

## Presentare: a tutto schermo, una pagina alla volta.

present = Presenta
exit-presentation = Esci dalla presentazione
previous-slide = Diapositiva precedente
next-slide = Diapositiva successiva
pause-auto-advance = Metti in pausa l’avanzamento automatico
resume-auto-advance = Riprendi l’avanzamento automatico
scope-presentation = Presentazione
fullscreen-notice = Questo documento è pensato per aprirsi come presentazione a tutto schermo.
fullscreen-notice-action = Presenta
gotor-confirm-title = Aprire { $name }?
gotor-confirm-body-parent = { $name } è fuori dalla cartella di questo documento.
gotor-confirm-body-absolute = { $name } si trova altrove su questo computer.
gotor-confirm-body-symlink = { $name } rimanda a un file fuori dalla cartella di questo documento.
gotor-confirm-open = Apri file
gotor-sandboxed-title = Trova { $name }
gotor-sandboxed-body = Questo documento rimanda a un altro PDF che non è aperto. Scegli il file per aprirlo.
gotor-sandboxed-body-hint = Si chiama { $name }.
gotor-sandboxed-pick = Scegli file…
gotor-not-found = Impossibile trovare { $name }.
gotor-blocked = Impossibile aprire { $name }.
gotor-open-failed = Impossibile aprire { $name }.
mobile-present = Presenta
mobile-exit-presentation = Esci dalla presentazione
mobile-previous-slide = Diapositiva precedente
mobile-next-slide = Diapositiva successiva
mobile-pause-auto-advance = Metti in pausa l’avanzamento automatico
mobile-resume-auto-advance = Riprendi l’avanzamento automatico
mobile-fullscreen-notice = La presentazione è in corso. Tocca Fine per uscire.
mobile-gotor-sandboxed-title = Trova { $name }
mobile-gotor-sandboxed-body = Questo documento rimanda a un altro PDF che non è aperto. Scegli il file per aprirlo.
mobile-gotor-sandboxed-pick = Scegli file…
mobile-gotor-blocked = Impossibile aprire { $name }.

settings-active-content = Contenuto attivo
settings-media = Audio e video
settings-media-about = Riproduci audio e video incorporati in un PDF.
settings-3d = Modelli 3D
settings-3d-about = Apri modelli 3D interattivi incorporati in un PDF.
mobile-settings-active-content = Contenuto attivo
mobile-settings-media = Audio e video
mobile-settings-media-about = Riproduci audio e video incorporati in un PDF.
mobile-settings-3d = Modelli 3D
mobile-settings-3d-about = Apri modelli 3D interattivi incorporati in un PDF.

mobile-tabs = Schede
mobile-new-tab = Nuova scheda
mobile-close-tab = Chiudi scheda
mobile-close-other-tabs = Chiudi altre schede
mobile-mute-tab = Disattiva audio scheda
mobile-unmute-tab = Riattiva audio scheda
mobile-all-tabs = Tutte le schede
mobile-recently-closed = Chiuse di recente
mobile-reopen-closed-tab = Riapri scheda chiusa
mobile-show-next-tab = Mostra scheda successiva
mobile-show-previous-tab = Mostra scheda precedente
mobile-show-tab-n = Mostra scheda { $n }
mobile-show-last-tab = Mostra ultima scheda
mobile-tab-of = Scheda { $current } di { $count }
mobile-tab-playing = In riproduzione
mobile-tab-muted = Audio disattivato

## Google Drive
drive-open-title = Aprire questo PDF da Google Drive?
drive-open-about = Accedi con Google per aprirlo. { $app } vede solo i file che apri o crei con l’app.
drive-save-title = Salvare “{ $name }” su Google Drive?
drive-save-about = Accedi con Google per salvarlo. Fino ad allora le modifiche restano qui.
drive-sign-in = Accedi con Google
drive-opening = Apertura da Google Drive…
drive-saving = Salvataggio di “{ $name }” su Google Drive…
drive-saved = Salvato su Google Drive
drive-read-only = “{ $name }” è di sola lettura su Google Drive
drive-read-only-about = Salva crea una tua copia in Google Drive; Scarica ne tiene una su questo dispositivo.
drive-open-failed = Impossibile aprire il file da Google Drive
drive-save-failed = Impossibile salvare “{ $name }” su Google Drive
drive-not-pdf = “{ $name }” non è un PDF.
drive-unreachable = Impossibile raggiungere Google Drive
drive-try-again = Riprova
drive-menu-save = Salva (Drive)
drive-menu-save-as = Salva con nome (Drive)…
drive-menu-download = Scarica…
drive-save-as-title = Salva come nuovo file in Google Drive
drive-save-as-about = Il nuovo PDF va nel tuo Google Drive e da ora questa scheda lavora su di esso.
drive-save-as-name = Nome file
drive-disconnect = Disconnetti Google Drive
drive-disconnected = Google Drive disconnesso

web-files-stay-local = I tuoi file restano su questo dispositivo.
web-open-from-drive = Apri da Google Drive
web-save-to-drive = Salva su Google Drive
web-privacy = Privacy
web-privacy-about = I PDF che apri e la tua posizione di lettura vengono conservati solo su questo dispositivo, nello spazio di archiviazione del browser, per una riapertura rapida, finché non li rimuovi o il browser li elimina per liberare spazio. Puoi eliminarli in Impostazioni. Solo i file che scegli di condividere o inviare a Google Drive lasciano il browser.
web-markup-and-edit = Annota e modifica
web-save-copy = Salva una copia
web-arrange-pages = Disponi pagine
web-export-reduce = Esporta o riduci le dimensioni del file
web-no-outline = Questo documento non ha un indice.
web-return-to-pdf = Torna al PDF
web-clear-recents = Cancella file recenti
web-move-earlier = Sposta prima
web-move-later = Sposta dopo
web-export-plain-text = Testo semplice
web-export-markdown = Markdown
web-ocr-about = Scarica i modelli di riconoscimento se necessario e riconosci le pagine scansionate su questo dispositivo.
web-redact-about-properties = Anche il testo corrispondente nelle proprietà del documento, nei segnalibri e nelle annotazioni viene rimosso.
web-previous = Precedente
web-next = Successivo
web-recent-files = File recenti
web-remove-recent = Rimuovi { $name } dai file recenti
web-release-scope = Novità di tutte le app. Le funzioni variano in base al dispositivo.

## What's new
whats-new = Novità
whats-new-in = Novità della versione { $version }
now-using = Ora usi la versione { $version }
see-whats-new = Scopri le novità

## P0 engine tools: properties inspector, permissions, flatten, image export, split/merge, trim margins, snapshot

# File menu and Start screen: combine several PDF files into one document.
merge-pdfs = Unisci PDF…
# File menu: make a new PDF from image files.
create-pdf-from-images = Crea PDF da immagini…
# Start screen drop zone hint: people can drop PDFs or image files; $keys is the shortcut (⌘O).
start-drop-hint-media = Trascina qui PDF o immagini, oppure premi { $keys }
# File -> Export submenu: save pages as PNG, JPEG or WebP images.
export-page-images = Immagini…
# Command palette and dialog title for export-page-images.
export-as-images = Esporta pagine come immagini
# Page thumbnail context menu: export selected pages as images.
page-export-as-images = Esporta come immagini…
# File -> Export submenu: extract embedded images from the PDF.
export-embedded-images = Immagini incorporate…
# Command palette and dialog title for export-embedded-images.
export-as-embedded-images = Esporta immagini incorporate
# Edit menu: select every odd-numbered page in the Pages panel.
select-odd-pages = Seleziona pagine dispari
# Edit menu: select every even-numbered page in the Pages panel.
select-even-pages = Seleziona pagine pari
# Edit menu: reverse the order of selected pages or all pages.
reverse-pages = Inverti ordine pagine
# Page thumbnail context menu: reverse the selected pages.
page-reverse = Inverti
# Edit menu and Pages menu: split the PDF into separate files.
split-pdf = Dividi…
# Command palette: open the Split dialog.
split-pdf-long = Dividi PDF
# Edit menu and Document menu: permanently bake form fields and annotations into page content.
flatten-forms-and-markup = Appiattisci moduli e annotazioni…
# Edit menu and page context menu: drag a rectangle to copy or save a PNG of part of a page.
take-snapshot = Scatta istantanea
# Command palette: open Properties on Info with Remove all metadata checked.
remove-metadata-cmd = Rimuovi tutti i metadati…
# Command palette: open Encrypt in Restrictions only mode.
restrict-permissions-cmd = Limita autorizzazioni…
# Crop bar button and Command palette: crop every page in scope to its drawn content.
crop-trim-margins = Ritaglia margini
# Tooltip for crop-trim-margins.
crop-trim-margins-help = Ritaglia ogni pagina su ciò che disegna
# Command palette: open Properties on the Security tab.
show-security = Mostra sicurezza
# Command palette: open Properties on the Fonts tab.
show-fonts = Mostra font
# Command palette: open Properties on the Attachments tab.
show-attachments = Mostra allegati
# Command palette: open Properties on the Page boxes tab.
show-page-boxes = Mostra riquadri pagina

# Properties inspector tabs.
props-tab-info = Info
props-tab-security = Sicurezza
props-tab-fonts = Font
props-tab-attachments = Allegati
props-tab-boxes = Riquadri pagina
# Properties -> Info: checkbox to clear all Info fields and remove the XMP packet.
props-strip-metadata = Rimuovi tutti i metadati, XMP incluso
# Helper text under props-strip-metadata.
props-strip-metadata-note = Svuota i campi qui sopra (digita quelli che vuoi conservare) e rimuove applicazione, produttore, date e il pacchetto XMP.
# Properties -> Info: primary button label when props-strip-metadata is checked.
props-remove-metadata-btn = Rimuovi metadati
# Properties -> Info facts labels.
meta-words = Parole
meta-characters = Caratteri
meta-counting = Conteggio…
meta-tagged = Etichettato
meta-language = Lingua
meta-pdfa = PDF/A
meta-fast-web-view = Visualizzazione web rapida
meta-yes = Sì
meta-no = No
# Hint pill after stripping metadata.
props-metadata-removed = Metadati rimossi

# Properties -> Security tab.
sec-not-protected = Non protetto
sec-not-protected-about = Chiunque può aprirlo, stamparlo, copiarlo e modificarlo.
sec-encryption = Crittografia
sec-password-to-open = Password per aprire
sec-encrypted-metadata = Metadati crittografati
sec-what-people-can-do = Cosa possono fare gli utenti
sec-honour-note = Le app scelgono se rispettare queste restrizioni.
sec-change-protection = Cambia protezione…

# Properties -> Fonts tab.
fonts-summary = { $total ->
    [one] { $total } font
   *[other] { $total } font
}
fonts-summary-unembedded = { $total ->
    [one] { $total } font · { $unembedded } non incorporato
   *[other] { $total } font · { $unembedded } non incorporati
}
fonts-embedded-subset = Sottoinsieme incorporato
fonts-embedded = Incorporato
fonts-not-embedded = Non incorporato
fonts-pages = Pagine { $pages }
fonts-page = Pagina { $page }
fonts-empty-title = Nessun font
fonts-empty-about = Le sue pagine non contengono testo, oppure contengono solo immagini.

# Properties -> Attachments tab.
attach-empty-title = Ancora nessun allegato
attach-empty-about = I file allegati qui viaggiano dentro il PDF.
attach-add = Aggiungi allegato…
attach-save = Salva allegato…
attach-remove = Rimuovi allegato
attach-on-page = A pagina { $page }
attach-added-date = Aggiunto { $date }
attach-removed-hint = Rimosso “{ $name }”
attach-saved-hint = Salvato “{ $name }”
attach-save-failed = Impossibile salvare “{ $name }”
attach-add-failed = Impossibile allegare “{ $name }”

# Properties -> Page boxes tab.
boxes-page = Pagina
boxes-of = di { $total }
boxes-prev-page = Pagina precedente
boxes-next-page = Pagina successiva
boxes-size = Dimensione
boxes-orientation = Orientamento
boxes-portrait = Verticale
boxes-landscape = Orizzontale
boxes-square = Quadrato
boxes-rotation = Rotazione
boxes-media = Riquadro media
boxes-crop = Riquadro di ritaglio
boxes-trim = Riquadro di rifilatura
boxes-bleed = Riquadro di abbondanza
boxes-art = Riquadro arte
boxes-at = in { $x }, { $y }
boxes-same-as-crop = Uguale al riquadro di ritaglio
boxes-same-as-media = Uguale al riquadro media
boxes-sizes-heading = Dimensioni in questo documento
boxes-pages-range = Pagine { $range } · { $desc }
boxes-page-single = Pagina { $page } · { $desc }

# Encrypt dialog: modes and granular permissions.
enc-protection = Protezione
enc-mode-open = Password per aprire
enc-mode-restrict = Solo restrizioni
enc-restrict-about = Chiunque può aprirlo. Per cambiare ciò che consente serve la password dei permessi.
enc-restrict-toggle = Limita ciò che gli utenti possono fare
enc-owner-password = Password dei permessi
enc-owner-verify = Verifica password dei permessi
enc-allow-heading = Consenti di
enc-perm-print = Stampare
enc-perm-print-hq = Stampare in alta qualità
enc-perm-copy = Copiare testo e immagini
enc-perm-modify = Modificare il contenuto
enc-perm-annotate = Aggiungere commenti
enc-perm-fill = Compilare moduli
enc-perm-assemble = Inserire, ruotare ed eliminare pagine
enc-perm-accessibility = Leggere con i lettori di schermo
enc-encrypt-metadata = Crittografa anche i metadati
enc-restrict-button = Limita autorizzazioni
enc-err-same-password = Usa una password diversa da quella per aprirlo.
enc-err-nothing-restricted = Nulla è limitato. Deseleziona ciò che gli utenti non possono fare.

# Flatten forms and markup dialog.
flatten-title = Appiattire moduli e annotazioni in “{ $name }”?
flatten-about = Diventano parte della pagina: non più compilabili o modificabili. Annulla funziona finché non salvi.
flatten-forms-check = { $count ->
    [one] Appiattisci campo modulo ({ $count })
   *[other] Appiattisci campi modulo ({ $count })
}
flatten-markup-check = { $count ->
    [one] Appiattisci commento e annotazione ({ $count })
   *[other] Appiattisci commenti e annotazioni ({ $count })
}
flatten-scripts-warn = Questo modulo esegue script (calcoli, controlli). I campi appiattiti smettono di eseguirli.
flatten-signed-warn = Le sue firme digitali non saranno più valide.
flatten-btn-both = Appiattisci moduli e annotazioni
flatten-btn-forms = Appiattisci campi modulo
flatten-btn-markup = Appiattisci annotazioni
flatten-choose-one = Scegli cosa appiattire.
flatten-done-both = Appiattiti { $forms } campi e { $markup } commenti
flatten-done-forms = { $count ->
    [one] Appiattito { $count } campo modulo
   *[other] Appiattiti { $count } campi modulo
}
flatten-done-markup = { $count ->
    [one] Appiattito { $count } commento
   *[other] Appiattiti { $count } commenti
}

# Export pages as images & embedded images dialogs.
img-export-format = Formato
img-export-resolution = Risoluzione
img-export-quality = Qualità
img-export-webp-note = Le immagini WebP vengono salvate senza perdita di qualità.
img-export-summary-each = { $count ->
    [one] { $count } immagine · { $w } × { $h } px
   *[other] { $count } immagini · { $w } × { $h } px ciascuna
}
img-export-summary-first = { $count } immagini · { $w } × { $h } px per la pagina { $page }
img-export-size-warn = La pagina { $page } è di { $w } × { $h } px; potrebbe volerci un po’.
img-export-btn-one = Esporta immagine…
img-export-btn-many = Esporta { $count } immagini…
img-export-folder-title = Scegli una cartella per le immagini
img-export-progress = Esportazione della pagina { $current } di { $total }…
img-export-replace-title = { $count ->
    [one] Sostituire { $count } immagine in “{ $folder }”?
   *[other] Sostituire { $count } immagini in “{ $folder }”?
}
img-export-replace-about = I file esistenti con gli stessi nomi verranno sovrascritti.
img-export-replace-btn = Sostituisci immagini
img-export-done = { $count ->
    [one] Esportata { $count } immagine
   *[other] Esportate { $count } immagini
}
img-export-show-folder = Mostra nella cartella
img-export-failed = Impossibile esportare le immagini
img-export-try-again = Riprova

embed-format-original = Originale
embed-skip-small = Ignora immagini sotto 32 × 32 px
embed-counting = Conteggio immagini…
embed-summary = { $images ->
    [one] { $images } immagine su { $pages } pagine
   *[other] { $images } immagini su { $pages } pagine
}
embed-summary-one-page = { $images ->
    [one] { $images } immagine su 1 pagina
   *[other] { $images } immagini su 1 pagina
}
embed-empty = Nessuna immagine in queste pagine
embed-all-pages-btn = Esporta da tutte le pagine
embed-export-failed = Impossibile esportare le immagini incorporate

# Split PDF dialog.
split-title = Dividi “{ $name }”
split-mode = Dividi
split-mode-count = Per numero di pagine
split-mode-at = Alle pagine
split-mode-bookmarks = Per segnalibri
split-pages-per-file = Pagine per file
split-start-at = Inizia un nuovo file da
split-start-at-placeholder = 5, 9, 14
split-err-count = Digita un numero da 1 a { $max }
split-err-pages = Digita numeri di pagina da 2 a { $max }
split-err-bookmarks = Questo documento non ha segnalibri di primo livello.
split-unsaved-note = Include le modifiche non salvate.
split-btn = { $count ->
    [one] Dividi in { $count } file…
   *[other] Dividi in { $count } file…
}
split-folder-title = Scegli una cartella per i PDF divisi
split-replace-title = { $count ->
    [one] Sostituire { $count } file in “{ $folder }”?
   *[other] Sostituire { $count } file in “{ $folder }”?
}
split-replace-btn = Sostituisci file
split-done = { $count ->
    [one] Diviso in { $count } file
   *[other] Diviso in { $count } file
}
split-failed = Impossibile dividere il documento

# Merge PDFs dialog & Create PDF from images.
merge-title = Unisci PDF
merge-this-document = { $name } (questo documento)
merge-pages-count = { $count ->
    [one] { $count } pagina
   *[other] { $count } pagine
}
merge-remove-file = Rimuovi dall’elenco
merge-add-files = Aggiungi file…
merge-total = { $files } file · { $pages } pagine
merge-btn = Unisci { $count } file
merge-err-need-two = Aggiungi un altro file per unire.
merge-failed = Impossibile unire i PDF
merge-picker-title = Scegli i PDF da unire
images-to-pdf-picker-title = Scegli le immagini per un nuovo PDF
images-to-pdf-done = { $count ->
    [one] Creato un PDF da { $count } immagine
   *[other] Creato un PDF da { $count } immagini
}

# Trim margins (auto-crop).
trim-done = { $count ->
    [one] Ritagliata { $count } pagina
   *[other] Ritagliate { $count } pagine
}
trim-done-skipped = { $count ->
    [one] Ritagliata { $count } pagina · { $skipped } senza nulla da ritagliare
   *[other] Ritagliate { $count } pagine · { $skipped } senza nulla da ritagliare
}
trim-nothing = Nulla da ritagliare in queste pagine

# Snapshot (region screenshot capture).
snapshot-prompt = Trascina per acquisire un’area
snapshot-save = Salva…
snapshot-copy = Copia
snapshot-close = Chiudi
snapshot-copied = Immagine da { $w } × { $h } px copiata
snapshot-saved = Istantanea salvata
snapshot-copy-failed = Impossibile copiare l’immagine
snapshot-save-failed = Impossibile salvare l’istantanea
snapshot-dpi-72 = 72 dpi
snapshot-dpi-144 = 144 dpi
snapshot-dpi-288 = 288 dpi

flatten-title-forms = Appiattire i campi modulo in “{ $name }”?
flatten-title-markup = Appiattire le annotazioni in “{ $name }”?
embed-empty-all = Questo PDF non contiene immagini incorporate.

## P1 vector/object-level PDF tools: impose, margins, size analyzer, watermarks, header/footer, colour spaces, greyscale, PDF/A, linearization

# File menu: export an archival PDF/A-2b copy.
save-as-pdfa = Salva come PDF/A…
# Edit menu: arrange multiple pages per sheet or make a saddle-stitch booklet.
arrange-on-sheets = Disponi su fogli…
# Edit menu: inspect and remove watermarks or stamps.
remove-watermarks = Rimuovi filigrane…
# Edit menu and Pages menu: add 6-slot running headers and footers.
header-footer = Aggiungi intestazione e piè di pagina…
# Edit menu: convert pages to true vector and image greyscale.
convert-to-greyscale = Converti in scala di grigi…
# Command palette: open Arrange on sheets in Booklet mode.
make-booklet-cmd = Crea un fascicolo…
# Command palette: open Page size in Margins mode.
add-margins-cmd = Aggiungi margini…
# Command palette: open Reduce file size showing the breakdown.
show-size-breakdown = Mostra la ripartizione della dimensione file
# Command palette: open Reduce file size with Fast web view checked.
save-fast-web-view-copy = Salva una copia per visualizzazione web rapida…
# Command palette: open Properties -> Pages scrolled to colour spaces.
show-colour-spaces = Mostra spazi colore
# Command palette: open Properties -> Pages scrolled to annotation counts.
show-annotation-counts = Mostra conteggio annotazioni

# Command palette search keywords (not shown as titles; comma-separated synonyms).
kw-arrange = n-up, 2-up, 4-up, pagine per foglio, imposizione, fascicolo, punto metallico
kw-margins = espandi pagina, abbondanza, riquadro pagina
kw-greyscale = scala di grigi, bianco e nero, monocromatico
kw-fast-web = linearizza, linearizzare, ottimizza per il web
kw-pdfa = archivio, archiviazione, PDF/A-2b, lungo termine
kw-watermarks = elimina filigrana, timbro, testo di sfondo
kw-header-footer = intestazione corrente, piè di pagina, data, numero di pagina
kw-size = analizza, perché così grande, spazio occupato

# Arrange on sheets (N-up and booklet) dialog.
impose-title = Disponi su fogli
impose-mode = Disposizione
impose-mode-nup = Pagine per foglio
impose-mode-booklet = Fascicolo
impose-per-sheet = Pagine per foglio
impose-binding = Rilegatura
impose-binding-left = Bordo sinistro
impose-binding-right = Bordo destro
impose-sheet = Foglio
impose-orientation = Orientamento
impose-orient-portrait = Verticale
impose-orient-landscape = Orizzontale
impose-booklet-orient-note = Fogli orizzontali, due pagine affiancate.
impose-order = Ordine
impose-order-row-ltr = Da sinistra a destra, poi in basso
impose-order-col-ltr = Dall’alto in basso, poi verso destra
impose-order-row-rtl = Da destra a sinistra, poi in basso
impose-booklet-padding = { $blanks ->
    [one] { $pages } pagine richiedono { $sheets } fogli. { $blanks } pagina vuota va alla fine.
   *[other] { $pages } pagine richiedono { $sheets } fogli. { $blanks } pagine vuote vanno alla fine.
}
impose-gutter = Margine di rilegatura
impose-margin = Margine
impose-auto-rotate = Ruota le pagine per adattarle
impose-pages = Pagine
impose-scope-all = Tutte le pagine
impose-scope-selected = { $count ->
    [one] Pagina selezionata ({ $count })
   *[other] Pagine selezionate ({ $count })
}
impose-scope-range = Pagine…
impose-sheet-of = Foglio { $current } di { $total }
impose-prev-sheet = Foglio precedente
impose-next-sheet = Foglio successivo
impose-foot-nup = { $sheets ->
    [one] { $pages } pagine su { $sheets } foglio ({ $paper }, { $orient }). Annulla le rimette al loro posto.
   *[other] { $pages } pagine su { $sheets } fogli ({ $paper }, { $orient }). Annulla le rimette al loro posto.
}
impose-foot-booklet = { $sheets ->
    [one] { $pages } pagine su { $sheets } foglio, stampate su entrambi i lati. Capovolgi sul lato corto.
   *[other] { $pages } pagine su { $sheets } fogli, stampate su entrambi i lati. Capovolgi sul lato corto.
}
impose-btn-nup = Disponi pagine
impose-btn-booklet = Crea fascicolo
impose-err-number = Digita un numero, 0 o più.
impose-err-tight = I margini non lasciano spazio per le pagine. Riducili.
impose-done-nup = Disposte { $pages } pagine su { $sheets } fogli
impose-done-booklet = Creato un fascicolo su { $sheets } fogli
impose-failed = Impossibile disporre le pagine

# Page size dialog: Add margins mode.
size-mode-paper = Formato carta
size-mode-margins = Margini
margin-top = Alto
margin-bottom = Basso
margin-left = Sinistra
margin-right = Destra
margin-link = Uguale su tutti i lati
margin-content = Contenuto
margin-keep = Mantieni al suo posto
margin-centre = Centra nella pagina
margin-foot-same = { $count ->
    [one] { $count } pagina va da { $from } a { $to }.
   *[other] { $count } pagine vanno da { $from } a { $to }.
}
margin-foot-mixed = Aggiunge margini a { $count } pagine.
margin-btn = Aggiungi margini
margin-err-number = Digita un numero per ogni lato, 0 o più.
margin-err-too-large = Le pagine non possono superare 5.080 × 5.080 mm.
margin-err-zero = Digita un margine per almeno un lato.
margin-done = { $count ->
    [one] Aggiunti margini a { $count } pagina
   *[other] Aggiunti margini a { $count } pagine
}

# Reduce file size: Size breakdown & Fast web view.
size-heading = Cosa contiene questo file
size-readout = { $category }: { $size }, { $share }% del file
size-bar-now = Ora
size-bar-copy = Copia
size-col-category = Categoria
size-col-size = Dimensione
size-col-share = Quota
size-col-copy = Copia
size-cat-images = Immagini
size-cat-fonts = Font
size-cat-content = Flussi di contenuto
size-cat-metadata = Metadati e XMP
size-cat-attachments = Allegati
size-cat-annots = Annotazioni e moduli
size-cat-structure = Struttura
size-none = Nessuna
size-bytes-tip = { $bytes } byte
size-superseded = Include { $size } da { $updates } salvataggi precedenti, che ogni livello rimuove.
size-reading = Lettura del file…
size-failed = Impossibile leggere il contenuto di questo file.
reduce-linearize = Visualizzazione web rapida
reduce-linearize-help = La prima pagina appare prima che arrivi il resto del file.

# Remove watermarks dialog.
wm-title = Rimuovi filigrane
wm-select-all = Seleziona tutti
wm-selected-count = { $selected } di { $total }
wm-kind-annotation = Annotazione filigrana
wm-kind-marked = Filigrana contrassegnata
wm-kind-layer = Livello filigrana
wm-kind-stamp = Annotazione timbro
wm-kind-artwork = Grafica ripetuta
wm-places = { $count ->
    [one] { $count } posizione
   *[other] { $count } posizioni
}
wm-scanning = Ricerca filigrane · pagina { $current } di { $total }
wm-empty-title = Nessuna filigrana trovata
wm-empty-about = Cercato in tutte le { $pages } pagine annotazioni di filigrana e timbro, filigrane contrassegnate, livelli di filigrana e grafica tenue ripetuta.
wm-empty-add = Aggiungi filigrana…
wm-scan-failed = Impossibile cercare le filigrane
wm-foot = { $count ->
    [one] Rimuove { $count } filigrana da { $pages } pagine. Annulla la ripristina.
   *[other] Rimuove { $count } filigrane da { $pages } pagine. Annulla le ripristina.
}
wm-foot-none = Seleziona le filigrane da rimuovere.
wm-btn = { $count ->
    [one] Rimuovi { $count } filigrana
   *[other] Rimuovi { $count } filigrane
}
wm-done = { $count ->
    [one] Rimossa { $count } filigrana
   *[other] Rimosse { $count } filigrane
}
wm-failed = Impossibile rimuovere le filigrane

# Add header and footer (6-slot mode in Stamps dialog).
hf-title = Aggiungi intestazione e piè di pagina
hf-about = Parole in cima e in fondo a ogni pagina.
hf-position = Posizione
hf-words-at = Parole in { $slot }
hf-chip-date = Data
hf-chip-page = Pagina
hf-chip-pages = Pagine
hf-chip-title = Titolo
hf-chip-filename = Nome file
hf-chip-tip = Inserisce { $token }: { $example }
hf-font = Font
hf-font-sans = Sans
hf-font-serif = Serif
hf-font-mono = Mono
hf-font-other = Altro font…
hf-size = Dimensione
hf-date-style = Stile data
hf-from-edge = Dal bordo
hf-skip-first = Escludi la prima pagina
hf-err-unknown-macro = “{ $token }” non può essere compilato. Usa uno dei pulsanti qui sotto.
hf-err-empty = Digita del testo in almeno una posizione.
hf-foot = { $count ->
    [one] Su { $count } pagina.
   *[other] Su { $count } pagine.
}
hf-btn = Aggiungi intestazione e piè di pagina
hf-done = { $count ->
    [one] Aggiunta intestazione e piè di pagina a { $count } pagina
   *[other] Aggiunta intestazione e piè di pagina a { $count } pagine
}

# Properties -> Pages tab: Colour spaces & Annotation counts.
props-tab-pages = Pagine
props-colour-label = Colore
props-annots-label = Annotazioni
props-colour-heading = Colore in questo documento
props-colour-convert = Converti in scala di grigi…
props-colour-col-space = Spazio colore
props-colour-col-pages = Pagine
props-colour-col-used = Usato per
props-colour-output-intent = Intento di output
props-colour-none = Nessuno
props-colour-images = { $count ->
    [one] Immagini ({ $count })
   *[other] Immagini ({ $count })
}
props-colour-text-drawings = testo, disegni
props-annots-heading = Annotazioni in questo documento
props-annots-col-type = Tipo
props-annots-col-count = Conteggio
props-annots-empty = Nessuna annotazione

# Save as PDF/A dialog.
pdfa-title = Salva come PDF/A
pdfa-about = Una copia archiviabile di “{ $name }”.
pdfa-standard = Standard
pdfa-standard-value = PDF/A-2b
pdfa-fonts-ok = { $count ->
    [one] { $count } font è incorporato
   *[other] Tutti i { $count } font sono incorporati
}
pdfa-fonts-none = Nessun font da incorporare
pdfa-fonts-missing = { $count ->
    [one] “{ $font }” non è incorporato né presente su questo computer. Installalo e controlla di nuovo.
   *[other] { $count } font non sono incorporati né presenti su questo computer ({ $font }). Installali e controlla di nuovo.
}
pdfa-check-again = Controlla di nuovo
pdfa-colour = Aggiunge un intento di output sRGB
pdfa-colour-kept = Mantiene l’intento di output esistente
pdfa-transparency = La trasparenza viene mantenuta (consentita in PDF/A-2)
pdfa-scripts-remove = { $count ->
    [one] Viene rimosso 1 script
   *[other] Vengono rimossi { $count } script
}
pdfa-scripts-none = Nessuno script
pdfa-attachments-remove = { $count ->
    [one] Viene rimosso 1 allegato non PDF/A
   *[other] Vengono rimossi { $count } allegati non PDF/A
}
pdfa-attachments-none = Nessun allegato da rimuovere
pdfa-password = La copia non ha password
pdfa-metadata = XMP viene scritto
pdfa-signed-warn = Le firme digitali non resteranno valide nella copia archiviabile.
pdfa-btn = Salva copia PDF/A…
pdfa-saved = Salvata “{ $name }”
pdfa-failed = Impossibile salvare la copia PDF/A

# Convert to greyscale dialog.
grey-title = Converti in scala di grigi
grey-include-markup = Anche annotazioni e campi modulo
grey-summary = { $pages ->
    [one] Modifica { $images } immagini e { $spaces } spazi colore su { $pages } pagina. Il testo resta testo selezionabile.
   *[other] Modifica { $images } immagini e { $spaces } spazi colore su { $pages } pagine. Il testo resta testo selezionabile.
}
grey-btn = Converti in scala di grigi
grey-done = { $count ->
    [one] Convertita { $count } pagina in scala di grigi
   *[other] Convertite { $count } pagine in scala di grigi
}
grey-failed = Impossibile convertire in scala di grigi
grey-already = Queste pagine sono già in scala di grigi.
## Standards and accessibility inspector & guided repair (#417)

# File menu: open the standards and accessibility inspector dialog.
check-accessibility = Controlla standard e accessibilità…
# Command palette: open the standards dialog directly on the Repair pane.
repair-accessibility = Ripara l’accessibilità…
# Command palette keywords for check-accessibility.
check-accessibility-words = accessibilità, accessibilita, a11y, pdf/ua, pdf/a, wcag, etichettato, etichettata, etichette, tag, struttura, standard, conformità, conformita, verapdf, lettore di schermo, lettori di schermo, ispettore, controllo
# Command palette keywords for repair-accessibility.
repair-accessibility-words = testo alternativo, testo alt, descrizione immagine, correggi tag, etichetta pdf, etichetta documento, lingua, titolo, decorativo, decorativa, decorazione, artefatto, wcag, pdf/ua, pdf/a, a11y, verapdf, accessibilità, accessibilita, ripara accessibilità
# Dialog title for check-accessibility.
a11y-title = Controlla standard e accessibilità
# Segmented pane labels inside the dialog.
a11y-pane-findings = Risultati
a11y-pane-repair = Riparazione
# Section headers inside Findings.
a11y-sec-claims = Dichiarazioni
a11y-sec-doc = Documento e metadati
a11y-sec-fonts = Font e testo
a11y-sec-structure = Struttura
a11y-sec-person = Da rivedere a mano
# Section summary: how many checks failed in this section.
a11y-sec-fails = { $fail } su { $total } non superati
a11y-sec-all-pass = Tutti i { $total } controlli superati
# Head strip states.
a11y-checking-pages = Controllo di { $pages } pagine in corso…
a11y-head-fails = { $fail ->
    [one] 1 controllo non superato · { $review } da rivedere a mano
   *[other] { $fail } controlli non superati · { $review } da rivedere a mano
}
a11y-head-claim-fails = { $fail ->
    [one] Dichiara { $claim }, ma 1 controllo non è superato
   *[other] Dichiara { $claim }, ma { $fail } controlli non sono superati
}
a11y-head-all-pass = Supera tutti i { $pass } controlli · { $review } da rivedere a mano
a11y-head-repaired = Corretti { $fixed } controlli su { $before } non superati. { $remaining } ancora non superati.
a11y-head-repaired-all = Corretti tutti i { $fixed } controlli non superati.
a11y-head-undone = Riparazione annullata.
# Claims section text.
a11y-claims-note = Ciò che il file dichiara di rispettare. Una dichiarazione non è una prova: i controlli qui sotto verificano quello che si può verificare qui.
a11y-not-claimed = Non dichiarato
a11y-claimed = { $standard } dichiarato
a11y-checking = Controllo in corso…
a11y-fixed-now = Corretto ora
a11y-needs-person = Da rivedere
a11y-go-to-page = Vai alla pagina { $page }
a11y-show-all = Mostra tutti i { $count }
a11y-back-to-check = Torna al controllo
a11y-jump-pill = Pagina { $page }, { $item }
# Repair pane head strip & automatic fixes.
a11y-repair-head = { $auto ->
    [one] Corregge 1 controllo non superato. { $guided } richiedono il tuo intervento.
   *[other] Corregge { $auto } controlli non superati. { $guided } richiedono il tuo intervento.
}
a11y-repair-signed-warn = Riparare il documento firmato lo modifica: le firme indicheranno che è stato modificato.
a11y-auto = Correggi struttura e metadati
a11y-auto-note = Non cambia l’aspetto delle pagine e non scrive mai testo alternativo.
a11y-what-changes = Cosa cambia ({ $count })
a11y-chg-mark-tagged = Contrassegna il documento come etichettato
a11y-chg-display-title = Mostra il titolo invece del nome del file
a11y-chg-tabs = { $count ->
    [one] Imposta l’ordine di tabulazione in base alla struttura su 1 pagina
   *[other] Imposta l’ordine di tabulazione in base alla struttura su { $count } pagine
}
a11y-chg-xmp = Copia titolo e lingua nei metadati XMP
a11y-chg-build-tree = Crea l’albero della struttura dal layout della pagina
a11y-chg-repair-tree = Ripara l’albero padre della struttura
a11y-chg-tag-text = { $count ->
    [one] Etichetta 1 sequenza di testo non etichettata nell’ordine di lettura
   *[other] Etichetta { $count } sequenze di testo non etichettate nell’ordine di lettura
}
a11y-chg-artifacts = { $count ->
    [one] Contrassegna 1 elemento grafico non etichettato come decorazione
   *[other] Contrassegna { $count } elementi grafici non etichettati come decorazione
}
a11y-chg-link-annots = Collega { $links } link e { $forms } campi modulo alla struttura
a11y-chg-headings = { $count ->
    [one] Rinumera 1 livello di titolo saltato
   *[other] Rinumera { $count } livelli di titolo saltati
}
# Guided fixes: title, language, figures.
a11y-guided-title = Titolo del documento
a11y-use-heading = Usa “{ $text }”
a11y-title-empty-err = Digita un titolo oppure lascia vuoto il campo.
a11y-guided-lang = Lingua del documento
a11y-lang-placeholder = es. en-US
a11y-lang-invalid = “{ $tag }” non è un tag di lingua. I tag usano i trattini, come en-US.
a11y-lang-unknown = Non è un tag di lingua comune. Verrà scritto così come digitato.
a11y-figures-heading = Figure senza testo alternativo ({ $count })
a11y-figure-label = Pagina { $page } · figura { $index }
a11y-figure-placeholder = Descrivi cosa mostra questa figura
a11y-decorative = Decorativa
a11y-decorative-note = I lettori di schermo la ignoreranno.
a11y-alt-weak = Scrivi cosa mostra la figura, non che è un’immagine.
# Repair pane actions & empty/error states.
a11y-apply = { $count ->
    [one] Applica 1 correzione
   *[other] Applica { $count } correzioni
}
a11y-apply-step = Seleziona una correzione o descrivi una figura per applicare le modifiche.
a11y-repaired = { $count ->
    [one] Accessibilità riparata: 1 controllo corretto
   *[other] Accessibilità riparata: { $count } controlli corretti
}
a11y-repair-failed = Impossibile riparare l’accessibilità
a11y-nothing-title = Nulla da riparare
a11y-nothing-about = Tutti i controlli correggibili qui sono superati.
a11y-show-findings = Mostra i risultati
a11y-perms-blocked = I permessi di questo file non consentono modifiche.
a11y-check-failed-title = Impossibile controllare questo file
a11y-check-failed-about = Non è stato possibile leggerne la struttura.
a11y-check-again = Controlla di nuovo
# Properties -> Info: Standards summary row.
props-standards = Standard
props-standards-check = Controlla…
props-standards-summary-fails = { $fail ->
    [one] { $claim } · { $tagged } · 1 controllo non superato
   *[other] { $claim } · { $tagged } · { $fail } controlli non superati
}
props-standards-summary-pass = { $claim } · { $tagged } · supera { $pass } controlli
props-standards-none-claimed = Nessuno dichiarato
props-standards-tagged = etichettato
props-standards-not-tagged = non etichettato
a11y-title-placeholder = Aggiungi un titolo al documento

switch-vertical-tabs = Passa alle schede verticali
switch-horizontal-tabs = Passa alle schede orizzontali
collapse-tab-rail = Comprimi barra delle schede verticale
expand-tab-rail = Espandi barra delle schede verticale
tabs-on-top = Schede in alto
tabs-on-side = Schede di lato
tab-position = Posizione schede
new-tab-group = Nuovo gruppo di schede
add-new-tab-group = Aggiungi a nuovo gruppo
add-to-group = Aggiungi al gruppo
remove-from-group = Rimuovi dal gruppo
collapse-tab-group = Comprimi gruppo
expand-tab-group = Espandi gruppo
rename-tab-group = Rinomina gruppo…
change-group-color = Cambia colore
ungroup-tabs = Dividi gruppo
close-tab-group = Chiudi gruppo
open-in-group = Apri nel gruppo
# Desktop: the + on a tab group's chip, a new tab (the start screen) in that group.
new-tab-in-group = Nuova scheda nel gruppo
tab-group-name = Nome gruppo
resize-tab-rail = Ridimensiona barra delle schede verticale
group-teal = Turchese
group-blue = Blu
group-purple = Viola
group-pink = Rosa
group-red = Rosso
group-orange = Arancione
group-yellow = Giallo
group-green = Verde
plugins-title = Plugin
plugins-about = I plugin vengono eseguiti localmente. L’attivazione di un plugin concede le autorizzazioni elencate di seguito.
plugins-import = Importa plugin…
plugins-invalid = Non è stato possibile importare questo plugin. Controlla formato, dimensione e identificatore.
plugins-fault = Questo plugin si è fermato. Controlla le sue autorizzazioni prima di riprovare.
plugins-disabled = Disattivato
plugins-enabled = Attivato
plugins-running = In esecuzione
plugins-reload = Ricarica plugin
plugins-remove = Rimuovi plugin
plugins-run = Esegui comando
plugins-read = Leggi i dettagli del documento e la selezione
plugins-edit = Proponi modifiche da confermare
plugins-ui = Mostra controlli
plugins-shader = Visualizza una superficie d’inchiostro
plugins-gpu = Usa grafica fuori schermo
plugins-storage = Mantieni le impostazioni locali
plugins-preview = Disegna un’anteprima
plugins-busy = L’anteprima è ancora in fase di rendering. Riprova tra un momento.
plugins-style = Stile firma
plugins-standard = Standard
plugins-output = Genera testo da copiare o salvare
plugins-save-text = Salva testo…
plugins-save-failed = Impossibile salvare questo testo. Scegli un altro file e riprova.
plugins-import-hint = Scegli un singolo pacchetto TOML oppure seleziona insieme plugin.toml, main.js e un shade.wgsl facoltativo.
plugins-result = Risultato del plugin
plugins-truncated = È inclusa solo la prima parte della selezione.
plugins-apply = Applica modifiche
plugins-ocr = Riconosci testo
plugins-image = Salva immagine…
plugins-go = Vai alla pagina
plugins-cancel = Annulla
plugins-stale = La pagina è cambiata. Esegui di nuovo il plugin.
plugins-failed = Impossibile applicare le modifiche. Controlla la pagina e riprova.
plugins-replay = Ripeti
plugins-hand = Scrittura a mano
plugins-material = Inchiostro
plugins-color = Colore
plugins-annotations-read = Leggi le annotazioni
plugins-outline-read = Leggi l’indice
plugins-page-text = Leggi il testo della pagina
plugins-links-resolve = Risolvi i collegamenti
plugins-page-preview = Leggi un’anteprima della pagina
plugins-export-text = Genera testo da copiare o salvare
plugins-export-image = Esporta un’immagine
plugins-metadata-propose = Proponi modifiche ai metadati da confermare
plugins-ocr-request = Richiedi il riconoscimento del testo
plugins-page-shader = Ombreggia una pagina
plugins-pdf-query = Interroga i dettagli della pagina PDF
plugins-page-overlay = Disegna sovrapposizioni sulla pagina
plugins-vector-recipe = Proponi grafica vettoriale da confermare
plugins-table-compute = Calcola tabelle dal contenuto della pagina
plugins-image-failed = Impossibile salvare l’immagine. Scegli un altro file e riprova.
plugins-ocr-failed = Impossibile riconoscere il testo in questa pagina. Riprova.
sign-material = Tipo di inchiostro
sign-plain = Semplice
sign-blood = Sangue liquido
sign-watercolor = Acquerello
sign-fountain = Stilografica
sign-ballpoint = Penna a sfera
sign-handwriting = Scrittura
sign-slash = Slash
sign-cursive = Esecutivo
sign-print = Corsivo
sign-loose = Libero
sign-vintage = Retrò
sign-replay = Ripeti
sign-ink-error = Impossibile generare l'effetto inchiostro. Scegli “Standard” al suo posto.

cert-command = Firma con un certificato…
cert-title = Firma con un certificato
cert-about = Firma una copia di “{ $name }”. L’originale resta invariato.
cert-source = Origine del certificato
cert-file = File PKCS#12
cert-card = Carta o token
cert-private = Sblocca i certificati privati
cert-token-hint = Scegli un token per sbloccare i suoi certificati. Potresti dover inserire di nuovo il PIN al momento della firma.
cert-pin-needed = Inserisci il PIN del token.
cert-bad-url = Inserisci un URL HTTP o HTTPS senza nome utente né password.
cert-open-failed = Impossibile aprire il certificato di firma. Verifica il file e la password.
cert-module = Scegli una libreria PKCS#11 attendibile del fornitore della carta o del token. Verrà eseguita su questo computer.
cert-pick = Certificato
cert-issuer = Emesso da { $issuer } · Scade il { $date }
cert-pin = PIN del token
cert-field = Campo firma
cert-new = Crea un nuovo campo
cert-root = Scegli una radice attendibile per la marca temporale…
cert-save = Firma e salva…
cert-filename = { $name } firmato.pdf
cert-failure = Impossibile firmare la copia. { $error }
cert-reason = Motivo (facoltativo)
cert-location = Luogo (facoltativo)
cert-details = Mostra i dati del firmatario sulla pagina
cert-artwork = Immagine della firma
cert-no-art = Nessuna
cert-add-time = Aggiungi una marca temporale attendibile
cert-server = Server di marcatura temporale
cert-custom = Server personalizzato…
cert-url = URL del server di marcatura temporale
cert-no-eligible = Nessun certificato di firma idoneo trovato. Scegli un certificato valido che consenta di firmare documenti.
cert-store-empty = Nessun certificato di firma trovato
cert-keychain-hint = Crea o importa un certificato di firma in Accesso Portachiavi, poi riprova.
cert-windows-hint = Importa un certificato di firma con la relativa chiave privata nell’archivio Personale, poi riprova.
cert-open-keychain = Apri Accesso Portachiavi
cert-open-windows = Apri Gestione certificati
cert-check-again = Controlla di nuovo
cert-store-failed = Impossibile aprire la gestione dei certificati. Prova ad aprirla manualmente.
cert-changed = Il documento è stato modificato. Riapri la finestra di firma per controllarlo.
cert-encrypted = Un PDF protetto da password non può essere firmato. Rimuovi la password, poi firma una copia.
cert-about-field = Firma il campo “{ $field }” in una copia di “{ $name }”.
cert-time-privacy = Il server riceve un’impronta della firma e, per una marca temporale di archiviazione, anche del documento. Il PDF resta sul dispositivo.

signatures-title = Firme
signature-details = Dettagli della firma
signature-view-cert = Mostra certificato
signature-view-version = Mostra versione firmata
signature-version = Versione firmata
signature-checking = Verifica delle firme in corso…
signature-empty = Questo documento non contiene firme.
signature-read-failed = Impossibile verificare le firme. Riapri il PDF salvato e riprova.
signature-changed = Il documento contiene modifiche non salvate. Riapri una copia salvata per verificarne le firme.
signature-preview-failed = Impossibile mostrare la versione firmata.
signature-intact = Il contenuto firmato è integro
signature-tampered = Il contenuto firmato è stato modificato
signature-invalid = Verifica della firma non riuscita
signature-unsupported = Firma non supportata
signature-later = Sono presenti revisioni successive
signature-latest = Nessuna revisione successiva
signature-coverage-unknown = Non è noto quali revisioni siano coperte dalla firma
signature-signer = Firmatario
signature-pdf-time = Ora indicata nel PDF
signature-cms-time = Ora dichiarata dal firmatario
signature-time = Ora della firma
signature-timestamp = Marca temporale
signature-provider = Fornitore della marca temporale
signature-verified-time = Ora verificata
signature-absent = Nessuna marca temporale
signature-verified = Verificata
signature-failed = Verifica non riuscita
signature-unknown = Sconosciuto
signature-unchecked = Verifica non eseguita
signature-not-supported = Non supportato
signature-valid-at-timestamp = Valido all’ora della marca temporale
signature-valid-at-signing = Valido all’ora dichiarata
signature-valid-now = Attualmente valido
signature-permitted = Consente di firmare documenti
signature-trust = Attendibilità del firmatario
signature-trusted = Attendibile
signature-untrusted = Non attendibile
signature-root = Scegli un certificato radice attendibile…
signature-root-hint = Scegli un certificato radice attendibile in formato PEM solo per questa verifica. Le impostazioni di attendibilità del sistema resteranno invariate.
signature-root-failed = Impossibile leggere il certificato radice. Scegli un certificato in formato PEM.
signature-revocation = Revoca
signature-issuer = Emittente
signature-serial = Numero di serie
signature-start = Valido dal
signature-end = Scade il
signature-fingerprint = Impronta SHA-256
signature-embedded = Certificati incorporati
signature-yes = Sì
signature-no = No
signature-reason = Motivo
signature-location = Luogo
signature-contact = Contatto

sig-panel-view = Visualizza firme
sig-panel-compare = Confronta versioni
sig-panel-current = Versione attuale
sig-panel-missing = Pagina assente in questa versione
sig-panel-bytes = Intervalli di byte
sig-panel-changes = Modifiche consentite
sig-panel-none = Nessuna
sig-panel-forms = Compilare moduli e firmare
sig-panel-notes = Compilare moduli, firmare e annotare
sig-panel-system = Verificato con una radice di sistema.
sig-panel-explicit = Verificato con la radice selezionata.
sig-panel-usage = Il certificato non permette di firmare documenti.
sig-panel-expired = Un certificato della catena è scaduto.
sig-panel-future = Un certificato della catena non è ancora valido.
sig-panel-self = Il certificato è autofirmato.
sig-panel-roots = Nessuna radice di sistema disponibile.
sig-panel-invalid = Impossibile verificare la catena di certificati.
sig-panel-root = Il certificato radice non è attendibile.
sig-panel-intermediate = Manca un certificato intermedio.
sig-panel-issuer = L’emittente è sconosciuto.

web-sign-verify = Verifica le firme
web-sign-save = Firma e scarica…
web-sign-key = Scegli la chiave privata…
web-sign-pem = Se il file PEM non contiene la chiave privata, scegli un file separato per la chiave.
web-sign-invisible = Firma senza segni visibili
web-sign-local = La firma avviene in questo browser. Il PDF e la chiave privata restano su questo dispositivo.

cert-sign-new-local = Locale
cert-sign-new-signer = Firmatario locale
cert-sign-new-local-hint = Crea un certificato di prova autofirmato solo per questa copia. Gli altri non lo considereranno automaticamente attendibile.
cert-sign-new-local-cert = Certificato locale autofirmato
cert-sign-new-generate = Crea certificato
cert-sign-new-formats = Scegli un file PKCS#12, PEM o DER. Per PEM o DER puoi scegliere una chiave privata separata.
cert-sign-new-key = Scegli una chiave privata separata…
cert-sign-new-kind = Tipo di firma
cert-sign-new-approve = Approva il documento
cert-sign-new-lock = Certifica: nessuna modifica (P1)
cert-sign-new-forms = Certifica: consenti moduli e firme (P2)
cert-sign-new-notes = Certifica: consenti moduli, firme e commenti (P3)
cert-sign-new-crls = Aggiungi elenchi di revoca…
cert-sign-new-lt = Per la convalida a lungo termine, aggiungi elenchi DER aggiornati per le catene del firmatario e dell’autorità di marcatura temporale.
cert-sign-new-archive = Aggiungi una marca temporale di archivio
cert-sign-new-name-limit = Inserisci un nome di massimo 45 caratteri.
cert-sign-new-crl-limit = Scegli fino a 64 elenchi di revoca per un totale massimo di 32 MiB.

sig-panel-trailing = Dati non verificati dopo la versione firmata
sig-panel-forbidden = Le modifiche successive non sono consentite
sig-panel-permitted = Le modifiche successive sono consentite
sig-panel-unclear = Impossibile confermare se le modifiche successive sono consentite
sig-panel-good = Non revocato
sig-panel-revoked = Revocato
sig-panel-ltv = Convalida a lungo termine
sig-panel-root-hint = Scegli una radice PEM o DER attendibile solo per questa verifica. Le impostazioni di sistema non cambieranno.

web-sign-format = File PEM o DER

sig-diff-revisions = Revisioni successive
sig-diff-fields = Campi modificati
sig-diff-locked = Campi bloccati modificati
sig-diff-content = Contenuto della pagina
sig-diff-evidence = Dati di convalida
sig-diff-other = Altre modifiche

synctex-section = SyncTeX
synctex-enabled = Integrazione SyncTeX
synctex-enabled-about = Consenti agli editor LaTeX di saltare alle righe in questo PDF e tornare al sorgente.
synctex-editor = Editor TeX
synctex-editor-about = Apre la riga di sorgente dietro un punto della pagina.
synctex-editor-args = Argomenti dell’editor
synctex-editor-args-about = %file, %line e %column indicano la sorgente; %file deve essere un argomento a sé.
synctex-jump-to-source = Vai al sorgente TeX
synctex-no-editor = Impossibile aprire la sorgente: non è stato scelto alcun editor TeX.
synctex-editor-failed = Impossibile aprire la sorgente nell’editor TeX.
synctex-no-match = Nessun sorgente TeX corrisponde a quel punto della pagina.
synctex-editor-choose = Scegli…
synctex-editor-other = Altro…
synctex-editor-program = Programma dell’editor
synctex-editor-program-about = Il suo nome o il percorso.
synctex-choose-editor = Scegli editor
synctex-confirm-title = Aprire { $name } nell’editor TeX?
synctex-confirm-body = { $name } è fuori dalla cartella di questo documento.
synctex-confirm-open = Apri nell’editor
