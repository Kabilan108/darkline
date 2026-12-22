# Deutsch: the interface translated from en.ftl (crates/i18n).

language-name = Deutsch
open = Öffnen …
open-recent = Zuletzt geöffnet
close-tab = Tab schließen
cancel = Abbrechen
close = Schließen
copy-as-markdown = Als Markdown kopieren
copy = Kopieren
select-all = Alles auswählen
fit-width = An Breite anpassen
fit-page = An Seite anpassen
zoom-percent = { $percent } %
reveal-finder = Im Finder zeigen
reveal-explorer = Im Explorer zeigen
reveal-folder = Im Ordner zeigen
done = Fertig
open-a-pdf = PDF öffnen
tab-opening = Wird geöffnet
tab-failed = Öffnen fehlgeschlagen
tab-edited = Bearbeitet
tab-attention = Aufmerksamkeit nötig
tabs = Tabs
main-menu = Hauptmenü
close-other-tabs = Andere Tabs schließen
close-tabs-right = Tabs rechts schließen
duplicate-tab = Tab duplizieren
mute-tab = Tab stummschalten
unmute-tab = Tab-Stummschaltung aufheben
sidebar = Seitenleiste
goto-of = von { $count }
go-to-page-help = Gehe zu Seite
zoom-out-help = Verkleinern
zoom = Zoom
zoom-in-help = Vergrößern
find = Suchen
find-invalid = Ungültiges Muster
find-no-matches = Keine Treffer
find-hit-page = Seite { $page }
previous-match = Vorheriger Treffer
next-match = Nächster Treffer
replace-with = Ersetzen durch
replace-match = Ersetzen
replace-all = Alle ersetzen
replace-done = Ersetzt: { $count }
replace-refused = Nicht ersetzt: { $count }
replace-failed = Ersetzen fehlgeschlagen
replace-toggle = Ersetzen
replace-menu = Ersetzen …
replace-skipped-layout = { $count ->
    [one] { $count } Treffer ließ sich nicht ersetzen, ohne das Layout seiner Zeile zu ändern
   *[other] { $count } Treffer ließen sich nicht ersetzen, ohne das Layout ihrer Zeilen zu ändern
}
replace-skipped-lines = { $count ->
    [one] { $count } Treffer reicht über zwei Zeilen
   *[other] { $count } Treffer reichen über zwei Zeilen
}
replace-skipped-styles = { $count ->
    [one] { $count } Treffer mischt Textstile
   *[other] { $count } Treffer mischen Textstile
}
replace-skipped-text = { $count ->
    [one] { $count } Treffer steht in Text, der sich noch nicht bearbeiten lässt
   *[other] { $count } Treffer stehen in Text, der sich noch nicht bearbeiten lässt
}
replace-skipped-other = { $count ->
    [one] { $count } Treffer ließ sich nicht sauber ersetzen
   *[other] { $count } Treffer ließen sich nicht sauber ersetzen
}
replace-pages = { $count ->
    [one] Seite { $pages }
   *[other] Seiten { $pages }
}
outline = Gliederung
add-bookmark = Lesezeichen hinzufügen
generate-outline = Gliederung erstellen
filter = Filtern
filter-outline-label = Gliederung filtern
outline-no-matches = Keine passenden Einträge.
outline-looking = Suche nach Überschriften …
outline-empty = Keine Lesezeichen. Für die angezeigte Seite eines hinzufügen ({ $keys }) oder eine Gliederung aus den Überschriften erstellen.
collapse = Einklappen
expand = Ausklappen
outline-row-matches = Treffer
recent = Zuletzt verwendet
start-drop-hint = Dateien hier ablegen oder { $keys } drücken
start-scan = Scannen …
start-new-blank = Leeres Dokument
start-try-sample = Beispiel ausprobieren
start-drop-pdfs = PDFs hier ablegen
start-open-another = Weitere öffnen
start-or-press = oder { $keys } drücken
start-more-recent = { $count ->
    [one] { $count } weitere unter „Zuletzt geöffnet“
   *[other] { $count } weitere unter „Zuletzt geöffnet“
}
start-recent-detail = { $folder } · { $pages } S.
start-recent-pages = { $count ->
    [one] { $count } Seite
   *[other] { $count } Seiten
}
cant-open = { $name } kann nicht geöffnet werden
open-missing = Die Datei ist nicht mehr da. Sie wurde vielleicht verschoben, umbenannt oder gelöscht.
open-denied = Du hast keine Berechtigung, diese Datei zu lesen.
open-folder = Das ist ein Ordner, kein PDF.
open-empty = Die Datei ist leer.
open-not-pdf = Diese Datei ist kein PDF.
open-damaged = Die Datei ist beschädigt und lässt sich nicht reparieren.
open-truncated = Die Datei ist unvollständig: Im vorhandenen Teil ist keine ihrer Seiten enthalten.
open-unreadable = Die Datei konnte nicht gelesen werden.
open-details = Details
open-hide-details = Details ausblenden
open-in-split-view = In Split View öffnen
choose-a-document = Dokument auswählen
this-document = Dieses Dokument
swap-sides = Bereiche tauschen
stack-top-and-bottom = Übereinander anordnen
side-by-side = Nebeneinander anordnen
separate-views = Getrennte Ansichten
close-left-pane = Linken Bereich schließen
close-right-pane = Rechten Bereich schließen
close-top-pane = Oberen Bereich schließen
close-bottom-pane = Unteren Bereich schließen
split-right-ahead = { $count ->
    [one] Rechts ist { $count } Seite voraus
   *[other] Rechts ist { $count } Seiten voraus
}
split-left-ahead = { $count ->
    [one] Links ist { $count } Seite voraus
   *[other] Links ist { $count } Seiten voraus
}
split-bottom-ahead = { $count ->
    [one] Unten ist { $count } Seite voraus
   *[other] Unten ist { $count } Seiten voraus
}
split-top-ahead = { $count ->
    [one] Oben ist { $count } Seite voraus
   *[other] Oben ist { $count } Seiten voraus
}
split-pane-of = { $n } von 2
split-other-pane = Anderen Bereich anzeigen
compare-with = Vergleichen mit …
compare = Vergleichen
compare-with-current-tab = Mit aktuellem Tab vergleichen
stop-comparing = Vergleich beenden
next-change = Nächste Änderung
previous-change = Vorherige Änderung
change-n-of = { $n } von { $count }
changes-count = { $count ->
    [one] { $count } Änderung
   *[other] { $count } Änderungen
}
no-differences = Keine Unterschiede
comparing = Wird verglichen …
comparing-percent = Wird verglichen … { $percent } %
little-in-common = Diese Dokumente haben wenig gemeinsam
changes = Änderungen
changes-kinds = Hinzugefügt: { $added } · Gelöscht: { $deleted } · Geändert: { $changed } · Verschoben: { $moved }
old-side = Alt
new-side = Neu
synced-by-content = Nach Inhalt synchronisiert
only-in-new = Nur in Neu
not-in-new = Nicht in Neu
page-moved = Verschoben
page-changed = Seite geändert
page-only-in-new = Seite nur in Neu
page-not-in-new = Seite nicht in Neu
drawing-changed = Zeichnung geändert
field-changed = { $name }: „{ $old }“ → „{ $new }“
comment-changed = { $name } geändert
words-replaced = „{ $old }“ → „{ $new }“
words-moved = „{ $text }“ verschoben
words-added = { $count ->
    [one] { $count } Wort hinzugefügt
   *[other] { $count } Wörter hinzugefügt
}
words-added-text = „{ $text }“ hinzugefügt
words-deleted = { $count ->
    [one] { $count } Wort gelöscht
   *[other] { $count } Wörter gelöscht
}
words-deleted-text = „{ $text }“ gelöscht
change-map-page = Seite { $page } · { $count ->
    [one] { $count } Änderung
   *[other] { $count } Änderungen
}
settings = Einstellungen
troubleshooting = Fehlerbehebung
debug-logs = Debug-Protokolle
debug-logs-about = Mehr Details im Protokoll, um Probleme zu finden
log-file = Protokolldatei
log-not-written = Nicht geschrieben: Es gibt keinen Protokollordner
menu-file = Datei
menu-edit = Bearbeiten
menu-view = Darstellung
menu-bookmarks = Lesezeichen
menu-window = Fenster
save = Speichern
save-as = Speichern unter …
save-repaired-copy = Reparierte Kopie speichern …
reduce-file-size = Dateigröße reduzieren …
encrypt = Verschlüsseln …
properties = Eigenschaften …
save-as-pdf = Als PDF speichern …
print = Drucken …
export = Exportieren
export-text = Text …
export-markdown = Markdown …
export-word = Word …
export-excel = Excel …
export-as-text = Als Text exportieren
export-as-markdown = Als Markdown exportieren
export-as-word = Als Word exportieren
export-as-excel = Als Excel exportieren
export-pages = Seiten
export-pages-all = Alle
export-pages-current = Aktuelle Seite
export-pages-range = Bereich
export-range = Seiten zum Exportieren
export-range-example = 1-5, 8
export-range-invalid = { $count ->
    [one] Seiten wie 1-5, 8 eingeben (das Dokument hat eine Seite).
   *[other] Seiten wie 1-5, 8 eingeben (das Dokument hat { $count } Seiten).
}
export-images = Bilder in einem Ordner daneben speichern
export-page-marks = Seitenanfänge kennzeichnen
export-front-matter = Die Angaben zum Dokument oben hinzufügen
export-layout = Layout
export-layout-paragraphs = Absätze
export-layout-lines = Zeilen wie auf der Seite
export-layout-keep = Layout beibehalten
export-form-feeds = Seiten durch Seitenvorschubzeichen trennen
export-sheets = Tabellenblätter
export-sheets-table = Pro Tabelle
export-sheets-page = Pro Seite
export-sheets-document = Ein Blatt
export-ocr = Text in gescannten Seiten erkennen
export-button = Exportieren …
export-working = Wird exportiert …
export-failed = Export fehlgeschlagen: { $error }
settings-menu = Einstellungen …
undo = Widerrufen
redo = Wiederholen
rotate-left = Nach links drehen
rotate-right = Nach rechts drehen
duplicate-pages = Seiten duplizieren
delete-pages = Seiten löschen
insert-blank-page = Leere Seite einfügen
insert-from-file = Aus Datei einfügen …
extract-pages = Seiten extrahieren …
crop = Zuschneiden …
page-size = Seitengröße …
sign = Signieren …
stamp = Wasserzeichen …
number-pages = Seiten nummerieren …
add-image = Bild hinzufügen …
find-menu = Suchen …
find-next = Weitersuchen
find-previous = Vorheriges suchen
zoom-in = Vergrößern
zoom-out = Verkleinern
automatic-layout = Automatisches Layout
single-page = Einzelne Seite
two-pages = Zwei Seiten
page-grid = Seitenraster
cover-page-alone = Deckblatt allein
right-to-left = Rechts nach links
go-to-page = Gehe zu Seite …
back = Zurück
forward = Vorwärts
toggle-sidebar = Seitenleiste ein-/ausblenden
pages = Seiten
customize-toolbar = Werkzeugleiste anpassen …
split-view = Split View
toggle-split-view = Split View ein-/ausblenden
close-pane = Bereich schließen
sync-scrolling = Scrollen synchronisieren
match-pages = Seiten angleichen
rename-bookmark = Lesezeichen umbenennen
delete-bookmark = Lesezeichen löschen
delete-bookmarks = { $count } Lesezeichen löschen
set-bookmark-to-current-view = Lesezeichen auf aktuelle Ansicht setzen
indent-bookmark = Lesezeichen einrücken
outdent-bookmark = Lesezeichen ausrücken
expand-all = Alles ausklappen
collapse-all = Alles einklappen
filter-outline = Gliederung filtern
generate-outline-from-contents = Gliederung aus Inhaltsverzeichnis erstellen
generate-outline-from-headings = Gliederung aus Überschriften erstellen
use-generated-outline = Generierte Gliederung verwenden
discard-generated-outline = Generierte Gliederung verwerfen
show-next-tab = Nächsten Tab anzeigen
show-previous-tab = Vorherigen Tab anzeigen
exit = Beenden
quit = Beenden
tools-add = { $name } hinzufügen
reset-to-default = Auf Standard zurücksetzen
page-layout = Seitenlayout
pages-per-row = Seiten pro Zeile
pages-per-row-auto = Automatisch
colour = Farbe
colour-yellow = Gelb
colour-green = Grün
colour-blue = Blau
colour-purple = Violett
colour-red = Rot
colour-black = Schwarz
colour-white = Weiß
markup-highlight = Hervorheben
markup-underline = Unterstreichen
markup-strike-through = Durchstreichen
markup-note = Notiz
markup-rectangle = Rechteck
markup-ellipse = Ellipse
markup-fill = Füllung
markup-fill-none = Keine
markup-arrow = Pfeil
markup-line = Linie
markup-line-width = Linienstärke
markup-redact = Schwärzen
markup-edit-text = Text bearbeiten
markup-text-size = Größe
markup-text-font = Schrift
markup-text-box = Textfeld
markup-move-left = Nach links verschieben
markup-move-right = Nach rechts verschieben
markup-move-up = Nach oben verschieben
markup-move-down = Nach unten verschieben
markup-delete-note = Notiz löschen
page-n = Seite { $n }
page-failed = Seite konnte nicht dargestellt werden
page-incomplete = Die Seite konnte nicht vollständig gezeichnet werden. Versuche es mit einer niedrigeren Auflösung.
pages-duplicate = Duplizieren
pages-delete = Löschen
pages-extract = Extrahieren …
pages-field = Seiten
scope-this-page = Diese Seite
scope-all = Alle
scope-odd = Ungerade
scope-even = Gerade
scope-range = Bereich
crop-apply-to = Anwenden auf
crop-misses-pages = Der Rahmen liegt außerhalb dieser Seiten
crop-needs-box = Zuerst einen Rahmen auf der Seite aufziehen
crop-note = Blendet aus, was außerhalb des Rahmens liegt. Schwärzen entfernt Inhalte.
crop-fit-to-content = An Inhalt anpassen
crop-reset = Zurücksetzen
crop-button = Zuschneiden
crop-button-help = Eingabe. Blendet aus, was außerhalb des Rahmens liegt; Schwärzen entfernt Inhalte
page-size-title = Seitengröße
page-size-about = Legt Seiten auf anderes Papier. Beim Skalieren bleibt alles erhalten; in Originalgröße wird ausgeblendet, was über den neuen Rand hinausragt.
page-size-size = Größe
paper-letter = US Letter
paper-legal = US Legal
paper-custom = Benutzerdefiniert
page-size-width = Breite
page-size-height = Höhe
page-size-unit = Einheit
page-size-content = Inhalt
page-size-scale-to-fit = Skalieren
page-size-keep-centred = Größe halten, zentriert
page-size-note = { $count ->
    [one] Auf { $count } Seite. Jede Seite behält ihre Ausrichtung.
   *[other] Auf { $count } Seiten. Jede Seite behält ihre Ausrichtung.
}
page-size-invalid = Breite und Höhe müssen zwischen ¼ Zoll und 200 Zoll liegen
page-size-change = Größe ändern
save-changes = Änderungen an „{ $name }“ speichern?
save-changes-about = Ohne Speichern gehen die Änderungen verloren.
dont-save = Nicht speichern
file-changed = Eine andere App hat „{ $name }“ geändert
file-changed-about = Die nicht gespeicherten Änderungen sind noch vorhanden. Eine Kopie speichern, um beide Versionen zu behalten, oder trotzdem speichern, um die Version der anderen App zu überschreiben.
save-copy = Kopie speichern …
save-anyway = Trotzdem speichern
discard-changes = Änderungen verwerfen
file-missing = „{ $name }“ wurde verschoben oder gelöscht. Die nicht gespeicherten Änderungen sind noch vorhanden: zum Behalten eine Kopie speichern.
journal-failed = Der Gerätespeicher ist voll, daher können nicht gespeicherte Änderungen nicht geschützt werden. Speicherplatz freigeben.
password-changes-body = „{ $name }“ wurde verschoben oder gelöscht, die nicht gespeicherten Änderungen bleiben aber erhalten. Zum Wiederherstellen das Passwort eingeben.
save-as-title = Speichern unter
save-repaired-copy-title = Reparierte Kopie speichern
repaired-copy-name = { $name } (repariert).pdf
repaired-notice = Diese Datei war beschädigt. { $app } hat sie für die Anzeige repariert; die Datei auf dem Datenträger ist unverändert.
insert-dialog-title = Seiten einfügen aus:
extract-dialog-title = Seiten extrahieren nach:
extract-file-name = { $name } (Seiten).pdf
add-image-title = Bild hinzufügen
images-filter = Bilder
untitled = Unbenannt
untitled-n = Unbenannt { $n }
cant-edit = „{ $name }“ kann nicht bearbeitet werden: { $error }
cant-show-edit = Die Bearbeitung kann nicht angezeigt werden: { $error }
needs-a-page = Ein Dokument braucht mindestens eine Seite
cant-insert = „{ $name }“ kann nicht eingefügt werden: { $error }
cant-save = „{ $name }“ kann nicht gespeichert werden: { $error }
save-as-open-elsewhere = die Datei ist in einem anderen Tab mit nicht gespeicherten Änderungen geöffnet
not-saved-appended = Nicht gespeichert: { $name } wäre nur ergänzt statt neu geschrieben worden
not-saved-doesnt-open = Nicht gespeichert: Das Ergebnis lässt sich nicht öffnen ({ $error })
not-saved-page-count = { $got ->
    [one] Nicht gespeichert: Das Ergebnis hat eine Seite statt { $want }
   *[other] Nicht gespeichert: Das Ergebnis hat { $got } Seiten statt { $want }
}
not-saved-redactions = { $count ->
    [one] Nicht gespeichert: { $count } Zeichen verbleibt unter den Schwärzungen („{ $sample }“)
   *[other] Nicht gespeichert: { $count } Zeichen verbleiben unter den Schwärzungen („{ $sample }“)
}
not-saved-unchecked = Nicht gespeichert: Das Ergebnis konnte nicht geprüft werden ({ $error })
cant-read = „{ $name }“ kann nicht gelesen werden: { $error }
cant-add = „{ $name }“ kann nicht hinzugefügt werden: { $error }
cant-add-images = Die Bilder können nicht hinzugefügt werden: { $error }
cant-make-from-images = Aus den Bildern kann kein Dokument erstellt werden: { $error }
outline-still-reading = Die Gliederung wird noch gelesen; bitte gleich noch einmal versuchen.
outline-no-contents = Keine Inhaltsseiten mit Links für eine Gliederung gefunden.
outline-no-headings = Keine Überschriften für eine Gliederung gefunden.
outline-cant-make = Gliederung kann nicht erstellt werden: { $error }
apply = Anwenden
size-mb = { $size } MB
size-kb = { $size } KB
size-bytes = { $count ->
    [one] { $count } Byte
   *[other] { $count } Byte
}
month-1 = Jan.
month-2 = Feb.
month-3 = März
month-4 = Apr.
month-5 = Mai
month-6 = Juni
month-7 = Juli
month-8 = Aug.
month-9 = Sept.
month-10 = Okt.
month-11 = Nov.
month-12 = Dez.
date = { $day }. { $month } { $year }
date-time = { $date }, { $time }
reduce-title = Dateigröße reduzieren
reduce-about = Eine kleinere Kopie von „{ $name }“, geprüft, dass sie sich öffnen lässt und alle Seiten enthält.
reduce-lossless = Verlustfrei
reduce-balanced = Ausgewogen
reduce-smallest = Kleinste
reduce-compression = Komprimierung
reduce-lossless-about = Streams werden gepackt und neu komprimiert; die Seiten sehen genau gleich aus.
reduce-balanced-about = Außerdem: Bilder mit mehr als 150 dpi werden verkleinert und als JPEG gespeichert, gut zum Lesen und Drucken.
reduce-smallest-about = Außerdem: Bilder mit mehr als 72 dpi werden verkleinert und als JPEG mit geringerer Qualität gespeichert, für den Bildschirm.
reduce-working = Die Größe wird ermittelt …
reduce-cant = Komprimierung nicht möglich: { $error }
reduce-no-smaller = Aktuell { $size }; Komprimieren würde es nicht kleiner machen.
reduce-smaller = Von { $before } auf { $after }, { $percent } % kleiner
reduce-target = Zielgröße
reduce-target-about = Die feinste Kopie, die unter die gewählte Größe passt: Bilder werden nur so weit wie nötig verkleinert und als JPEG gespeichert, nie unter 72 dpi.
reduce-target-sizes = Höchstgröße
reduce-target-other = Andere
reduce-target-invalid = Eine Größe wie 2 MB oder 500 KB eingeben
reduce-target-met = Von { $before } auf { $after }, { $percent } % kleiner, unter { $target }
reduce-target-already = Aktuell { $size }; schon unter { $target }.
reduce-target-missed = Die kleinste lesbare Kopie hat { $after }, noch über { $target }
reduce-signed = Das Reduzieren entfernt die digitale Signatur; „Kopie speichern“ behält die signierte Datei.
reduce-unsaved-kept = Nicht gespeicherte Änderungen werden mit der Kopie gespeichert.
reduce-save-copy = Kopie speichern …
reduce-save-title = Reduzierte Kopie speichern
reduce-file-name = { $name } (reduziert).pdf
result-page-count = { $got ->
    [one] das Ergebnis hat eine Seite statt { $want }
   *[other] das Ergebnis hat { $got } Seiten statt { $want }
}
result-doesnt-open = das Ergebnis lässt sich nicht öffnen ({ $error })
cant-write = Datei { $name } kann nicht geschrieben werden: { $error }
not-saved = Nicht gespeichert: { $error }
encrypt-title = „{ $name }“ verschlüsseln
encrypt-about = Wer es öffnet, benötigt das Passwort (AES-256). Ein vergessenes Passwort kann nicht wiederhergestellt werden.
encrypt-button = Verschlüsseln
password = Passwort
password-verify = Bestätigen
password-dialog-about = „{ $name }“ benötigt zum Öffnen ein Passwort. Ein neues Passwort eingeben, um es zu ändern, oder das Passwort entfernen, damit jeder es öffnen kann.
password-change = Passwort ändern
password-remove = Passwort entfernen
password-needed = Ein Passwort eingeben.
passwords-differ = Die Passwörter stimmen nicht überein.
password-locked = { $name } ist gesperrt
password-agent-waiting = { $agent } wartet darauf, die Datei zu öffnen. Das Passwort bleibt in { $app }.
password-didnt-work = Dieses Passwort hat nicht funktioniert
password-show = Passwort anzeigen
password-hide = Passwort ausblenden
password-unlock = Entsperren
password-protected-about = Zum Öffnen das Passwort eingeben.
properties-title = Eigenschaften
meta-title = Titel
meta-author = Autor
meta-subject = Thema
meta-keywords = Stichwörter
meta-application = Anwendung
meta-producer = Erzeuger
meta-created = Erstellt
meta-modified = Geändert
meta-pdf-version = PDF-Version
meta-size = Größe
meta-password-yes = Ja (AES)
meta-password-none = Keins
number-pages-title = Seiten nummerieren
number-pages-about = Seitenzahlen oder Bates-Nummern für juristische Unterlagen werden auf den Seiten eingefügt.
stamp-title = Wasserzeichen
stamp-about = Ein Wasserzeichen über die Seiten oder ein Stempel am Rand wird hinzugefügt.
stamp-add = Wasserzeichen hinzufügen
stamp-style = Stil
stamp-format = Format
stamp-position = Position
stamp-size = Größe
stamp-opacity = Deckkraft
stamp-text = Text
stamp-prefix = Präfix
stamp-start-at = Beginnen bei
stamp-digits = Stellen
stamp-page-numbers = Seitenzahlen
stamp-bates = Bates
stamp-watermark = Wasserzeichen
stamp-stamp = Stempel
stamp-format-page = Seite { $n }
stamp-format-of = { $n } von { $pages }
stamp-text-help = { $page }, { $pages } und { $file } werden eingesetzt.
at-top-left = Oben links
at-top = Oben
at-top-right = Oben rechts
at-left = Links
at-centre = Mitte
at-right = Rechts
at-bottom-left = Unten links
at-bottom = Unten
at-bottom-right = Unten rechts
stamp-all-pages = Alle Seiten
stamp-selected-pages = { $count ->
    [one] Ausgewählte Seite
   *[other] { $count } ausgewählte Seiten
}
stamp-preview = Vorschau
stamp-on-pages = { $count ->
    [one] Auf { $count } Seite.
   *[other] Auf { $count } Seiten.
}
stamp-start-invalid = „Beginnen bei“ akzeptiert nur ganze Zahlen.
stamp-digits-invalid = Zulässig sind 1 bis 12 Stellen.
stamp-text-needed = Stempeltext eingeben.
stamp-source = Wasserzeichen aus
stamp-image-title = Bild auswählen
stamp-image-needed = Zuerst ein Bild auswählen.
stamp-rotation = Drehung
stamp-behind = Hinter dem Seiteninhalt
clear = Leeren
sign-help = Signieren
sign-signatures = Signaturen
sign-click-where = Klicken, um die Signatur zu platzieren
sign-signature-n = Signatur { $n }
sign-place = Auf einer Seite platzieren
sign-delete = Signatur löschen
sign-create = Signatur erstellen …
sign-new-title = Neue Signatur
sign-new-about = Zeichnen, eingeben oder ein Bild davon verwenden. Sie wird so auf der Seite platziert, wie sie hier erscheint.
sign-from = Signatur aus
sign-draw = Zeichnen
sign-type = Eingeben
sign-image = Bild
sign-here = Hier unterschreiben
sign-pad = Signaturfeld
sign-typed-empty = Name als Signatur
sign-image-empty = Ein Foto oder Scan der Signatur auf hellem Papier
sign-ink = Tinte
sign-name = Name
sign-your-name = Name
sign-image-note = Das Papier wird entfernt; nur die Tinte wird platziert.
sign-choose-image = Bild auswählen …
sign-choose-image-title = Signaturbild auswählen
sign-kept-here = Wird nur auf diesem Computer gespeichert.
sign-save = Signatur speichern
sign-need-drawing = Zuerst die Signatur in das Feld zeichnen.
sign-need-name = Zuerst den Namen eingeben.
sign-need-image = Zuerst ein Bild der Signatur auswählen.
sign-no-folder = Auf diesem Computer gibt es keinen Ordner für Signaturen.
sign-cant-keep = Signatur kann nicht gespeichert werden: { $error }
sign-cant-use = { $name } kann nicht verwendet werden: { $error }
redact-drag = Ziehen, um einen Bereich zu markieren
redact-marked = { $count ->
    [one] { $count } Bereich markiert
   *[other] { $count } Bereiche markiert
}
redact-mark-hit = Treffer markieren
redact-mark-hit-help = Aktuellen Suchtreffer markieren
redact-mark-all = Alle { $count } markieren
redact-mark-all-help = Alle Suchtreffer markieren
redact-apply-ellipsis = Schwärzungen anwenden …
redact-confirm = { $count ->
    [one] { $count } Schwärzung anwenden?
   *[other] { $count } Schwärzungen anwenden?
}
redact-about = Der Text, die Bildpixel und die Anmerkungen unter den markierten Bereichen werden entfernt und schwarz überdeckt. Nach dem Speichern sind sie aus der Datei verschwunden; bis dahin holt sie „Widerrufen“ zurück.
redact-apply = Schwärzungen anwenden
form-certified = Dieses Dokument ist zertifiziert: Das Ausfüllen des Formulars kann die Zertifizierung ungültig machen
form-certified-locked = Dieses Dokument ist gegen jede Änderung zertifiziert: Das Ausfüllen des Formulars macht die Zertifizierung ungültig
redact-pictures = Wo sich etwas nicht exakt entfernen lässt, wird dieser Teil der Seite zu einem Bild.
redact-hidden = { $count ->
    [one] Ein Lesezeichen oder eine Dokumenteigenschaft enthält den markierten Text ebenfalls.
   *[other] { $count } Lesezeichen oder Dokumenteigenschaften enthalten den markierten Text ebenfalls.
}
redact-remove-hidden = Auch dort entfernen
redact-not-applied = Nicht angewendet.
redact-not-applied-because = Nicht angewendet: { $error }
redact-unchecked = Nicht angewendet: Das Ergebnis konnte nicht geprüft werden ({ $error }).
redact-left = { $count ->
    [one] Nicht angewendet: { $count } Zeichen unter den Markierungen konnte nicht entfernt werden („{ $sample }“). Der Text ist möglicherweise so gezeichnet, dass die Schwärzungsfunktion ihn noch nicht neu schreiben kann.
   *[other] Nicht angewendet: { $count } Zeichen unter den Markierungen konnten nicht entfernt werden („{ $sample }“). Der Text ist möglicherweise so gezeichnet, dass die Schwärzungsfunktion ihn noch nicht neu schreiben kann.
}
text-cant-set = Nicht setzbar: { $chars } – weder in { $font } noch in den Standardschriften enthalten
text-box-cant-set = Nicht setzbar: { $chars } – in keiner Schrift auf diesem Computer enthalten
text-substituted = Nicht in der eingebetteten Schrift { $font } enthalten: { $chars }; stattdessen in { $other } gesetzt
text-embedded = Schrift { $font } (eingebettet)
text-not-embedded = Schrift { $font } (nicht eingebettet: Leseprogramme zeichnen sie selbst)
text-past-edge = Reicht über den Rand des umgebenden Texts hinaus
text-click-block-mac = Absatz oder Zeile anklicken, um den Text zu ändern, mit ⌥ nur eine Zeile
text-click-block = Absatz oder Zeile anklicken, um den Text zu ändern, mit { $alt } nur eine Zeile
text-line-only = Wird zeilenweise geändert: { $why }
text-split = Vor dieser Zeile teilen
text-join = Mit dem nächsten verbinden
text-wont-fit = Passt nicht in den Platz darunter
text-fit = Einpassen ({ $size } pt)
text-fit-none = Auch ein Zehntel kleiner passt es nicht
text-overlap = Überlappen lassen
text-close-up = Lücke schließen
signed-notice = Digitale Signaturen erkannt, aber nicht geprüft. Änderungen am Seiteninhalt machen sie ungültig.
signed-save-about = Beim Speichern dieser Änderungen werden die digitalen Signaturen ungültig. Speichere eine Kopie, um das signierte Original zu behalten.
signed-copy-name = { $name } (Kopie).pdf
ok = OK
saved-at = Gespeichert um { $time }
window-title-edited = { $name } — Bearbeitet — { $app }
save-failed = „{ $name }“ konnte nicht gespeichert werden
save-failed-about = Die Datei ist unverändert, und die Änderungen sind weiterhin vorhanden (und bleiben erhalten, falls die App beendet wird). Erneut versuchen oder eine Kopie an einem anderen Ort speichern.
recovery-title = Nicht gespeicherte Änderungen wiederherstellen?
recovery-about = Vor dem Speichern dieser Änderungen wurde { $app } beendet. Beim Wiederherstellen werden sie als nicht gespeichert geöffnet, um sie zu prüfen, zu widerrufen oder zu speichern; die Dateien bleiben bis zum Speichern unangetastet.
recovery-changes-from = { $count ->
    [one] { $count } Änderung von { $time }
   *[other] { $count } Änderungen von { $time }
}
recovery-restore = Wiederherstellen
recovery-restore-anyway = Trotzdem wiederherstellen
recovery-discard = Verwerfen
recovery-file-changed = Die Datei wurde seitdem geändert. Einige Änderungen passen möglicherweise nicht mehr zur Datei.
recovery-file-missing = Die Datei wurde verschoben oder gelöscht.
recovery-partial-title = Einige Änderungen konnten nicht wiederhergestellt werden
recovery-failed-title = Die Änderungen konnten nicht wiederhergestellt werden
recovery-reason-page = Seite { $page } ist nicht mehr vorhanden
recovery-reason-gone = eine Notiz, ein Bild, ein Text oder ein Feld, das sie ändern, ist nicht mehr in der Datei
recovery-reason-changed = die Datei wurde seitdem geändert
recovery-reason-unreadable = die Datei lässt sich nicht öffnen
recovery-own-changes = Die Datei { $name } hat eigene Änderungen: diese speichern oder verwerfen, dann die anderen wiederherstellen
recovery-cant = Die Änderungen an { $name } können nicht wiederhergestellt werden: { $error }
recovery-none-apply = Keine der Änderungen lässt sich auf { $name } in der aktuellen Fassung anwenden
recovery-none-apply-because = Keine der Änderungen lässt sich auf { $name } in der aktuellen Fassung anwenden ({ $error })
recovery-some-apply = { $all ->
    [one] { $done } von { $all } Änderung wiederhergestellt: Der Rest lässt sich nicht auf die Datei in ihrer aktuellen Fassung anwenden ({ $error })
   *[other] { $done } von { $all } Änderungen wiederhergestellt: Der Rest lässt sich nicht auf die Datei in ihrer aktuellen Fassung anwenden ({ $error })
}
ocr-preparing = Texterkennung wird vorbereitet (erster Lauf) …
ocr-running = Text wird erkannt …
ocr-failed = Text auf dieser Seite konnte nicht erkannt werden
ocr-web-downloading = Texterkennung wird heruntergeladen
ocr-web-downloading-size = Texterkennung wird heruntergeladen { $loaded } / { $total }
ocr-web-recognising = Seite { $done } von { $total } wird erkannt
ocr-web-preparing = Durchsuchbares PDF wird vorbereitet · { $done } von { $total }
ocr-web-saving = Durchsuchbares PDF wird gespeichert
ocr-web-download-failed = Texterkennung konnte nicht heruntergeladen werden
ocr-web-offline = Internetverbindung prüfen und erneut versuchen.
ocr-web-damaged = Eine Datei kam beschädigt an.
ocr-web-page-failed = Diese Seite konnte nicht gelesen werden
ocr-web-save-failed = Durchsuchbares PDF konnte nicht gespeichert werden
ocr-web-find = Text erkennen
ocr-recognize-all = Text auf allen Seiten erkennen
ocr-recognize-page = Text auf dieser Seite erkennen
ocr-save-searchable = Durchsuchbares PDF speichern …
ocr-models-row-title = Erkennungsmodelle
ocr-models-download = Herunterladen
ocr-models-try-again = Erneut versuchen
ocr-models-ready = Heruntergeladen
ocr-models-percent = { $percent } %
ocr-models-downloading = Texterkennung wird geladen … { $percent } %
ocr-models-failed = Texterkennung konnte nicht heruntergeladen werden: { $reason }. In den Einstellungen erneut versuchen.
ocr-models-row-failed = Download fehlgeschlagen: { $reason }.
ocr-models-offline = keine Internetverbindung
ocr-models-stopped = der Download wurde abgebrochen (curl { $code })
ocr-models-no-curl = curl ist nicht installiert
ocr-models-damaged = eine Datei kam beschädigt an
link-not-opened = Nicht geöffnet: { $address }
open-dialog-title = PDF öffnen
key-ctrl = Strg
key-alt = Alt
print-orientation = Druckausrichtung wählen
print-orientation-about = „Automatisch“ dreht jede Seite passend zum Papier. Wenn du die Ausrichtung im Druckdialog änderst, gilt sie für den gesamten Auftrag.
print-auto-orientation = Druckausrichtung automatisch wählen
print-preparing = Druck wird vorbereitet …
print-refused = Dieses Dokument lässt sich nicht drucken
print-unavailable = Drucken ist auf diesem System noch nicht verfügbar; stattdessen als PDF speichern
print-no-dialog = Kein Druckdialog auf diesem Desktop: als PDF speichern und die Datei drucken
print-no-portal = Kein Druckdialog (Desktop-Portal)
print-failed = Drucken fehlgeschlagen
print-failed-about = Drucker prüfen und erneut versuchen oder als PDF speichern
cant-print = { $name } kann nicht gedruckt werden
print-document = Dokument
print-save-title = Als PDF speichern
print-file-name = { $name } (Druck).pdf
print-same-file = Einen anderen Namen wählen: Das ist das Dokument selbst
print-cant-save = { $name } kann nicht als PDF gespeichert werden
print-markups = Kommentare und Markierungen
print-as-image = Als Bild drucken
print-on = Ein
print-off = Aus
general = Allgemein
language = Sprache
language-about = Menüs, Schaltflächen und Meldungen der App
# Settings > General: saves edits to the file they came from once editing pauses (off by default).
auto-save = Änderungen automatisch speichern
auto-save-about = Einige Sekunden nach dem letzten Bearbeiten werden Änderungen in ihrer Datei gespeichert. Neue Dokumente, signierte PDFs und Schwärzungen warten weiter auf „Speichern“.
language-system = Systemstandard
language-system-is = Systemstandard ({ $name })
cut = Ausschneiden
paste = Einsetzen
learn-spelling = Rechtschreibung lernen
no-guesses = Keine Vorschläge
spellcheck = Rechtschreibprüfung
spellcheck-languages = Sprachen der Rechtschreibprüfung
minimize = Im Dock ablegen
maximize = Maximieren
restore = Wiederherstellen
window-zoom = Zoomen
bring-all-to-front = Alle nach vorne bringen
start-dictation = Diktat starten …
emoji-and-symbols = Emoji & Symbole
about-app = Über { $app }
services = Dienste
hide-app = { $app } ausblenden
hide-others = Andere ausblenden
show-all = Alle einblenden
quit-app = { $app } beenden
more-nested-lines = { $count ->
    [one] { $count } weitere verschachtelte Zeile
   *[other] { $count } weitere verschachtelte Zeilen
}
open-link = Link öffnen
copy-link = Link kopieren
save-image-as = Bild speichern unter …
copy-image = Bild kopieren
copy-image-address = Bildadresse kopieren
sounds = Töne
sounds-play = Töne abspielen
sounds-play-about = Kurze, leise Töne in wenigen Momenten.
sounds-agent = Agent übernimmt oder gibt Kontrolle ab
sounds-agent-about = Aufsteigende Töne, wenn ein Agent in einem Fenster zu arbeiten beginnt; absteigende, wenn er fertig ist oder gestoppt wird.
sounds-beep = Skript-Signaltöne
sounds-beep-about = Der Warnton des Systems, wenn ein Skript eines Dokuments einen Signalton anfordert.
scripts-setting = Dokumentskripte ausführen
scripts-setting-about = Formulare können Eingaben prüfen, Summen berechnen und Fragen stellen. Skripte laufen abgeschottet: Sie erreichen deine Dateien nicht, und vor dem Drucken oder Öffnen eines Links wirst du gefragt.
scripts-off-notice = Dieses Dokument enthält Skripte, und Dokumentskripte sind ausgeschaltet. Manche seiner Felder reagieren daher womöglich nicht.
scripts-stopped-notice = Die Skripte dieses Dokuments sind angehalten. Manche seiner Felder reagieren daher womöglich nicht.
scripts-failed-notice = Die Skripte dieses Dokuments wurden beendet: Eines lief zu lange oder brauchte zu viel Speicher.
scripts-turn-on = Einschalten
script-alert-title = Nachricht von „{ $file }“
script-response-title = „{ $file }“ fragt
script-from-document = Aus diesem Dokument — nicht { $app }
script-password-hint = Deine Antwort geht an das Skript dieses Dokuments, nicht an { $app }.
script-continue = Fortfahren
script-dont-continue = Nicht fortfahren
scripts-stop = Skripte anhalten
script-answer = Deine Antwort
scripts-paused = Dieses Dokument hat zu viele Dialoge geöffnet, daher sind seine Skripte angehalten.
scripts-resume = Fortsetzen
script-link-title = { $host } öffnen?
script-link-about = Die Skripte dieses Dokuments möchten { $link } öffnen.
# Under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
script-link-leak-warning = Diese Adresse enthält Text aus Ihrem Formular ({ $fields }). Wenn Sie sie öffnen, werden diese Daten an { $host } weitergegeben.
script-link-refused = Dieses Dokument hat versucht, einen Link zu öffnen, der keine Web- oder E-Mail-Adresse ist. Er wurde nicht geöffnet.
script-reset-title = Felder des Formulars leeren?
script-reset-about = Die Skripte dieses Dokuments möchten alle Eingaben leeren. Du kannst das widerrufen.
script-reset = Felder leeren
script-launch-refused = Dieses Dokument hat versucht, eine andere Datei oder App zu öffnen. Sie wurde nicht geöffnet.
action-submit-auto-refused = Dieses Dokument hat versucht, das Formular automatisch an { $host } zu senden. Es wurde nichts gesendet.
action-submit-http-refused = Dieses Dokument hat versucht, das Formular ohne Verschlüsselung an { $host } zu senden. Es wurde nichts gesendet.
action-submit-private-refused = Dieses Dokument hat versucht, das Formular an eine lokale oder private Adresse ({ $host }) zu senden. Es wurde nichts gesendet.
action-submit-scheme-refused = Dieses Dokument hat versucht, das Formular an eine nicht unterstützte Adresse zu senden. Es wurde nichts gesendet.
submit-title = Formular an { $host } senden?
submit-about = Dieses Dokument möchte Formulardaten an { $url } senden.
submit-fields-heading = Zu sendende Felder ({ $format })
submit-fields-empty = Keine ausgefüllten Felder.
submit-whole-heading = Was gesendet wird
submit-whole-pdf = Das gesamte Dokument (PDF)
submit-format-html = HTML-Formular
submit-format-fdf = FDF
submit-format-xfdf = XFDF
submit-send = Formular senden
submit-sending = Formular wird an { $host } gesendet…
submit-sent = Formular an { $host } gesendet (HTTP { $status }).
submit-http-error = Formular konnte nicht an { $host } gesendet werden. Der Server antwortete mit HTTP { $status }.
submit-network-error = Formular konnte nicht an { $host } gesendet werden. Prüfen Sie Ihre Verbindung und versuchen Sie es erneut.
submit-private-error = Formular wurde nicht an { $host } gesendet. Die Adresse verweist auf ein lokales oder privates Netzwerk.
submit-web-cors-error = Es konnte nicht bestätigt werden, ob { $host } das Formular erhalten hat. Diese Website erlaubt keine Formularübermittlungen aus einem Webbrowser.
field-invalid = Dieses Feld nimmt die Eingabe nicht an. Ändere sie oder drücke Esc, um zurückzugehen.
shortcuts-title = Tastaturkurzbefehle
shortcuts-search = Kurzbefehle suchen
shortcuts-no-match = Kein Befehl gefunden
shortcuts-reset-all = Alle zurücksetzen
shortcuts-reset-one = Auf Standard zurücksetzen
shortcuts-type = Kurzbefehl eingeben
shortcuts-none = Keiner
shortcuts-row-label = Kurzbefehl für { $command }: { $keys }
shortcuts-set-by-macos = Von macOS festgelegt
shortcuts-click-to-change = Klicken, dann den neuen Kurzbefehl eingeben
shortcuts-hint = { $esc } bricht ab, { $backspace } löscht
shortcuts-swap = Tauschen
shortcuts-bad-key = Einen Buchstaben, eine Ziffer oder eine Funktionstaste verwenden: Diese Taste erzeugt ein Zeichen, das nicht jede Tastatur hat
shortcuts-add-mods-mac = ⌘, ⌃ oder ⌥ hinzufügen
shortcuts-add-mods = { $ctrl } oder { $alt } hinzufügen
shortcuts-taken-system = { $keys } ist vom System belegt ({ $owner })
shortcuts-taken-command = { $keys } gehört zu { $command } ({ $scope }). Tauschen?
shortcuts-moves-around = { $keys } dient zum Bewegen im Fenster (Esc, Tab, F6) und kann kein Kurzbefehl sein.
previous-shortcut = Vorheriger Kurzbefehl
next-shortcut = Nächster Kurzbefehl
show-tab-n = Tab { $n } anzeigen
show-last-tab = Letzten Tab anzeigen
sys-windows-itself = Windows
sys-the-desktop = der Desktop
sys-hide = Ausblenden
sys-minimize-all = Alle minimieren
sys-spotlight = Spotlight
sys-input-sources = Eingabequellen
sys-app-switcher = App-Umschalter
sys-window-switcher = Fensterumschalter
sys-force-quit = Sofort beenden
sys-screenshot = Bildschirmfoto
sys-log-out = Abmelden
sys-lock-screen = Bildschirm sperren
sys-full-screen = Vollbild
sys-dock = Dock
sys-voiceover = VoiceOver
sys-task-switcher = Aufgabenumschalter
sys-windows = Windows
sys-close-window = Fenster schließen
sys-window-menu = Fenstermenü
sys-start = Start
sys-task-manager = Task-Manager
sys-windows-security = Windows-Sicherheit
sys-context-menu = Kontextmenü
sys-system-areas = Systembereiche
sys-unmaximize = Wiederherstellen
sys-move-window = Fenster verschieben
sys-resize-window = Fenstergröße ändern
sys-power-off = Ausschalten
sys-terminal = Terminal
sys-workspaces = Arbeitsbereiche
about-tagline = Ein schneller, kostenloser, nativer PDF-Reader.
about-version = Version { $version }
about-copy-version = Version kopieren
about-copied = Kopiert
about-built-on = { $count ->
    [one] Basiert auf hayro, vello, Rune und einem weiteren Open-Source-Crate.
   *[other] Basiert auf hayro, vello, Rune und { $count } weiteren Open-Source-Crates.
}
about-website = Website
about-source = Quellcode
about-licence = Lizenz
about-acknowledgements = Danksagungen
about-icon = { $app }-Symbol
about-licence-text = { $app } ist freie Software, nach Wahl unter der MIT- oder der Apache-2.0-Lizenz.
about-crates = { $count ->
    [one] Erstellt mit einem Open-Source-Crate unter eigener Lizenz:
   *[other] Erstellt mit { $count } Open-Source-Crates, jeweils unter eigener Lizenz:
}
about-back = Über
check-for-updates = Nach Updates suchen
restart-to-update = Zum Aktualisieren neu starten
updates = Updates
updates-app-version = { $app } { $version }
updates-about = Neue Versionen werden im Hintergrund geladen und beim Neustart installiert.
updates-web-about = Neue Versionen werden im Hintergrund geladen; „Jetzt aktualisieren“ lädt die Seite mit der neuen Version neu und fragt vorher nach nicht gespeicherten Änderungen.
updates-checking = Suche nach Updates …
updates-current = { $app } ist auf dem neuesten Stand.
updates-downloading = Version { $version } wird geladen …
updates-percent = { $percent } %
updates-ready-title = Eine neue Version von { $app } ist bereit
updates-out-title = Eine neue Version von { $app } ist verfügbar
updates-read-only = Version { $version } ist verfügbar. { $app } kann sich an diesem Ort nicht selbst ersetzen: Die neue Version herunterladen und in den Ordner „Programme“ verschieben.
updates-not-installed = Version { $version } ist verfügbar. Diese Kopie wurde nicht mit dem Installationsprogramm von { $app } installiert und kann sich daher nicht selbst ersetzen: Die neue Version herunterladen.
updates-switch = Version { $version } ist die neueste { $channel }-Version. Beim Wechseln wird sie geladen und beim Neustart installiert.
updates-switch-to = Zu { $channel } { $version } wechseln
updates-failed-title = Suche nach Updates fehlgeschlagen
updates-failed = Suche nach Updates fehlgeschlagen: { $error }
updates-web-incomplete = die neue Version wurde nicht vollständig geladen
updates-try-again = Erneut versuchen
updates-source = Diese Kopie wurde aus dem Quellcode erstellt und sucht daher nicht nach Updates.
updates-disabled = Updates sind für diesen Start deaktiviert.
updates-managed = Updates auf diesem Computer werden von der Organisation verwaltet.
update-channel = Update-Kanal
update-channel-about = „Stabil“ erhält getestete Versionen. „Dev“ erhält jede Änderung, sobald sie verfügbar ist – mehrmals täglich.
update-channel-stable = Stabil
update-channel-dev = Dev
update-now = Jetzt aktualisieren
download-update = Update herunterladen
updates-downloading-short = Update wird geladen …
updates-downloading-percent = Wird geladen: { $percent } %
updates-available = Version { $version } ist verfügbar.
updates-ready-quit = Version { $version } wird beim Beenden oder Neustart installiert. Offene Dokumente werden danach wieder geöffnet.
updates-ready-ask = Version { $version } ist bereit. Zum Installieren neu starten; offene Dokumente werden danach wieder geöffnet.
updates-ready-now = Version { $version } wird jetzt installiert. Offene Dokumente werden danach wieder geöffnet.
updates-ready-unsaved = Version { $version } wird installiert, sobald alle Änderungen gespeichert sind. Offene Dokumente werden danach wieder geöffnet.
updates-download-auto = Updates automatisch laden
updates-download-auto-about = Ist diese Option deaktiviert, wird eine neue Version nur gemeldet und erst mit „Jetzt aktualisieren“ geladen.
updates-install = Updates installieren
updates-install-about = Nicht gespeicherte Änderungen gehen nie verloren: Zuvor wird immer gefragt, ob sie gespeichert werden sollen.
updates-install-quit = Beim Beenden oder Neustart
updates-install-ask = Nachfragen
updates-install-now = Sofort, sofern alles gespeichert ist
scan-new = Neu vom Scanner …
scan-insert = Vom Scanner einfügen …
scan-row = Scannen
scan-scanner = Scanner
scan-add-address = Über Adresse hinzufügen …
scan-source = Quelle
scan-feeder = Einzug
scan-glass = Vorlagenglas
scan-two-sided = Beidseitig
scan-options = Scanoptionen
scan-button = Scannen
scan-next-page = Nächste Seite scannen
scan-stop = Stoppen
scan-continue = Fortfahren
scan-try-again = Erneut versuchen
scan-done = Fertig
scan-back-sides = Rückseiten scannen
scan-back-sides-hint = Rückseiten? Den Stapel so umdrehen, wie er herauskam.
scan-backs-reversed = Rückseiten umgekehrt
scan-rescan-last = Letzte Seite erneut scannen
scan-looking = Scanner werden gesucht …
scan-connecting = Verbindung wird hergestellt …
scan-warming-up = Wird aufgewärmt …
scan-paper-loaded = Papier eingelegt
scan-feeder-empty = Einzug leer
scan-on-glass = Seite auf das Vorlagenglas legen
scan-next-on-glass = Nächste Seite auf das Vorlagenglas legen
scan-scanning-page = Seite { $page } wird gescannt
scan-size = { $count ->
    [one] Eine Seite · { $size }
   *[other] { $count } Seiten · { $size }
}
scan-none-found = Kein Scanner gefunden
scan-help = Scanner nicht gefunden?
scan-help-title = Scanner nicht gefunden?
scan-help-on = Ist er eingeschaltet und in diesem Netzwerk? Bei einem USB-Scanner: Ist er angeschlossen?
scan-help-driver = Die meisten Netzwerkscanner brauchen keinen Treiber. Dokumentenscanner (ScanSnap, fi, Canon DR) brauchen den des Herstellers.
scan-help-address = Oder ihn über die Adresse auf seinem Bedienfeld oder in der Liste des Routers hinzufügen.
scan-help-looking = Suche läuft weiter: Ein Scanner, der erscheint, wird automatisch ausgewählt.
scan-address-title = Scanneradresse
scan-address-hint = Seine IP-Adresse oder URL, wie sie das Bedienfeld oder der Router anzeigt.
scan-address-add = Hinzufügen
scan-address-failed = Unter dieser Adresse antwortet kein Scanner.
scan-jam = Papierstau. Beheben, die restlichen Blätter wieder einlegen und „Fortfahren“ drücken.
scan-jam-after = Papierstau nach Seite { $page }. Beheben, die restlichen Blätter wieder einlegen und „Fortfahren“ drücken.
scan-double-feed = Nach Seite { $page } wurden möglicherweise zwei Blätter gleichzeitig eingezogen.
scan-cover-open = Die Abdeckung des Scanners ist offen.
scan-no-paper = Der Einzug ist leer.
scan-in-use = Scanner wird von einer anderen Sitzung verwendet ({ $owner }).
scan-busy = Der Scanner ist beschäftigt.
scan-offline = { $name } antwortet nicht.
scan-failed = Scannen gestoppt: { $reason }
scan-count = { $fronts } Vorderseiten, { $backs } Rückseiten: Reihenfolge prüfen.
scan-replaces = Der nächste Scan ersetzt Seite { $page }.
scan-replaces-pages = Der nächste Scan ersetzt die Seiten { $first } und { $last }.
scan-blanks = { $count ->
    [one] Eine leere Seite entfernt
   *[other] { $count } leere Seiten entfernt
}
scan-restore = Wiederherstellen
scan-untitled = Scan { $date } { $time }
scan-saving-waits = { $count ->
    [one] Text wird vor dem Speichern erkannt · noch eine Seite
   *[other] Text wird vor dem Speichern erkannt · noch { $count } Seiten
}
scan-colour = Farbe
scan-colour-auto = Automatisch
scan-colour-colour = Farbe
scan-colour-grey = Graustufen
scan-colour-bw = S/W
scan-paper = Papierformat
scan-paper-auto = Automatisch
scan-paper-a4 = A4
scan-paper-letter = US Letter
scan-paper-legal = US Legal
scan-resolution = Auflösung
scan-dpi = { $dpi } dpi
scan-straighten = Begradigen und zuschneiden
scan-upright = Seiten aufrecht drehen
scan-remove-blank = Leere Seiten entfernen
scan-recognize = Text erkennen
scan-keep-images = Bilder des Scanners behalten
scan-remembered = Für { $name } gemerkt
rescan-pages = { $count ->
    [one] Seite erneut scannen
   *[other] { $count } Seiten erneut scannen
}
insert-after-page = Nach Seite { $page } einfügen
insert-before-page = Vor Seite { $page } einfügen
insert-between = Zwischen { $before } und { $after } einfügen
insert-blank = Leere Seite
insert-file = Aus Datei …
insert-scanner = Vom Scanner …
scope-selected = { $count ->
    [one] Ausgewählte
   *[other] { $count } ausgewählt
}
pages-interleave = Verschachteln
pages-interleave-reversed = Verschachteln (Rückseiten umgekehrt)
pages-deinterleave = Entschachteln
sys-working = In Arbeit
sys-needs-attention = Aufmerksamkeit nötig
sys-unread = Ungelesen
sys-failed = Fehlgeschlagen
sys-loading = Wird geladen
sys-search = Suchen
sys-search-named = { $name } durchsuchen
sys-zoom-to-fit = An Fenster anpassen
key-shift = Umschalt
key-super = Super
key-win = Win
key-space = Leertaste
key-return = Eingabe
key-tab = Tab
key-esc = Esc
key-backspace = Rücktaste
key-delete = Entf
key-insert = Einfg
key-home = Pos1
key-end = Ende
key-page-up = Bild auf
key-page-down = Bild ab
key-left = Nach links
key-right = Nach rechts
key-up = Nach oben
key-down = Nach unten
mobile-open-a-pdf = PDF öffnen
mobile-nothing-to-read = Noch nichts zu lesen
mobile-nothing-to-read-body-scan = PDF öffnen oder ein Papierdokument scannen. Geöffnete Dateien bleiben hier, an der zuletzt gelesenen Seite.
mobile-try-sample = Beispiel ausprobieren
mobile-default-offer = PDFs aus anderen Apps mit { $app } öffnen
mobile-set-up = Einrichten
mobile-recent = Zuletzt verwendet
mobile-scans = Scans
mobile-password-protected = Passwortgeschützt
mobile-settings = Einstellungen
mobile-general = Allgemein
mobile-appearance = Erscheinungsbild
mobile-appearance-system = System
mobile-appearance-light = Hell
mobile-appearance-dark = Dunkel
mobile-theme-colour = Designfarbe
mobile-theme-colour-black-and-white = Schwarz-Weiß
mobile-theme-colour-verdigris = Grünspan
mobile-theme-colour-harbor = Hafen
mobile-theme-colour-lagoon = Lagune
mobile-theme-colour-sage = Salbei
mobile-theme-colour-lavender = Lavendel
mobile-theme-colour-rose = Rose
mobile-theme-colour-clay = Ton
mobile-theme-colour-slate = Schiefer
mobile-theme-colour-heather = Heide
mobile-default-reader = Standard-PDF-Reader
mobile-default-reader-is = { $app } öffnet PDF-Dateien.
mobile-default-reader-other = Eine andere App öffnet PDF-Dateien. In deren Einstellungen die Standardeinstellungen löschen.
mobile-default-reader-ask = Android fragt, welche App PDF-Dateien öffnet.
mobile-reading = Lesen
mobile-dim-pages-dark = Seiten im dunklen Modus abdunkeln
mobile-dim-pages-about = Verringert die Helligkeit von weißem Papier.
mobile-fit = Anpassen
mobile-fit-width-choice = Breite
mobile-fit-page-choice = Seite
mobile-keep-screen-on = Bildschirm eingeschaltet lassen
mobile-saved-signatures = Gespeicherte Signaturen
mobile-signatures-kept = { $count ->
    [one] { $count } auf diesem Gerät gespeichert
   *[other] { $count } auf diesem Gerät gespeichert
}
mobile-no-signatures = Noch keine. Beim Signieren gespeicherte Signaturen erscheinen hier.
mobile-sounds = Töne und Haptik
mobile-play-sounds = Töne abspielen
mobile-play-sounds-about = Kurze, leise Töne. Im Stummmodus sind sie aus.
mobile-sound-page-added = Seite durch automatische Aufnahme hinzugefügt
mobile-sound-page-added-about = Ein sanfter Ton, wenn eine Seite ohne Tippen aufgenommen wird.
mobile-haptics = Haptik
mobile-haptics-about = Spürbares Feedback beim Scannen und Verschieben von Seiten.
mobile-storage = Speicher
mobile-page-images = Seitenbilder und Miniaturansichten
mobile-troubleshooting = Fehlerbehebung
mobile-debug-logs = Debug-Protokolle
mobile-debug-logs-about = Mehr Details im Protokoll, um Probleme zu finden
mobile-share-log = Protokolldatei teilen
mobile-log-empty = Noch nichts protokolliert. Debug-Protokolle aktivieren und erneut versuchen.
mobile-about = Über
mobile-version = Version
mobile-licences = Open-Source-Lizenzen
mobile-licence-text = { $app } ist freie Software, nach Wahl unter der MIT- oder der Apache-2.0-Lizenz.
mobile-crates = { $count ->
    [one] Erstellt mit einem Open-Source-Crate unter eigener Lizenz:
   *[other] Erstellt mit { $count } Open-Source-Crates, jeweils unter eigener Lizenz:
}
mobile-recent-meta = Seite { $page } von { $count }
mobile-page-count = { $count ->
    [one] { $count } Seite
   *[other] { $count } Seiten
}
mobile-just-now = Gerade eben
mobile-remove-recent = Aus „Zuletzt verwendet“ entfernen
mobile-removed-recent = Aus „Zuletzt verwendet“ entfernt
mobile-scan-deleted = Scan gelöscht
mobile-rename = Umbenennen …
mobile-rename-title = Umbenennen
mobile-file-name = Name
mobile-name-empty = Namen eingeben.
mobile-name-characters = Ein Name darf { $chars } nicht enthalten.
mobile-name-taken = Es gibt bereits eine Datei namens „{ $name }“.
mobile-name-taken-title = „{ $name }“ ist bereits vorhanden
mobile-name-taken-about = Ersetzen oder beide behalten?
mobile-replace = Ersetzen
mobile-keep-both = Beide behalten
mobile-cant-rename = Diese Datei kann nicht umbenannt werden
mobile-cant-rename-about = Der Speicherort erlaubt kein Umbenennen. Stattdessen eine Kopie unter neuem Namen speichern.
mobile-remove = Entfernen
mobile-tab-recents = Zuletzt verwendet
mobile-tab-all-pdfs = Alle PDFs
mobile-scans-empty = Dokumente, die du scannst und als PDF speicherst, werden hier aufgeführt.
mobile-clear-search = Suche löschen
mobile-search-results = { $count ->
    [one] { $count } PDF gefunden
   *[other] { $count } PDFs gefunden
}
mobile-all-pdfs-about = Alle PDFs auf diesem Gerät anzeigen oder nur die in einem ausgewählten Ordner.
mobile-all-pdfs-about-ios = iOS zeigt einer App nur die Ordner, die du auswählst. Einen hinzufügen, um seine PDFs hier aufzulisten.
mobile-all-pdfs-list-all = Alle PDFs auflisten
mobile-all-pdfs-add-folder = Ordner hinzufügen
mobile-all-pdfs-folders = Ordner…
mobile-all-pdfs-folders-title = Ordner
mobile-all-pdfs-folders-about = Ihre PDFs werden hier aufgelistet. Wenn du einen Ordner entfernst, wird er nur aus dieser Liste genommen; die Dateien bleiben, wo sie sind.
mobile-all-pdfs-search = PDFs suchen
mobile-all-pdfs-sort = Sortieren
mobile-sort-name = Name
mobile-sort-date = Änderungsdatum
mobile-sort-size = Größe
mobile-sort-folder = Ordner
mobile-sort-ascending = Aufsteigend
mobile-sort-descending = Absteigend
mobile-all-pdfs-none = Keine PDFs gefunden.
mobile-all-pdfs-no-match = Keine PDFs für „{ $query }“ gefunden.
mobile-more = Mehr
mobile-back = Zurück
mobile-search = Suchen
mobile-search-hint = Im Dokument suchen
mobile-close-search = Suche schließen
mobile-previous-match = Vorheriger Treffer
mobile-next-match = Nächster Treffer
mobile-match-count = { $current } von { $count }
mobile-no-matches = Keine Treffer
mobile-replace-toggle = Ersetzen
mobile-replace-with = Ersetzen durch
mobile-replace-match = Ersetzen
mobile-replace-all = Alle ersetzen
mobile-replaced = { $count ->
   *[other] Ersetzt: { $count }
}
mobile-not-replaced = { $count ->
   *[other] Nicht ersetzt: { $count }
}
mobile-show-details = Details zeigen
mobile-replace-skipped-layout = { $count ->
    [one] { $count } Treffer ließ sich nicht ersetzen, ohne das Layout seiner Zeile zu ändern
   *[other] { $count } Treffer ließen sich nicht ersetzen, ohne das Layout ihrer Zeilen zu ändern
}
mobile-replace-skipped-lines = { $count ->
    [one] { $count } Treffer reicht über zwei Zeilen
   *[other] { $count } Treffer reichen über zwei Zeilen
}
mobile-replace-skipped-styles = { $count ->
    [one] { $count } Treffer mischt Textstile
   *[other] { $count } Treffer mischen Textstile
}
mobile-replace-skipped-text = { $count ->
    [one] { $count } Treffer steht in Text, der sich noch nicht bearbeiten lässt
   *[other] { $count } Treffer stehen in Text, der sich noch nicht bearbeiten lässt
}
mobile-replace-skipped-other = { $count ->
    [one] { $count } Treffer ließ sich nicht sauber ersetzen
   *[other] { $count } Treffer ließen sich nicht sauber ersetzen
}
mobile-replace-pages = { $count ->
    [one] Seite { $pages }
   *[other] Seiten { $pages }
}
mobile-replace-menu = Ersetzen …
mobile-searching = Wird gesucht …
mobile-finding = Wird gesucht …
mobile-contents = Inhalt
mobile-pages = Seiten
mobile-outline = Gliederung
mobile-page-of = { $page } / { $count }
mobile-page-of-count = Seite { $page } von { $count }
mobile-page = Seite { $page }
mobile-go-to-page = Gehe zu Seite
mobile-go = Los
mobile-done = Fertig
mobile-ok = OK
mobile-page-number = Seitenzahl, 1 bis { $count }
mobile-share = Teilen
mobile-copy = Kopieren
mobile-opening = „{ $name }“ wird geöffnet …
mobile-cant-open = „{ $name }“ kann nicht geöffnet werden
mobile-cant-open-body = { $reason }. Erneut vom Speicherort öffnen oder eine andere Datei öffnen.
mobile-open-another = Andere Datei öffnen
mobile-gone = Die Datei wurde möglicherweise verschoben oder gelöscht, oder die Quell-App erlaubt keinen Zugriff mehr
mobile-document = Dokument
mobile-error-encrypted = Das Dokument ist so verschlüsselt, dass diese App es nicht öffnen kann.
mobile-error-io = Die Datei konnte nicht gelesen werden.
mobile-error-invalid = Die Datei ist kein PDF, das diese App lesen kann.
mobile-error-other = Beim Lesen ist ein Fehler aufgetreten ({ $error }).
mobile-password-title = „{ $name }“ ist geschützt
mobile-password-body = Zum Öffnen das Passwort eingeben.
mobile-password = Passwort
mobile-password-empty = Passwort eingeben
mobile-password-wrong = Dieses Passwort passt nicht. Bitte erneut versuchen.
mobile-open = Öffnen
mobile-language = Sprache
mobile-dark-pages = Dunkle Seiten
mobile-dark-pages-about = Hellen Text auf dunklem Papier anzeigen, ohne die Datei zu ändern.
use-dark-pages = Dunkle Seiten verwenden
dark-pages-default = Standardmäßig dunkle Seiten
mobile-dim-pages = Seiten abdunkeln
mobile-matches = Treffer
mobile-show-matches = Alle Treffer zeigen
mobile-from = Aus { $place }
mobile-open-location = Speicherort öffnen
mobile-print = Drucken
mobile-next-page = Nächste Seite
mobile-previous-page = Vorherige Seite
mobile-fit-page = An Seite anpassen
mobile-fit-width = An Breite anpassen
mobile-choose-again = Datei erneut auswählen
mobile-try-again = Erneut versuchen
mobile-moved = Die Datei befindet sich nicht mehr am ursprünglichen Ort. Erneut über „Dateien“ öffnen.
mobile-find = Suchen …
mobile-find-next = Weitersuchen
mobile-find-previous = Vorheriges suchen
mobile-zoom-in = Vergrößern
mobile-zoom-out = Verkleinern
mobile-show-sidebar = Seitenleiste einblenden
mobile-hide-sidebar = Seitenleiste ausblenden
mobile-resize-sidebar = Seitenleistengröße ändern
mobile-open-in-new-window = In neuem Fenster öffnen
mobile-move-to-new-window = In neues Fenster bewegen
mobile-move-tab-left = Nach links bewegen
mobile-move-tab-right = Nach rechts bewegen
mobile-look-up = Nachschlagen
mobile-select-all = Alles auswählen
mobile-link-to-page = Link zu Seite { $page }
mobile-link-to-site = Link zu { $site }
mobile-print-dialog = Drucken …
mobile-copy-page-text = Seitentext kopieren
mobile-export-to-word = Nach Word exportieren
mobile-share-pages = Seiten teilen …
mobile-export-to-excel = Nach Excel exportieren
mobile-show-in-files = In „Dateien“ zeigen
mobile-in-folder = In „{ $folder }“
mobile-match-total = { $count ->
    [one] { $count } Treffer
   *[other] { $count } Treffer
}
mobile-open-from-files = Aus „Dateien“ öffnen …
mobile-no-access = Diese App darf die Datei dort möglicherweise nicht mehr lesen. Erneut über „Dateien“ öffnen.
mobile-damaged = Die Datei ist beschädigt oder kein PDF.
mobile-truncated = Die Datei ist unvollständig: Im vorhandenen Teil ist keine ihrer Seiten enthalten.
mobile-highlight = Hervorheben
mobile-underline = Unterstreichen
mobile-strike-through = Durchstreichen
mobile-strike = Durchstreichen
mobile-ink = Freihand
mobile-note = Notiz
mobile-rectangle = Rechteck
mobile-arrow = Pfeil
mobile-text-box = Textfeld
mobile-text-unsupported = Dieser Text enthält Zeichen, die keine Schrift auf diesem Gerät darstellen kann.
mobile-colour = Farbe
mobile-colour-yellow = Gelb
mobile-colour-green = Grün
mobile-colour-blue = Blau
mobile-colour-purple = Violett
mobile-colour-red = Rot
mobile-colour-black = Schwarz
mobile-undo = Widerrufen
mobile-redo = Wiederholen
mobile-edit-text = Text bearbeiten
mobile-delete = Löschen
mobile-search-text-and-commands = Text und Befehle durchsuchen
mobile-commands = Befehle
mobile-add-note = Notiz hinzufügen
mobile-add-text-box = Textfeld hinzufügen
mobile-add-image = Bild hinzufügen …
mobile-rotate-left = Nach links drehen
mobile-rotate-right = Nach rechts drehen
mobile-extract-pages = Seiten extrahieren …
mobile-delete-pages = Seiten löschen
mobile-duplicate-pages = Seiten duplizieren
mobile-page-no-text = Kein Text auf dieser Seite
mobile-text-options = Textoptionen
mobile-text-size = Textgröße
mobile-size-from-system = Die Größe geht von der Textgröße des Systems aus
mobile-serif = Serif
mobile-sans = Sans
mobile-theme-auto = Auto
mobile-sepia = Sepia
mobile-figure-page = Abbildung, Seite { $page }
mobile-table-page = Tabelle, Seite { $page }
mobile-as-text = Als Text
mobile-as-on-page = Wie auf der Seite
mobile-show-on-page = Auf der Seite zeigen
mobile-footnote = Fußnote { $n }
mobile-no-headings = Keine Überschriften gefunden
mobile-reading-mode = Lesemodus
mobile-page-form = Diese Seite ist ein Formular: auf der Seite ausfüllen
mobile-insert-blank-page = Leere Seite einfügen
mobile-stamp = Stempel
mobile-add-stamp = Stempel hinzufügen
mobile-watermark = Wasserzeichen
mobile-stamp-text = Text
mobile-stamp-text-help = { $number }, { $total } und { $file } werden eingesetzt.
mobile-stamp-text-needed = Stempeltext eingeben.
mobile-stamp-position = Position
mobile-at-top-left = Oben links
mobile-at-top = Oben
mobile-at-top-right = Oben rechts
mobile-at-left = Links
mobile-at-centre = Mitte
mobile-at-right = Rechts
mobile-at-bottom-left = Unten links
mobile-at-bottom = Unten
mobile-at-bottom-right = Unten rechts
mobile-stamp-size = Größe
mobile-stamp-opacity = Deckkraft
mobile-stamp-all-pages = Alle Seiten
mobile-stamp-selected-pages = { $count ->
    [one] Ausgewählte Seite
   *[other] { $count } ausgewählte Seiten
}
mobile-stamp-cant-set = Einige dieser Zeichen können nicht gestempelt werden: Die Schrift des Stempels enthält nur westeuropäische Buchstaben.
mobile-go-to-page-number = Gehe zu Seite { $page }
mobile-repaired-notice = Diese Datei war beschädigt. { $app } hat sie für die Anzeige repariert; die Datei auf dem Datenträger ist unverändert.
mobile-edited = Bearbeitet
mobile-save-failed = „{ $name }“ konnte nicht gespeichert werden
mobile-save-failed-about = Die Datei ist unverändert, und die Änderungen sind weiterhin vorhanden (und bleiben erhalten, falls die App beendet wird). Erneut versuchen oder eine Kopie an einem anderen Ort speichern.
mobile-discard = Verwerfen
mobile-text = Text
mobile-add = Hinzufügen
mobile-save-read-only = Die Datei kann an ihrem Ort nicht geändert werden. Zum Behalten der Änderungen eine Kopie speichern. Bis dahin bleiben sie hier erhalten.
mobile-leave-anyway = Trotzdem verlassen
mobile-sign = Signieren
mobile-signatures = Signaturen
mobile-sign-new = Neue Signatur
mobile-sign-new-about = Zeichnen, eingeben oder ein Bild davon verwenden. Sie wird so auf der Seite platziert, wie sie hier erscheint.
mobile-sign-draw = Zeichnen
mobile-sign-type = Eingeben
mobile-sign-image = Bild
mobile-sign-here = Hier unterschreiben
mobile-sign-pad = Signaturfeld
mobile-sign-ink = Tinte
mobile-sign-your-name = Name
mobile-sign-image-note = Das Papier wird entfernt; nur die Tinte wird platziert.
mobile-sign-save = Signatur speichern
mobile-sign-need-drawing = Zuerst die Signatur in das Feld zeichnen.
mobile-sign-need-name = Zuerst den Namen eingeben.
mobile-sign-need-image = Zuerst ein Bild der Signatur auswählen.
mobile-sign-delete = Signatur löschen
mobile-clear = Leeren
mobile-sign-kept = Nur auf diesem Gerät gespeichert.
mobile-sign-from-photos = Aus „Fotos“
mobile-sign-from-files = Aus „Dateien“
mobile-signature-n = Signatur { $n }
mobile-delete-signature = Signatur löschen
mobile-kept-on-device = Wird nur auf diesem Gerät gespeichert.
mobile-new-signature = Neue Signatur
mobile-signature-from = Signatur aus
mobile-draw = Zeichnen
mobile-type = Eingeben
mobile-image = Bild
mobile-sign-name = Name
mobile-your-name = Name
mobile-signature-pad = Signaturfeld
mobile-typed-empty = Name als Signatur
mobile-image-empty = Ein Foto oder Scan der Signatur auf hellem Papier
mobile-image-note = Das Papier wird entfernt; nur die Tinte wird platziert.
mobile-choose-image = Bild auswählen …
mobile-save-signature = Signatur speichern
mobile-not-a-picture = Dieses Bild kann nicht gelesen werden. Ein anderes versuchen.
mobile-form-certified = Dieses Dokument ist zertifiziert: Das Ausfüllen des Formulars kann die Zertifizierung ungültig machen
mobile-form-certified-locked = Dieses Dokument ist gegen jede Änderung zertifiziert: Das Ausfüllen des Formulars macht die Zertifizierung ungültig
mobile-previous-field = Vorheriges Feld
mobile-next-field = Nächstes Feld
mobile-choice-other = Andere
mobile-scan-document = Dokument scannen
mobile-scan-pages = Seiten scannen
mobile-scan-new-pdf = Neues PDF in Scans
mobile-scan-after-page = Nach Seite { $page } · { $name }
mobile-close = Schließen
mobile-torch = Taschenlampe
mobile-capture-page = Seite aufnehmen
mobile-auto = Auto
mobile-auto-capture = Automatische Aufnahme
mobile-on = Ein
mobile-off = Aus
mobile-line-up-page = Seite ausrichten
mobile-hold-steady = Ruhig halten
mobile-page-found = Seite erkannt
mobile-move-closer = Näher herangehen
mobile-pages-captured = { $count ->
    [one] { $count } Seite aufgenommen
   *[other] { $count } Seiten aufgenommen
}
mobile-keep-scanning = Weiter scannen
mobile-crop = Zuschneiden
mobile-rotate = Drehen
mobile-retake = Neu aufnehmen
mobile-text-mode = Text
mobile-colour-mode = Farbe
mobile-add-pages = { $count ->
    [one] { $count } Seite zu { $name } hinzufügen
   *[other] { $count } Seiten zu { $name } hinzufügen
}
mobile-save-as-pdf = Als PDF speichern
mobile-scanned-page = Seite { $page }, gescannt, { $size }
mobile-reset = Zurücksetzen
mobile-pages-added = { $count ->
    [one] { $count } Seite hinzugefügt
   *[other] { $count } Seiten hinzugefügt
}
mobile-unfinished-scan = Unfertiger Scan
mobile-scan-for = { $count ->
    [one] { $count } Seite für { $name }
   *[other] { $count } Seiten für { $name }
}
mobile-resume-scan = Scan fortsetzen
mobile-camera-off = Kamerazugriff ist deaktiviert. In den Einstellungen aktivieren.
mobile-open-settings = Einstellungen öffnen
mobile-camera-failed = Kamera konnte nicht verwendet werden. Erneut versuchen.
mobile-scan-not-saved = { $count ->
    [one] Speichern fehlgeschlagen. Die Seite bleibt erhalten.
   *[other] Speichern fehlgeschlagen. Die { $count } Seiten bleiben erhalten.
}
mobile-getting-ocr = Texterkennung wird geladen · { $percent } %
mobile-scan-untitled = Scan { $date } { $time }
mobile-page-not-kept = Diese Seite konnte nicht gespeichert werden. Speicherplatz freigeben und die Seite erneut aufnehmen.
mobile-camera-usage = Zum Scannen von Seiten in PDFs. Die Fotos bleiben in der App.
mobile-corner-top-left = Ecke oben links
mobile-corner-top-right = Ecke oben rechts
mobile-corner-bottom-right = Ecke unten rechts
mobile-corner-bottom-left = Ecke unten links
mobile-scan-write-failed = Speichern fehlgeschlagen. Speicherplatz auf dem Gerät prüfen und erneut versuchen.

## Agents working in the window (OpenCode, and other apps through MCP).

agents-undo-title = Widerrufen ({ $agent }): { $label }
agents-working = { $agent } arbeitet in { $document }
agents-stopped = { $agent } wurde gestoppt. Die Änderungen bleiben erhalten.
agents-stop = Stoppen
agents-resume = Fortsetzen
agents-undo-changes = Änderungen widerrufen
agents-step-reading = Liest
agents-step-marking = Markiert
agents-step-redacting = Schwärzt
agents-step-turning = Dreht Seiten
agents-step-arranging = Ordnet Seiten
agents-step-writing = Schreibt
agents-in-document = Arbeitet in { $document }
agents-waiting-password = Wartet auf das Passwort
agents-stopped-step = Gestoppt
agents-failed = Nicht abgeschlossen
agents-dismiss = Ausblenden
agents-said = { $agent }: { $step }
agents-section = Agenten
agents-opencode = OpenCode
agents-beta = Beta
agents-opencode-about = Den Agenten von OpenCode in diesem Fenster arbeiten lassen: öffnen, lesen, auf Stellen hinweisen, hervorheben und speichern. Alles, was er tut, ist sichtbar und lässt sich stoppen.
agents-opencode-connected = Verbunden. Der Agent von OpenCode kann in diesem Fenster arbeiten.
agents-opencode-not-running = Verbunden. OpenCode wird nicht ausgeführt. Sobald es startet, kann sein Agent hier arbeiten.
agents-opencode-too-old = Diese OpenCode-Version ({ $version }) kann sich noch nicht mit Apps verbinden. Ein Update auf 2.3.1 oder neuer ist erforderlich.
agents-opencode-not-installed = OpenCode ist nicht installiert. Damit kann sein Agent in diesem Fenster mit PDFs arbeiten.
agents-opencode-not-ours = Die von OpenCode registrierte Adresse gehört nicht zu einem OpenCode, das unter dem aktuellen Benutzer ausgeführt wird. Daher wird nichts dorthin gesendet.
agents-connect = Verbinden
agents-disconnect = Trennen
agents-get-opencode = OpenCode laden
agents-update-opencode = OpenCode aktualisieren
agents-local = Andere Apps
agents-local-switch = Anderen Apps die Steuerung von { $app } erlauben (MCP)
agents-local-about = Anderen Apps die Steuerung von { $app } erlauben (MCP): Claude, Cursor, Codex und andere starten die App als Server. Einrichtung über „Einrichtung kopieren“.
agents-local-connected = Verbundene Apps: { $count }
agents-copy-setup = Einrichtung kopieren
agents-copy-claude = Für Claude Desktop
agents-copy-cursor = Für Cursor
agents-copy-codex = Für Codex
agents-copy-json = Als JSON
agents-working-now = { $agent } arbeitet gerade.
agents-local-off-error = Der MCP-Server von { $app } ist deaktiviert. In den Einstellungen von { $app } unter „Agenten“ die Option „Anderen Apps die Steuerung von { $app } erlauben“ aktivieren und dann erneut versuchen.
agents-local-not-listening = { $app } hat seinen MCP-Server nicht rechtzeitig gestartet. { $app } öffnen, die Einstellungen unter „Agenten“ prüfen und dann erneut versuchen.
agents-offer-title = { $app } mit OpenCode verwenden
agents-offer-about = OpenCode ist auf diesem Computer installiert. Nach dem Verbinden kann sein Agent PDFs in diesem Fenster öffnen, lesen und hervorheben – alles lässt sich dabei mitverfolgen.
agents-connecting = Verbindung mit OpenCode wird hergestellt …
agents-connecting-about = OpenCode wird auf diesem Computer gesucht.
agents-connected-title = Alles eingerichtet
agents-connected-about = Du kannst jetzt mit OpenCode sprechen und es { $app } steuern lassen.
agents-connect-failed = Verbindung mit OpenCode nicht möglich
agents-opencode-not-started = OpenCode wird nicht ausgeführt. Starte es, dann verbindet es sich von selbst, oder versuche es erneut.
agents-connect-silent = OpenCode hat nicht geantwortet. Prüfe, ob es läuft, und versuche es dann erneut.
agents-open-settings = Einstellungen öffnen
agents-try-again = Erneut versuchen
agents-stop-menu = Agent stoppen
agents-resume-menu = Agent fortsetzen
setup-title = Setup von { $name }
setup-tagline = Ein schneller PDF-Reader
desktop-generic-name = PDF-Reader
setup-install = Installieren
setup-uninstall = Deinstallieren
setup-try-again = Erneut versuchen
setup-close = Schließen
setup-closing = { $name } wird beendet …
setup-installing = Wird installiert … { $percent } %
setup-finishing = { $name } wird vorbereitet …
setup-checking = Windows prüft { $name } (nur dieses eine Mal) …
setup-removing = { $name } wird entfernt …
setup-uninstall-note = Einstellungen und Dokumente bleiben erhalten.
setup-removed = { $name } wurde entfernt. Die Einstellungen bleiben erhalten.
setup-still-running = { $name } ist noch geöffnet. Die App beenden und erneut versuchen.
setup-empty = Dieses Setup enthält keine App. Erneut herunterladen.
setup-failed = Installation fehlgeschlagen: { $reason }
setup-remove-failed = Entfernen fehlgeschlagen: { $reason }
default-app = Standard-PDF-Reader
default-app-is = { $name } öffnet PDF-Dateien.
default-app-other = Eine andere App öffnet PDF-Dateien.
default-app-other-windows = Eine andere App öffnet PDF-Dateien. Unter Windows lässt sich das nur manuell in den Einstellungen ändern.
default-app-set = Als Standard festlegen
default-app-choose = Unter „Standard-Apps“ { $name } für .pdf-Dateien auswählen.
default-app-failed = { $name } konnte nicht als PDF-Reader festgelegt werden: { $reason }
default-app-toast = PDFs mit { $name } öffnen
default-app-toast-about = PDF-Dateien werden jetzt in einer anderen App geöffnet.
ocr-models = Texterkennung
ocr-models-about = Liest Scans besser. 31 MB, werden bei Bedarf heruntergeladen.
all-commands = Alle Befehle …
mark-up = Markieren
draw = Zeichnen
text-box = Text hinzufügen
add-text-box = Textfeld hinzufügen
add-note = Notiz hinzufügen
more = Mehr
more-add = Hinzufügen
more-document = Dokument
tool-options = Optionen für { $name }
pen = Stift
show-tool-labels = Werkzeugnamen anzeigen
large-toolbar-icons = Große Symbole
search-commands = Befehle suchen
no-commands = Kein Befehl gefunden
rotate = Drehen
tools-add-help = In die Werkzeugleiste ziehen oder klicken, um { $name } hinzuzufügen
tools-customize-note = Werkzeuge in die Werkzeugleiste ziehen oder heraus.
pages-selected = { $count ->
    [one] { $count } Seite
   *[other] { $count } Seiten
}
mobile-manual = Manuell
mobile-scan-page-added = Seite { $page } hinzugefügt
mobile-move-left = Nach links
mobile-move-right = Nach rechts
mobile-delete-page = Seite löschen
mobile-straightening = Wird begradigt …
mobile-scan-size = { $size } · durchsuchbar
mobile-scan-size-unsearchable = { $size } · nicht durchsuchbar
mobile-scan-unread = Die Texterkennung konnte nicht geladen werden, daher ist dieser Scan nicht durchsuchbar. Bitte mit dem Internet verbinden und erneut versuchen.
mobile-colour-mode-label = Farbmodus
mobile-tip-dark = Mehr Licht hilft
mobile-tip-dark-action = Licht einschalten
mobile-tip-dark-no-torch = Mehr Licht suchen
mobile-tip-moving = Telefon ruhig halten
mobile-tip-contrast = Dunkleren Untergrund probieren
mobile-tip-partial = Etwas zurückgehen
agents-opencode-server-old = OpenCode ist aktualisiert ({ $installed }), aber sein Hintergrundserver führt noch die alte Version ({ $running }) aus. Zum Verbinden den Server neu starten; offene OpenCode-Sitzungen werden wieder verbunden.
agents-restart-server = OpenCode-Server neu starten
agents-updating-opencode = OpenCode wird aktualisiert …
agents-restarting-server = OpenCode-Server wird neu gestartet …
agents-update-failed = OpenCode konnte nicht aktualisiert werden: { $reason }
agents-restart-failed = Der OpenCode-Server konnte nicht neu gestartet werden: { $reason }

mobile-pen = Stift
mobile-highlight-hint = Zum Hervorheben über den Text ziehen
mobile-note-hint = Tippen, wo die Notiz hin soll
mobile-text-box-hint = Tippen, wo der Text hin soll
mobile-nothing-to-undo = Nichts zum Widerrufen
mobile-text-line-only = Wird zeilenweise geändert: { $why }
mobile-text-one-line = Nur eine Zeile bearbeiten
mobile-text-split = Vor dieser Zeile teilen
mobile-text-join = Mit dem nächsten verbinden
mobile-text-wont-fit = Passt nicht in den Platz darunter
mobile-text-fit = Einpassen ({ $size } pt)
mobile-text-fit-none = Auch ein Zehntel kleiner passt es nicht
mobile-text-overlap = Überlappen lassen
mobile-text-close-up = Lücke schließen
mobile-text-saved-signed = Als Aktualisierung gespeichert
mobile-text-saved-signed-about = Die Datei ist signiert, daher bleibt der ersetzte Text in ihrem Verlauf.
mobile-text-not-editable = Dieser Text kann nicht bearbeitet werden
mobile-text-substituted = { $count ->
    [one] { $count } Zeichen fehlt in { $font }: Es wird in { $other } gesetzt
   *[other] { $count } Zeichen fehlen in { $font }: Sie werden in { $other } gesetzt
}
mobile-text-cant-set = { $count ->
    [one] { $count } Zeichen kann nicht gesetzt werden: Weder { $font } noch die Standardschriften enthalten es
   *[other] { $count } Zeichen können nicht gesetzt werden: Weder { $font } noch die Standardschriften enthalten sie
}
mobile-select = Auswählen
mobile-select-pages = Seiten auswählen
mobile-insert-after-page = Nach Seite { $page } einfügen
mobile-blank-page = Leere Seite
mobile-insert-file = Aus Datei …
mobile-select-page-range = Seiten { $from }–{ $to } auswählen
mobile-select-one-page = Seite { $page } auswählen
mobile-extract = Extrahieren
mobile-extract-more = Extrahieren…
mobile-extracted-name = { $count ->
    [one] { $name }, Seite { $pages }
   *[other] { $name }, Seiten { $pages }
}
mobile-extracted = „{ $name }“ gespeichert
mobile-keep-one-page = Ein Dokument behält mindestens eine Seite
mobile-couldnt-change-pages = Die Seiten konnten nicht geändert werden
mobile-couldnt-delete-pages = Es können nicht alle Seiten gelöscht werden
mobile-couldnt-add-file = „{ $name }“ konnte nicht hinzugefügt werden
mobile-couldnt-save-pages = Die Seiten konnten nicht gespeichert werden
mobile-couldnt-share-pages = Die Seiten konnten nicht geteilt werden
mobile-couldnt-export = Das Dokument konnte nicht exportiert werden
mobile-couldnt-keep-text-box = Das Textfeld konnte nicht behalten werden
mobile-as-it-was = Das Dokument ist unverändert. Erneut versuchen.
mobile-tool-options = Optionen für { $name }
mobile-restored-first = Die Änderungen vom letzten Mal sind wieder da. Bitte erneut versuchen.
mobile-insert-failed = Seiten aus „{ $name }“ konnten nicht hinzugefügt werden
mobile-details = Details

reading-mode = Lesemodus
reading-bigger = Größerer Text
reading-smaller = Kleinerer Text
reading-read = Lesen
reading-text-and-theme = Textgröße und Design
reading-points = { $size } pt
reading-serif = Serif
reading-sans = Serifenlos
reading-face = Schrift
reading-theme = Design
reading-theme-auto = Automatisch
reading-theme-light = Hell
reading-theme-sepia = Sepia
reading-theme-dark = Dunkel
theme-colour = Designfarbe
theme-colour-about = Primäre Schaltflächen, Schalter und Kontrollkästchen sowie Fokus, Auswahl, aktuelle Seite und aktives Werkzeug in dieser Farbe.
theme-colour-named = Designfarbe: { $colour }
theme-colour-black-and-white = Schwarz-Weiß
theme-colour-verdigris = Grünspan
theme-colour-harbor = Hafen
theme-colour-lagoon = Lagune
theme-colour-sage = Salbei
theme-colour-lavender = Lavendel
theme-colour-rose = Rose
theme-colour-clay = Ton
theme-colour-slate = Schiefer
theme-colour-heather = Heide
reading-figure-page = Abbildung, Seite { $page }
reading-table-page = Tabelle, Seite { $page }
reading-footnote = Fußnote { $mark }
reading-show-on-page = Auf der Seite zeigen
reading-page-form = Diese Seite ist ein Formular: auf der Seite ausfüllen
reading-page-no-text = Kein Text auf dieser Seite
reading-as-text = Als Text
reading-as-on-page = Wie auf der Seite
reading-contents = Inhalt
reading-no-headings = Keine Überschriften gefunden
reading-finding-headings = Überschriften werden gesucht
mobile-export = Exportieren
mobile-export-menu = Exportieren …
mobile-export-word = Word
mobile-export-word-about = Überschriften, Listen, Tabellen und Abbildungen, bereit zum Bearbeiten.
mobile-export-excel = Excel
mobile-export-excel-about = Jede Tabelle auf einem eigenen Blatt.
mobile-save-to-files = In Dateien speichern …
mobile-exporting = Wird exportiert …
mobile-export-failed = Export fehlgeschlagen: { $error }
mobile-export-cant-write = Export fehlgeschlagen: Die Datei konnte nicht geschrieben werden.
mobile-export-no-tables = In diesem Dokument wurden keine Tabellen gefunden.
mobile-open-image = Bild öffnen
mobile-image-position = Bild { $n } von { $count } · Seite { $page }
mobile-image-next = Nächstes Bild
mobile-image-previous = Vorheriges Bild
mobile-image-save = Bild speichern …
mobile-image-copy = Bild kopieren
mobile-image-file-name = { $name } Bild { $n }
mobile-image-copied = Kopiert
mobile-image-save-failed = Das Bild konnte nicht gespeichert werden

settings-file = Einstellungsdatei
settings-file-about = Deine Einstellungen und Kurzbefehle in einer Datei, die du bearbeiten, speichern oder auf einen anderen Computer kopieren kannst.
settings-file-import = Importieren …
settings-file-export = Exportieren …
settings-file-import-title = Einstellungen importieren
settings-file-export-title = Einstellungen exportieren
settings-file-import-failed = { $file } lässt sich nicht lesen ({ $why }), daher wurde nichts importiert.
settings-file-export-failed = Die Einstellungen lassen sich nicht exportieren: { $why }
settings-file-no-folder = Dieser Computer hat keinen Ordner für Einstellungen.
settings-storage-unavailable = Einstellungen werden nicht gespeichert
settings-storage-unavailable-about = Der Browserspeicher ist voll oder deaktiviert. Änderungen bleiben bis zum Schließen dieses Tabs erhalten; exportieren Sie die Einstellungen, um eine Kopie zu behalten.
settings-file-broken = { $file } lässt sich nicht lesen ({ $why }). Bis das behoben ist, gelten die Standardwerte und Änderungen werden nicht gespeichert.
settings-file-version = { $file } hat Version { $version }; diese Version der App liest Version 1.
settings-file-unknown = { $key } ist keine Einstellung; der Eintrag bleibt, wie er ist.
settings-file-not-number = { $key } sollte eine ganze Zahl sein; der Eintrag wird ignoriert.
settings-file-not-text = { $key } sollte Text in Anführungszeichen sein; der Eintrag wird ignoriert.
settings-file-not-switch = { $key } sollte true oder false sein; der Eintrag wird ignoriert.
settings-file-not-list = { $key } sollte eine Liste von Texten in Anführungszeichen sein; der Eintrag wird ignoriert.
settings-file-not-shortcut = { $key }: „{ $keys }“ ist kein Kurzbefehl; der Eintrag wird ignoriert.
settings-file-not-command = { $key } ist kein Befehl; der Eintrag bleibt, wie er ist.

scope-field = Textfelder
scope-menu = Menüs und Popover
scope-modal = Dialoge und Einstellungen
scope-selection = Auswahl und Seitenleiste
scope-tool = Werkzeuge
scope-document = Dokument
scope-global = Allgemein
sys-help = Hilfe
sys-spaces = Schreibtische
sys-mission-control = Mission Control
sys-keyboard-access = Tastaturnavigation
sys-unicode-input = Unicode-Eingabe
scroll-up = Nach oben scrollen
scroll-down = Nach unten scrollen
scroll-left = Nach links scrollen
scroll-right = Nach rechts scrollen
previous-screen = Vorheriger Bildschirm
next-screen = Nächster Bildschirm
next-screen-or-pan = Nächster Bildschirm, gehalten verschieben
first-page = Erste Seite
last-page = Letzte Seite
page-above = Seite darüber
page-below = Seite darunter
page-left = Seite links
page-right = Seite rechts
open-the-page = Zur Seite gehen
select-page-before = Vorherige Seite auswählen
select-page-after = Nächste Seite auswählen
add-page-before = Vorherige Seite hinzufügen
add-page-after = Nächste Seite hinzufügen
select-all-pages = Alle Seiten auswählen
fold-or-parent = Einklappen oder zum übergeordneten Eintrag
unfold-or-child = Ausklappen oder zum ersten Untereintrag
fold-all-inside = Alles darin einklappen
unfold-all-inside = Alles darin ausklappen
add-entry-above = Vorherigen Eintrag hinzufügen
add-entry-below = Nächsten Eintrag hinzufügen
delete-selected = Auswahl löschen
remove-last-mark = Letzte Markierung entfernen
previous-choice = Vorherige Auswahl
next-choice = Nächste Auswahl
choose = Auswählen
first-match = Zum ersten Treffer
finish-editing = Bearbeitung beenden
next-field = Nächstes Feld
previous-field = Vorheriges Feld
press-field = Feld betätigen
previous-command = Vorheriger Befehl
next-command = Nächster Befehl
run-command = Befehl ausführen
previous-settings-page = Vorherige Einstellungsseite
next-settings-page = Nächste Einstellungsseite
remove-tool = Werkzeug entfernen
move-tool-left = Werkzeug nach links
move-tool-right = Werkzeug nach rechts
stop-scanning = Scannen beenden
close-about = Über schließen
previous-page = Vorherige Seite
next-page = Nächste Seite
rescan-selected-pages = Ausgewählte Seiten neu scannen

scope-image-viewer = Bildbetrachter
reading-open-image = Bild öffnen
image-left = Bild links
image-right = Bild rechts
image-next = Nächstes Bild
image-previous = Vorheriges Bild
image-first = Erstes Bild
image-last = Letztes Bild
image-fit = Bild einpassen
image-save = Bild speichern …
image-copy = Bild kopieren
image-position = Bild { $n } von { $count } · Seite { $page }
image-file-name = { $name } Bild { $n }
image-saved = Gespeichert
image-copied = Kopiert
image-save-failed = Das Bild konnte nicht gespeichert werden
shortcuts-or = oder
shortcuts-altgr = Strg+Alt tippt auf vielen Tastaturen Zeichen (AltGr): nimm Strg+Umschalt oder Alt allein.
shortcuts-option-types = ⌥ allein tippt ein Zeichen: füge ⌘ oder ⌃ hinzu.
shortcuts-set-by-windows = Von Windows festgelegt
swap-shortcuts = Kurzbefehle tauschen
selection-menu = Menü der Auswahl zeigen

suggested-outline = Vorgeschlagene Gliederung
suggested-outline-entries = { $count ->
    [one] { $count } Eintrag
   *[other] { $count } Einträge
}
suggested-outline-kept = { $count ->
    [one] { $kept } von { $count } Eintrag
   *[other] { $kept } von { $count } Einträgen
}
outline-source = Erstellt aus
outline-source-headings = Überschriften
outline-source-contents = Inhalt
outline-replaces = Ersetzt die aktuelle Gliederung ({ $count })
use-outline = Gliederung übernehmen
outline-none-kept = Keine Einträge ausgewählt.
keep-all-entries = Alle Einträge auswählen
outline-replaced = Gliederung ersetzt.
outline-added = Gliederung hinzugefügt.
notes = Notizen
next-note = Nächste Notiz
previous-note = Vorherige Notiz
show-notes = Notizen einblenden
search-notes = Notizen durchsuchen
notes-empty = Notizen, die du hinzufügst, erscheinen hier.
notes-no-match = Keine Notiz passt zu „{ $query }“.
clear-search = Suche leeren
note-replies = { $count ->
    [one] { $count } Antwort
   *[other] { $count } Antworten
}
note-marker = Notiz: { $text }
comment-marker = Kommentar zu „{ $quote }“: { $text }
mobile-notes = Notizen
mobile-show-notes = Notizen einblenden
mobile-search-notes = Notizen durchsuchen
mobile-notes-empty = Notizen, die du hinzufügst, erscheinen hier.
mobile-notes-no-match = Keine Notiz passt zu „{ $query }“.
mobile-note-replies = { $count ->
    [one] { $count } Antwort
   *[other] { $count } Antworten
}
mobile-note-marker = Notiz: { $text }
mobile-comment-marker = Kommentar zu „{ $quote }“: { $text }
stamps = Stempel
stamps-help = Einen Stempel auf die Seite setzen
stamps-library = Stempel
stamps-standard = Standard
stamps-mine = Eigene
stamps-new = Neuer Stempel …
stamps-click-where = Klicken, um den Stempel zu platzieren, oder Eingabetaste für die Seitenmitte drücken
stamps-named = Stempel: { $words }
stamps-place = Auf einer Seite platzieren
stamp-approved = Genehmigt
stamp-rejected = Abgelehnt
stamp-draft = Entwurf
stamp-final = Endgültig
stamp-confidential = Vertraulich
stamp-received = Erhalten
stamp-reviewed = Geprüft
stamp-for-comment = Zur Stellungnahme
stamps-new-title = Neuer Stempel
stamps-new-about = Text mit Datum, Name oder Seite, die beim Platzieren eingesetzt werden, oder ein Bild wie ein Firmensiegel.
stamps-from = Stempel aus
stamps-text = Text
stamps-image = Bild
stamps-words = Beschriftung
stamps-words-empty = Bezahlt
stamps-add = Hinzufügen
stamps-field-date = Datum
stamps-field-name = Name
stamps-field-page = Seite
stamps-border = Rahmen
stamps-border-none = Keiner
stamps-border-box = Einfach
stamps-border-double = Doppelt
stamps-choose-file = Datei auswählen …
stamps-choose-title = Stempelbild auswählen
stamps-background = Hintergrund
stamps-background-remove = Entfernen
stamps-background-keep = Beibehalten
stamps-opacity = Deckkraft
stamps-name = Name
stamps-image-empty = Eine PNG-, JPEG- oder PDF-Seite oder ein kopiertes Bild
stamps-save = Stempel speichern
stamps-need-words = Zuerst die Beschriftung des Stempels eingeben.
stamps-need-image = Zuerst ein Bild auswählen oder einsetzen.
stamps-no-image = In der Zwischenablage ist kein Bild.
stamps-cant-use = { $name } kann nicht verwendet werden: { $error }
stamps-cant-keep = Stempel kann nicht gespeichert werden: { $error }
stamps-turn = 90° drehen
stamps-opacity-menu = Deckkraft …
stamps-save-mine = In eigenen Stempeln speichern
stamps-repeat-all = Auf allen Seiten wiederholen
stamps-apply-all = Auf alle Seiten anwenden…
stamps-saved = In eigenen Stempeln gespeichert.
stamps-settings = Stempel
stamps-your-name = Name
stamps-your-name-about = Standardstempel tragen ihn zusammen mit dem Datum.
stamps-file = Eigene Stempel
stamps-file-about = In einer Datei speichern, um sie auf einem anderen Computer oder Telefon zu verwenden.
stamps-export = Exportieren …
stamps-import = Importieren …
stamps-export-title = Eigene Stempel exportieren
stamps-import-title = Stempel importieren
stamps-file-filter = Stempel
stamps-exported = Eigene Stempel wurden in { $name } gespeichert.
stamps-imported = { $count ->
    [one] Ein Stempel importiert.
   *[other] { $count } Stempel importiert.
}
stamps-cant-file = Das ist nicht möglich: { $error }
picked-grow = Ausgewählten Stempel vergrößern
picked-shrink = Ausgewählten Stempel verkleinern
stamps-turn-right = Stempel um 15° im Uhrzeigersinn drehen
stamps-turn-left = Stempel um 15° gegen den Uhrzeigersinn drehen
stamps-place-middle = Stempel in der Seitenmitte platzieren
mobile-stamps = Stempel
mobile-stamps-title = Stempel
mobile-stamps-mine = Deine Stempel
mobile-stamps-standard = Standard
mobile-stamps-new = Neu
mobile-stamps-new-from = Neuer Stempel aus
mobile-stamps-photos = Fotos
mobile-stamps-camera = Kamera
mobile-stamps-files = Dateien
mobile-stamps-paste = Einsetzen
mobile-stamps-text = Text
mobile-stamps-new-title = Neuer Stempel
mobile-stamps-words = Wortlaut
mobile-stamps-words-empty = Bezahlt
mobile-stamps-add = Hinzufügen
mobile-stamps-field-date = Datum
mobile-stamps-field-name = Name
mobile-stamps-field-page = Seite
mobile-stamps-border = Rahmen
mobile-stamps-border-none = Ohne
mobile-stamps-border-box = Kasten
mobile-stamps-border-double = Doppelt
mobile-stamps-name = Name
mobile-stamps-save = Stempel speichern
mobile-stamps-need-words = Gib zuerst den Wortlaut des Stempels ein.
mobile-stamps-no-image = Kein Bild zum Einsetzen vorhanden.
mobile-stamps-cant-use = Bild nicht verwendbar: { $error }
mobile-stamps-delete = Stempel löschen
mobile-stamp-approved = Genehmigt
mobile-stamp-rejected = Abgelehnt
mobile-stamp-draft = Entwurf
mobile-stamp-final = Endgültig
mobile-stamp-confidential = Vertraulich
mobile-stamp-received = Erhalten
mobile-stamp-reviewed = Geprüft
mobile-stamp-for-comment = Zur Stellungnahme
mobile-stamps-named = Stempel: { $words }
mobile-stamps-turn = 90° drehen
mobile-stamps-turn-right = Im Uhrzeigersinn drehen
mobile-stamps-turn-left = Gegen den Uhrzeigersinn drehen
mobile-stamps-opacity = Deckkraft
mobile-stamps-save-mine = In meinen Stempeln speichern
mobile-stamps-saved = In deinen Stempeln gespeichert
mobile-stamps-move-up = Nach oben
mobile-stamps-move-down = Nach unten
mobile-stamps-bigger = Vergrößern
mobile-stamps-smaller = Verkleinern
mobile-stamps-settings = Stempel
mobile-stamps-your-name-about = Standardstempel zeigen ihn mit dem Datum.
mobile-stamps-export = Stempel exportieren
mobile-stamps-import = Stempel importieren
mobile-stamps-imported = { $count ->
    [one] Ein Stempel importiert.
   *[other] { $count } Stempel importiert.
}
mobile-stamps-cant-file = Nicht möglich: { $error }
mobile-clean-margin = Rand bereinigen
mobile-thumb-over-text = Daumen verdeckt möglicherweise Text
mobile-brush = Pinsel
mobile-apply = Anwenden
mobile-text-protected = Text geschützt · 0 Tintenpixel berührt
mobile-reduce-file-size = Dateigröße reduzieren …
mobile-reduce-title = Dateigröße reduzieren
mobile-reduce-lossless = Verlustfrei
mobile-reduce-balanced = Ausgewogen
mobile-reduce-smallest = Kleinste
mobile-reduce-compression = Komprimierung
mobile-reduce-lossless-about = Streams werden gepackt und neu komprimiert; die Seiten sehen genau gleich aus.
mobile-reduce-balanced-about = Außerdem: Bilder mit mehr als 150 dpi werden verkleinert und als JPEG gespeichert, gut zum Lesen und Drucken.
mobile-reduce-smallest-about = Außerdem: Bilder mit mehr als 72 dpi werden verkleinert und als JPEG mit geringerer Qualität gespeichert, für den Bildschirm.
mobile-reduce-working = Die Größe wird ermittelt …
mobile-reduce-cant = Komprimierung nicht möglich: { $error }
mobile-reduce-no-smaller = Aktuell { $size }; Komprimieren würde es nicht kleiner machen.
mobile-reduce-smaller = Von { $before } auf { $after }, { $percent } % kleiner
mobile-reduce-target = Zielgröße
mobile-reduce-target-about = Die feinste Kopie, die unter die gewählte Größe passt: Bilder werden nur so weit wie nötig verkleinert und als JPEG gespeichert, nie unter 72 dpi.
mobile-reduce-target-sizes = Höchstgröße
mobile-reduce-target-other = Andere
mobile-reduce-target-invalid = Eine Größe wie 2 MB oder 500 KB eingeben
mobile-reduce-target-met = Von { $before } auf { $after }, { $percent } % kleiner, unter { $target }
mobile-reduce-target-already = Aktuell { $size }; schon unter { $target }.
mobile-reduce-target-missed = Die kleinste lesbare Kopie hat { $after }, noch über { $target }
mobile-reduce-signed = Das Reduzieren entfernt die digitale Signatur; „Kopie speichern“ behält die signierte Datei.
mobile-reduce-unsaved-kept = Nicht gespeicherte Änderungen werden mit der Kopie gespeichert.
mobile-reduce-save-copy = Kopie speichern …
mobile-reduce-file-name = { $name } (reduziert).pdf
mobile-reduce-replace = Original ersetzen …
mobile-reduce-replace-question = „{ $name }“ durch die kleinere Kopie ersetzen?
mobile-reduce-replace-button = „{ $name }“ ersetzen
mobile-reduce-size-mb = { $size } MB
mobile-reduce-size-kb = { $size } KB
mobile-media-play = Abspielen
mobile-media-pause = Pausieren
mobile-media-play-again = Erneut abspielen
mobile-media-mute = Ton aus
mobile-media-unmute = Ton ein
mobile-media-fullscreen = Vollbild
mobile-media-exit-fullscreen = Vollbild beenden
mobile-media-close = Schließen
mobile-media-video = Video
mobile-media-audio = Audio
mobile-media-share = Medium speichern …
mobile-media-unsupported = Dieses Medium konnte nicht abgespielt werden
mobile-media-unsupported-detail = Dieses Format wird auf diesem Gerät nicht unterstützt.
mobile-media-flash = Dieses Medium verwendet Flash, das nicht unterstützt wird
mobile-media-external-title = Externes Medium öffnen?
mobile-media-external-body = Dieses Dokument verweist auf ein Medium bei { $host }.
mobile-media-external-open = Im Browser öffnen
mobile-media-external-file = Dieses Medium ist außerhalb des Dokuments gespeichert

scope-media = Video und Ton
media-play = Abspielen
media-pause = Pausieren
media-play-again = Erneut abspielen
media-play-named = { $title } abspielen
media-video = Video
media-sound = Ton
media-video-named = Video: { $title }
media-sound-named = Ton: { $title }
media-mute = Ton aus
media-unmute = Ton ein
media-position = Wiedergabeposition
media-time = { $time } / { $length }
media-time-said = { $time } von { $length }
media-enter-full-screen = Vollbild aktivieren
media-leave-full-screen = Vollbild beenden
media-open-floating = In schwebendem Fenster öffnen
media-put-back = Zurück auf die Seite
media-close-player = Player schließen
media-cant-play = Dieses Video konnte nicht abgespielt werden
media-cant-play-sound = Dieser Ton konnte nicht abgespielt werden
media-cant-play-about = Dieses System hat keinen Player für diese Art von Datei.
media-unsupported = Diese Art von Medien wird nicht unterstützt
media-flash = Dieses Video verwendet Flash, das nicht unterstützt wird
media-flash-about = Flash wird seit 2020 nicht mehr abgespielt. Fragen Sie nach einer Version dieser Datei ohne Flash.
media-file-outside = Dieses Medium ist außerhalb des Dokuments gespeichert
media-file-outside-about = Das Dokument nennt nur seine Datei, und diese App öffnet keine Dateien, die ein Dokument nennt.
media-refused = Dieses Medium verweist auf ein Ziel, das diese App nicht öffnet
media-save = Medium speichern …
media-save-failed = Das Medium konnte nicht gespeichert werden
media-file-name = medium
media-ask-title = Externes Medium öffnen?
media-ask-body = Dieses Dokument verweist auf ein Medium bei { $host }.
media-ask-unencrypted = Der Link ist nicht verschlüsselt: Andere im Netzwerk könnten sehen oder ändern, was er öffnet.
media-open-in-browser = Im Browser öffnen
media-play-or-pause = Abspielen oder pausieren
media-seek-back = 5 Sekunden zurück
media-seek-forward = 5 Sekunden vor
media-mute-or-unmute = Ton aus- oder einschalten
media-play-full-screen = Im Vollbild abspielen

mobile-media-share = Save media…
mobile-media-unsupported = Couldn’t play this media
mobile-media-unsupported-detail = This format isn’t supported on this device.
mobile-media-flash = This media uses Flash, which isn’t supported
mobile-media-external-title = Open remote media?
mobile-media-external-body = This document links to media at { $host }.
mobile-media-external-open = Open in browser
mobile-media-external-file = This media is stored outside the document
mobile-scene3d-badge = 3D
mobile-scene3d-open = 3D-Modell öffnen
mobile-scene3d-model = 3D-Modell
mobile-scene3d-loading = 3D-Modell wird vorbereitet …
mobile-scene3d-error = 3D-Modell konnte nicht geöffnet werden
mobile-scene3d-reset = Ansicht zurücksetzen
mobile-scene3d-views = Ansichten
mobile-scene3d-default-view = Standardansicht
mobile-scene3d-render-mode = Darstellungsmodus
mobile-scene3d-lighting = Beleuchtung
mobile-scene3d-parts = Teile
mobile-scene3d-hide-part = { $name } ausblenden
mobile-scene3d-show-part = { $name } einblenden
mobile-scene3d-show-all = Alle einblenden
mobile-scene3d-section = Querschnitt
mobile-scene3d-expand = Maximieren
mobile-scene3d-restore = Auf der Seite zeigen
mobile-scene3d-solid = Volumenkörper
mobile-scene3d-solid-wireframe = Volumenkörper mit Drahtgitter
mobile-scene3d-solid-outline = Volumenkörper mit Umriss
mobile-scene3d-transparent = Transparent
mobile-scene3d-transparent-wireframe = Transparentes Drahtgitter
mobile-scene3d-illustration = Illustration
mobile-scene3d-shaded-illustration = Schattierte Illustration
mobile-scene3d-wireframe = Drahtgitter
mobile-scene3d-shaded-wireframe = Schattiertes Drahtgitter
mobile-scene3d-hidden-wireframe = Verdecktes Drahtgitter
mobile-scene3d-vertices = Eckpunkte
mobile-scene3d-shaded-vertices = Schattierte Eckpunkte
mobile-scene3d-bounding-box = Begrenzungsrahmen
mobile-scene3d-transparent-bounding-box = Transparenter Begrenzungsrahmen
mobile-scene3d-transparent-bounding-box-outline = Umriss des transparenten Begrenzungsrahmens
mobile-scene3d-light-artwork = Aus der Datei
mobile-scene3d-light-cad = CAD
mobile-scene3d-light-white = Weiß
mobile-scene3d-light-day = Tag
mobile-scene3d-light-night = Nacht
mobile-scene3d-light-hard = Hart
mobile-scene3d-light-primary = Primärfarben
mobile-scene3d-light-blue = Blau
mobile-scene3d-light-red = Rot
mobile-scene3d-light-cube = Würfel
mobile-scene3d-light-headlamp = Stirnlampe
mobile-scene3d-light-none = Keine
mobile-scene3d-section-off = Aus
mobile-scene3d-axis-x = X
mobile-scene3d-axis-y = Y
mobile-scene3d-axis-z = Z
mobile-scene3d-section-position = Position
mobile-scene3d-view-n = Ansicht { $n }
mobile-scene3d-part-n = Teil { $n }
scope-scene3d = 3D-Modell
scene3d-badge = 3D
scene3d-open = 3D-Modell öffnen
scene3d-model = 3D-Modell
scene3d-loading = 3D-Modell wird vorbereitet …
scene3d-error = 3D-Modell konnte nicht geöffnet werden
scene3d-reset = Ansicht zurücksetzen
scene3d-views = Ansichten
scene3d-default-view = Standardansicht
scene3d-view-n = Ansicht { $n }
scene3d-render-mode = Darstellungsmodus
scene3d-solid = Volumenkörper
scene3d-solid-wireframe = Volumenkörper mit Drahtgitter
scene3d-transparent = Transparent
scene3d-illustration = Illustration
scene3d-shaded-illustration = Schattierte Illustration
scene3d-wireframe = Drahtgitter
scene3d-hidden-wireframe = Verdecktes Drahtgitter
scene3d-vertices = Eckpunkte
scene3d-bounding-box = Begrenzungsrahmen
scene3d-lighting = Beleuchtung
scene3d-light-cad = CAD
scene3d-light-white = Weiß
scene3d-light-day = Tag
scene3d-light-night = Nacht
scene3d-light-headlamp = Stirnlampe
scene3d-light-artwork = Aus der Datei
scene3d-light-primary = Primärfarben
scene3d-light-cube = Würfel
scene3d-light-none = Keine
scene3d-parts = Teile
scene3d-part-n = Teil { $n }
scene3d-hide-part = { $name } ausblenden
scene3d-show-part = { $name } einblenden
scene3d-isolate-part = Nur { $name } einblenden
scene3d-show-all = Alle einblenden
scene3d-section = Querschnitt
scene3d-section-off = Aus
scene3d-axis-x = X
scene3d-axis-y = Y
scene3d-axis-z = Z
scene3d-section-position = Position
scene3d-percent = { $n } %
scene3d-expand = Maximieren
scene3d-restore = Auf der Seite zeigen
scene3d-orbit-left = Modell nach links drehen
scene3d-orbit-right = Modell nach rechts drehen
scene3d-orbit-up = Modell nach oben drehen
scene3d-orbit-down = Modell nach unten drehen
scene3d-zoom-in = Näher an das Modell
scene3d-zoom-out = Weiter weg vom Modell
settings-3d-open = 3D-Modelle automatisch öffnen
settings-3d-open-about = Modelle, die laut Dokument mit ihrer Seite geöffnet werden sollen, öffnen sich kurz darauf von selbst. Ist die Option aus, warten sie auf einen Klick.
settings-reopen = Dokumente beim Start wieder öffnen
settings-reopen-about = Die zuletzt geöffneten Dokumente werden wieder geöffnet. Ist die Option aus, erscheinen nur die Dateien, die geöffnet werden; nicht gespeicherte Änderungen werden trotzdem zum Wiederherstellen angeboten.
settings-recent-files = Zuletzt verwendete Dateien merken
settings-recent-files-about = Zeigt die zuletzt geschlossenen Dateien, wenn kein Dokument geöffnet ist, und unter „Zuletzt geöffnet“. Ist die Option aus, wird nichts gemerkt und die Liste geleert.

mobile-scripts-setting = Dokumentskripte ausführen
mobile-scripts-setting-about = Formulare können Eingaben prüfen, Summen berechnen und Fragen stellen. Skripte laufen abgeschottet: Sie erreichen deine Dateien nicht, und vor dem Drucken oder Öffnen eines Links wirst du gefragt.
mobile-sounds-beep = Skript-Signaltöne
mobile-sounds-beep-about = Der Warnton des Systems, wenn ein Skript eines Dokuments einen Signalton anfordert.
mobile-scripts-off-notice = Dieses Dokument enthält Skripte, und Dokumentskripte sind ausgeschaltet. Manche seiner Felder reagieren daher womöglich nicht.
mobile-scripts-stopped-notice = Die Skripte dieses Dokuments sind angehalten. Manche seiner Felder reagieren daher womöglich nicht.
mobile-scripts-failed-notice = Die Skripte dieses Dokuments wurden beendet: Eines lief zu lange oder brauchte zu viel Speicher.
mobile-scripts-turn-on = Einschalten
mobile-script-alert-title = Nachricht von „{ $file }“
mobile-script-response-title = „{ $file }“ fragt
mobile-script-from-document = Aus diesem Dokument — nicht { $app }
mobile-script-password-hint = Deine Antwort geht an das Skript dieses Dokuments, nicht an { $app }.
mobile-script-continue = Fortfahren
mobile-script-dont-continue = Nicht fortfahren
mobile-scripts-stop = Skripte anhalten
mobile-script-answer = Deine Antwort
mobile-scripts-paused = Dieses Dokument hat zu viele Dialoge geöffnet, daher sind seine Skripte angehalten.
mobile-scripts-resume = Fortsetzen
mobile-script-link-title = { $host } öffnen?
mobile-script-link-about = Die Skripte dieses Dokuments möchten { $link } öffnen.
# Both apps, under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
mobile-script-link-leak-warning = Diese Adresse enthält Text aus Ihrem Formular ({ $fields }). Wenn Sie sie öffnen, werden diese Daten an { $host } weitergegeben.
mobile-script-open-link = Link öffnen
mobile-script-link-refused = Dieses Dokument hat versucht, einen Link zu öffnen, der keine Web- oder E-Mail-Adresse ist. Er wurde nicht geöffnet.
mobile-script-reset-title = Felder des Formulars leeren?
mobile-script-reset-about = Die Skripte dieses Dokuments möchten alle Eingaben leeren. Du kannst das widerrufen.
mobile-script-reset = Felder leeren
mobile-script-launch-refused = Dieses Dokument hat versucht, eine andere Datei oder App zu öffnen. Sie wurde nicht geöffnet.
mobile-action-submit-auto-refused = Dieses Dokument hat versucht, das Formular automatisch an { $host } zu senden. Es wurde nichts gesendet.
mobile-action-submit-http-refused = Dieses Dokument hat versucht, das Formular ohne Verschlüsselung an { $host } zu senden. Es wurde nichts gesendet.
mobile-action-submit-private-refused = Dieses Dokument hat versucht, das Formular an eine lokale oder private Adresse ({ $host }) zu senden. Es wurde nichts gesendet.
mobile-action-submit-scheme-refused = Dieses Dokument hat versucht, das Formular an eine nicht unterstützte Adresse zu senden. Es wurde nichts gesendet.
mobile-submit-title = Formular an { $host } senden?
mobile-submit-about = Dieses Dokument möchte Formulardaten an { $url } senden.
mobile-submit-fields-heading = Zu sendende Felder ({ $format })
mobile-submit-fields-empty = Keine ausgefüllten Felder.
mobile-submit-whole-heading = Was gesendet wird
mobile-submit-whole-pdf = Das gesamte Dokument (PDF)
mobile-submit-format-html = HTML-Formular
mobile-submit-format-fdf = FDF
mobile-submit-format-xfdf = XFDF
mobile-submit-send = Formular senden
mobile-submit-sending = Formular wird an { $host } gesendet…
mobile-submit-sent = Formular an { $host } gesendet (HTTP { $status }).
mobile-submit-http-error = Formular konnte nicht an { $host } gesendet werden. Der Server antwortete mit HTTP { $status }.
mobile-submit-network-error = Formular konnte nicht an { $host } gesendet werden. Prüfen Sie Ihre Verbindung und versuchen Sie es erneut.
mobile-submit-private-error = Formular wurde nicht an { $host } gesendet. Die Adresse verweist auf ein lokales oder privates Netzwerk.
mobile-field-invalid = Dieses Feld nimmt die Eingabe nicht an. Ändere sie oder tippe auf „Abbrechen“, um sie zurückzusetzen.

layers = Ebenen
layers-help = Ebenen des Dokuments ein- oder ausblenden
layers-reset = Ebenen zurücksetzen
layers-reset-help = Die standardmäßige Ebenensichtbarkeit des Dokuments wiederherstellen
layer-show = { $name } einblenden
layer-hide = { $name } ausblenden
layer-locked = Vom Dokument gesperrt
layer-locked-help = { $name } ist vom Dokument gesperrt und kann nicht umgeschaltet werden
layer-unnamed = Ebene { $n }
layer-radio-help = In dieser Gruppe kann immer nur eine Ebene sichtbar sein
layer-expand = { $name } aufklappen
layer-collapse = { $name } zuklappen
layers-empty = Dieses Dokument enthält keine Ebenen.
mobile-layers = Ebenen
mobile-layers-reset = Ebenen zurücksetzen
mobile-layer-show = { $name } einblenden
mobile-layer-hide = { $name } ausblenden
mobile-layer-locked = Vom Dokument gesperrt
mobile-layer-unnamed = Ebene { $n }
mobile-layer-radio-group = In dieser Gruppe kann immer nur eine Ebene sichtbar sein

## Präsentieren: bildschirmfüllend, eine Seite nach der anderen.

present = Präsentieren
exit-presentation = Präsentation beenden
previous-slide = Vorherige Folie
next-slide = Nächste Folie
pause-auto-advance = Automatischen Wechsel pausieren
resume-auto-advance = Automatischen Wechsel fortsetzen
scope-presentation = Präsentation
fullscreen-notice = Dieses Dokument soll als Präsentation im Vollbild geöffnet werden.
fullscreen-notice-action = Präsentieren
gotor-confirm-title = { $name } öffnen?
gotor-confirm-body-parent = { $name } liegt außerhalb des Ordners dieses Dokuments.
gotor-confirm-body-absolute = { $name } liegt an anderer Stelle auf diesem Computer.
gotor-confirm-body-symlink = { $name } verweist auf eine Datei außerhalb des Ordners dieses Dokuments.
gotor-confirm-open = Datei öffnen
gotor-sandboxed-title = { $name } suchen
gotor-sandboxed-body = Dieses Dokument verweist auf ein anderes PDF, das nicht geöffnet ist. Wähle die Datei, um sie zu öffnen.
gotor-sandboxed-body-hint = Sie heißt { $name }.
gotor-sandboxed-pick = Datei wählen …
gotor-not-found = { $name } wurde nicht gefunden.
gotor-blocked = { $name } konnte nicht geöffnet werden.
gotor-open-failed = { $name } konnte nicht geöffnet werden.
mobile-present = Präsentieren
mobile-exit-presentation = Präsentation beenden
mobile-previous-slide = Vorherige Folie
mobile-next-slide = Nächste Folie
mobile-pause-auto-advance = Automatischen Wechsel pausieren
mobile-resume-auto-advance = Automatischen Wechsel fortsetzen
mobile-fullscreen-notice = Die Präsentation läuft. Tippe auf „Fertig“, um sie zu beenden.
mobile-gotor-sandboxed-title = { $name } suchen
mobile-gotor-sandboxed-body = Dieses Dokument verweist auf ein anderes PDF, das nicht geöffnet ist. Wähle die Datei, um sie zu öffnen.
mobile-gotor-sandboxed-pick = Datei wählen …
mobile-gotor-blocked = { $name } konnte nicht geöffnet werden.

settings-active-content = Aktive Inhalte
settings-media = Audio und Video
settings-media-about = In ein PDF eingebettete Audio- und Videodateien wiedergeben.
settings-3d = 3D-Modelle
settings-3d-about = In ein PDF eingebettete interaktive 3D-Modelle öffnen.
mobile-settings-active-content = Aktive Inhalte
mobile-settings-media = Audio und Video
mobile-settings-media-about = In ein PDF eingebettete Audio- und Videodateien wiedergeben.
mobile-settings-3d = 3D-Modelle
mobile-settings-3d-about = In ein PDF eingebettete interaktive 3D-Modelle öffnen.

mobile-tabs = Tabs
mobile-new-tab = Neuer Tab
mobile-close-tab = Tab schließen
mobile-close-other-tabs = Andere Tabs schließen
mobile-mute-tab = Tab stummschalten
mobile-unmute-tab = Tab-Stummschaltung aufheben
mobile-all-tabs = Alle Tabs
mobile-recently-closed = Zuletzt geschlossen
mobile-reopen-closed-tab = Geschlossenen Tab wieder öffnen
mobile-show-next-tab = Nächsten Tab anzeigen
mobile-show-previous-tab = Vorherigen Tab anzeigen
mobile-show-tab-n = Tab { $n } anzeigen
mobile-show-last-tab = Letzten Tab anzeigen
mobile-tab-of = Tab { $current } von { $count }
mobile-tab-playing = Wird abgespielt
mobile-tab-muted = Stumm

## Google Drive
drive-open-title = Dieses PDF aus Google Drive öffnen?
drive-open-about = Zum Öffnen über Google anmelden. { $app } sieht nur die Dateien, die damit geöffnet oder erstellt werden.
drive-save-title = „{ $name }“ in Google Drive speichern?
drive-save-about = Zum Speichern über Google anmelden. Bis dahin bleiben die Änderungen hier.
drive-sign-in = Über Google anmelden
drive-opening = Wird aus Google Drive geöffnet …
drive-saving = „{ $name }“ wird in Google Drive gespeichert …
drive-saved = In Google Drive gespeichert
drive-read-only = „{ $name }“ kann in Google Drive nur angesehen werden
drive-read-only-about = Speichern legt eine eigene Kopie in Google Drive an, Herunterladen eine auf diesem Gerät.
drive-open-failed = Die Datei konnte nicht aus Google Drive geöffnet werden
drive-save-failed = „{ $name }“ konnte nicht in Google Drive gespeichert werden
drive-not-pdf = „{ $name }“ ist kein PDF.
drive-unreachable = Google Drive ist nicht erreichbar
drive-try-again = Erneut versuchen
drive-menu-save = Speichern (Drive)
drive-menu-save-as = Speichern unter (Drive) …
drive-menu-download = Herunterladen …
drive-save-as-title = Als neue Datei in Google Drive speichern
drive-save-as-about = Das neue PDF kommt in Google Drive, und dieser Tab arbeitet ab jetzt damit.
drive-save-as-name = Dateiname
drive-disconnect = Google Drive trennen
drive-disconnected = Von Google Drive getrennt

web-files-stay-local = Ihre Dateien bleiben auf diesem Gerät.
web-open-from-drive = Von Google Drive öffnen
web-save-to-drive = In Google Drive speichern
web-privacy = Datenschutz
web-privacy-about = PDFs, die Sie öffnen, und Ihre Leseposition werden nur auf diesem Gerät im Browserspeicher aufbewahrt, um sie schnell wieder zu öffnen – bis Sie sie entfernen oder der Browser sie entfernt, um Platz zu schaffen. Sie können sie in den Einstellungen löschen. Nur Dateien, die Sie zum Teilen oder Senden an Google Drive auswählen, verlassen Ihren Browser.
web-markup-and-edit = Markieren und bearbeiten
web-save-copy = Kopie speichern
web-arrange-pages = Seiten anordnen
web-export-reduce = Exportieren oder Dateigröße reduzieren
web-no-outline = Dieses Dokument hat keine Gliederung.
web-return-to-pdf = Zurück zum PDF
web-clear-recents = Zuletzt verwendete Dateien löschen
web-move-earlier = Früher verschieben
web-move-later = Später verschieben
web-export-plain-text = Nur Text
web-export-markdown = Markdown
web-ocr-about = Erkennungsmodelle bei Bedarf herunterladen und gescannte Seiten auf diesem Gerät erkennen.
web-redact-about-properties = Übereinstimmender Text in Dokumenteigenschaften, Lesezeichen und Anmerkungen wird ebenfalls entfernt.
web-previous = Zurück
web-next = Weiter
web-recent-files = Zuletzt verwendete Dateien
web-remove-recent = { $name } aus den zuletzt verwendeten Dateien entfernen
web-release-scope = Neues in allen Apps. Die verfügbaren Funktionen hängen vom Gerät ab.

## What's new
whats-new = Was ist neu
whats-new-in = Was ist neu in Version { $version }
now-using = Jetzt wird Version { $version } verwendet
see-whats-new = Neuigkeiten ansehen

## P0 engine tools: properties inspector, permissions, flatten, image export, split/merge, trim margins, snapshot

# File menu and Start screen: combine several PDF files into one document.
merge-pdfs = PDFs zusammenführen …
# File menu: make a new PDF from image files.
create-pdf-from-images = PDF aus Bildern erstellen …
# Start screen drop zone hint: people can drop PDFs or image files; $keys is the shortcut (⌘O).
start-drop-hint-media = PDFs oder Bilder hier ablegen oder { $keys } drücken
# File -> Export submenu: save pages as PNG, JPEG or WebP images.
export-page-images = Bilder …
# Command palette and dialog title for export-page-images.
export-as-images = Seiten als Bilder exportieren
# Page thumbnail context menu: export selected pages as images.
page-export-as-images = Als Bilder exportieren …
# File -> Export submenu: extract embedded images from the PDF.
export-embedded-images = Eingebettete Bilder …
# Command palette and dialog title for export-embedded-images.
export-as-embedded-images = Eingebettete Bilder exportieren
# Edit menu: select every odd-numbered page in the Pages panel.
select-odd-pages = Ungerade Seiten auswählen
# Edit menu: select every even-numbered page in the Pages panel.
select-even-pages = Gerade Seiten auswählen
# Edit menu: reverse the order of selected pages or all pages.
reverse-pages = Seiten umkehren
# Page thumbnail context menu: reverse the selected pages.
page-reverse = Umkehren
# Edit menu and Pages menu: split the PDF into separate files.
split-pdf = Teilen …
# Command palette: open the Split dialog.
split-pdf-long = PDF teilen
# Edit menu and Document menu: permanently bake form fields and annotations into page content.
flatten-forms-and-markup = Formulare und Markierungen reduzieren …
# Edit menu and page context menu: drag a rectangle to copy or save a PNG of part of a page.
take-snapshot = Schnappschuss aufnehmen
# Command palette: open Properties on Info with Remove all metadata checked.
remove-metadata-cmd = Alle Metadaten entfernen …
# Command palette: open Encrypt in Restrictions only mode.
restrict-permissions-cmd = Berechtigungen einschränken …
# Crop bar button and Command palette: crop every page in scope to its drawn content.
crop-trim-margins = Ränder zuschneiden
# Tooltip for crop-trim-margins.
crop-trim-margins-help = Schneidet jede Seite auf den dargestellten Inhalt zu
# Command palette: open Properties on the Security tab.
show-security = Sicherheit anzeigen
# Command palette: open Properties on the Fonts tab.
show-fonts = Schriften anzeigen
# Command palette: open Properties on the Attachments tab.
show-attachments = Anhänge anzeigen
# Command palette: open Properties on the Page boxes tab.
show-page-boxes = Seitenkästen anzeigen

# Properties inspector tabs.
props-tab-info = Info
props-tab-security = Sicherheit
props-tab-fonts = Schriften
props-tab-attachments = Anhänge
props-tab-boxes = Seitenkästen
# Properties -> Info: checkbox to clear all Info fields and remove the XMP packet.
props-strip-metadata = Alle Metadaten entfernen, einschließlich XMP
# Helper text under props-strip-metadata.
props-strip-metadata-note = Leert die Felder oben (alles, was bleiben soll, erneut eingeben) und entfernt Anwendung, Hersteller, Datumsangaben und das XMP-Paket.
# Properties -> Info: primary button label when props-strip-metadata is checked.
props-remove-metadata-btn = Metadaten entfernen
# Properties -> Info facts labels.
meta-words = Wörter
meta-characters = Zeichen
meta-counting = Wird gezählt …
meta-tagged = Markiert
meta-language = Sprache
meta-pdfa = PDF/A
meta-fast-web-view = Schnelle Webansicht
meta-yes = Ja
meta-no = Nein
# Hint pill after stripping metadata.
props-metadata-removed = Metadaten entfernt

# Properties -> Security tab.
sec-not-protected = Nicht geschützt
sec-not-protected-about = Jeder kann es öffnen, drucken, kopieren und ändern.
sec-encryption = Verschlüsselung
sec-password-to-open = Passwort zum Öffnen
sec-encrypted-metadata = Verschlüsselte Metadaten
sec-what-people-can-do = Was andere tun dürfen
sec-honour-note = Apps entscheiden selbst, ob sie diese Einschränkungen beachten.
sec-change-protection = Schutz ändern …

# Properties -> Fonts tab.
fonts-summary = { $total ->
    [one] { $total } Schrift
   *[other] { $total } Schriften
}
fonts-summary-unembedded = { $total ->
    [one] { $total } Schrift · { $unembedded } nicht eingebettet
   *[other] { $total } Schriften · { $unembedded } nicht eingebettet
}
fonts-embedded-subset = Eingebettete Teilmenge
fonts-embedded = Eingebettet
fonts-not-embedded = Nicht eingebettet
fonts-pages = Seiten { $pages }
fonts-page = Seite { $page }
fonts-empty-title = Keine Schriften
fonts-empty-about = Die Seiten enthalten keinen Text oder nur Bilder.

# Properties -> Attachments tab.
attach-empty-title = Noch keine Anhänge
attach-empty-about = Hier angehängte Dateien werden im PDF mitgeführt.
attach-add = Anhang hinzufügen …
attach-save = Anhang speichern …
attach-remove = Anhang entfernen
attach-on-page = Auf Seite { $page }
attach-added-date = Hinzugefügt am { $date }
attach-removed-hint = „{ $name }“ entfernt
attach-saved-hint = „{ $name }“ gespeichert
attach-save-failed = „{ $name }“ konnte nicht gespeichert werden
attach-add-failed = „{ $name }“ konnte nicht angehängt werden

# Properties -> Page boxes tab.
boxes-page = Seite
boxes-of = von { $total }
boxes-prev-page = Vorherige Seite
boxes-next-page = Nächste Seite
boxes-size = Größe
boxes-orientation = Ausrichtung
boxes-portrait = Hochformat
boxes-landscape = Querformat
boxes-square = Quadratisch
boxes-rotation = Drehung
boxes-media = Medienbox
boxes-crop = Zuschneidebox
boxes-trim = Endformatbox
boxes-bleed = Anschnittbox
boxes-art = Art-Box
boxes-at = bei { $x }, { $y }
boxes-same-as-crop = Wie Zuschneidebox
boxes-same-as-media = Wie Medienbox
boxes-sizes-heading = Größen in diesem Dokument
boxes-pages-range = Seiten { $range } · { $desc }
boxes-page-single = Seite { $page } · { $desc }

# Encrypt dialog: modes and granular permissions.
enc-protection = Schutz
enc-mode-open = Passwort zum Öffnen
enc-mode-restrict = Nur Einschränkungen
enc-restrict-about = Jeder kann es öffnen. Um zu ändern, was erlaubt ist, ist das Berechtigungspasswort nötig.
enc-restrict-toggle = Einschränken, was andere tun dürfen
enc-owner-password = Berechtigungspasswort
enc-owner-verify = Berechtigungspasswort bestätigen
enc-allow-heading = Anderen erlauben
enc-perm-print = Drucken
enc-perm-print-hq = In hoher Qualität drucken
enc-perm-copy = Text und Bilder kopieren
enc-perm-modify = Inhalt ändern
enc-perm-annotate = Kommentare hinzufügen
enc-perm-fill = Formulare ausfüllen
enc-perm-assemble = Seiten einfügen, drehen und löschen
enc-perm-accessibility = Mit Screenreadern lesen
enc-encrypt-metadata = Metadaten ebenfalls verschlüsseln
enc-restrict-button = Berechtigungen einschränken
enc-err-same-password = Ein anderes Passwort als das zum Öffnen verwenden.
enc-err-nothing-restricted = Nichts ist eingeschränkt. Abwählen, was nicht erlaubt sein soll.

# Flatten forms and markup dialog.
flatten-title = Formulare und Markierungen in „{ $name }“ reduzieren?
flatten-about = Sie werden Teil der Seite: nicht mehr ausfüllbar oder bearbeitbar. Widerrufen funktioniert bis zum Speichern.
flatten-forms-check = { $count ->
    [one] Formularfeld reduzieren ({ $count })
   *[other] Formularfelder reduzieren ({ $count })
}
flatten-markup-check = { $count ->
    [one] Kommentar und Markierung reduzieren ({ $count })
   *[other] Kommentare und Markierungen reduzieren ({ $count })
}
flatten-scripts-warn = Dieses Formular führt Skripte aus (Berechnungen, Prüfungen). Reduzierte Felder führen sie nicht mehr aus.
flatten-signed-warn = Die digitalen Signaturen sind danach nicht mehr gültig.
flatten-btn-both = Formulare und Markierungen reduzieren
flatten-btn-forms = Formularfelder reduzieren
flatten-btn-markup = Markierungen reduzieren
flatten-choose-one = Auswählen, was reduziert werden soll.
flatten-done-both = { $forms } Felder und { $markup } Kommentare reduziert
flatten-done-forms = { $count ->
    [one] { $count } Formularfeld reduziert
   *[other] { $count } Formularfelder reduziert
}
flatten-done-markup = { $count ->
    [one] { $count } Kommentar reduziert
   *[other] { $count } Kommentare reduziert
}

# Export pages as images & embedded images dialogs.
img-export-format = Format
img-export-resolution = Auflösung
img-export-quality = Qualität
img-export-webp-note = WebP-Bilder werden verlustfrei gespeichert.
img-export-summary-each = { $count ->
    [one] { $count } Bild · { $w } × { $h } px
   *[other] { $count } Bilder · { $w } × { $h } px pro Bild
}
img-export-summary-first = { $count } Bilder · { $w } × { $h } px für Seite { $page }
img-export-size-warn = Seite { $page } hat { $w } × { $h } px; das kann etwas dauern.
img-export-btn-one = Bild exportieren …
img-export-btn-many = { $count } Bilder exportieren …
img-export-folder-title = Ordner für die Bilder auswählen
img-export-progress = Seite { $current } von { $total } wird exportiert …
img-export-replace-title = { $count ->
    [one] { $count } Bild in „{ $folder }“ ersetzen?
   *[other] { $count } Bilder in „{ $folder }“ ersetzen?
}
img-export-replace-about = Vorhandene Dateien mit denselben Namen werden überschrieben.
img-export-replace-btn = Bilder ersetzen
img-export-done = { $count ->
    [one] { $count } Bild exportiert
   *[other] { $count } Bilder exportiert
}
img-export-show-folder = Im Ordner anzeigen
img-export-failed = Die Bilder konnten nicht exportiert werden
img-export-try-again = Erneut versuchen

embed-format-original = Original
embed-skip-small = Bilder unter 32 × 32 px überspringen
embed-counting = Bilder werden gezählt …
embed-summary = { $images ->
    [one] { $images } Bild auf { $pages } Seiten
   *[other] { $images } Bilder auf { $pages } Seiten
}
embed-summary-one-page = { $images ->
    [one] { $images } Bild auf 1 Seite
   *[other] { $images } Bilder auf 1 Seite
}
embed-empty = Keine Bilder auf diesen Seiten
embed-all-pages-btn = Aus allen Seiten exportieren
embed-export-failed = Die eingebetteten Bilder konnten nicht exportiert werden

# Split PDF dialog.
split-title = „{ $name }“ teilen
split-mode = Teilen
split-mode-count = Nach Seitenanzahl
split-mode-at = An Seiten
split-mode-bookmarks = Nach Lesezeichen
split-pages-per-file = Seiten pro Datei
split-start-at = Neue Datei beginnen bei
split-start-at-placeholder = 5, 9, 14
split-err-count = Eine Zahl von 1 bis { $max } eingeben
split-err-pages = Seitenzahlen von 2 bis { $max } eingeben
split-err-bookmarks = Dieses Dokument hat keine übergeordneten Lesezeichen.
split-unsaved-note = Enthält nicht gespeicherte Änderungen.
split-btn = { $count ->
    [one] In { $count } Datei teilen …
   *[other] In { $count } Dateien teilen …
}
split-folder-title = Ordner für die geteilten PDFs auswählen
split-replace-title = { $count ->
    [one] { $count } Datei in „{ $folder }“ ersetzen?
   *[other] { $count } Dateien in „{ $folder }“ ersetzen?
}
split-replace-btn = Dateien ersetzen
split-done = { $count ->
    [one] In { $count } Datei geteilt
   *[other] In { $count } Dateien geteilt
}
split-failed = Das Dokument konnte nicht geteilt werden

# Merge PDFs dialog & Create PDF from images.
merge-title = PDFs zusammenführen
merge-this-document = { $name } (dieses Dokument)
merge-pages-count = { $count ->
    [one] { $count } Seite
   *[other] { $count } Seiten
}
merge-remove-file = Aus der Liste entfernen
merge-add-files = Dateien hinzufügen …
merge-total = { $files } Dateien · { $pages } Seiten
merge-btn = { $count } Dateien zusammenführen
merge-err-need-two = Eine weitere Datei zum Zusammenführen hinzufügen.
merge-failed = Die PDFs konnten nicht zusammengeführt werden
merge-picker-title = PDFs zum Zusammenführen auswählen
images-to-pdf-picker-title = Bilder für ein neues PDF auswählen
images-to-pdf-done = { $count ->
    [one] PDF aus { $count } Bild erstellt
   *[other] PDF aus { $count } Bildern erstellt
}

# Trim margins (auto-crop).
trim-done = { $count ->
    [one] { $count } Seite zugeschnitten
   *[other] { $count } Seiten zugeschnitten
}
trim-done-skipped = { $count ->
    [one] { $count } Seite zugeschnitten · bei { $skipped } war nichts zuzuschneiden
   *[other] { $count } Seiten zugeschnitten · bei { $skipped } war nichts zuzuschneiden
}
trim-nothing = Auf diesen Seiten gibt es nichts zuzuschneiden

# Snapshot (region screenshot capture).
snapshot-prompt = Zum Aufnehmen eines Bereichs ziehen
snapshot-save = Speichern …
snapshot-copy = Kopieren
snapshot-close = Schließen
snapshot-copied = Bild mit { $w } × { $h } px kopiert
snapshot-saved = Schnappschuss gespeichert
snapshot-copy-failed = Das Bild konnte nicht kopiert werden
snapshot-save-failed = Der Schnappschuss konnte nicht gespeichert werden
snapshot-dpi-72 = 72 dpi
snapshot-dpi-144 = 144 dpi
snapshot-dpi-288 = 288 dpi
flatten-title-forms = Formularfelder in „{ $name }“ reduzieren?
flatten-title-markup = Markierungen in „{ $name }“ reduzieren?
embed-empty-all = Dieses PDF enthält keine eingebetteten Bilder.

## P1 vector/object-level PDF tools: impose, margins, size analyzer, watermarks, header/footer, colour spaces, greyscale, PDF/A, linearization

# File menu: export an archival PDF/A-2b copy.
save-as-pdfa = Als PDF/A speichern …
# Edit menu: arrange multiple pages per sheet or make a saddle-stitch booklet.
arrange-on-sheets = Auf Blättern anordnen …
# Edit menu: inspect and remove watermarks or stamps.
remove-watermarks = Wasserzeichen entfernen …
# Edit menu and Pages menu: add 6-slot running headers and footers.
header-footer = Kopf- und Fußzeile hinzufügen …
# Edit menu: convert pages to true vector and image greyscale.
convert-to-greyscale = In Graustufen umwandeln …
# Command palette: open Arrange on sheets in Booklet mode.
make-booklet-cmd = Broschüre erstellen …
# Command palette: open Page size in Margins mode.
add-margins-cmd = Ränder hinzufügen …
# Command palette: open Reduce file size showing the breakdown.
show-size-breakdown = Aufschlüsselung der Dateigröße anzeigen
# Command palette: open Reduce file size with Fast web view checked.
save-fast-web-view-copy = Kopie für die schnelle Webansicht speichern …
# Command palette: open Properties -> Pages scrolled to colour spaces.
show-colour-spaces = Farbenräume anzeigen
# Command palette: open Properties -> Pages scrolled to annotation counts.
show-annotation-counts = Anzahl der Anmerkungen anzeigen

# Command palette search keywords (not shown as titles; comma-separated synonyms).
kw-arrange = n-up, 2-up, 4-up, Seiten pro Blatt, Ausschießen, Broschüre, Sattelheftung
kw-margins = Seite erweitern, Anschnitt, Seitenkasten
kw-greyscale = Graustufen, Schwarz-Weiß, Monochrom
kw-fast-web = Linearisieren, für das Web optimieren
kw-pdfa = Archiv, Archivierung, PDF/A-2b, Langzeit
kw-watermarks = Wasserzeichen löschen, Stempel, Hintergrundtext
kw-header-footer = Kopfzeile, Fußzeile, Datum, Seitenzahl
kw-size = analysieren, warum so groß, belegter Speicherplatz

# Arrange on sheets (N-up and booklet) dialog.
impose-title = Auf Blättern anordnen
impose-mode = Layout
impose-mode-nup = Seiten pro Blatt
impose-mode-booklet = Broschüre
impose-per-sheet = Seiten pro Blatt
impose-binding = Bindung
impose-binding-left = Linker Rand
impose-binding-right = Rechter Rand
impose-sheet = Blatt
impose-orientation = Ausrichtung
impose-orient-portrait = Hochformat
impose-orient-landscape = Querformat
impose-booklet-orient-note = Blätter im Querformat, zwei Seiten nebeneinander.
impose-order = Reihenfolge
impose-order-row-ltr = Links nach rechts, dann nach unten
impose-order-col-ltr = Nach unten, dann nach rechts
impose-order-row-rtl = Rechts nach links, dann nach unten
impose-booklet-padding = { $blanks ->
    [one] { $pages } Seiten brauchen { $sheets } Blätter. { $blanks } Leerseite kommt ans Ende.
   *[other] { $pages } Seiten brauchen { $sheets } Blätter. { $blanks } Leerseiten kommen ans Ende.
}
impose-gutter = Bundsteg
impose-margin = Rand
impose-auto-rotate = Seiten zum Einpassen drehen
impose-pages = Seiten
impose-scope-all = Alle Seiten
impose-scope-selected = { $count ->
    [one] Ausgewählte Seite ({ $count })
   *[other] Ausgewählte Seiten ({ $count })
}
impose-scope-range = Seiten …
impose-sheet-of = Blatt { $current } von { $total }
impose-prev-sheet = Vorheriges Blatt
impose-next-sheet = Nächstes Blatt
impose-foot-nup = { $sheets ->
    [one] { $pages } Seiten auf 1 Blatt ({ $paper }, { $orient }). „Widerrufen“ stellt sie wieder her.
   *[other] { $pages } Seiten auf { $sheets } Blättern ({ $paper }, { $orient }). „Widerrufen“ stellt sie wieder her.
}
impose-foot-booklet = { $sheets ->
    [one] { $pages } Seiten auf 1 Blatt, beidseitig gedruckt. An der kurzen Kante wenden.
   *[other] { $pages } Seiten auf { $sheets } Blättern, beidseitig gedruckt. An der kurzen Kante wenden.
}
impose-btn-nup = Seiten anordnen
impose-btn-booklet = Broschüre erstellen
impose-err-number = Eine Zahl von 0 oder größer eingeben.
impose-err-tight = Die Ränder lassen keinen Platz für die Seiten. Ränder verkleinern.
impose-done-nup = { $pages } Seiten auf { $sheets } Blättern angeordnet
impose-done-booklet = Broschüre auf { $sheets } Blättern erstellt
impose-failed = Die Seiten konnten nicht angeordnet werden

# Page size dialog: Add margins mode.
size-mode-paper = Papierformat
size-mode-margins = Ränder
margin-top = Oben
margin-bottom = Unten
margin-left = Links
margin-right = Rechts
margin-link = An allen Rändern gleich
margin-content = Inhalt
margin-keep = An Ort und Stelle belassen
margin-centre = Auf der Seite zentrieren
margin-foot-same = { $count ->
    [one] { $count } Seite, von { $from } bis { $to }.
   *[other] { $count } Seiten, von { $from } bis { $to }.
}
margin-foot-mixed = Fügt { $count } Seiten Ränder hinzu.
margin-btn = Ränder hinzufügen
margin-err-number = Für jeden Rand eine Zahl von 0 oder größer eingeben.
margin-err-too-large = Seiten können nicht größer als 5.080 × 5.080 mm sein.
margin-err-zero = Für mindestens einen Rand einen Wert eingeben.
margin-done = { $count ->
    [one] Ränder auf { $count } Seite hinzugefügt
   *[other] Ränder auf { $count } Seiten hinzugefügt
}

# Reduce file size: Size breakdown & Fast web view.
size-heading = Was in dieser Datei steckt
size-readout = { $category }: { $size }, { $share } % der Datei
size-bar-now = Jetzt
size-bar-copy = Kopie
size-col-category = Kategorie
size-col-size = Größe
size-col-share = Anteil
size-col-copy = Kopie
size-cat-images = Bilder
size-cat-fonts = Schriften
size-cat-content = Inhalts-Streams
size-cat-metadata = Metadaten & XMP
size-cat-attachments = Anhänge
size-cat-annots = Anmerkungen & Formulare
size-cat-structure = Struktur
size-none = Keine
size-bytes-tip = { $bytes } Byte
size-superseded = Enthält { $size } aus { $updates } früheren Speichervorgängen, die bei jeder Stufe entfernt werden.
size-reading = Datei wird gelesen …
size-failed = Der Inhalt dieser Datei konnte nicht gelesen werden.
reduce-linearize = Schnelle Webansicht
reduce-linearize-help = Die erste Seite erscheint, bevor der Rest der Datei geladen ist.

# Remove watermarks dialog.
wm-title = Wasserzeichen entfernen
wm-select-all = Alle auswählen
wm-selected-count = { $selected } von { $total }
wm-kind-annotation = Wasserzeichen-Anmerkung
wm-kind-marked = Markiertes Wasserzeichen
wm-kind-layer = Wasserzeichen-Ebene
wm-kind-stamp = Stempel-Anmerkung
wm-kind-artwork = Wiederholte Grafik
wm-places = { $count ->
    [one] { $count } Stelle
   *[other] { $count } Stellen
}
wm-scanning = Suche nach Wasserzeichen · Seite { $current } von { $total }
wm-empty-title = Keine Wasserzeichen gefunden
wm-empty-about = Alle { $pages } Seiten wurden nach Wasserzeichen- und Stempel-Anmerkungen, markierten Wasserzeichen, Wasserzeichen-Ebenen und wiederholter blasser Grafik durchsucht.
wm-empty-add = Wasserzeichen hinzufügen …
wm-scan-failed = Die Suche nach Wasserzeichen ist fehlgeschlagen
wm-foot = { $count ->
    [one] { $count } Wasserzeichen wird von { $pages } Seiten entfernt. „Widerrufen“ stellt es wieder her.
   *[other] { $count } Wasserzeichen werden von { $pages } Seiten entfernt. „Widerrufen“ stellt sie wieder her.
}
wm-foot-none = Die Wasserzeichen auswählen, die entfernt werden sollen.
wm-btn = { $count ->
    [one] { $count } Wasserzeichen entfernen
   *[other] { $count } Wasserzeichen entfernen
}
wm-done = { $count ->
    [one] { $count } Wasserzeichen entfernt
   *[other] { $count } Wasserzeichen entfernt
}
wm-failed = Die Wasserzeichen konnten nicht entfernt werden

# Add header and footer (6-slot mode in Stamps dialog).
hf-title = Kopf- und Fußzeile hinzufügen
hf-about = Text oben und unten auf jeder Seite.
hf-position = Position
hf-words-at = Text bei { $slot }
hf-chip-date = Datum
hf-chip-page = Seite
hf-chip-pages = Seiten
hf-chip-title = Titel
hf-chip-filename = Dateiname
hf-chip-tip = Fügt { $token } ein: { $example }
hf-font = Schrift
hf-font-sans = Sans
hf-font-serif = Serif
hf-font-mono = Mono
hf-font-other = Andere Schrift …
hf-size = Größe
hf-date-style = Datumsformat
hf-from-edge = Abstand vom Rand
hf-skip-first = Erste Seite auslassen
hf-err-unknown-macro = „{ $token }“ kann nicht eingesetzt werden. Eine der Schaltflächen unten verwenden.
hf-err-empty = Mindestens an einer Stelle Text eingeben.
hf-foot = { $count ->
    [one] Auf { $count } Seite.
   *[other] Auf { $count } Seiten.
}
hf-btn = Kopf- und Fußzeile hinzufügen
hf-done = { $count ->
    [one] Kopf- und Fußzeile auf { $count } Seite hinzugefügt
   *[other] Kopf- und Fußzeile auf { $count } Seiten hinzugefügt
}

# Properties -> Pages tab: Colour spaces & Annotation counts.
props-tab-pages = Seiten
props-colour-label = Farbe
props-annots-label = Anmerkungen
props-colour-heading = Farben in diesem Dokument
props-colour-convert = In Graustufen umwandeln …
props-colour-col-space = Farbraum
props-colour-col-pages = Seiten
props-colour-col-used = Verwendet für
props-colour-output-intent = Ausgabeabsicht
props-colour-none = Keine
props-colour-images = { $count ->
    [one] Bilder ({ $count })
   *[other] Bilder ({ $count })
}
props-colour-text-drawings = Text, Zeichnungen
props-annots-heading = Anmerkungen in diesem Dokument
props-annots-col-type = Typ
props-annots-col-count = Anzahl
props-annots-empty = Keine Anmerkungen

# Save as PDF/A dialog.
pdfa-title = Als PDF/A speichern
pdfa-about = Eine Archivkopie von „{ $name }“.
pdfa-standard = Standard
pdfa-standard-value = PDF/A-2b
pdfa-fonts-ok = { $count ->
    [one] { $count } Schrift ist eingebettet
   *[other] Alle { $count } Schriften sind eingebettet
}
pdfa-fonts-none = Keine Schriften einzubetten
pdfa-fonts-missing = { $count ->
    [one] „{ $font }“ ist weder eingebettet noch auf diesem Computer vorhanden. Installieren und dann erneut prüfen.
   *[other] { $count } Schriften sind weder eingebettet noch auf diesem Computer vorhanden ({ $font }). Installieren und dann erneut prüfen.
}
pdfa-check-again = Erneut prüfen
pdfa-colour = Fügt eine sRGB-Ausgabeabsicht hinzu
pdfa-colour-kept = Behält die vorhandene Ausgabeabsicht
pdfa-transparency = Transparenz bleibt erhalten (in PDF/A-2 erlaubt)
pdfa-scripts-remove = { $count ->
    [one] 1 Skript wird entfernt
   *[other] { $count } Skripte werden entfernt
}
pdfa-scripts-none = Keine Skripte
pdfa-attachments-remove = { $count ->
    [one] 1 nicht PDF/A-konformer Anhang wird entfernt
   *[other] { $count } nicht PDF/A-konforme Anhänge werden entfernt
}
pdfa-attachments-none = Keine Anhänge zu entfernen
pdfa-password = Die Kopie hat kein Passwort
pdfa-metadata = XMP wird geschrieben
pdfa-signed-warn = Digitale Signaturen bleiben in der Archivkopie nicht gültig.
pdfa-btn = PDF/A-Kopie speichern …
pdfa-saved = „{ $name }“ gespeichert
pdfa-failed = Die PDF/A-Kopie konnte nicht gespeichert werden

# Convert to greyscale dialog.
grey-title = In Graustufen umwandeln
grey-include-markup = Auch Markierungen und Formularfelder
grey-summary = { $pages ->
    [one] Ändert { $images } Bilder und { $spaces } Farbräume auf 1 Seite. Text bleibt als Text auswählbar.
   *[other] Ändert { $images } Bilder und { $spaces } Farbräume auf { $pages } Seiten. Text bleibt als Text auswählbar.
}
grey-btn = In Graustufen umwandeln
grey-done = { $count ->
    [one] { $count } Seite in Graustufen umgewandelt
   *[other] { $count } Seiten in Graustufen umgewandelt
}
grey-failed = Die Umwandlung in Graustufen ist fehlgeschlagen
grey-already = Diese Seiten sind bereits in Graustufen.

## Standards and accessibility inspector & guided repair (#417)

# File menu: open the standards and accessibility inspector dialog.
check-accessibility = Standards und Barrierefreiheit prüfen …
# Command palette: open the standards dialog directly on the Repair pane.
repair-accessibility = Barrierefreiheit reparieren …
# Command palette keywords for check-accessibility.
check-accessibility-words = barrierefreiheit, barrierefrei, zugänglichkeit, a11y, pdf/ua, pdf/a, wcag, markiert, tags, struktur, aufbau, standards, normen, konformität, verapdf, screenreader, vorleseprogramm, prüfer, prüfung, inspektor
# Command palette keywords for repair-accessibility.
repair-accessibility-words = alternativtext, alt-text, bildbeschreibung, tags reparieren, pdf taggen, sprache, titel, dekorativ, dekoration, artefakt, a11y, pdf/ua, pdf/a, wcag, verapdf, barrierefreiheit, barrierefrei, struktur, tags
# Dialog title for check-accessibility.
a11y-title = Standards und Barrierefreiheit prüfen
# Segmented pane labels inside the dialog.
a11y-pane-findings = Befunde
a11y-pane-repair = Reparieren
# Section headers inside Findings.
a11y-sec-claims = Angaben
a11y-sec-doc = Dokument und Metadaten
a11y-sec-fonts = Schriften und Text
a11y-sec-structure = Struktur
a11y-sec-person = Braucht eine Person
# Section summary: how many checks failed in this section.
a11y-sec-fails = { $fail } von { $total } schlagen fehl
a11y-sec-all-pass = Alle { $total } bestanden
# Head strip states.
a11y-checking-pages = { $pages } Seiten werden geprüft …
a11y-head-fails = { $fail ->
    [one] 1 Prüfung schlägt fehl · { $review } persönlich zu prüfen
   *[other] { $fail } Prüfungen schlagen fehl · { $review } persönlich zu prüfen
}
a11y-head-claim-fails = { $fail ->
    [one] Gibt { $claim } an, aber 1 Prüfung schlägt fehl
   *[other] Gibt { $claim } an, aber { $fail } Prüfungen schlagen fehl
}
a11y-head-all-pass = Besteht alle { $pass } Prüfungen · { $review } persönlich zu prüfen
a11y-head-repaired = { $fixed } von { $before } fehlgeschlagenen Prüfungen behoben. Noch fehlgeschlagen: { $remaining }.
a11y-head-repaired-all = Alle fehlgeschlagenen Prüfungen behoben ({ $fixed }).
a11y-head-undone = Reparatur rückgängig gemacht.
# Claims section text.
a11y-claims-note = Was die Datei angibt zu erfüllen. Eine Angabe ist kein Beweis: Die Prüfungen unten testen, was sich hier testen lässt.
a11y-not-claimed = Nicht angegeben
a11y-claimed = { $standard } angegeben
a11y-checking = Wird geprüft …
a11y-fixed-now = Jetzt behoben
a11y-needs-person = Prüfen
a11y-go-to-page = Gehe zu Seite { $page }
a11y-show-all = Alle { $count } anzeigen
a11y-back-to-check = Zurück zur Prüfung
a11y-jump-pill = Seite { $page }, { $item }
# Repair pane head strip & automatic fixes.
a11y-repair-head = { $auto ->
    [one] Behebt 1 fehlgeschlagene Prüfung. { $guided } brauchen deine Angaben.
   *[other] Behebt { $auto } fehlgeschlagene Prüfungen. { $guided } brauchen deine Angaben.
}
a11y-repair-signed-warn = Die Reparatur ändert das signierte Dokument: Die Signaturen weisen es dann als geändert aus.
a11y-auto = Struktur und Metadaten reparieren
a11y-auto-note = Ändert das Aussehen der Seiten nicht und schreibt nie Alternativtext.
a11y-what-changes = Was sich ändert ({ $count })
a11y-chg-mark-tagged = Das Dokument als markiert kennzeichnen
a11y-chg-display-title = Titel statt Dateinamen anzeigen
a11y-chg-tabs = { $count ->
    [one] Tab-Reihenfolge auf 1 Seite der Struktur folgen lassen
   *[other] Tab-Reihenfolge auf { $count } Seiten der Struktur folgen lassen
}
a11y-chg-xmp = Titel und Sprache in die XMP-Metadaten kopieren
a11y-chg-build-tree = Strukturbaum aus dem Seitenlayout aufbauen
a11y-chg-repair-tree = Übergeordneten Strukturbaum reparieren
a11y-chg-tag-text = { $count ->
    [one] 1 nicht markierten Textabschnitt in Lesereihenfolge markieren
   *[other] { $count } nicht markierte Textabschnitte in Lesereihenfolge markieren
}
a11y-chg-artifacts = { $count ->
    [one] 1 nicht markierte Grafik als Dekoration kennzeichnen
   *[other] { $count } nicht markierte Grafiken als Dekoration kennzeichnen
}
a11y-chg-link-annots = { $links } Links und { $forms } Formularfelder in die Struktur einbinden
a11y-chg-headings = { $count ->
    [one] 1 übersprungene Überschriftenebene neu nummerieren
   *[other] { $count } übersprungene Überschriftenebenen neu nummerieren
}
# Guided fixes: title, language, figures.
a11y-guided-title = Dokumenttitel
a11y-use-heading = „{ $text }“ verwenden
a11y-title-empty-err = Titel eingeben oder das Feld leer lassen.
a11y-guided-lang = Dokumentsprache
a11y-lang-placeholder = z. B. en-US
a11y-lang-invalid = „{ $tag }“ ist keine Sprachkennung. Sprachkennungen enthalten Bindestriche, wie en-US.
a11y-lang-unknown = Keine gängige Sprachkennung. Sie wird so geschrieben, wie du sie eingibst.
a11y-figures-heading = Abbildungen ohne Alternativtext ({ $count })
a11y-figure-label = Seite { $page } · Abbildung { $index }
a11y-figure-placeholder = Beschreibe, was diese Abbildung zeigt
a11y-decorative = Dekorativ
a11y-decorative-note = Wird von Screenreadern übersprungen.
a11y-alt-weak = Beschreibe, was die Abbildung zeigt, nicht, dass es ein Bild ist.
# Repair pane actions & empty/error states.
a11y-apply = { $count ->
    [one] 1 Korrektur anwenden
   *[other] { $count } Korrekturen anwenden
}
a11y-apply-step = Eine Korrektur auswählen oder eine Abbildung beschreiben, um sie anzuwenden.
a11y-repaired = { $count ->
    [one] Barrierefreiheit repariert: 1 Prüfung behoben
   *[other] Barrierefreiheit repariert: { $count } Prüfungen behoben
}
a11y-repair-failed = Barrierefreiheit konnte nicht repariert werden
a11y-nothing-title = Nichts zu reparieren
a11y-nothing-about = Alle Prüfungen, die sich hier beheben lassen, sind bestanden.
a11y-show-findings = Befunde anzeigen
a11y-perms-blocked = Die Berechtigungen dieser Datei lassen keine Änderungen zu.
a11y-check-failed-title = Diese Datei konnte nicht geprüft werden
a11y-check-failed-about = Ihre Struktur konnte nicht gelesen werden.
a11y-check-again = Erneut prüfen
# Properties -> Info: Standards summary row.
props-standards = Standards
props-standards-check = Prüfen …
props-standards-summary-fails = { $fail ->
    [one] { $claim } · { $tagged } · 1 Prüfung schlägt fehl
   *[other] { $claim } · { $tagged } · { $fail } Prüfungen schlagen fehl
}
props-standards-summary-pass = { $claim } · { $tagged } · besteht { $pass } Prüfungen
props-standards-none-claimed = Keine angegeben
props-standards-tagged = markiert
props-standards-not-tagged = nicht markiert
a11y-title-placeholder = Dokumenttitel hinzufügen

switch-vertical-tabs = Zu vertikalen Tabs wechseln
switch-horizontal-tabs = Zu horizontalen Tabs wechseln
collapse-tab-rail = Vertikale Tab-Leiste einklappen
expand-tab-rail = Vertikale Tab-Leiste ausklappen
tabs-on-top = Tabs oben
tabs-on-side = Tabs an der Seite
tab-position = Tab-Position
new-tab-group = Neue Tab-Gruppe
add-new-tab-group = Zu neuer Tab-Gruppe hinzufügen
add-to-group = Zur Gruppe hinzufügen
remove-from-group = Aus Gruppe entfernen
collapse-tab-group = Gruppe einklappen
expand-tab-group = Gruppe ausklappen
rename-tab-group = Gruppe umbenennen …
change-group-color = Farbe ändern
ungroup-tabs = Gruppierung aufheben
close-tab-group = Gruppe schließen
open-in-group = In Gruppe öffnen
# Desktop: the + on a tab group's chip, a new tab (the start screen) in that group.
new-tab-in-group = Neuer Tab in Gruppe
tab-group-name = Gruppenname
resize-tab-rail = Größe der vertikalen Tab-Leiste ändern
group-teal = Türkis
group-blue = Blau
group-purple = Violett
group-pink = Rosa
group-red = Rot
group-orange = Orange
group-yellow = Gelb
group-green = Grün
plugins-title = Plugins
plugins-about = Plugins laufen lokal. Wenn du ein Plugin aktivierst, werden die unten aufgeführten Berechtigungen erteilt.
plugins-import = Plugin importieren …
plugins-invalid = Dieses Plugin konnte nicht importiert werden. Prüfe Format, Größe und Kennung.
plugins-fault = Dieses Plugin wurde angehalten. Prüfe seine Berechtigungen, bevor du es erneut versuchst.
plugins-disabled = Aus
plugins-enabled = An
plugins-running = Läuft
plugins-reload = Plugin neu laden
plugins-remove = Plugin entfernen
plugins-run = Befehl ausführen
plugins-read = Dokumentdetails und Auswahl lesen
plugins-edit = Änderungen vorschlagen, die du bestätigen kannst
plugins-ui = Steuerelemente anzeigen
plugins-shader = Eine Tuscheoberfläche rendern
plugins-gpu = Offscreen-Grafik verwenden
plugins-storage = Lokale Einstellungen behalten
plugins-preview = Vorschau zeichnen
plugins-busy = Die Vorschau wird noch gerendert. Versuche es gleich noch einmal.
plugins-style = Signaturstil
plugins-standard = Standard
plugins-output = Text erzeugen, den du kopieren oder speichern kannst
plugins-save-text = Text speichern …
plugins-save-failed = Dieser Text konnte nicht gespeichert werden. Wähle eine andere Datei und versuche es erneut.
plugins-import-hint = Wähle ein einzelnes TOML-Paket oder markiere plugin.toml, main.js und eine optionale shade.wgsl zusammen.
plugins-result = Plugin-Ergebnis
plugins-truncated = Nur der erste Teil der Auswahl ist enthalten.
plugins-apply = Änderungen anwenden
plugins-ocr = Text erkennen
plugins-image = Bild speichern …
plugins-go = Gehe zu Seite
plugins-cancel = Abbrechen
plugins-stale = Die Seite hat sich geändert. Führe das Plugin erneut aus.
plugins-failed = Die Änderungen konnten nicht angewendet werden. Prüfe die Seite und versuche es erneut.
plugins-replay = Wiederholen
plugins-hand = Handschrift
plugins-material = Tinte
plugins-color = Farbe
plugins-annotations-read = Anmerkungen lesen
plugins-outline-read = Gliederung lesen
plugins-page-text = Seitentext lesen
plugins-links-resolve = Links auflösen
plugins-page-preview = Seitenvorschau lesen
plugins-export-text = Text erzeugen, den du kopieren oder speichern kannst
plugins-export-image = Ein Bild exportieren
plugins-metadata-propose = Metadatenänderungen vorschlagen, die du bestätigen kannst
plugins-ocr-request = Texterkennung anfordern
plugins-page-shader = Eine Seite schattieren
plugins-pdf-query = PDF-Seitendetails abfragen
plugins-page-overlay = Overlays auf der Seite zeichnen
plugins-vector-recipe = Vektorgrafiken vorschlagen, die du bestätigen kannst
plugins-table-compute = Tabellen aus Seiteninhalt berechnen
plugins-image-failed = Das Bild konnte nicht gespeichert werden. Wähle eine andere Datei und versuche es erneut.
plugins-ocr-failed = Text auf dieser Seite konnte nicht erkannt werden. Versuche es erneut.
sign-material = Tintenart
sign-plain = Einfach
sign-blood = Flüssiges Blut
sign-watercolor = Aquarell
sign-fountain = Füller
sign-ballpoint = Kugelschreiber
sign-handwriting = Handschrift
sign-slash = Slash
sign-cursive = Business
sign-print = Kursiv
sign-loose = Locker
sign-vintage = Vintage
sign-replay = Erneut abspielen
sign-ink-error = Tinteneffekt konnte nicht erzeugt werden. Stattdessen „Standard“ wählen.

cert-command = Mit Zertifikat signieren…
cert-title = Mit Zertifikat signieren
cert-about = Eine Kopie von „{ $name }“ signieren. Das Original bleibt unverändert.
cert-source = Zertifikatsquelle
cert-file = PKCS#12-Datei
cert-card = Karte oder Token
cert-private = Private Zertifikate entsperren
cert-token-hint = Wähle einen Token aus, um seine Zertifikate zu entsperren. Beim Signieren musst du die PIN eventuell erneut eingeben.
cert-pin-needed = Gib die PIN des Tokens ein.
cert-bad-url = Gib eine HTTP- oder HTTPS-URL ohne Benutzernamen oder Passwort ein.
cert-open-failed = Signaturzertifikat konnte nicht geöffnet werden. Prüfe die Datei und das Passwort.
cert-module = Wähle eine vertrauenswürdige PKCS#11-Bibliothek deines Karten- oder Tokenanbieters. Sie wird auf diesem Computer ausgeführt.
cert-pick = Zertifikat
cert-issuer = Ausgestellt von { $issuer } · Gültig bis { $date }
cert-pin = Token-PIN
cert-field = Signaturfeld
cert-new = Neues Feld erstellen
cert-root = Vertrauenswürdiges Stammzertifikat wählen…
cert-save = Signieren und sichern…
cert-filename = { $name } signiert.pdf
cert-failure = Kopie konnte nicht signiert werden. { $error }
cert-reason = Grund (optional)
cert-location = Ort (optional)
cert-details = Angaben zur unterzeichnenden Person auf der Seite anzeigen
cert-artwork = Signaturbild
cert-no-art = Keins
cert-add-time = Vertrauenswürdigen Zeitstempel hinzufügen
cert-server = Zeitstempelserver
cert-custom = Benutzerdefinierter Server…
cert-url = URL des Zeitstempelservers
cert-no-eligible = Keine geeigneten Signaturzertifikate gefunden. Wähle ein gültiges Zertifikat, das das Signieren von Dokumenten erlaubt.
cert-store-empty = Keine Signaturzertifikate gefunden
cert-keychain-hint = Erstelle oder importiere ein Signaturzertifikat in der Schlüsselbundverwaltung und prüfe dann erneut.
cert-windows-hint = Importiere ein Signaturzertifikat mit seinem privaten Schlüssel in „Eigene Zertifikate“ und prüfe dann erneut.
cert-open-keychain = Schlüsselbundverwaltung öffnen
cert-open-windows = Zertifikatverwaltung öffnen
cert-check-again = Erneut prüfen
cert-store-failed = Die Zertifikatverwaltung konnte nicht geöffnet werden. Versuche, sie manuell zu öffnen.
cert-changed = Das Dokument wurde geändert. Öffne den Signaturdialog erneut, um es zu prüfen.
cert-encrypted = Ein passwortgeschütztes PDF kann nicht signiert werden. Entferne das Passwort und signiere dann eine Kopie.
cert-about-field = Das Feld „{ $field }“ in einer Kopie von „{ $name }“ signieren.
cert-time-privacy = Der Server erhält einen Hashwert der Signatur und für einen Archivzeitstempel zusätzlich einen des Dokuments. Die PDF bleibt auf diesem Gerät.

signatures-title = Signaturen
signature-details = Signaturdetails
signature-view-cert = Zertifikat anzeigen
signature-view-version = Signierte Version anzeigen
signature-version = Signierte Version
signature-checking = Signaturen werden geprüft…
signature-empty = Dieses Dokument enthält keine Signaturen.
signature-read-failed = Signaturen konnten nicht geprüft werden. Öffne das gespeicherte PDF erneut und versuche es noch einmal.
signature-changed = Das Dokument enthält nicht gespeicherte Änderungen. Öffne eine gespeicherte Kopie erneut, um ihre Signaturen zu prüfen.
signature-preview-failed = Die signierte Version konnte nicht angezeigt werden.
signature-intact = Signierter Inhalt ist unverändert
signature-tampered = Signierter Inhalt wurde geändert
signature-invalid = Signaturprüfung fehlgeschlagen
signature-unsupported = Nicht unterstützte Signatur
signature-later = Neuere Versionen vorhanden
signature-latest = Keine neueren Versionen
signature-coverage-unknown = Unklar, welche Versionen die Signatur abdeckt
signature-signer = Unterzeichnende Person
signature-pdf-time = Zeitangabe im PDF
signature-cms-time = Zeitangabe der unterzeichnenden Person
signature-time = Signaturzeitpunkt
signature-timestamp = Zeitstempel
signature-provider = Zeitstempelanbieter
signature-verified-time = Verifizierte Zeit
signature-absent = Kein Zeitstempel
signature-verified = Verifiziert
signature-failed = Fehlgeschlagen
signature-unknown = Unbekannt
signature-unchecked = Nicht geprüft
signature-not-supported = Nicht unterstützt
signature-valid-at-timestamp = Zum Zeitpunkt des Zeitstempels gültig
signature-valid-at-signing = Zum angegebenen Zeitpunkt gültig
signature-valid-now = Derzeit gültig
signature-permitted = Erlaubt das Signieren von Dokumenten
signature-trust = Vertrauen in die unterzeichnende Person
signature-trusted = Vertrauenswürdig
signature-untrusted = Nicht vertrauenswürdig
signature-root = Vertrauenswürdiges Stammzertifikat wählen…
signature-root-hint = Wähle nur für diese Prüfung ein Stammzertifikat im PEM-Format, dem du vertraust. Die Vertrauenseinstellungen des Systems bleiben unverändert.
signature-root-failed = Das Stammzertifikat konnte nicht gelesen werden. Wähle ein Zertifikat im PEM-Format.
signature-revocation = Widerruf
signature-issuer = Aussteller
signature-serial = Seriennummer
signature-start = Gültig ab
signature-end = Gültig bis
signature-fingerprint = SHA-256-Fingerabdruck
signature-embedded = Eingebettete Zertifikate
signature-yes = Ja
signature-no = Nein
signature-reason = Grund
signature-location = Ort
signature-contact = Kontakt

sig-panel-view = Signaturen anzeigen
sig-panel-compare = Versionen vergleichen
sig-panel-current = Aktuelle Version
sig-panel-missing = Keine Seite in dieser Version
sig-panel-bytes = Bytebereiche
sig-panel-changes = Erlaubte Änderungen
sig-panel-none = Keine
sig-panel-forms = Formulare ausfüllen und signieren
sig-panel-notes = Formulare ausfüllen, signieren und kommentieren
sig-panel-system = Mit einem Stammzertifikat des Systems geprüft.
sig-panel-explicit = Mit dem gewählten Stammzertifikat geprüft.
sig-panel-usage = Das Zertifikat erlaubt keine Dokumentsignaturen.
sig-panel-expired = Ein Zertifikat in der Kette ist abgelaufen.
sig-panel-future = Ein Zertifikat in der Kette ist noch nicht gültig.
sig-panel-self = Das Zertifikat ist selbstsigniert.
sig-panel-roots = Keine Stammzertifikate im System verfügbar.
sig-panel-invalid = Die Zertifikatskette konnte nicht geprüft werden.
sig-panel-root = Das Stammzertifikat ist nicht vertrauenswürdig.
sig-panel-intermediate = Ein Zwischenzertifikat fehlt.
sig-panel-issuer = Der Aussteller ist unbekannt.

web-sign-verify = Signaturen prüfen
web-sign-save = Signieren und herunterladen…
web-sign-key = Privaten Schlüssel wählen…
web-sign-pem = Enthält die PEM-Datei keinen privaten Schlüssel, wähle eine separate Schlüsseldatei.
web-sign-invisible = Ohne sichtbare Markierung signieren
web-sign-local = Die Signatur wird in diesem Browser erstellt. PDF und privater Schlüssel bleiben auf diesem Gerät.

cert-sign-new-local = Lokal
cert-sign-new-signer = Lokaler Unterzeichner
cert-sign-new-local-hint = Erstellen Sie ein selbstsigniertes Testzertifikat nur für diese Kopie. Andere vertrauen ihm nicht automatisch.
cert-sign-new-local-cert = Lokales selbstsigniertes Zertifikat
cert-sign-new-generate = Zertifikat erstellen
cert-sign-new-formats = Wählen Sie eine PKCS#12-, PEM- oder DER-Datei. Für PEM und DER können Sie einen separaten privaten Schlüssel auswählen.
cert-sign-new-key = Separaten privaten Schlüssel wählen…
cert-sign-new-kind = Signaturtyp
cert-sign-new-approve = Dokument genehmigen
cert-sign-new-lock = Zertifizieren: keine Änderungen (P1)
cert-sign-new-forms = Zertifizieren: Formulare und Signaturen zulassen (P2)
cert-sign-new-notes = Zertifizieren: Formulare, Signaturen und Kommentare (P3)
cert-sign-new-crls = Sperrlisten hinzufügen…
cert-sign-new-lt = Fügen Sie für die Langzeitvalidierung aktuelle DER-Sperrlisten für die Zertifikatsketten des Unterzeichners und des Zeitstempeldienstes hinzu.
cert-sign-new-archive = Archivzeitstempel hinzufügen
cert-sign-new-name-limit = Geben Sie einen Namen mit bis zu 45 Zeichen ein.
cert-sign-new-crl-limit = Wählen Sie bis zu 64 Sperrlisten mit insgesamt höchstens 32 MiB aus.

sig-panel-trailing = Auf die signierte Version folgen ungeprüfte Daten
sig-panel-forbidden = Spätere Änderungen sind nicht zulässig
sig-panel-permitted = Spätere Änderungen sind zulässig
sig-panel-unclear = Zulässigkeit späterer Änderungen unklar
sig-panel-good = Nicht widerrufen
sig-panel-revoked = Widerrufen
sig-panel-ltv = Langzeitvalidierung
sig-panel-root-hint = Wähle ein vertrauenswürdiges PEM- oder DER-Stammzertifikat nur für diese Prüfung. Die Systemeinstellungen bleiben unverändert.

web-sign-format = PEM- oder DER-Datei

sig-diff-revisions = Spätere Versionen
sig-diff-fields = Geänderte Felder
sig-diff-locked = Geänderte gesperrte Felder
sig-diff-content = Seiteninhalt
sig-diff-evidence = Prüfdaten
sig-diff-other = Weitere Änderungen

synctex-section = SyncTeX
synctex-enabled = SyncTeX-Integration
synctex-enabled-about = Erlaubt LaTeX-Editoren, zu Zeilen in diesem PDF und zurück zur Quelle zu springen.
synctex-editor = TeX-Editor
synctex-editor-about = Öffnet die Quellzeile hinter einer Stelle auf der Seite.
synctex-editor-args = Editor-Argumente
synctex-editor-args-about = %file, %line und %column stehen für die Quelle; %file muss ein eigenes Argument sein.
synctex-jump-to-source = Zur TeX-Quelle springen
synctex-no-editor = Die Quelle konnte nicht geöffnet werden: Es ist kein TeX-Editor gewählt.
synctex-editor-failed = Die Quelle konnte nicht im TeX-Editor geöffnet werden.
synctex-no-match = Keine TeX-Quelle passt zu dieser Stelle auf der Seite.
synctex-editor-choose = Wählen…
synctex-editor-other = Anderer…
synctex-editor-program = Editor-Programm
synctex-editor-program-about = Sein Name oder der Pfad dorthin.
synctex-choose-editor = Editor wählen
synctex-confirm-title = { $name } im TeX-Editor öffnen?
synctex-confirm-body = { $name } liegt außerhalb des Ordners dieses Dokuments.
synctex-confirm-open = Im Editor öffnen
