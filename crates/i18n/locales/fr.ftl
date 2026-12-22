# Français: the interface translated from en.ftl (crates/i18n).

language-name = Français
open = Ouvrir…
open-recent = Ouvrir un fichier récent
close-tab = Fermer l’onglet
cancel = Annuler
close = Fermer
copy-as-markdown = Copier en Markdown
copy = Copier
select-all = Tout sélectionner
fit-width = Ajuster à la largeur
fit-page = Ajuster à la page
zoom-percent = { $percent } %
reveal-finder = Afficher dans le Finder
reveal-explorer = Afficher dans l’Explorateur de fichiers
reveal-folder = Afficher dans le dossier
done = Terminé
open-a-pdf = Ouvrir un PDF
tab-opening = Ouverture
tab-failed = Ouverture impossible
tab-edited = Modifié
tab-attention = Attention requise
tabs = Onglets
main-menu = Menu principal
close-other-tabs = Fermer les autres onglets
close-tabs-right = Fermer les onglets à droite
duplicate-tab = Dupliquer l’onglet
mute-tab = Couper le son de l'onglet
unmute-tab = Réactiver le son de l'onglet
sidebar = Barre latérale
goto-of = sur { $count }
go-to-page-help = Aller à la page
zoom-out-help = Zoom arrière
zoom = Zoom
zoom-in-help = Zoom avant
find = Rechercher
find-invalid = Motif non valide
find-no-matches = Aucun résultat
find-hit-page = page { $page }
previous-match = Résultat précédent
next-match = Résultat suivant
replace-with = Remplacer par
replace-match = Remplacer
replace-all = Tout remplacer
replace-done = Remplacées : { $count }
replace-refused = Non remplacées : { $count }
replace-failed = Remplacement impossible
replace-toggle = Remplacer
replace-menu = Remplacer…
replace-skipped-layout = { $count ->
    [one] { $count } occurrence n’a pas pu être remplacée sans modifier la mise en page de sa ligne
   *[other] { $count } occurrences n’ont pas pu être remplacées sans modifier la mise en page de leurs lignes
}
replace-skipped-lines = { $count ->
    [one] { $count } occurrence s’étend sur deux lignes
   *[other] { $count } occurrences s’étendent sur deux lignes
}
replace-skipped-styles = { $count ->
    [one] { $count } occurrence mêle plusieurs styles de texte
   *[other] { $count } occurrences mêlent plusieurs styles de texte
}
replace-skipped-text = { $count ->
    [one] { $count } occurrence se trouve dans un texte qu’on ne peut pas encore modifier
   *[other] { $count } occurrences se trouvent dans un texte qu’on ne peut pas encore modifier
}
replace-skipped-other = { $count ->
    [one] { $count } occurrence n’a pas pu être remplacée proprement
   *[other] { $count } occurrences n’ont pas pu être remplacées proprement
}
replace-pages = { $count ->
    [one] page { $pages }
   *[other] pages { $pages }
}
outline = Plan
add-bookmark = Ajouter un signet
generate-outline = Générer le plan
filter = Filtrer
filter-outline-label = Filtrer le plan
outline-no-matches = Aucune entrée ne correspond.
outline-looking = Recherche des titres…
outline-empty = Aucun signet. Ajoutez-en un pour la page affichée ({ $keys }), ou générez un plan à partir des titres.
collapse = Réduire
expand = Développer
outline-row-matches = Correspond
recent = Récents
start-drop-hint = Déposez des fichiers ici ou appuyez sur { $keys }
start-scan = Numériser…
start-new-blank = Document vierge
start-try-sample = Essayer l’exemple
start-drop-pdfs = Déposez des PDF ici
start-open-another = Ouvrir un autre
start-or-press = ou appuyez sur { $keys }
start-more-recent = { $count ->
    [one] { $count } autre dans Ouvrir un fichier récent
   *[other] { $count } autres dans Ouvrir un fichier récent
}
start-recent-detail = { $folder } · { $pages } p.
start-recent-pages = { $count ->
    [one] { $count } page
   *[other] { $count } pages
}
cant-open = Impossible d’ouvrir { $name }
open-missing = Le fichier n’est plus là. Il a peut-être été déplacé, renommé ou supprimé.
open-denied = Vous n’avez pas l’autorisation de lire ce fichier.
open-folder = Ceci est un dossier, pas un PDF.
open-empty = Le fichier est vide.
open-not-pdf = Ce fichier n’est pas un PDF.
open-damaged = Le fichier est endommagé et ne peut pas être réparé.
open-truncated = Le fichier est tronqué : aucune de ses pages ne figure dans la partie présente.
open-unreadable = Le fichier n’a pas pu être lu.
open-details = Détails
open-hide-details = Masquer les détails
open-in-split-view = Ouvrir en vue partagée
choose-a-document = Choisir un document
this-document = Ce document
swap-sides = Permuter les côtés
stack-top-and-bottom = Empiler l’un au-dessus de l’autre
side-by-side = Côte à côte
separate-views = Vues séparées
close-left-pane = Fermer le volet gauche
close-right-pane = Fermer le volet droit
close-top-pane = Fermer le volet supérieur
close-bottom-pane = Fermer le volet inférieur
split-right-ahead = { $count ->
    [one] Le volet droit a { $count } page d’avance
    [many] Le volet droit a { $count } de pages d’avance
   *[other] Le volet droit a { $count } pages d’avance
}
split-left-ahead = { $count ->
    [one] Le volet gauche a { $count } page d’avance
    [many] Le volet gauche a { $count } de pages d’avance
   *[other] Le volet gauche a { $count } pages d’avance
}
split-bottom-ahead = { $count ->
    [one] Le volet inférieur a { $count } page d’avance
    [many] Le volet inférieur a { $count } de pages d’avance
   *[other] Le volet inférieur a { $count } pages d’avance
}
split-top-ahead = { $count ->
    [one] Le volet supérieur a { $count } page d’avance
    [many] Le volet supérieur a { $count } de pages d’avance
   *[other] Le volet supérieur a { $count } pages d’avance
}
split-pane-of = { $n } sur 2
split-other-pane = Afficher l’autre volet
compare-with = Comparer avec…
compare = Comparer
compare-with-current-tab = Comparer avec l’onglet actuel
stop-comparing = Arrêter la comparaison
next-change = Modification suivante
previous-change = Modification précédente
change-n-of = { $n } sur { $count }
changes-count = { $count ->
    [one] { $count } modification
    [many] { $count } de modifications
   *[other] { $count } modifications
}
no-differences = Aucune différence
comparing = Comparaison…
comparing-percent = Comparaison… { $percent } %
little-in-common = Ces documents ont peu en commun
changes = Modifications
changes-kinds = Ajouts : { $added } · Suppressions : { $deleted } · Modifications : { $changed } · Déplacements : { $moved }
old-side = Ancien
new-side = Nouveau
synced-by-content = Synchronisé par le contenu
only-in-new = Uniquement dans le nouveau
not-in-new = Absent du nouveau
page-moved = Déplacée
page-changed = Page modifiée
page-only-in-new = Page uniquement dans le nouveau
page-not-in-new = Page absente du nouveau
drawing-changed = Dessin modifié
field-changed = { $name } : « { $old } » → « { $new } »
comment-changed = Annotation modifiée : { $name }
words-replaced = « { $old } » → « { $new } »
words-moved = « { $text } » déplacé
words-added = { $count ->
    [one] { $count } mot ajouté
    [many] { $count } de mots ajoutés
   *[other] { $count } mots ajoutés
}
words-added-text = « { $text } » ajouté
words-deleted = { $count ->
    [one] { $count } mot supprimé
    [many] { $count } de mots supprimés
   *[other] { $count } mots supprimés
}
words-deleted-text = « { $text } » supprimé
change-map-page = Page { $page } · { $count ->
    [one] { $count } modification
    [many] { $count } de modifications
   *[other] { $count } modifications
}
settings = Réglages
troubleshooting = Dépannage
debug-logs = Journaux de débogage
debug-logs-about = Plus de détails dans le journal, pour aider à trouver un problème
log-file = Fichier journal
log-not-written = Non écrit : il n’y a pas de dossier de journaux
menu-file = Fichier
menu-edit = Édition
menu-view = Présentation
menu-bookmarks = Signets
menu-window = Fenêtre
save = Enregistrer
save-as = Enregistrer sous…
save-repaired-copy = Enregistrer une copie réparée…
reduce-file-size = Réduire la taille du fichier…
encrypt = Chiffrer…
properties = Propriétés…
save-as-pdf = Enregistrer au format PDF…
print = Imprimer…
export = Exporter
export-text = Texte…
export-markdown = Markdown…
export-word = Word…
export-excel = Excel…
export-as-text = Exporter au format texte
export-as-markdown = Exporter au format Markdown
export-as-word = Exporter au format Word
export-as-excel = Exporter au format Excel
export-pages = Pages
export-pages-all = Toutes
export-pages-current = Page affichée
export-pages-range = Plage
export-range = Pages à exporter
export-range-example = 1-5, 8
export-range-invalid = { $count ->
    [one] Saisissez les pages sous la forme 1-5, 8 (le document contient { $count } page).
    [many] Saisissez les pages sous la forme 1-5, 8 (le document contient { $count } de pages).
   *[other] Saisissez les pages sous la forme 1-5, 8 (le document contient { $count } pages).
}
export-images = Enregistrer les images dans un dossier à côté du fichier
export-page-marks = Marquer le début des pages
export-front-matter = Ajouter les informations du document en tête du fichier
export-layout = Disposition
export-layout-paragraphs = Paragraphes
export-layout-lines = Lignes comme sur la page
export-layout-keep = Conserver la disposition
export-form-feeds = Séparer les pages par des sauts de page
export-sheets = Feuilles
export-sheets-table = Par tableau
export-sheets-page = Par page
export-sheets-document = Une feuille
export-ocr = Reconnaître le texte des pages numérisées
export-button = Exporter…
export-working = Export en cours…
export-failed = Impossible d’exporter : { $error }
settings-menu = Réglages…
undo = Annuler
redo = Rétablir
rotate-left = Pivoter à gauche
rotate-right = Pivoter à droite
duplicate-pages = Dupliquer les pages
delete-pages = Supprimer les pages
insert-blank-page = Insérer une page vierge
insert-from-file = Insérer depuis un fichier…
extract-pages = Extraire les pages…
crop = Recadrer…
page-size = Format de page…
sign = Signer…
stamp = Filigrane…
number-pages = Numéroter les pages…
add-image = Ajouter une image…
find-menu = Rechercher…
find-next = Rechercher le suivant
find-previous = Rechercher le précédent
zoom-in = Zoom avant
zoom-out = Zoom arrière
automatic-layout = Disposition automatique
single-page = Une page
two-pages = Deux pages
page-grid = Grille de pages
cover-page-alone = Page de couverture seule
right-to-left = De droite à gauche
go-to-page = Aller à la page…
back = Précédent
forward = Suivant
toggle-sidebar = Afficher/Masquer la barre latérale
pages = Pages
customize-toolbar = Personnaliser la barre d’outils…
split-view = Vue partagée
toggle-split-view = Afficher/Masquer la vue partagée
close-pane = Fermer le volet
sync-scrolling = Synchroniser le défilement
match-pages = Aligner les pages
rename-bookmark = Renommer le signet
delete-bookmark = Supprimer le signet
delete-bookmarks = { $count ->
    [one] Supprimer { $count } signet
   *[other] Supprimer { $count } signets
}
set-bookmark-to-current-view = Définir le signet sur la vue actuelle
indent-bookmark = Indenter le signet
outdent-bookmark = Désindenter le signet
expand-all = Tout développer
collapse-all = Tout réduire
filter-outline = Filtrer le plan
generate-outline-from-contents = Générer un plan à partir du sommaire
generate-outline-from-headings = Générer un plan à partir des titres
use-generated-outline = Utiliser le plan généré
discard-generated-outline = Ignorer le plan généré
show-next-tab = Afficher l’onglet suivant
show-previous-tab = Afficher l’onglet précédent
exit = Quitter
quit = Quitter
tools-add = Ajouter { $name }
reset-to-default = Réinitialiser
page-layout = Disposition de la page
pages-per-row = Pages par rangée
pages-per-row-auto = Auto
colour = Couleur
colour-yellow = Jaune
colour-green = Vert
colour-blue = Bleu
colour-purple = Violet
colour-red = Rouge
colour-black = Noir
colour-white = Blanc
markup-highlight = Surligner
markup-underline = Souligner
markup-strike-through = Barrer
markup-note = Note
markup-rectangle = Rectangle
markup-ellipse = Ellipse
markup-fill = Remplissage
markup-fill-none = Aucun
markup-arrow = Flèche
markup-line = Ligne
markup-line-width = Épaisseur du trait
markup-redact = Masquer
markup-edit-text = Modifier le texte
markup-text-size = Taille
markup-text-font = Police
markup-text-box = Zone de texte
markup-move-left = Déplacer à gauche
markup-move-right = Déplacer à droite
markup-move-up = Déplacer vers le haut
markup-move-down = Déplacer vers le bas
markup-delete-note = Supprimer la note
page-n = Page { $n }
page-failed = Impossible d’afficher cette page
page-incomplete = Impossible de dessiner la page entière. Essayez une résolution plus basse.
pages-duplicate = Dupliquer
pages-delete = Supprimer
pages-extract = Extraire…
pages-field = Pages
scope-this-page = Cette page
scope-all = Toutes
scope-odd = Impaires
scope-even = Paires
scope-range = Plage
crop-apply-to = Appliquer à
crop-misses-pages = Le cadre ne couvre pas ces pages
crop-needs-box = Tracez d’abord un cadre sur la page
crop-note = Le recadrage masque ce qui est hors du cadre. Masquer supprime le contenu.
crop-fit-to-content = Ajuster au contenu
crop-reset = Réinitialiser
crop-button = Recadrer
crop-button-help = Entrée. Masque ce qui est hors du cadre ; Masquer supprime le contenu
page-size-title = Format de page
page-size-about = Place les pages sur un autre papier. Mises à l’échelle pour tenir, elles restent entières ; à leur taille d’origine, ce qui dépasse du nouveau bord est masqué.
page-size-size = Format
paper-letter = US Letter
paper-legal = US Legal
paper-custom = Personnalisé
page-size-width = Largeur
page-size-height = Hauteur
page-size-unit = Unité
page-size-content = Contenu
page-size-scale-to-fit = Mettre à l’échelle
page-size-keep-centred = Conserver la taille et centrer
page-size-note = { $count ->
    [one] Sur { $count } page. Chaque page conserve son orientation.
    [many] Sur { $count } de pages. Chaque page conserve son orientation.
   *[other] Sur { $count } pages. Chaque page conserve son orientation.
}
page-size-invalid = Saisissez une largeur et une hauteur comprises entre ¼ de pouce et 200 pouces
page-size-change = Modifier le format
save-changes = Enregistrer les modifications apportées à « { $name } » ?
save-changes-about = Vos modifications seront perdues si vous ne les enregistrez pas.
dont-save = Ne pas enregistrer
file-changed = Une autre app a modifié « { $name } »
file-changed-about = Vos modifications non enregistrées sont toujours là. Enregistrez une copie pour conserver les deux versions, ou enregistrez quand même pour remplacer la version de l’autre app par la vôtre.
save-copy = Enregistrer une copie…
save-anyway = Enregistrer quand même
discard-changes = Ignorer les modifications
file-missing = « { $name } » a été déplacé ou supprimé. Vos modifications non enregistrées sont toujours là : enregistrez une copie pour les conserver.
journal-failed = L’espace de stockage est plein : les modifications non enregistrées ne peuvent pas être protégées. Libérez de l’espace.
password-changes-body = « { $name } » a été déplacé ou supprimé, mais vos modifications non enregistrées sont conservées. Saisissez son mot de passe pour les récupérer.
save-as-title = Enregistrer sous
save-repaired-copy-title = Enregistrer une copie réparée
repaired-copy-name = { $name } (réparé).pdf
repaired-notice = Ce fichier était endommagé. { $app } l’a réparé pour l’affichage ; le fichier sur le disque n’a pas été modifié.
insert-dialog-title = Insérer des pages depuis
extract-dialog-title = Extraire les pages vers
extract-file-name = { $name } (pages).pdf
add-image-title = Ajouter une image
images-filter = Images
untitled = Sans titre
untitled-n = Sans titre { $n }
cant-edit = Impossible de modifier { $name } : { $error }
cant-show-edit = Impossible d’afficher la modification : { $error }
needs-a-page = Un document doit contenir au moins une page
cant-insert = Impossible d’insérer { $name } : { $error }
cant-save = Impossible d’enregistrer { $name } : { $error }
save-as-open-elsewhere = le fichier est ouvert dans un autre onglet avec des modifications non enregistrées
not-saved-appended = Non enregistré : { $name } aurait été complété, et non réécrit
not-saved-doesnt-open = Non enregistré : le résultat ne s’ouvre pas ({ $error })
not-saved-page-count = { $got ->
    [one] Non enregistré : le résultat contient { $got } page au lieu de { $want }
    [many] Non enregistré : le résultat contient { $got } de pages au lieu de { $want }
   *[other] Non enregistré : le résultat contient { $got } pages au lieu de { $want }
}
not-saved-redactions = { $count ->
    [one] Non enregistré : { $count } caractère subsiste sous les masquages (« { $sample } »)
    [many] Non enregistré : { $count } de caractères subsistent sous les masquages (« { $sample } »)
   *[other] Non enregistré : { $count } caractères subsistent sous les masquages (« { $sample } »)
}
not-saved-unchecked = Non enregistré : le résultat n’a pas pu être vérifié ({ $error })
cant-read = Impossible de lire { $name } : { $error }
cant-add = Impossible d’ajouter { $name } : { $error }
cant-add-images = Impossible d’ajouter les images : { $error }
cant-make-from-images = Impossible de créer un document à partir des images : { $error }
outline-still-reading = Le plan est en cours de lecture ; réessayez dans un instant.
outline-no-contents = Aucune page de sommaire avec des liens n’a été trouvée pour créer un plan.
outline-no-headings = Aucun titre n’a été trouvé pour créer un plan.
outline-cant-make = Impossible de créer un plan : { $error }
apply = Appliquer
size-mb = { $size } Mo
size-kb = { $size } Ko
size-bytes = { $count ->
    [one] { $count } octet
    [many] { $count } d’octets
   *[other] { $count } octets
}
month-1 = janv.
month-2 = févr.
month-3 = mars
month-4 = avr.
month-5 = mai
month-6 = juin
month-7 = juil.
month-8 = août
month-9 = sept.
month-10 = oct.
month-11 = nov.
month-12 = déc.
date = { $day } { $month } { $year }
date-time = { $date } à { $time }
reduce-title = Réduire la taille du fichier
reduce-about = Une copie plus légère de « { $name } », vérifiée pour s’ouvrir avec toutes ses pages.
reduce-lossless = Sans perte
reduce-balanced = Équilibrée
reduce-smallest = Minimale
reduce-compression = Compression
reduce-lossless-about = Les flux sont compactés et recompressés ; les pages restent exactement identiques.
reduce-balanced-about = En plus : les images dont la résolution dépasse 150 dpi sont réduites et enregistrées au format JPEG, adaptées à la lecture et à l’impression.
reduce-smallest-about = En plus : les images dont la résolution dépasse 72 dpi sont réduites et enregistrées au format JPEG de moindre qualité, pour l’écran.
reduce-working = Calcul de la taille…
reduce-cant = Compression impossible : { $error }
reduce-no-smaller = { $size } actuellement ; la compression ne permettrait pas de réduire la taille.
reduce-smaller = { $before } → { $after }, { $percent } % de moins
reduce-target = Taille cible
reduce-target-about = La copie la plus fine qui tient sous la taille choisie : les images sont réduites et enregistrées en JPEG juste ce qu’il faut, jamais sous 72 dpi.
reduce-target-sizes = Taille maximale
reduce-target-other = Autre taille
reduce-target-invalid = Saisissez une taille comme 2 Mo ou 500 Ko
reduce-target-met = { $before } → { $after }, { $percent } % de moins, sous { $target }
reduce-target-already = { $size } actuellement ; déjà sous { $target }.
reduce-target-missed = La plus petite copie lisible fait { $after }, encore au-dessus de { $target }
reduce-signed = La réduction supprime la signature numérique ; « Enregistrer la copie » conserve le fichier signé.
reduce-unsaved-kept = Vos modifications non enregistrées sont conservées avec la copie.
reduce-save-copy = Enregistrer la copie…
reduce-save-title = Enregistrer la copie réduite
reduce-file-name = { $name } (réduit).pdf
result-page-count = { $got ->
    [one] le résultat compte { $got } page au lieu de { $want }
    [many] le résultat compte { $got } de pages au lieu de { $want }
   *[other] le résultat compte { $got } pages au lieu de { $want }
}
result-doesnt-open = le résultat ne s’ouvre pas ({ $error })
cant-write = Impossible d’écrire { $name } : { $error }
not-saved = Non enregistré : { $error }
encrypt-title = Chiffrer « { $name } »
encrypt-about = Toute personne qui l’ouvrira devra saisir le mot de passe (AES-256). Un mot de passe oublié ne peut pas être récupéré.
encrypt-button = Chiffrer
password = Mot de passe
password-verify = Vérifier
password-dialog-about = « { $name } » nécessite un mot de passe pour s’ouvrir. Saisissez-en un nouveau pour le modifier, ou supprimez-le pour que tout le monde puisse l’ouvrir.
password-change = Modifier le mot de passe
password-remove = Supprimer le mot de passe
password-needed = Saisissez un mot de passe.
passwords-differ = Les mots de passe ne correspondent pas.
password-locked = { $name } est verrouillé
password-agent-waiting = { $agent } attend pour l’ouvrir. Votre mot de passe reste dans { $app }.
password-didnt-work = Ce mot de passe n’a pas fonctionné
password-show = Afficher le mot de passe
password-hide = Masquer le mot de passe
password-unlock = Déverrouiller
password-protected-about = Saisissez son mot de passe pour l’ouvrir.
properties-title = Propriétés
meta-title = Titre
meta-author = Auteur
meta-subject = Sujet
meta-keywords = Mots-clés
meta-application = Application
meta-producer = Producteur
meta-created = Créé
meta-modified = Modifié
meta-pdf-version = Version PDF
meta-size = Taille
meta-password-yes = Oui (AES)
meta-password-none = Aucun
number-pages-title = Numéroter les pages
number-pages-about = Numéros de page ou numéros Bates pour les productions juridiques, apposés sur les pages.
stamp-title = Filigrane
stamp-about = Un filigrane sur les pages, ou un tampon sur un bord.
stamp-add = Ajouter un filigrane
stamp-style = Style
stamp-format = Format
stamp-position = Position
stamp-size = Taille
stamp-opacity = Opacité
stamp-text = Texte
stamp-prefix = Préfixe
stamp-start-at = Commencer à
stamp-digits = Chiffres
stamp-page-numbers = Numéros de page
stamp-bates = Bates
stamp-watermark = Filigrane
stamp-stamp = Tampon
stamp-format-page = Page { $n }
stamp-format-of = { $n } sur { $pages }
stamp-text-help = Les codes { $page }, { $pages } et { $file } sont remplacés automatiquement.
at-top-left = En haut à gauche
at-top = En haut
at-top-right = En haut à droite
at-left = Gauche
at-centre = Centre
at-right = Droite
at-bottom-left = En bas à gauche
at-bottom = En bas
at-bottom-right = En bas à droite
stamp-all-pages = Toutes les pages
stamp-selected-pages = { $count ->
    [one] { $count } page sélectionnée
    [many] { $count } de pages sélectionnées
   *[other] { $count } pages sélectionnées
}
stamp-preview = Aperçu
stamp-on-pages = { $count ->
    [one] Sur { $count } page.
    [many] Sur { $count } de pages.
   *[other] Sur { $count } pages.
}
stamp-start-invalid = La valeur de « Commencer à » doit être un nombre entier.
stamp-digits-invalid = Le nombre de chiffres doit être compris entre 1 et 12.
stamp-text-needed = Saisissez le texte du tampon.
stamp-source = Filigrane issu de
stamp-image-title = Choisir une image
stamp-image-needed = Choisissez d’abord une image.
stamp-rotation = Rotation
stamp-behind = Derrière le contenu de la page
clear = Effacer
sign-help = Signer
sign-signatures = Signatures
sign-click-where = Cliquez à l’endroit où placer la signature
sign-signature-n = Signature { $n }
sign-place = Placer sur une page
sign-delete = Supprimer la signature
sign-create = Créer une signature…
sign-new-title = Nouvelle signature
sign-new-about = Dessinez-la, saisissez-la ou utilisez-en une image. Elle est placée sur la page telle que vous la voyez ici.
sign-from = Signature issue de
sign-draw = Dessiner
sign-type = Saisir
sign-image = Image
sign-here = Signez ici
sign-pad = Zone de signature
sign-typed-empty = Votre nom, en guise de signature
sign-image-empty = Une photo ou une numérisation de votre signature sur papier clair
sign-ink = Encre
sign-name = Nom
sign-your-name = Votre nom
sign-image-note = Le papier est retiré ; seule l’encre est placée.
sign-choose-image = Choisir une image…
sign-choose-image-title = Choisir une image de signature
sign-kept-here = Conservée uniquement sur cet ordinateur.
sign-save = Enregistrer la signature
sign-need-drawing = Dessinez d’abord votre signature dans la zone.
sign-need-name = Saisissez d’abord votre nom.
sign-need-image = Choisissez d’abord une image de votre signature.
sign-no-folder = Aucun dossier ne permet de conserver les signatures sur cet ordinateur.
sign-cant-keep = Impossible de conserver la signature : { $error }
sign-cant-use = Impossible d’utiliser { $name } : { $error }
redact-drag = Faites glisser pour marquer une zone
redact-marked = { $count ->
    [one] { $count } zone marquée
    [many] { $count } de zones marquées
   *[other] { $count } zones marquées
}
redact-mark-hit = Marquer
redact-mark-hit-help = Marquer le résultat de recherche actuel
redact-mark-all = Tout marquer ({ $count })
redact-mark-all-help = Marquer tous les résultats de recherche
redact-apply-ellipsis = Appliquer les masquages…
redact-confirm = { $count ->
    [one] Appliquer { $count } masquage ?
    [many] Appliquer { $count } de masquages ?
   *[other] Appliquer { $count } masquages ?
}
redact-about = Le texte, les pixels d’image et les annotations sous les zones marquées sont supprimés et recouverts de noir. Une fois que vous enregistrez, ils disparaissent du fichier ; d’ici là, Annuler les rétablit.
redact-apply = Appliquer les masquages
form-certified = Ce document est certifié : remplir son formulaire peut invalider la certification
form-certified-locked = Ce document est certifié contre toute modification : remplir son formulaire invalide la certification
redact-pictures = Là où un élément ne peut pas être supprimé exactement, cette partie de la page devient une image.
redact-hidden = { $count ->
    [one] Un signet ou une propriété du document contient aussi le texte marqué.
    [many] { $count } de signets ou propriétés du document contiennent aussi le texte marqué.
   *[other] { $count } signets ou propriétés du document contiennent aussi le texte marqué.
}
redact-remove-hidden = Le supprimer également à ces endroits
redact-not-applied = Non appliqué.
redact-not-applied-because = Non appliqué : { $error }
redact-unchecked = Non appliqué : le résultat n’a pas pu être vérifié ({ $error }).
redact-left = { $count ->
    [one] Non appliqué : { $count } caractère sous les marques n’a pas pu être supprimé (« { $sample } »). Le texte est peut-être dessiné d’une manière que l’outil de masquage ne peut pas encore réécrire.
    [many] Non appliqué : { $count } de caractères sous les marques n’ont pas pu être supprimés (« { $sample } »). Le texte est peut-être dessiné d’une manière que l’outil de masquage ne peut pas encore réécrire.
   *[other] Non appliqué : { $count } caractères sous les marques n’ont pas pu être supprimés (« { $sample } »). Le texte est peut-être dessiné d’une manière que l’outil de masquage ne peut pas encore réécrire.
}
text-cant-set = Impossible de composer { $chars } : ni { $font } ni les polices standard ne le permettent
text-box-cant-set = Impossible de composer { $chars } : aucune police de cet ordinateur ne le contient
text-substituted = La police { $font } intégrée ne contient pas { $chars } : { $other } est utilisée à la place
text-embedded = { $font } (intégrée)
text-not-embedded = { $font } (non intégrée : les lecteurs utilisent la leur)
text-past-edge = Dépasse le bord du texte qui l’entoure
text-click-block-mac = Cliquez sur un paragraphe ou une ligne pour en modifier le texte ; avec ⌥, une seule ligne
text-click-block = Cliquez sur un paragraphe ou une ligne pour en modifier le texte ; avec { $alt }, une seule ligne
text-line-only = Modifié ligne par ligne : { $why }
text-split = Scinder avant cette ligne
text-join = Joindre au suivant
text-wont-fit = Ne tient pas dans l’espace en dessous
text-fit = Ajuster ({ $size } pt)
text-fit-none = Même un dixième plus petit, ça ne tient pas
text-overlap = Laisser chevaucher
text-close-up = Refermer l’espace
signed-notice = Signatures numériques détectées, non vérifiées. Modifier le contenu des pages les invalide.
signed-save-about = Enregistrer ces modifications invalidera les signatures numériques. Enregistrez une copie pour conserver l’original signé.
signed-copy-name = { $name } (copie).pdf
ok = OK
saved-at = Enregistré à { $time }
window-title-edited = { $name } — Modifié — { $app }
save-failed = Impossible d’enregistrer « { $name } »
save-failed-about = Le fichier est dans son état d’origine, et vos modifications sont toujours là (et conservées au cas où l’application se fermerait). Réessayez ou enregistrez une copie ailleurs.
recovery-title = Restaurer les modifications non enregistrées ?
recovery-about = { $app } s’est fermé avant que ces modifications soient enregistrées. La restauration les ouvre non enregistrées, pour que vous puissiez les vérifier, les annuler ou les enregistrer ; les fichiers ne sont pas modifiés tant que vous n’enregistrez pas.
recovery-changes-from = { $count ->
    [one] { $count } modification datant de { $time }
    [many] { $count } de modifications datant de { $time }
   *[other] { $count } modifications datant de { $time }
}
recovery-restore = Restaurer
recovery-restore-anyway = Restaurer quand même
recovery-discard = Ignorer
recovery-file-changed = Le fichier a été modifié depuis. Certaines modifications risquent de ne plus s’y appliquer.
recovery-file-missing = Le fichier a été déplacé ou supprimé.
recovery-partial-title = Certaines modifications n’ont pas pu être restaurées
recovery-failed-title = Les modifications n’ont pas pu être restaurées
recovery-reason-page = la page { $page } n’existe plus
recovery-reason-gone = une note, une image, un texte ou un champ modifié ne figure plus dans le fichier
recovery-reason-changed = le fichier a été modifié depuis
recovery-reason-unreadable = le fichier ne peut pas être ouvert
recovery-own-changes = { $name } a ses propres modifications : enregistrez-les ou ignorez-les, puis restaurez les autres
recovery-cant = Impossible de restaurer les modifications apportées à { $name } : { $error }
recovery-none-apply = Aucune modification ne s’applique à { $name } dans son état actuel
recovery-none-apply-because = Aucune modification ne s’applique à { $name } dans son état actuel ({ $error })
recovery-some-apply = { $all ->
    [one] Modification restaurée : { $done } sur { $all } ; le reste ne s’applique pas au fichier dans son état actuel ({ $error }).
    [many] Modifications restaurées : { $done } sur { $all } ; les autres ne s’appliquent pas au fichier dans son état actuel ({ $error }).
   *[other] Modifications restaurées : { $done } sur { $all } ; les autres ne s’appliquent pas au fichier dans son état actuel ({ $error }).
}
ocr-preparing = Préparation de la reconnaissance de texte (première exécution)…
ocr-running = Reconnaissance du texte…
ocr-failed = Le texte de cette page n’a pas pu être reconnu
ocr-web-downloading = Téléchargement de la reconnaissance de texte
ocr-web-downloading-size = Téléchargement de la reconnaissance de texte { $loaded } / { $total }
ocr-web-recognising = Reconnaissance de la page { $done } sur { $total }
ocr-web-preparing = Préparation du PDF consultable · { $done } sur { $total }
ocr-web-saving = Enregistrement du PDF consultable
ocr-web-download-failed = Impossible de télécharger la reconnaissance de texte
ocr-web-offline = Vérifiez votre connexion Internet et réessayez.
ocr-web-damaged = Un fichier est arrivé endommagé.
ocr-web-page-failed = Impossible de lire cette page
ocr-web-save-failed = Impossible d’enregistrer le PDF consultable
ocr-web-find = Reconnaître le texte
ocr-recognize-all = Reconnaître toutes les pages
ocr-recognize-page = Reconnaître le texte de cette page
ocr-save-searchable = Enregistrer un PDF consultable…
ocr-models-row-title = Modèles de reconnaissance
ocr-models-download = Télécharger
ocr-models-try-again = Réessayer
ocr-models-ready = Téléchargés
ocr-models-percent = { $percent } %
ocr-models-downloading = Téléchargement de la reconnaissance de texte… { $percent } %
ocr-models-failed = Impossible de télécharger la reconnaissance de texte : { $reason }. Réessayez dans les Réglages.
ocr-models-row-failed = Impossible de télécharger : { $reason }.
ocr-models-offline = pas de connexion Internet
ocr-models-stopped = le téléchargement s’est interrompu (curl { $code })
ocr-models-no-curl = curl n’est pas installé
ocr-models-damaged = un fichier est arrivé endommagé
link-not-opened = { $address } (non ouvert)
open-dialog-title = Ouvrir un PDF
key-ctrl = Ctrl
key-alt = Alt
print-orientation = Choisir l’orientation d’impression
print-orientation-about = Le mode automatique fait pivoter chaque page pour l’adapter au papier. Modifier l’orientation dans la fenêtre d’impression désactive ce mode pour cette impression.
print-auto-orientation = Choisir automatiquement l’orientation d’impression
print-preparing = Préparation de l’impression…
print-refused = Ce document n’autorise pas l’impression
print-unavailable = L’impression n’est pas encore disponible sur ce système ; utilisez Enregistrer au format PDF
print-no-dialog = Aucune boîte de dialogue d’impression sur ce bureau : enregistrez au format PDF, puis imprimez ce fichier
print-no-portal = Aucune boîte de dialogue d’impression (portail du bureau)
print-failed = L’impression a échoué
print-failed-about = Vérifiez l’imprimante et réessayez, ou enregistrez au format PDF
cant-print = Impossible d’imprimer { $name }
print-document = Document
print-save-title = Enregistrer au format PDF
print-file-name = { $name } (impression).pdf
print-same-file = Choisissez un autre nom : il s’agit du document lui-même
print-cant-save = Impossible d’enregistrer { $name } au format PDF
print-markups = Commentaires et annotations
print-as-image = Imprimer comme image
print-on = Activé
print-off = Désactivé
general = Général
language = Langue
language-about = Menus, boutons et messages de l’application
# Settings > General: saves edits to the file they came from once editing pauses (off by default).
auto-save = Enregistrer les modifications automatiquement
auto-save-about = Quelques secondes après la fin de vos modifications, elles sont enregistrées dans leur fichier. Les nouveaux documents, les PDF signés et les masquages attendent toujours Enregistrer.
language-system = Par défaut du système
language-system-is = Par défaut du système ({ $name })
cut = Couper
paste = Coller
learn-spelling = Apprendre l’orthographe
no-guesses = Aucune suggestion
spellcheck = Vérifier l’orthographe
spellcheck-languages = Langues du correcteur
minimize = Réduire
maximize = Agrandir
restore = Restaurer
window-zoom = Zoom
bring-all-to-front = Tout ramener au premier plan
start-dictation = Démarrer la dictée…
emoji-and-symbols = Émoticônes et symboles
about-app = À propos de { $app }
services = Services
hide-app = Masquer { $app }
hide-others = Masquer les autres
show-all = Tout afficher
quit-app = Quitter { $app }
more-nested-lines = { $count ->
    [one] { $count } ligne imbriquée de plus
    [many] { $count } de lignes imbriquées de plus
   *[other] { $count } lignes imbriquées de plus
}
open-link = Ouvrir le lien
copy-link = Copier le lien
save-image-as = Enregistrer l’image sous…
copy-image = Copier l’image
copy-image-address = Copier l’adresse de l’image
sounds = Sons
sounds-play = Activer les sons
sounds-play-about = Des sons courts et discrets, à quelques moments.
sounds-agent = Un agent prend ou rend la main
sounds-agent-about = Des notes montantes quand un agent commence à travailler dans une fenêtre, descendantes quand il termine ou est arrêté.
sounds-beep = Bips des scripts
sounds-beep-about = Le son d’alerte du système quand un script d’un document demande un bip.
scripts-setting = Exécuter les scripts des documents
scripts-setting-about = Les formulaires peuvent vérifier la saisie, calculer des totaux et poser des questions. Les scripts s’exécutent isolés : ils n’accèdent pas à vos fichiers, et une impression ou un lien vous est toujours demandé d’abord.
scripts-off-notice = Ce document contient des scripts et les scripts des documents sont désactivés : certains de ses champs peuvent ne pas réagir.
scripts-stopped-notice = Les scripts de ce document sont arrêtés : certains de ses champs peuvent ne pas réagir.
scripts-failed-notice = Les scripts de ce document se sont arrêtés : l’un d’eux a duré trop longtemps ou utilisé trop de mémoire.
scripts-turn-on = Activer
script-alert-title = Message de « { $file } »
script-response-title = « { $file } » demande
script-from-document = De ce document — pas de { $app }
script-password-hint = Votre réponse va au script de ce document, pas à { $app }.
script-continue = Continuer
script-dont-continue = Ne pas continuer
scripts-stop = Arrêter les scripts
script-answer = Votre réponse
scripts-paused = Ce document a ouvert trop de dialogues : ses scripts sont en pause.
scripts-resume = Reprendre
script-link-title = Ouvrir { $host } ?
script-link-about = Les scripts de ce document veulent ouvrir { $link }.
# Under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
script-link-leak-warning = Cette adresse contient du texte de votre formulaire ({ $fields }). L’ouvrir partagera ces données avec { $host }.
script-link-refused = Ce document a tenté d’ouvrir un lien qui n’est pas une adresse web ou e-mail. Il n’a pas été ouvert.
script-reset-title = Effacer les champs du formulaire ?
script-reset-about = Les scripts de ce document demandent d’effacer ce qui a été rempli. Vous pourrez l’annuler.
script-reset = Effacer les champs
script-launch-refused = Ce document a tenté d’ouvrir un autre fichier ou une autre application. Il n’a pas été ouvert.
action-submit-auto-refused = Ce document a tenté d’envoyer automatiquement le formulaire à { $host }. Rien n’a été envoyé.
action-submit-http-refused = Ce document a tenté d’envoyer le formulaire à { $host } sans chiffrement. Rien n’a été envoyé.
action-submit-private-refused = Ce document a tenté d’envoyer le formulaire à une adresse locale ou privée ({ $host }). Rien n’a été envoyé.
action-submit-scheme-refused = Ce document a tenté d’envoyer le formulaire à une adresse non prise en charge. Rien n’a été envoyé.
submit-title = Envoyer le formulaire à { $host } ?
submit-about = Ce document veut envoyer les données du formulaire à { $url }.
submit-fields-heading = Champs à envoyer ({ $format })
submit-fields-empty = Aucun champ rempli.
submit-whole-heading = Ce qui est envoyé
submit-whole-pdf = Le document entier (PDF)
submit-format-html = Formulaire HTML
submit-format-fdf = FDF
submit-format-xfdf = XFDF
submit-send = Envoyer le formulaire
submit-sending = Envoi du formulaire à { $host }…
submit-sent = Formulaire envoyé à { $host } (HTTP { $status }).
submit-http-error = Impossible d’envoyer le formulaire à { $host }. Le serveur a renvoyé HTTP { $status }.
submit-network-error = Impossible d’envoyer le formulaire à { $host }. Vérifiez votre connexion et réessayez.
submit-private-error = Le formulaire n’a pas été envoyé à { $host }. L’adresse pointe vers un réseau local ou privé.
submit-web-cors-error = Impossible de confirmer que { $host } a reçu le formulaire. Ce site n’autorise pas l’envoi de formulaires depuis un navigateur web.
field-invalid = Ce champ n’accepte pas ce qui a été saisi. Modifiez-le, ou appuyez sur Échap pour revenir en arrière.
shortcuts-title = Raccourcis clavier
shortcuts-search = Rechercher des raccourcis
shortcuts-no-match = Aucune commande ne correspond.
shortcuts-reset-all = Tout réinitialiser
shortcuts-reset-one = Rétablir le raccourci par défaut
shortcuts-type = Saisissez un raccourci
shortcuts-none = Aucun
shortcuts-row-label = Raccourci pour { $command } : { $keys }
shortcuts-set-by-macos = Défini par macOS
shortcuts-click-to-change = Cliquez, puis saisissez le nouveau raccourci
shortcuts-hint = { $esc } annule, { $backspace } efface
shortcuts-swap = Permuter
shortcuts-bad-key = Utilisez une lettre, un chiffre ou une touche de fonction : cette touche ne sert qu’à saisir un caractère disponible sur certains claviers seulement.
shortcuts-add-mods-mac = Ajoutez ⌘, ⌃ ou ⌥.
shortcuts-add-mods = Ajoutez { $ctrl } ou { $alt }.
shortcuts-taken-system = { $keys } est réservé au système ({ $owner }).
shortcuts-taken-command = { $keys } est attribué à { $command }, dans { $scope }. Permuter les deux ?
shortcuts-moves-around = { $keys } sert à se déplacer dans la fenêtre (Échap, Tab, F6) et ne peut pas être un raccourci.
previous-shortcut = Raccourci précédent
next-shortcut = Raccourci suivant
show-tab-n = Afficher l’onglet { $n }
show-last-tab = Afficher le dernier onglet
sys-windows-itself = Windows
sys-the-desktop = le bureau
sys-hide = Masquer
sys-minimize-all = Tout réduire
sys-spotlight = Spotlight
sys-input-sources = Sources de saisie
sys-app-switcher = Sélecteur d’applications
sys-window-switcher = Sélecteur de fenêtres
sys-force-quit = Forcer à quitter
sys-screenshot = Capture d’écran
sys-log-out = Fermer la session
sys-lock-screen = Verrouiller l’écran
sys-full-screen = Plein écran
sys-dock = Dock
sys-voiceover = VoiceOver
sys-task-switcher = Sélecteur de tâches
sys-windows = Windows
sys-close-window = Fermer la fenêtre
sys-window-menu = Menu Fenêtre
sys-start = Démarrer
sys-task-manager = Gestionnaire des tâches
sys-windows-security = Sécurité Windows
sys-context-menu = Menu contextuel
sys-system-areas = Zones système
sys-unmaximize = Restaurer
sys-move-window = Déplacer la fenêtre
sys-resize-window = Redimensionner la fenêtre
sys-power-off = Éteindre
sys-terminal = Terminal
sys-workspaces = Espaces de travail
about-tagline = Un lecteur PDF rapide, gratuit et natif.
about-version = Version { $version }
about-copy-version = Copier la version
about-copied = Copié
about-built-on = { $count ->
    [one] Conçu avec hayro, vello, Rune et une autre crate open source.
    [many] Conçu avec hayro, vello, Rune et { $count } d’autres crates open source.
   *[other] Conçu avec hayro, vello, Rune et { $count } autres crates open source.
}
about-website = Site web
about-source = Code source
about-licence = Licence
about-acknowledgements = Remerciements
about-icon = Icône de { $app }
about-licence-text = { $app } est un logiciel libre, sous licence MIT ou Apache 2.0, au choix.
about-crates = { $count ->
    [one] Conçu avec une crate open source, sous sa propre licence :
    [many] Conçu avec { $count } de crates open source, chacune sous sa propre licence :
   *[other] Conçu avec { $count } crates open source, chacune sous sa propre licence :
}
about-back = À propos
check-for-updates = Rechercher les mises à jour
restart-to-update = Redémarrer pour mettre à jour
updates = Mises à jour
updates-app-version = { $app } { $version }
updates-about = Les nouvelles versions se téléchargent en arrière-plan et s’installent au redémarrage.
updates-web-about = Les nouvelles versions se téléchargent en arrière-plan ; Mettre à jour maintenant recharge la page avec la nouvelle version, après vous avoir demandé quoi faire des modifications non enregistrées.
updates-checking = Recherche de mises à jour…
updates-current = { $app } est à jour.
updates-downloading = Téléchargement de la version { $version }…
updates-percent = { $percent } %
updates-ready-title = Une nouvelle version de { $app } est prête
updates-out-title = Une nouvelle version de { $app } est disponible
updates-read-only = La version { $version } est disponible. { $app } ne peut pas se remplacer à son emplacement actuel : téléchargez-le et placez-le dans le dossier Applications.
updates-not-installed = La version { $version } est disponible. Cette copie n’a pas été installée par le programme d’installation de { $app } et ne peut donc pas se remplacer : téléchargez la nouvelle version.
updates-switch = La version { $version } est la plus récente du canal { $channel }. Si vous changez de canal, elle sera téléchargée et s’installera au redémarrage.
updates-switch-to = Passer à { $channel } { $version }
updates-failed-title = Impossible de rechercher les mises à jour
updates-failed = Impossible de rechercher les mises à jour : { $error }
updates-web-incomplete = la nouvelle version n’a pas été téléchargée entièrement
updates-try-again = Réessayer
updates-source = Cette copie a été compilée à partir du code source ; elle ne recherche donc pas les mises à jour.
updates-disabled = Les mises à jour sont désactivées pour cette session.
updates-managed = Votre organisation gère les mises à jour sur cet ordinateur.
update-channel = Canal de mise à jour
update-channel-about = Le canal Stable reçoit les versions testées ; le canal Dev reçoit chaque modification dès son intégration, plusieurs fois par jour.
update-channel-stable = Stable
update-channel-dev = Dev
update-now = Mettre à jour maintenant
download-update = Télécharger la mise à jour
updates-downloading-short = Téléchargement de la mise à jour…
updates-downloading-percent = Téléchargement : { $percent } %
updates-available = La version { $version } est disponible.
updates-ready-quit = La version { $version } s’installera lorsque vous quitterez ou redémarrerez l’application. Vos documents ouverts seront restaurés.
updates-ready-ask = La version { $version } est prête. Redémarrez pour l’installer ; vos documents ouverts seront restaurés.
updates-ready-now = La version { $version } s’installe maintenant. Vos documents ouverts seront restaurés.
updates-ready-unsaved = La version { $version } s’installera dès que vos modifications seront enregistrées. Vos documents ouverts seront restaurés.
updates-download-auto = Télécharger automatiquement les mises à jour
updates-download-auto-about = Lorsque cette option est désactivée, chaque nouvelle version vous est signalée et se télécharge lorsque vous choisissez « Mettre à jour maintenant ».
updates-install = Installer les mises à jour
updates-install-about = Les modifications non enregistrées ne sont jamais perdues : il vous est d’abord demandé de les enregistrer.
updates-install-quit = Quand je quitte ou redémarre
updates-install-ask = Me demander
updates-install-now = Immédiatement si tout est enregistré
scan-new = Nouveau depuis le scanner…
scan-insert = Insérer depuis le scanner…
scan-row = Numérisation
scan-scanner = Scanner
scan-add-address = Ajouter par adresse…
scan-source = Source
scan-feeder = Chargeur
scan-glass = Vitre
scan-two-sided = Recto verso
scan-options = Options de numérisation
scan-button = Numériser
scan-next-page = Numériser la page suivante
scan-stop = Arrêter
scan-continue = Continuer
scan-try-again = Réessayer
scan-done = Terminé
scan-back-sides = Numériser les versos
scan-back-sides-hint = Les versos ? Retournez la pile telle qu’elle est sortie.
scan-backs-reversed = Versos inversés
scan-rescan-last = Renumériser la dernière page
scan-looking = Recherche de scanners…
scan-connecting = Connexion…
scan-warming-up = Préchauffage…
scan-paper-loaded = Papier chargé
scan-feeder-empty = Chargeur vide
scan-on-glass = Placez la page sur la vitre
scan-next-on-glass = Placez la page suivante sur la vitre
scan-scanning-page = Numérisation de la page { $page }
scan-size = { $count ->
    [one] Une page · { $size }
    [many] { $count } de pages · { $size }
   *[other] { $count } pages · { $size }
}
scan-none-found = Aucun scanner trouvé
scan-help = Vous ne trouvez pas votre scanner ?
scan-help-title = Vous ne trouvez pas votre scanner ?
scan-help-on = Est-il allumé et connecté à ce réseau ? Pour un scanner USB : est-il branché ?
scan-help-driver = La plupart des scanners réseau n’ont besoin d’aucun pilote. Les scanners de documents (ScanSnap, fi, Canon DR) nécessitent celui de leur fabricant.
scan-help-address = Vous pouvez aussi l’ajouter à l’aide de l’adresse affichée sur son panneau ou dans la liste de votre routeur.
scan-help-looking = Recherche en cours : un scanner qui apparaît est sélectionné automatiquement.
scan-address-title = Adresse du scanner
scan-address-hint = Son adresse IP ou son URL, telle qu’affichée sur son panneau ou par votre routeur.
scan-address-add = Ajouter
scan-address-failed = Aucun scanner ne répond à cette adresse.
scan-jam = Bourrage papier. Dégagez-le, remettez le reste des feuilles en place et appuyez sur Continuer.
scan-jam-after = Bourrage papier après la page { $page }. Dégagez-le, remettez le reste des feuilles en place et appuyez sur Continuer.
scan-double-feed = Deux feuilles ont peut-être été entraînées ensemble après la page { $page }.
scan-cover-open = Le capot du scanner est ouvert.
scan-no-paper = Le chargeur est vide.
scan-in-use = Scanner utilisé par une autre session ({ $owner }).
scan-busy = Le scanner est occupé.
scan-offline = { $name } ne répond pas.
scan-failed = Numérisation interrompue : { $reason }
scan-count = { $fronts } rectos, { $backs } versos : vérifiez l’ordre.
scan-replaces = La prochaine numérisation remplacera la page { $page }.
scan-replaces-pages = La prochaine numérisation remplacera les pages { $first } et { $last }.
scan-blanks = { $count ->
    [one] Une page vierge supprimée
    [many] { $count } de pages vierges supprimées
   *[other] { $count } pages vierges supprimées
}
scan-restore = Restaurer
scan-untitled = Numérisation { $date } { $time }
scan-saving-waits = { $count ->
    [one] Reconnaissance du texte avant l’enregistrement · une page restante
    [many] Reconnaissance du texte avant l’enregistrement · { $count } de pages restantes
   *[other] Reconnaissance du texte avant l’enregistrement · { $count } pages restantes
}
scan-colour = Couleur
scan-colour-auto = Auto
scan-colour-colour = Couleur
scan-colour-grey = Gris
scan-colour-bw = N&B
scan-paper = Format du papier
scan-paper-auto = Auto
scan-paper-a4 = A4
scan-paper-letter = US Letter
scan-paper-legal = US Legal
scan-resolution = Résolution
scan-dpi = { $dpi } dpi
scan-straighten = Redresser et recadrer
scan-upright = Remettre les pages à l’endroit
scan-remove-blank = Supprimer les pages vierges
scan-recognize = Reconnaître le texte
scan-keep-images = Conserver les images du scanner
scan-remembered = Mémorisé pour { $name }
rescan-pages = { $count ->
    [one] Renumériser la page
    [many] Renumériser { $count } de pages
   *[other] Renumériser { $count } pages
}
insert-after-page = Insérer après la page { $page }
insert-before-page = Insérer avant la page { $page }
insert-between = Insérer entre { $before } et { $after }
insert-blank = Page vierge
insert-file = Depuis un fichier…
insert-scanner = Depuis le scanner…
scope-selected = { $count ->
    [one] Sélectionnée
   *[other] { $count } sélectionnées
}
pages-interleave = Entrelacer
pages-interleave-reversed = Entrelacer (versos inversés)
pages-deinterleave = Désentrelacer
sys-working = En cours
sys-needs-attention = Attention requise
sys-unread = Non lu
sys-failed = Échec
sys-loading = Chargement
sys-search = Rechercher
sys-search-named = Rechercher dans { $name }
sys-zoom-to-fit = Ajuster à la fenêtre
key-shift = Maj
key-super = Super
key-win = Win
key-space = Espace
key-return = Entrée
key-tab = Tabulation
key-esc = Échap
key-backspace = Retour arrière
key-delete = Suppr
key-insert = Inser
key-home = Origine
key-end = Fin
key-page-up = Page préc.
key-page-down = Page suiv.
key-left = Gauche
key-right = Droite
key-up = Haut
key-down = Bas
mobile-open-a-pdf = Ouvrir un PDF
mobile-nothing-to-read = Rien à lire pour l’instant
mobile-nothing-to-read-body-scan = Ouvrez un PDF ou numérisez un document papier. Ce que vous ouvrez reste ici, à la page où vous l’avez laissé.
mobile-try-sample = Essayer un exemple
mobile-default-offer = Ouvrir les PDF d’autres applications avec { $app }
mobile-set-up = Configurer
mobile-recent = Récents
mobile-scans = Scans
mobile-password-protected = Protégé par mot de passe
mobile-settings = Réglages
mobile-general = Général
mobile-appearance = Apparence
mobile-appearance-system = Système
mobile-appearance-light = Clair
mobile-appearance-dark = Sombre
mobile-theme-colour = Couleur du thème
mobile-theme-colour-black-and-white = Noir et blanc
mobile-theme-colour-verdigris = Vert-de-gris
mobile-theme-colour-harbor = Port
mobile-theme-colour-lagoon = Lagon
mobile-theme-colour-sage = Sauge
mobile-theme-colour-lavender = Lavande
mobile-theme-colour-rose = Rose
mobile-theme-colour-clay = Argile
mobile-theme-colour-slate = Ardoise
mobile-theme-colour-heather = Bruyère
mobile-default-reader = Lecteur PDF par défaut
mobile-default-reader-is = { $app } ouvre les fichiers PDF.
mobile-default-reader-other = Une autre application ouvre les fichiers PDF. Ouvrez ses réglages et effacez ses valeurs par défaut.
mobile-default-reader-ask = Android demande quelle application ouvre les fichiers PDF.
mobile-reading = Lecture
mobile-dim-pages-dark = Assombrir les pages en mode sombre
mobile-dim-pages-about = Réduit la luminosité du papier blanc.
mobile-fit = Ajustement
mobile-fit-width-choice = Largeur
mobile-fit-page-choice = Page
mobile-keep-screen-on = Garder l’écran allumé
mobile-saved-signatures = Signatures enregistrées
mobile-signatures-kept = { $count ->
    [one] { $count } enregistrée sur cet appareil
    [many] { $count } enregistrées sur cet appareil
   *[other] { $count } enregistrées sur cet appareil
}
mobile-no-signatures = Aucune pour l’instant. Les signatures que vous enregistrez en signant apparaissent ici.
mobile-sounds = Sons et retour haptique
mobile-play-sounds = Activer les sons
mobile-play-sounds-about = Des sons courts et discrets. Le mode silencieux les coupe.
mobile-sound-page-added = Page ajoutée par la capture automatique
mobile-sound-page-added-about = Une note douce quand une page est prise sans toucher l’écran.
mobile-haptics = Retour haptique
mobile-haptics-about = De légères vibrations quand une page est numérisée ou déplacée.
mobile-storage = Stockage
mobile-page-images = Images des pages et miniatures
mobile-troubleshooting = Dépannage
mobile-debug-logs = Journaux de débogage
mobile-debug-logs-about = Plus de détails dans le journal, pour aider à trouver un problème
mobile-share-log = Partager le fichier journal
mobile-log-empty = Le journal est vide pour l’instant. Activez Journaux de débogage, puis réessayez.
mobile-about = À propos
mobile-version = Version
mobile-licences = Licences open source
mobile-licence-text = { $app } est un logiciel libre, sous licence MIT ou Apache 2.0, au choix.
mobile-crates = { $count ->
    [one] Conçu avec une crate open source, sous sa propre licence :
    [many] Conçu avec { $count } de crates open source, chacune sous sa propre licence :
   *[other] Conçu avec { $count } crates open source, chacune sous sa propre licence :
}
mobile-recent-meta = Page { $page } sur { $count }
mobile-page-count = { $count ->
    [one] { $count } page
    [many] { $count } de pages
   *[other] { $count } pages
}
mobile-just-now = À l’instant
mobile-remove-recent = Retirer des récents
mobile-removed-recent = Retiré des récents
mobile-scan-deleted = Scan supprimé
mobile-rename = Renommer…
mobile-rename-title = Renommer
mobile-file-name = Nom
mobile-name-empty = Saisissez un nom.
mobile-name-characters = Un nom ne peut pas contenir { $chars }.
mobile-name-taken = Un fichier nommé « { $name } » existe déjà.
mobile-name-taken-title = « { $name } » existe déjà
mobile-name-taken-about = Le remplacer ou conserver les deux ?
mobile-replace = Remplacer
mobile-keep-both = Conserver les deux
mobile-cant-rename = Impossible de renommer ce fichier
mobile-cant-rename-about = Son emplacement de stockage ne permet pas de le renommer. Enregistrez plutôt une copie sous un nouveau nom.
mobile-remove = Retirer
mobile-tab-recents = Récents
mobile-tab-all-pdfs = Tous les PDF
mobile-scans-empty = Les documents que vous numérisez et enregistrez au format PDF s’affichent ici.
mobile-clear-search = Effacer la recherche
mobile-search-results = { $count ->
    [one] { $count } PDF trouvé
    [many] { $count } de PDF trouvés
   *[other] { $count } PDF trouvés
}
mobile-all-pdfs-about = Affichez tous les PDF de cet appareil, ou seulement ceux d’un dossier de votre choix.
mobile-all-pdfs-about-ios = iOS ne laisse une app voir que les dossiers que vous choisissez. Ajoutez-en un pour lister ses PDF ici.
mobile-all-pdfs-list-all = Afficher tous les PDF
mobile-all-pdfs-add-folder = Ajouter un dossier
mobile-all-pdfs-folders = Dossiers…
mobile-all-pdfs-folders-title = Dossiers
mobile-all-pdfs-folders-about = Leurs PDF sont listés ici. Retirer un dossier le supprime de cette liste ; ses fichiers restent à leur place.
mobile-all-pdfs-search = Rechercher des PDF
mobile-all-pdfs-sort = Trier
mobile-sort-name = Nom
mobile-sort-date = Date de modification
mobile-sort-size = Taille
mobile-sort-folder = Dossier
mobile-sort-ascending = Croissant
mobile-sort-descending = Décroissant
mobile-all-pdfs-none = Aucun PDF trouvé.
mobile-all-pdfs-no-match = Aucun PDF ne correspond à « { $query } ».
mobile-more = Plus
mobile-back = Retour
mobile-search = Rechercher
mobile-search-hint = Rechercher dans le document
mobile-close-search = Fermer la recherche
mobile-previous-match = Résultat précédent
mobile-next-match = Résultat suivant
mobile-match-count = { $current } sur { $count }
mobile-no-matches = Aucun résultat
mobile-replace-toggle = Remplacer
mobile-replace-with = Remplacer par
mobile-replace-match = Remplacer
mobile-replace-all = Tout remplacer
mobile-replaced = { $count ->
    [one] Remplacée : { $count }
   *[other] Remplacées : { $count }
}
mobile-not-replaced = { $count ->
    [one] Non remplacée : { $count }
   *[other] Non remplacées : { $count }
}
mobile-show-details = Afficher les détails
mobile-replace-skipped-layout = { $count ->
    [one] { $count } occurrence n’a pas pu être remplacée sans modifier la mise en page de sa ligne
   *[other] { $count } occurrences n’ont pas pu être remplacées sans modifier la mise en page de leurs lignes
}
mobile-replace-skipped-lines = { $count ->
    [one] { $count } occurrence s’étend sur deux lignes
   *[other] { $count } occurrences s’étendent sur deux lignes
}
mobile-replace-skipped-styles = { $count ->
    [one] { $count } occurrence mêle plusieurs styles de texte
   *[other] { $count } occurrences mêlent plusieurs styles de texte
}
mobile-replace-skipped-text = { $count ->
    [one] { $count } occurrence se trouve dans un texte qu’on ne peut pas encore modifier
   *[other] { $count } occurrences se trouvent dans un texte qu’on ne peut pas encore modifier
}
mobile-replace-skipped-other = { $count ->
    [one] { $count } occurrence n’a pas pu être remplacée proprement
   *[other] { $count } occurrences n’ont pas pu être remplacées proprement
}
mobile-replace-pages = { $count ->
    [one] page { $pages }
   *[other] pages { $pages }
}
mobile-replace-menu = Remplacer…
mobile-searching = Recherche…
mobile-finding = Recherche…
mobile-contents = Sommaire
mobile-pages = Pages
mobile-outline = Plan
mobile-page-of = { $page } / { $count }
mobile-page-of-count = Page { $page } sur { $count }
mobile-page = Page { $page }
mobile-go-to-page = Aller à la page
mobile-go = Aller
mobile-done = Terminé
mobile-ok = OK
mobile-page-number = Numéro de page, de 1 à { $count }
mobile-share = Partager
mobile-copy = Copier
mobile-opening = Ouverture de « { $name } »…
mobile-cant-open = Impossible d’ouvrir « { $name } »
mobile-cant-open-body = { $reason }. Rouvrez-le depuis son emplacement, ou ouvrez un autre fichier.
mobile-open-another = Ouvrir un autre fichier
mobile-gone = Il a peut-être été déplacé ou supprimé, ou l’app d’où il provient ne nous permet plus de le lire
mobile-document = Document
mobile-error-encrypted = Il est chiffré d’une manière que cette app ne peut pas ouvrir.
mobile-error-io = Le fichier n’a pas pu être lu.
mobile-error-invalid = Ce n’est pas un PDF que cette app peut lire.
mobile-error-other = Une erreur s’est produite lors de la lecture ({ $error }).
mobile-password-title = « { $name } » est protégé
mobile-password-body = Saisissez son mot de passe pour l’ouvrir.
mobile-password = Mot de passe
mobile-password-empty = Saisissez le mot de passe
mobile-password-wrong = Ce mot de passe ne l’a pas ouvert. Réessayez.
mobile-open = Ouvrir
mobile-language = Langue
mobile-dark-pages = Pages sombres
mobile-dark-pages-about = Affichez du texte clair sur du papier sombre sans modifier le fichier.
use-dark-pages = Utiliser des pages sombres
dark-pages-default = Pages sombres par défaut
mobile-dim-pages = Assombrir les pages
mobile-matches = Résultats
mobile-show-matches = Afficher tous les résultats
mobile-from = Depuis { $place }
mobile-open-location = Ouvrir l’emplacement
mobile-print = Imprimer
mobile-next-page = Page suivante
mobile-previous-page = Page précédente
mobile-fit-page = Ajuster à la page
mobile-fit-width = Ajuster à la largeur
mobile-choose-again = Choisir à nouveau le fichier
mobile-try-again = Réessayer
mobile-moved = Il n’est plus à son emplacement d’origine. Rouvrez-le depuis Fichiers.
mobile-find = Rechercher…
mobile-find-next = Rechercher le suivant
mobile-find-previous = Rechercher le précédent
mobile-zoom-in = Zoom avant
mobile-zoom-out = Zoom arrière
mobile-show-sidebar = Afficher la barre latérale
mobile-hide-sidebar = Masquer la barre latérale
mobile-resize-sidebar = Redimensionner la barre latérale
mobile-open-in-new-window = Ouvrir dans une nouvelle fenêtre
mobile-move-to-new-window = Déplacer dans une nouvelle fenêtre
mobile-move-tab-left = Déplacer vers la gauche
mobile-move-tab-right = Déplacer vers la droite
mobile-look-up = Rechercher
mobile-select-all = Tout sélectionner
mobile-link-to-page = Lien vers la page { $page }
mobile-link-to-site = Lien vers { $site }
mobile-print-dialog = Imprimer…
mobile-copy-page-text = Copier le texte de la page
mobile-export-to-word = Exporter vers Word
mobile-share-pages = Partager des pages…
mobile-export-to-excel = Exporter vers Excel
mobile-show-in-files = Afficher dans Fichiers
mobile-in-folder = Dans « { $folder } »
mobile-match-total = { $count ->
    [one] { $count } résultat
    [many] { $count } de résultats
   *[other] { $count } résultats
}
mobile-open-from-files = Ouvrir depuis Fichiers…
mobile-no-access = Cette app ne peut peut-être plus le lire à cet emplacement. Rouvrez-le depuis Fichiers.
mobile-damaged = Il est endommagé, ou ce n’est pas un PDF.
mobile-truncated = Il est tronqué : aucune de ses pages ne figure dans la partie présente.
mobile-highlight = Surligner
mobile-underline = Souligner
mobile-strike-through = Barrer
mobile-strike = Barrer
mobile-ink = Encre
mobile-note = Note
mobile-rectangle = Rectangle
mobile-arrow = Flèche
mobile-text-box = Zone de texte
mobile-text-unsupported = Ce texte contient des lettres qu’aucune police de cet appareil ne peut afficher.
mobile-colour = Couleur
mobile-colour-yellow = Jaune
mobile-colour-green = Vert
mobile-colour-blue = Bleu
mobile-colour-purple = Violet
mobile-colour-red = Rouge
mobile-colour-black = Noir
mobile-undo = Annuler
mobile-redo = Rétablir
mobile-edit-text = Modifier le texte
mobile-delete = Supprimer
mobile-search-text-and-commands = Rechercher du texte et des commandes
mobile-commands = Commandes
mobile-add-note = Ajouter une note
mobile-add-text-box = Ajouter une zone de texte
mobile-add-image = Ajouter une image…
mobile-rotate-left = Pivoter à gauche
mobile-rotate-right = Pivoter à droite
mobile-extract-pages = Extraire les pages…
mobile-delete-pages = Supprimer les pages
mobile-duplicate-pages = Dupliquer les pages
mobile-page-no-text = Aucun texte sur cette page
mobile-text-options = Options du texte
mobile-text-size = Taille du texte
mobile-size-from-system = La taille part de la taille du texte du système
mobile-serif = Serif
mobile-sans = Sans
mobile-theme-auto = Auto
mobile-sepia = Sépia
mobile-figure-page = Figure, page { $page }
mobile-table-page = Tableau, page { $page }
mobile-as-text = En texte
mobile-as-on-page = Comme sur la page
mobile-show-on-page = Afficher sur la page
mobile-footnote = Note de bas de page { $n }
mobile-no-headings = Aucun titre trouvé
mobile-reading-mode = Mode lecture
mobile-page-form = Cette page est un formulaire : remplissez-le sur la page
mobile-insert-blank-page = Insérer une page vierge
mobile-stamp = Tampon
mobile-add-stamp = Ajouter un tampon
mobile-watermark = Filigrane
mobile-stamp-text = Texte
mobile-stamp-text-help = Les codes { $number }, { $total } et { $file } sont remplacés automatiquement.
mobile-stamp-text-needed = Saisissez le texte du tampon.
mobile-stamp-position = Position
mobile-at-top-left = En haut à gauche
mobile-at-top = En haut
mobile-at-top-right = En haut à droite
mobile-at-left = Gauche
mobile-at-centre = Centre
mobile-at-right = Droite
mobile-at-bottom-left = En bas à gauche
mobile-at-bottom = En bas
mobile-at-bottom-right = En bas à droite
mobile-stamp-size = Taille
mobile-stamp-opacity = Opacité
mobile-stamp-all-pages = Toutes les pages
mobile-stamp-selected-pages = { $count ->
    [one] { $count } page sélectionnée
    [many] { $count } de pages sélectionnées
   *[other] { $count } pages sélectionnées
}
mobile-stamp-cant-set = Certains de ces caractères ne peuvent pas être tamponnés : la police du tampon ne contient que des lettres d’Europe occidentale.
mobile-go-to-page-number = Aller à la page { $page }
mobile-repaired-notice = Ce fichier était endommagé. { $app } l’a réparé pour l’affichage ; le fichier sur le disque n’a pas été modifié.
mobile-edited = Modifié
mobile-save-failed = Impossible d’enregistrer « { $name } »
mobile-save-failed-about = Le fichier est dans son état d’origine, et vos modifications sont toujours là (et conservées au cas où l’application se fermerait). Réessayez ou enregistrez une copie ailleurs.
mobile-discard = Ignorer
mobile-text = Texte
mobile-add = Ajouter
mobile-save-read-only = Il ne peut pas être modifié à cet emplacement. Enregistrez une copie pour conserver vos modifications ; elles sont conservées ici en attendant.
mobile-leave-anyway = Quitter quand même
mobile-sign = Signer
mobile-signatures = Signatures
mobile-sign-new = Nouvelle signature
mobile-sign-new-about = Dessinez-la, saisissez-la ou utilisez-en une image. Elle est placée sur la page telle que vous la voyez ici.
mobile-sign-draw = Dessiner
mobile-sign-type = Saisir
mobile-sign-image = Image
mobile-sign-here = Signez ici
mobile-sign-pad = Zone de signature
mobile-sign-ink = Encre
mobile-sign-your-name = Votre nom
mobile-sign-image-note = Le papier est retiré ; seule l’encre est placée.
mobile-sign-save = Enregistrer la signature
mobile-sign-need-drawing = Dessinez d’abord votre signature dans le cadre.
mobile-sign-need-name = Saisissez d’abord votre nom.
mobile-sign-need-image = Choisissez d’abord une image de votre signature.
mobile-sign-delete = Supprimer la signature
mobile-clear = Effacer
mobile-sign-kept = Conservées uniquement sur cet appareil.
mobile-sign-from-photos = Depuis Photos
mobile-sign-from-files = Depuis Fichiers
mobile-signature-n = Signature { $n }
mobile-delete-signature = Supprimer la signature
mobile-kept-on-device = Conservées uniquement sur cet appareil.
mobile-new-signature = Nouvelle signature
mobile-signature-from = Signature issue de
mobile-draw = Dessiner
mobile-type = Saisir
mobile-image = Image
mobile-sign-name = Nom
mobile-your-name = Votre nom
mobile-signature-pad = Zone de signature
mobile-typed-empty = Votre nom, en guise de signature
mobile-image-empty = Une photo ou une numérisation de votre signature sur papier clair
mobile-image-note = Le papier est retiré ; seule l’encre est placée.
mobile-choose-image = Choisir une image…
mobile-save-signature = Enregistrer la signature
mobile-not-a-picture = Impossible de lire cette image. Essayez-en une autre.
mobile-form-certified = Ce document est certifié : remplir son formulaire peut invalider la certification
mobile-form-certified-locked = Ce document est certifié contre toute modification : remplir son formulaire invalide la certification
mobile-previous-field = Champ précédent
mobile-next-field = Champ suivant
mobile-choice-other = Autre
mobile-scan-document = Numériser un document
mobile-scan-pages = Numériser des pages
mobile-scan-new-pdf = Nouveau PDF dans Scans
mobile-scan-after-page = Après la page { $page } · { $name }
mobile-close = Fermer
mobile-torch = Lampe torche
mobile-capture-page = Capturer la page
mobile-auto = Auto
mobile-auto-capture = Capture automatique
mobile-on = Activé
mobile-off = Désactivé
mobile-line-up-page = Cadrez la page
mobile-hold-steady = Ne bougez plus
mobile-page-found = Page détectée
mobile-move-closer = Rapprochez-vous
mobile-pages-captured = { $count ->
    [one] { $count } page capturée
    [many] { $count } de pages capturées
   *[other] { $count } pages capturées
}
mobile-keep-scanning = Continuer à numériser
mobile-crop = Recadrer
mobile-rotate = Pivoter
mobile-retake = Reprendre
mobile-text-mode = Texte
mobile-colour-mode = Couleur
mobile-add-pages = { $count ->
    [one] Ajouter { $count } page à { $name }
    [many] Ajouter { $count } de pages à { $name }
   *[other] Ajouter { $count } pages à { $name }
}
mobile-save-as-pdf = Enregistrer en PDF
mobile-scanned-page = Page { $page }, numérisée, { $size }
mobile-reset = Réinitialiser
mobile-pages-added = { $count ->
    [one] { $count } page ajoutée
    [many] { $count } de pages ajoutées
   *[other] { $count } pages ajoutées
}
mobile-unfinished-scan = Numérisation inachevée
mobile-scan-for = { $count ->
    [one] { $count } page pour { $name }
    [many] { $count } de pages pour { $name }
   *[other] { $count } pages pour { $name }
}
mobile-resume-scan = Reprendre la numérisation
mobile-camera-off = L’accès à l’appareil photo est désactivé. Activez-le dans les paramètres.
mobile-open-settings = Ouvrir les paramètres
mobile-camera-failed = Impossible d’utiliser l’appareil photo. Réessayez.
mobile-scan-not-saved = { $count ->
    [one] Échec de l’enregistrement. { $count } page conservée.
    [many] Échec de l’enregistrement. Vos { $count } de pages sont conservées.
   *[other] Échec de l’enregistrement. Vos { $count } pages sont conservées.
}
mobile-getting-ocr = Téléchargement de la reconnaissance de texte · { $percent } %
mobile-scan-untitled = Numérisation { $date } { $time }
mobile-page-not-kept = Impossible de garder cette page. Libérez de l’espace, puis reprenez-la.
mobile-camera-usage = Pour numériser des pages en PDF. Les photos restent dans l’app.
mobile-corner-top-left = Coin supérieur gauche
mobile-corner-top-right = Coin supérieur droit
mobile-corner-bottom-right = Coin inférieur droit
mobile-corner-bottom-left = Coin inférieur gauche
mobile-scan-write-failed = Échec de l’enregistrement. Vérifiez l’espace disponible sur cet appareil, puis réessayez.

## Agents working in the window (OpenCode, and other apps through MCP).

agents-undo-title = Annuler l’action de { $agent } : { $label }
agents-working = { $agent } travaille dans { $document }
agents-stopped = Vous avez arrêté { $agent }. Ses modifications sont conservées.
agents-stop = Arrêter
agents-resume = Reprendre
agents-undo-changes = Annuler ses modifications
agents-step-reading = Lecture
agents-step-marking = Annotation
agents-step-redacting = Masquage
agents-step-turning = Rotation des pages
agents-step-arranging = Organisation des pages
agents-step-writing = Écriture
agents-in-document = Travaille dans { $document }
agents-waiting-password = En attente du mot de passe
agents-stopped-step = Arrêté
agents-failed = N’a pas pu terminer
agents-dismiss = Ignorer
agents-said = { $agent } : { $step }
agents-section = Agents
agents-opencode = OpenCode
agents-beta = Bêta
agents-opencode-about = Autorisez l’agent d’OpenCode à travailler dans cette fenêtre : ouvrir, lire, signaler des éléments, surligner et enregistrer. Vous voyez ce qu’il fait et pouvez l’arrêter.
agents-opencode-connected = Connecté. L’agent d’OpenCode peut travailler dans cette fenêtre.
agents-opencode-not-running = Connecté. OpenCode n’est pas ouvert ; son agent pourra travailler ici dès son lancement.
agents-opencode-too-old = Cette version d’OpenCode ({ $version }) ne peut pas encore se connecter aux apps. Mettez-la à jour vers la version 2.3.1 ou ultérieure.
agents-opencode-not-installed = OpenCode n’est pas installé. Une fois installé, son agent pourra travailler sur vos PDF dans cette fenêtre.
agents-opencode-not-ours = L’adresse enregistrée par OpenCode n’appartient pas à une instance d’OpenCode exécutée sous votre compte ; rien ne lui est donc envoyé.
agents-connect = Connecter
agents-disconnect = Déconnecter
agents-get-opencode = Obtenir OpenCode
agents-update-opencode = Mettre à jour OpenCode
agents-local = Autres apps
agents-local-switch = Autoriser d’autres apps à contrôler { $app } (MCP)
agents-local-about = Autorisez d’autres apps à contrôler { $app } (MCP) : Claude, Cursor, Codex et d’autres le lancent comme serveur, via « Copier la configuration ».
agents-local-connected = Apps connectées : { $count }
agents-copy-setup = Copier la configuration
agents-copy-claude = Pour Claude Desktop
agents-copy-cursor = Pour Cursor
agents-copy-codex = Pour Codex
agents-copy-json = Au format JSON
agents-working-now = { $agent } est en train de travailler.
agents-local-off-error = Le serveur MCP de { $app } est désactivé. Activez « Autoriser d’autres apps à contrôler { $app } » dans les Réglages de { $app }, sous Agents, puis réessayez.
agents-local-not-listening = { $app } n’a pas démarré son serveur MCP à temps. Ouvrez { $app }, vérifiez les Réglages, sous Agents, puis réessayez.
agents-offer-title = Utiliser { $app } avec OpenCode
agents-offer-about = OpenCode est installé sur cet ordinateur. Connectez-le pour que son agent puisse ouvrir, lire et surligner vos PDF dans cette fenêtre, sous vos yeux.
agents-connecting = Connexion à OpenCode…
agents-connecting-about = Recherche d’OpenCode sur cet ordinateur.
agents-connected-title = Tout est prêt
agents-connected-about = Vous pouvez maintenant parler à OpenCode et le laisser piloter { $app }.
agents-connect-failed = Impossible de se connecter à OpenCode
agents-opencode-not-started = OpenCode n’est pas ouvert. Lancez-le et la connexion se fera d’elle-même, ou réessayez.
agents-connect-silent = OpenCode n’a pas répondu. Vérifiez qu’il est ouvert, puis réessayez.
agents-open-settings = Ouvrir les paramètres
agents-try-again = Réessayer
agents-stop-menu = Arrêter l’agent
agents-resume-menu = Reprendre l’agent
setup-title = Installation de { $name }
setup-tagline = Un lecteur PDF rapide
desktop-generic-name = Lecteur PDF
setup-install = Installer
setup-uninstall = Désinstaller
setup-try-again = Réessayer
setup-close = Fermer
setup-closing = Fermeture de { $name }…
setup-installing = Installation… { $percent } %
setup-finishing = Préparation de { $name }…
setup-checking = Windows vérifie { $name } (une seule fois)…
setup-removing = Suppression de { $name }…
setup-uninstall-note = Vos réglages et vos documents sont conservés.
setup-removed = { $name } a été supprimé. Vos réglages sont conservés.
setup-still-running = { $name } est toujours ouvert. Fermez-le, puis réessayez.
setup-empty = Ce programme d’installation ne contient aucune application. Téléchargez-le à nouveau.
setup-failed = Impossible d’installer : { $reason }
setup-remove-failed = Impossible de le supprimer : { $reason }
default-app = Lecteur PDF par défaut
default-app-is = { $name } ouvre les fichiers PDF.
default-app-other = Une autre application ouvre les fichiers PDF.
default-app-other-windows = Une autre application ouvre les fichiers PDF. Vous seul pouvez changer cela, dans les paramètres de Windows.
default-app-set = Définir par défaut
default-app-choose = Dans Applications par défaut, choisissez { $name } pour les fichiers .pdf.
default-app-failed = Impossible de faire de { $name } le lecteur PDF : { $reason }
default-app-toast = Ouvrir les PDF avec { $name }
default-app-toast-about = Les fichiers PDF s’ouvrent actuellement dans une autre application.
ocr-models = Reconnaissance de texte
ocr-models-about = Améliore la lecture des numérisations. 31 Mo, téléchargés au premier besoin.
all-commands = Toutes les commandes…
mark-up = Annoter
draw = Dessiner
text-box = Ajouter du texte
add-text-box = Ajouter une zone de texte
add-note = Ajouter une note
more = Plus
more-add = Ajouter
more-document = Document
tool-options = Options de { $name }
pen = Stylo
show-tool-labels = Afficher le nom des outils
large-toolbar-icons = Grandes icônes
search-commands = Rechercher des commandes
no-commands = Aucune commande ne correspond
rotate = Pivoter
tools-add-help = Faites glisser dans la barre d’outils ou cliquez pour ajouter { $name }
tools-customize-note = Glissez les outils dans la barre d’outils, ou hors de celle-ci.
pages-selected = { $count ->
    [one] { $count } page
    [many] { $count } de pages
   *[other] { $count } pages
}
mobile-manual = Manuel
mobile-scan-page-added = Page { $page } ajoutée
mobile-move-left = Déplacer à gauche
mobile-move-right = Déplacer à droite
mobile-delete-page = Supprimer la page
mobile-straightening = Redressement…
mobile-scan-size = { $size } · recherchable
mobile-scan-size-unsearchable = { $size } · non recherchable
mobile-scan-unread = Impossible de télécharger la reconnaissance de texte : ce scan ne sera pas recherchable. Connectez-vous à Internet et réessayez.
mobile-colour-mode-label = Mode couleur
mobile-tip-dark = Plus de lumière aiderait
mobile-tip-dark-action = Allumer la lampe
mobile-tip-dark-no-torch = Trouvez plus de lumière
mobile-tip-moving = Tenez le téléphone immobile
mobile-tip-contrast = Essayez une surface plus sombre
mobile-tip-partial = Reculez un peu
agents-opencode-server-old = OpenCode a été mis à jour ({ $installed }), mais son serveur en arrière-plan exécute encore l’ancienne version ({ $running }). Redémarrez le serveur pour vous connecter ; les sessions OpenCode ouvertes se reconnecteront.
agents-restart-server = Redémarrer le serveur OpenCode
agents-updating-opencode = Mise à jour d’OpenCode…
agents-restarting-server = Redémarrage du serveur OpenCode…
agents-update-failed = Impossible de mettre à jour OpenCode : { $reason }
agents-restart-failed = Impossible de redémarrer le serveur OpenCode : { $reason }

mobile-pen = Stylo
mobile-highlight-hint = Faites glisser sur le texte pour le surligner
mobile-note-hint = Touchez l’endroit où placer la note
mobile-text-box-hint = Touchez l’endroit où placer le texte
mobile-nothing-to-undo = Rien à annuler
mobile-text-line-only = Modifié ligne par ligne : { $why }
mobile-text-one-line = Modifier une seule ligne
mobile-text-split = Scinder avant cette ligne
mobile-text-join = Joindre au suivant
mobile-text-wont-fit = Ne tient pas dans l’espace en dessous
mobile-text-fit = Ajuster ({ $size } pt)
mobile-text-fit-none = Même un dixième plus petit, ça ne tient pas
mobile-text-overlap = Laisser chevaucher
mobile-text-close-up = Refermer l’espace
mobile-text-saved-signed = Enregistré en mise à jour
mobile-text-saved-signed-about = Le fichier est signé : le texte remplacé reste donc dans son historique.
mobile-text-not-editable = Ce texte ne peut pas être modifié
mobile-text-substituted = { $count ->
    [one] { $count } caractère ne figure pas dans { $font } : il est composé en { $other }
    [many] { $count } de caractères ne figurent pas dans { $font } : ils sont composés en { $other }
   *[other] { $count } caractères ne figurent pas dans { $font } : ils sont composés en { $other }
}
mobile-text-cant-set = { $count ->
    [one] { $count } caractère ne peut pas être composé : ni { $font } ni les polices standard ne le contiennent
    [many] { $count } de caractères ne peuvent pas être composés : ni { $font } ni les polices standard ne les contiennent
   *[other] { $count } caractères ne peuvent pas être composés : ni { $font } ni les polices standard ne les contiennent
}
mobile-select = Sélectionner
mobile-select-pages = Sélectionner des pages
mobile-insert-after-page = Insérer après la page { $page }
mobile-blank-page = Page vierge
mobile-insert-file = Depuis un fichier…
mobile-select-page-range = Sélectionner les pages { $from }–{ $to }
mobile-select-one-page = Sélectionner la page { $page }
mobile-extract = Extraire
mobile-extract-more = Extraire…
mobile-extracted-name = { $count ->
    [one] { $name }, page { $pages }
    [many] { $name }, pages { $pages }
   *[other] { $name }, pages { $pages }
}
mobile-extracted = « { $name } » enregistré
mobile-keep-one-page = Un document garde au moins une page
mobile-couldnt-change-pages = Impossible de modifier les pages
mobile-couldnt-delete-pages = Impossible de supprimer toutes les pages
mobile-couldnt-add-file = Impossible d’ajouter « { $name } »
mobile-couldnt-save-pages = Impossible d’enregistrer les pages
mobile-couldnt-share-pages = Impossible de partager les pages
mobile-couldnt-export = Impossible d’exporter le document
mobile-couldnt-keep-text-box = Impossible de conserver la zone de texte
mobile-as-it-was = Le document n’a pas changé. Réessayez.
mobile-tool-options = Options de { $name }
mobile-restored-first = Les modifications de la dernière fois sont de retour. Réessayez.
mobile-insert-failed = Impossible d’ajouter des pages depuis « { $name } »
mobile-details = Détails

reading-mode = Mode lecture
reading-bigger = Texte plus grand
reading-smaller = Texte plus petit
reading-read = Lire
reading-text-and-theme = Taille du texte et thème
reading-points = { $size } pt
reading-serif = Avec empattements
reading-sans = Sans empattements
reading-face = Police
reading-theme = Thème
reading-theme-auto = Auto
reading-theme-light = Clair
reading-theme-sepia = Sépia
reading-theme-dark = Sombre
theme-colour = Couleur du thème
theme-colour-about = Les boutons principaux, interrupteurs et cases à cocher, ainsi que le focus, la sélection, la page actuelle et l’outil actif, dans cette couleur.
theme-colour-named = Couleur du thème : { $colour }
theme-colour-black-and-white = Noir et blanc
theme-colour-verdigris = Vert-de-gris
theme-colour-harbor = Port
theme-colour-lagoon = Lagon
theme-colour-sage = Sauge
theme-colour-lavender = Lavande
theme-colour-rose = Rose
theme-colour-clay = Argile
theme-colour-slate = Ardoise
theme-colour-heather = Bruyère
reading-figure-page = Figure, page { $page }
reading-table-page = Tableau, page { $page }
reading-footnote = Note { $mark }
reading-show-on-page = Afficher sur la page
reading-page-form = Cette page est un formulaire : remplissez-le sur la page
reading-page-no-text = Aucun texte sur cette page
reading-as-text = En texte
reading-as-on-page = Comme sur la page
reading-contents = Sommaire
reading-no-headings = Aucun titre trouvé
reading-finding-headings = Recherche des titres
mobile-export = Exporter
mobile-export-menu = Exporter…
mobile-export-word = Word
mobile-export-word-about = Titres, listes, tableaux et figures, prêts à modifier.
mobile-export-excel = Excel
mobile-export-excel-about = Chaque tableau sur sa propre feuille.
mobile-save-to-files = Enregistrer dans Fichiers…
mobile-exporting = Export en cours…
mobile-export-failed = Impossible d’exporter : { $error }
mobile-export-cant-write = Impossible d’exporter : le fichier n’a pas pu être écrit.
mobile-export-no-tables = Aucun tableau trouvé dans ce document.
mobile-open-image = Ouvrir l’image
mobile-image-position = Image { $n } sur { $count } · page { $page }
mobile-image-next = Image suivante
mobile-image-previous = Image précédente
mobile-image-save = Enregistrer l’image…
mobile-image-copy = Copier l’image
mobile-image-file-name = { $name } image { $n }
mobile-image-copied = Copiée
mobile-image-save-failed = Impossible d’enregistrer l’image

settings-file = Fichier de réglages
settings-file-about = Vos réglages et raccourcis, dans un fichier que vous pouvez modifier, sauvegarder ou copier sur un autre ordinateur.
settings-file-import = Importer…
settings-file-export = Exporter…
settings-file-import-title = Importer les réglages
settings-file-export-title = Exporter les réglages
settings-file-import-failed = { $file } est illisible ({ $why }) : rien n’a été importé.
settings-file-export-failed = Impossible d’exporter les réglages : { $why }
settings-file-no-folder = Cet ordinateur n’a pas de dossier pour les réglages.
settings-storage-unavailable = Les réglages ne seront pas conservés
settings-storage-unavailable-about = Le stockage du navigateur est plein ou désactivé. Les modifications restent jusqu’à la fermeture de cet onglet ; exportez les réglages pour en garder une copie.
settings-file-broken = { $file } est illisible ({ $why }). Tant qu’il n’est pas corrigé, les valeurs par défaut s’appliquent et les modifications ne sont pas enregistrées.
settings-file-version = { $file } indique la version { $version } ; cette version de l’app lit la version 1.
settings-file-unknown = { $key } n’est pas un réglage ; il est laissé tel quel.
settings-file-not-number = { $key } doit être un nombre entier ; il est ignoré.
settings-file-not-text = { $key } doit être du texte entre guillemets ; il est ignoré.
settings-file-not-switch = { $key } doit valoir true ou false ; il est ignoré.
settings-file-not-list = { $key } doit être une liste de textes entre guillemets ; il est ignoré.
settings-file-not-shortcut = { $key } : « { $keys } » n’est pas un raccourci ; il est ignoré.
settings-file-not-command = { $key } n’est pas une commande ; il est laissé tel quel.

scope-field = Champs de texte
scope-menu = Menus et popovers
scope-modal = Dialogues et Réglages
scope-selection = Sélection et barre latérale
scope-tool = Outils
scope-document = Document
scope-global = Général
sys-help = Aide
sys-spaces = Bureaux
sys-mission-control = Mission Control
sys-keyboard-access = Navigation au clavier
sys-unicode-input = Saisie Unicode
scroll-up = Défiler vers le haut
scroll-down = Défiler vers le bas
scroll-left = Défiler vers la gauche
scroll-right = Défiler vers la droite
previous-screen = Écran précédent
next-screen = Écran suivant
next-screen-or-pan = Écran suivant, ou déplacer en maintenant
first-page = Première page
last-page = Dernière page
page-above = Page au-dessus
page-below = Page en dessous
page-left = Page à gauche
page-right = Page à droite
open-the-page = Aller à la page
select-page-before = Sélectionner la page précédente
select-page-after = Sélectionner la page suivante
add-page-before = Ajouter la page précédente
add-page-after = Ajouter la page suivante
select-all-pages = Sélectionner toutes les pages
fold-or-parent = Replier, ou aller au parent
unfold-or-child = Déplier, ou aller au premier enfant
fold-all-inside = Tout replier à l’intérieur
unfold-all-inside = Tout déplier à l’intérieur
add-entry-above = Ajouter l’entrée précédente
add-entry-below = Ajouter l’entrée suivante
delete-selected = Supprimer la sélection
remove-last-mark = Retirer la dernière marque
previous-choice = Choix précédent
next-choice = Choix suivant
choose = Choisir
first-match = Aller au premier résultat
finish-editing = Terminer la modification
next-field = Champ suivant
previous-field = Champ précédent
press-field = Activer le champ
previous-command = Commande précédente
next-command = Commande suivante
run-command = Exécuter la commande
previous-settings-page = Page de réglages précédente
next-settings-page = Page de réglages suivante
remove-tool = Retirer l’outil
move-tool-left = Déplacer l’outil à gauche
move-tool-right = Déplacer l’outil à droite
stop-scanning = Arrêter la numérisation
close-about = Fermer À propos
previous-page = Page précédente
next-page = Page suivante
rescan-selected-pages = Numériser à nouveau les pages sélectionnées

scope-image-viewer = Visionneuse d’images
reading-open-image = Ouvrir l’image
image-left = Image à gauche
image-right = Image à droite
image-next = Image suivante
image-previous = Image précédente
image-first = Première image
image-last = Dernière image
image-fit = Ajuster l’image
image-save = Enregistrer l’image…
image-copy = Copier l’image
image-position = Image { $n } sur { $count } · page { $page }
image-file-name = { $name } image { $n }
image-saved = Enregistrée
image-copied = Copiée
image-save-failed = Impossible d’enregistrer l’image
shortcuts-or = ou
shortcuts-altgr = Ctrl+Alt tape des caractères sur de nombreux claviers (AltGr) : utilisez Ctrl+Maj, ou Alt seul.
shortcuts-option-types = ⌥ seul tape un caractère : ajoutez ⌘ ou ⌃.
shortcuts-set-by-windows = Défini par Windows
swap-shortcuts = Permuter les raccourcis
selection-menu = Afficher le menu de la sélection

suggested-outline = Plan suggéré
suggested-outline-entries = { $count ->
    [one] { $count } entrée
   *[other] { $count } entrées
}
suggested-outline-kept = { $count ->
    [one] { $kept } sur { $count } entrée
   *[other] { $kept } sur { $count } entrées
}
outline-source = Créé à partir de
outline-source-headings = Titres
outline-source-contents = Sommaire
outline-replaces = Remplace le plan actuel ({ $count })
use-outline = Utiliser le plan
outline-none-kept = Aucune entrée cochée.
keep-all-entries = Cocher toutes les entrées
outline-replaced = Plan remplacé.
outline-added = Plan ajouté.
notes = Notes
next-note = Note suivante
previous-note = Note précédente
show-notes = Afficher les notes
search-notes = Rechercher dans les notes
notes-empty = Les notes que vous ajoutez s’affichent ici.
notes-no-match = Aucune note ne correspond à « { $query } ».
clear-search = Effacer la recherche
note-replies = { $count ->
    [one] { $count } réponse
   *[other] { $count } réponses
}
note-marker = Note : { $text }
comment-marker = Commentaire sur « { $quote } » : { $text }
mobile-notes = Notes
mobile-show-notes = Afficher les notes
mobile-search-notes = Rechercher dans les notes
mobile-notes-empty = Les notes que vous ajoutez s’affichent ici.
mobile-notes-no-match = Aucune note ne correspond à « { $query } ».
mobile-note-replies = { $count ->
    [one] { $count } réponse
   *[other] { $count } réponses
}
mobile-note-marker = Note : { $text }
mobile-comment-marker = Commentaire sur « { $quote } » : { $text }
stamps = Tampon
stamps-help = Apposer un tampon sur la page
stamps-library = Tampons
stamps-standard = Standard
stamps-mine = Les miens
stamps-new = Nouveau tampon…
stamps-click-where = Cliquez à l’endroit où placer le tampon, ou appuyez sur Entrée pour le centre de la page
stamps-named = Tampon : { $words }
stamps-place = Placer sur une page
stamp-approved = Approuvé
stamp-rejected = Rejeté
stamp-draft = Brouillon
stamp-final = Final
stamp-confidential = Confidentiel
stamp-received = Reçu
stamp-reviewed = Vérifié
stamp-for-comment = Pour commentaires
stamps-new-title = Nouveau tampon
stamps-new-about = Un texte avec la date, votre nom ou la page ajoutés lors du placement, ou une image comme le sceau d’une entreprise.
stamps-from = Tampon issu de
stamps-text = Texte
stamps-image = Image
stamps-words = Libellé
stamps-words-empty = Payé
stamps-add = Ajouter
stamps-field-date = Date
stamps-field-name = Nom
stamps-field-page = Page
stamps-border = Bordure
stamps-border-none = Aucune
stamps-border-box = Cadre
stamps-border-double = Double
stamps-choose-file = Choisir un fichier…
stamps-choose-title = Choisir une image de tampon
stamps-background = Arrière-plan
stamps-background-remove = Retirer
stamps-background-keep = Conserver
stamps-opacity = Opacité
stamps-name = Nom
stamps-image-empty = Une page PNG, JPEG ou PDF, ou une image que vous avez copiée
stamps-save = Enregistrer le tampon
stamps-need-words = Saisissez d’abord le libellé du tampon.
stamps-need-image = Choisissez ou collez d’abord une image.
stamps-no-image = Le presse-papiers ne contient aucune image.
stamps-cant-use = Impossible d’utiliser { $name } : { $error }
stamps-cant-keep = Impossible de conserver le tampon : { $error }
stamps-turn = Pivoter de 90°
stamps-opacity-menu = Opacité…
stamps-save-mine = Enregistrer dans mes tampons
stamps-repeat-all = Répéter sur toutes les pages
stamps-apply-all = Appliquer à toutes les pages…
stamps-saved = Enregistré dans vos tampons.
stamps-settings = Tampons
stamps-your-name = Votre nom
stamps-your-name-about = Les tampons standard l’affichent avec la date.
stamps-file = Vos tampons
stamps-file-about = Conservez-les dans un seul fichier pour les utiliser sur un autre ordinateur ou téléphone.
stamps-export = Exporter…
stamps-import = Importer…
stamps-export-title = Exporter vos tampons
stamps-import-title = Importer des tampons
stamps-file-filter = Tampons
stamps-exported = Vos tampons sont dans { $name }.
stamps-imported = { $count ->
    [one] { $count } tampon importé.
    [many] { $count } de tampons importés.
   *[other] { $count } tampons importés.
}
stamps-cant-file = Impossible d’effectuer cette opération : { $error }
picked-grow = Agrandir le tampon sélectionné
picked-shrink = Réduire le tampon sélectionné
stamps-turn-right = Pivoter le tampon de 15° dans le sens horaire
stamps-turn-left = Pivoter le tampon de 15° dans le sens antihoraire
stamps-place-middle = Placer le tampon au centre de la page
mobile-stamps = Tampon
mobile-stamps-title = Tampons
mobile-stamps-mine = Vos tampons
mobile-stamps-standard = Standard
mobile-stamps-new = Nouveau
mobile-stamps-new-from = Nouveau tampon depuis
mobile-stamps-photos = Photos
mobile-stamps-camera = Appareil photo
mobile-stamps-files = Fichiers
mobile-stamps-paste = Coller
mobile-stamps-text = Texte
mobile-stamps-new-title = Nouveau tampon
mobile-stamps-words = Libellé
mobile-stamps-words-empty = Payé
mobile-stamps-add = Ajouter
mobile-stamps-field-date = Date
mobile-stamps-field-name = Nom
mobile-stamps-field-page = Page
mobile-stamps-border = Bordure
mobile-stamps-border-none = Aucune
mobile-stamps-border-box = Cadre
mobile-stamps-border-double = Double
mobile-stamps-name = Nom
mobile-stamps-save = Enregistrer le tampon
mobile-stamps-need-words = Saisissez d’abord le libellé du tampon.
mobile-stamps-no-image = Aucune image à coller.
mobile-stamps-cant-use = Impossible d’utiliser cette image : { $error }
mobile-stamps-delete = Supprimer le tampon
mobile-stamp-approved = Approuvé
mobile-stamp-rejected = Rejeté
mobile-stamp-draft = Brouillon
mobile-stamp-final = Final
mobile-stamp-confidential = Confidentiel
mobile-stamp-received = Reçu
mobile-stamp-reviewed = Vérifié
mobile-stamp-for-comment = Pour commentaires
mobile-stamps-named = Tampon : { $words }
mobile-stamps-turn = Pivoter de 90°
mobile-stamps-turn-right = Rotation horaire
mobile-stamps-turn-left = Rotation antihoraire
mobile-stamps-opacity = Opacité
mobile-stamps-save-mine = Enregistrer dans mes tampons
mobile-stamps-saved = Enregistré dans vos tampons
mobile-stamps-move-up = Monter
mobile-stamps-move-down = Descendre
mobile-stamps-bigger = Agrandir
mobile-stamps-smaller = Réduire
mobile-stamps-settings = Tampons
mobile-stamps-your-name-about = Les tampons standard l’affichent avec la date.
mobile-stamps-export = Exporter les tampons
mobile-stamps-import = Importer les tampons
mobile-stamps-imported = { $count ->
    [one] { $count } tampon importé.
   *[other] { $count } tampons importés.
}
mobile-stamps-cant-file = Action impossible : { $error }
mobile-clean-margin = Nettoyer la marge
mobile-thumb-over-text = Le pouce masque peut-être le texte
mobile-brush = Pinceau
mobile-apply = Appliquer
mobile-text-protected = Texte protégé · 0 pixel d’encre touché
mobile-reduce-file-size = Réduire la taille du fichier…
mobile-reduce-title = Réduire la taille du fichier
mobile-reduce-lossless = Sans perte
mobile-reduce-balanced = Équilibrée
mobile-reduce-smallest = Minimale
mobile-reduce-compression = Compression
mobile-reduce-lossless-about = Les flux sont compactés et recompressés ; les pages restent exactement identiques.
mobile-reduce-balanced-about = En plus : les images dont la résolution dépasse 150 dpi sont réduites et enregistrées au format JPEG, adaptées à la lecture et à l’impression.
mobile-reduce-smallest-about = En plus : les images dont la résolution dépasse 72 dpi sont réduites et enregistrées au format JPEG de moindre qualité, pour l’écran.
mobile-reduce-working = Calcul de la taille…
mobile-reduce-cant = Compression impossible : { $error }
mobile-reduce-no-smaller = { $size } actuellement ; la compression ne permettrait pas de réduire la taille.
mobile-reduce-smaller = { $before } → { $after }, { $percent } % de moins
mobile-reduce-target = Taille cible
mobile-reduce-target-about = La copie la plus fine qui tient sous la taille choisie : les images sont réduites et enregistrées en JPEG juste ce qu’il faut, jamais sous 72 dpi.
mobile-reduce-target-sizes = Taille maximale
mobile-reduce-target-other = Autre taille
mobile-reduce-target-invalid = Saisissez une taille comme 2 Mo ou 500 Ko
mobile-reduce-target-met = { $before } → { $after }, { $percent } % de moins, sous { $target }
mobile-reduce-target-already = { $size } actuellement ; déjà sous { $target }.
mobile-reduce-target-missed = La plus petite copie lisible fait { $after }, encore au-dessus de { $target }
mobile-reduce-signed = La réduction supprime la signature numérique ; « Enregistrer la copie » conserve le fichier signé.
mobile-reduce-unsaved-kept = Vos modifications non enregistrées sont conservées avec la copie.
mobile-reduce-save-copy = Enregistrer la copie…
mobile-reduce-file-name = { $name } (réduit).pdf
mobile-reduce-replace = Remplacer l’original…
mobile-reduce-replace-question = Remplacer « { $name } » par la copie plus légère ?
mobile-reduce-replace-button = Remplacer « { $name } »
mobile-reduce-size-mb = { $size } Mo
mobile-reduce-size-kb = { $size } Ko
mobile-media-play = Lire
mobile-media-pause = Mettre en pause
mobile-media-play-again = Relire
mobile-media-mute = Couper le son
mobile-media-unmute = Réactiver le son
mobile-media-fullscreen = Plein écran
mobile-media-exit-fullscreen = Quitter le plein écran
mobile-media-close = Fermer
mobile-media-video = Vidéo
mobile-media-audio = Audio
mobile-media-share = Enregistrer le média…
mobile-media-unsupported = Impossible de lire ce média
mobile-media-unsupported-detail = Ce format n’est pas pris en charge sur cet appareil.
mobile-media-flash = Ce média utilise Flash, qui n’est pas pris en charge
mobile-media-external-title = Ouvrir le média distant ?
mobile-media-external-body = Ce document renvoie vers un média sur { $host }.
mobile-media-external-open = Ouvrir dans le navigateur
mobile-media-external-file = Ce média est stocké en dehors du document

scope-media = Vidéo et son
media-play = Lire
media-pause = Mettre en pause
media-play-again = Relire
media-play-named = Lire { $title }
media-video = Vidéo
media-sound = Son
media-video-named = Vidéo : { $title }
media-sound-named = Son : { $title }
media-mute = Couper le son
media-unmute = Réactiver le son
media-position = Position de lecture
media-time = { $time } / { $length }
media-time-said = { $time } sur { $length }
media-enter-full-screen = Passer en plein écran
media-leave-full-screen = Quitter le plein écran
media-open-floating = Ouvrir dans une fenêtre flottante
media-put-back = Remettre sur la page
media-close-player = Fermer le lecteur
media-cant-play = Impossible de lire cette vidéo
media-cant-play-sound = Impossible de lire ce son
media-cant-play-about = Ce système n’a pas de lecteur pour ce type de fichier.
media-unsupported = Ce type de média n’est pas pris en charge
media-flash = Cette vidéo utilise Flash, qui n’est pas pris en charge
media-flash-about = Flash n’est plus lu depuis 2020. Demandez une version de ce fichier sans Flash.
media-file-outside = Ce média est stocké en dehors du document
media-file-outside-about = Le document ne fait que nommer son fichier, et cette application n’ouvre pas les fichiers qu’un document nomme.
media-refused = Ce média renvoie vers un emplacement que cette application n’ouvre pas
media-save = Enregistrer le média…
media-save-failed = Impossible d’enregistrer le média
media-file-name = média
media-ask-title = Ouvrir le média distant ?
media-ask-body = Ce document renvoie vers un média sur { $host }.
media-ask-unencrypted = Le lien n’est pas chiffré : d’autres personnes sur le réseau pourraient voir ou modifier ce qu’il ouvre.
media-open-in-browser = Ouvrir dans le navigateur
media-play-or-pause = Lire ou mettre en pause
media-seek-back = Reculer de 5 secondes
media-seek-forward = Avancer de 5 secondes
media-mute-or-unmute = Couper ou réactiver le son
media-play-full-screen = Lire en plein écran

mobile-media-share = Save media…
mobile-media-unsupported = Couldn’t play this media
mobile-media-unsupported-detail = This format isn’t supported on this device.
mobile-media-flash = This media uses Flash, which isn’t supported
mobile-media-external-title = Open remote media?
mobile-media-external-body = This document links to media at { $host }.
mobile-media-external-open = Open in browser
mobile-media-external-file = This media is stored outside the document
mobile-scene3d-badge = 3D
mobile-scene3d-open = Ouvrir le modèle 3D
mobile-scene3d-model = Modèle 3D
mobile-scene3d-loading = Préparation du modèle 3D…
mobile-scene3d-error = Impossible d’ouvrir le modèle 3D
mobile-scene3d-reset = Réinitialiser la vue
mobile-scene3d-views = Vues
mobile-scene3d-default-view = Vue par défaut
mobile-scene3d-render-mode = Mode de rendu
mobile-scene3d-lighting = Éclairage
mobile-scene3d-parts = Pièces
mobile-scene3d-hide-part = Masquer { $name }
mobile-scene3d-show-part = Afficher { $name }
mobile-scene3d-show-all = Tout afficher
mobile-scene3d-section = Coupe transversale
mobile-scene3d-expand = Agrandir
mobile-scene3d-restore = Afficher dans la page
mobile-scene3d-solid = Solide
mobile-scene3d-solid-wireframe = Solide filaire
mobile-scene3d-solid-outline = Solide avec contour
mobile-scene3d-transparent = Transparent
mobile-scene3d-transparent-wireframe = Filaire transparent
mobile-scene3d-illustration = Illustration
mobile-scene3d-shaded-illustration = Illustration ombrée
mobile-scene3d-wireframe = Filaire
mobile-scene3d-shaded-wireframe = Filaire ombré
mobile-scene3d-hidden-wireframe = Filaire masqué
mobile-scene3d-vertices = Sommets
mobile-scene3d-shaded-vertices = Sommets ombrés
mobile-scene3d-bounding-box = Boîte englobante
mobile-scene3d-transparent-bounding-box = Boîte englobante transparente
mobile-scene3d-transparent-bounding-box-outline = Contour de boîte englobante transparente
mobile-scene3d-light-artwork = Du fichier
mobile-scene3d-light-cad = CAD
mobile-scene3d-light-white = Blanc
mobile-scene3d-light-day = Jour
mobile-scene3d-light-night = Nuit
mobile-scene3d-light-hard = Dur
mobile-scene3d-light-primary = Couleurs primaires
mobile-scene3d-light-blue = Bleu
mobile-scene3d-light-red = Rouge
mobile-scene3d-light-cube = Cube
mobile-scene3d-light-headlamp = Lampe frontale
mobile-scene3d-light-none = Aucun
mobile-scene3d-section-off = Désactivée
mobile-scene3d-axis-x = X
mobile-scene3d-axis-y = Y
mobile-scene3d-axis-z = Z
mobile-scene3d-section-position = Position
mobile-scene3d-view-n = Vue { $n }
mobile-scene3d-part-n = Pièce { $n }
scope-scene3d = Modèle 3D
scene3d-badge = 3D
scene3d-open = Ouvrir le modèle 3D
scene3d-model = Modèle 3D
scene3d-loading = Préparation du modèle 3D…
scene3d-error = Impossible d’ouvrir le modèle 3D
scene3d-reset = Réinitialiser la vue
scene3d-views = Vues
scene3d-default-view = Vue par défaut
scene3d-view-n = Vue { $n }
scene3d-render-mode = Mode de rendu
scene3d-solid = Solide
scene3d-solid-wireframe = Solide filaire
scene3d-transparent = Transparent
scene3d-illustration = Illustration
scene3d-shaded-illustration = Illustration ombrée
scene3d-wireframe = Filaire
scene3d-hidden-wireframe = Filaire masqué
scene3d-vertices = Sommets
scene3d-bounding-box = Boîte englobante
scene3d-lighting = Éclairage
scene3d-light-cad = CAD
scene3d-light-white = Blanc
scene3d-light-day = Jour
scene3d-light-night = Nuit
scene3d-light-headlamp = Lampe frontale
scene3d-light-artwork = Du fichier
scene3d-light-primary = Couleurs primaires
scene3d-light-cube = Cube
scene3d-light-none = Aucun
scene3d-parts = Pièces
scene3d-part-n = Pièce { $n }
scene3d-hide-part = Masquer { $name }
scene3d-show-part = Afficher { $name }
scene3d-isolate-part = Afficher uniquement { $name }
scene3d-show-all = Tout afficher
scene3d-section = Coupe transversale
scene3d-section-off = Désactivée
scene3d-axis-x = X
scene3d-axis-y = Y
scene3d-axis-z = Z
scene3d-section-position = Position
scene3d-percent = { $n } %
scene3d-expand = Agrandir
scene3d-restore = Afficher dans la page
scene3d-orbit-left = Faire pivoter le modèle vers la gauche
scene3d-orbit-right = Faire pivoter le modèle vers la droite
scene3d-orbit-up = Faire pivoter le modèle vers le haut
scene3d-orbit-down = Faire pivoter le modèle vers le bas
scene3d-zoom-in = Se rapprocher du modèle
scene3d-zoom-out = S’éloigner du modèle
settings-3d-open = Ouvrir automatiquement les modèles 3D
settings-3d-open-about = Les modèles qu’un document indique d’ouvrir avec leur page s’ouvrent d’eux-mêmes, peu après l’ouverture du document. Si l’option est désactivée, ils s’ouvrent au clic.
settings-reopen = Rouvrir les documents au lancement
settings-reopen-about = Rouvre les documents restés ouverts la dernière fois. Si l’option est désactivée, seuls les fichiers que vous ouvrez apparaissent ; les modifications non enregistrées sont toujours proposées à la restauration.
settings-recent-files = Mémoriser les fichiers récents
settings-recent-files-about = Affiche les derniers fichiers fermés quand aucun document n’est ouvert, ainsi que dans Ouvrir un fichier récent. Si l’option est désactivée, aucun n’est conservé et la liste est effacée.

mobile-scripts-setting = Exécuter les scripts des documents
mobile-scripts-setting-about = Les formulaires peuvent vérifier la saisie, calculer des totaux et poser des questions. Les scripts s’exécutent isolés : ils n’accèdent pas à vos fichiers, et une impression ou un lien vous est toujours demandé d’abord.
mobile-sounds-beep = Bips des scripts
mobile-sounds-beep-about = Le son d’alerte du système quand un script d’un document demande un bip.
mobile-scripts-off-notice = Ce document contient des scripts et les scripts des documents sont désactivés : certains de ses champs peuvent ne pas réagir.
mobile-scripts-stopped-notice = Les scripts de ce document sont arrêtés : certains de ses champs peuvent ne pas réagir.
mobile-scripts-failed-notice = Les scripts de ce document se sont arrêtés : l’un d’eux a duré trop longtemps ou utilisé trop de mémoire.
mobile-scripts-turn-on = Activer
mobile-script-alert-title = Message de « { $file } »
mobile-script-response-title = « { $file } » demande
mobile-script-from-document = De ce document — pas de { $app }
mobile-script-password-hint = Votre réponse va au script de ce document, pas à { $app }.
mobile-script-continue = Continuer
mobile-script-dont-continue = Ne pas continuer
mobile-scripts-stop = Arrêter les scripts
mobile-script-answer = Votre réponse
mobile-scripts-paused = Ce document a ouvert trop de dialogues : ses scripts sont en pause.
mobile-scripts-resume = Reprendre
mobile-script-link-title = Ouvrir { $host } ?
mobile-script-link-about = Les scripts de ce document veulent ouvrir { $link }.
# Both apps, under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
mobile-script-link-leak-warning = Cette adresse contient du texte de votre formulaire ({ $fields }). L’ouvrir partagera ces données avec { $host }.
mobile-script-open-link = Ouvrir le lien
mobile-script-link-refused = Ce document a tenté d’ouvrir un lien qui n’est pas une adresse web ou e-mail. Il n’a pas été ouvert.
mobile-script-reset-title = Effacer les champs du formulaire ?
mobile-script-reset-about = Les scripts de ce document demandent d’effacer ce qui a été rempli. Vous pourrez l’annuler.
mobile-script-reset = Effacer les champs
mobile-script-launch-refused = Ce document a tenté d’ouvrir un autre fichier ou une autre application. Il n’a pas été ouvert.
mobile-action-submit-auto-refused = Ce document a tenté d’envoyer automatiquement le formulaire à { $host }. Rien n’a été envoyé.
mobile-action-submit-http-refused = Ce document a tenté d’envoyer le formulaire à { $host } sans chiffrement. Rien n’a été envoyé.
mobile-action-submit-private-refused = Ce document a tenté d’envoyer le formulaire à une adresse locale ou privée ({ $host }). Rien n’a été envoyé.
mobile-action-submit-scheme-refused = Ce document a tenté d’envoyer le formulaire à une adresse non prise en charge. Rien n’a été envoyé.
mobile-submit-title = Envoyer le formulaire à { $host } ?
mobile-submit-about = Ce document veut envoyer les données du formulaire à { $url }.
mobile-submit-fields-heading = Champs à envoyer ({ $format })
mobile-submit-fields-empty = Aucun champ rempli.
mobile-submit-whole-heading = Ce qui est envoyé
mobile-submit-whole-pdf = Le document entier (PDF)
mobile-submit-format-html = Formulaire HTML
mobile-submit-format-fdf = FDF
mobile-submit-format-xfdf = XFDF
mobile-submit-send = Envoyer le formulaire
mobile-submit-sending = Envoi du formulaire à { $host }…
mobile-submit-sent = Formulaire envoyé à { $host } (HTTP { $status }).
mobile-submit-http-error = Impossible d’envoyer le formulaire à { $host }. Le serveur a renvoyé HTTP { $status }.
mobile-submit-network-error = Impossible d’envoyer le formulaire à { $host }. Vérifiez votre connexion et réessayez.
mobile-submit-private-error = Le formulaire n’a pas été envoyé à { $host }. L’adresse pointe vers un réseau local ou privé.
mobile-field-invalid = Ce champ n’accepte pas ce qui a été saisi. Modifiez-le ou touchez Annuler pour revenir en arrière.

layers = Calques
layers-help = Afficher ou masquer les calques du document
layers-reset = Réinitialiser les calques
layers-reset-help = Rétablir la visibilité par défaut des calques du document
layer-show = Afficher { $name }
layer-hide = Masquer { $name }
layer-locked = Verrouillé par le document
layer-locked-help = { $name } est verrouillé par le document et ne peut pas être basculé
layer-unnamed = Calque { $n }
layer-radio-help = Un seul calque de ce groupe peut être affiché à la fois
layer-expand = Déplier { $name }
layer-collapse = Replier { $name }
layers-empty = Ce document ne contient aucun calque.
mobile-layers = Calques
mobile-layers-reset = Réinitialiser les calques
mobile-layer-show = Afficher { $name }
mobile-layer-hide = Masquer { $name }
mobile-layer-locked = Verrouillé par le document
mobile-layer-unnamed = Calque { $n }
mobile-layer-radio-group = Un seul calque de ce groupe peut être affiché à la fois

## Présenter : en plein écran, une page à la fois.

present = Présenter
exit-presentation = Quitter la présentation
previous-slide = Diapositive précédente
next-slide = Diapositive suivante
pause-auto-advance = Mettre l’avance automatique en pause
resume-auto-advance = Reprendre l’avance automatique
scope-presentation = Présentation
fullscreen-notice = Ce document est prévu pour s’ouvrir en présentation plein écran.
fullscreen-notice-action = Présenter
gotor-confirm-title = Ouvrir { $name } ?
gotor-confirm-body-parent = { $name } se trouve hors du dossier de ce document.
gotor-confirm-body-absolute = { $name } se trouve ailleurs sur cet ordinateur.
gotor-confirm-body-symlink = { $name } renvoie à un fichier hors du dossier de ce document.
gotor-confirm-open = Ouvrir le fichier
gotor-sandboxed-title = Trouver { $name }
gotor-sandboxed-body = Ce document renvoie à un autre PDF qui n’est pas ouvert. Choisissez le fichier pour l’ouvrir.
gotor-sandboxed-body-hint = Il s’appelle { $name }.
gotor-sandboxed-pick = Choisir un fichier…
gotor-not-found = Impossible de trouver { $name }.
gotor-blocked = Impossible d’ouvrir { $name }.
gotor-open-failed = Impossible d’ouvrir { $name }.
mobile-present = Présenter
mobile-exit-presentation = Quitter la présentation
mobile-previous-slide = Diapositive précédente
mobile-next-slide = Diapositive suivante
mobile-pause-auto-advance = Mettre l’avance automatique en pause
mobile-resume-auto-advance = Reprendre l’avance automatique
mobile-fullscreen-notice = La présentation est en cours. Touchez Terminé pour la quitter.
mobile-gotor-sandboxed-title = Trouver { $name }
mobile-gotor-sandboxed-body = Ce document renvoie à un autre PDF qui n’est pas ouvert. Choisissez le fichier pour l’ouvrir.
mobile-gotor-sandboxed-pick = Choisir un fichier…
mobile-gotor-blocked = Impossible d’ouvrir { $name }.

settings-active-content = Contenu actif
settings-media = Audio et vidéo
settings-media-about = Lire l’audio et la vidéo intégrés dans un PDF.
settings-3d = Modèles 3D
settings-3d-about = Ouvrir les modèles 3D interactifs intégrés dans un PDF.
mobile-settings-active-content = Contenu actif
mobile-settings-media = Audio et vidéo
mobile-settings-media-about = Lire l’audio et la vidéo intégrés dans un PDF.
mobile-settings-3d = Modèles 3D
mobile-settings-3d-about = Ouvrir les modèles 3D interactifs intégrés dans un PDF.

mobile-tabs = Onglets
mobile-new-tab = Nouvel onglet
mobile-close-tab = Fermer l’onglet
mobile-close-other-tabs = Fermer les autres onglets
mobile-mute-tab = Couper le son de l’onglet
mobile-unmute-tab = Réactiver le son de l’onglet
mobile-all-tabs = Tous les onglets
mobile-recently-closed = Fermés récemment
mobile-reopen-closed-tab = Rouvrir l’onglet fermé
mobile-show-next-tab = Afficher l’onglet suivant
mobile-show-previous-tab = Afficher l’onglet précédent
mobile-show-tab-n = Afficher l’onglet { $n }
mobile-show-last-tab = Afficher le dernier onglet
mobile-tab-of = Onglet { $current } sur { $count }
mobile-tab-playing = Lecture en cours
mobile-tab-muted = Son coupé

## Google Drive
drive-open-title = Ouvrir ce PDF depuis Google Drive ?
drive-open-about = Connectez-vous avec Google pour l’ouvrir. { $app } ne voit que les fichiers que vous ouvrez ou créez avec lui.
drive-save-title = Enregistrer « { $name } » dans Google Drive ?
drive-save-about = Connectez-vous avec Google pour l’enregistrer. Vos modifications restent ici en attendant.
drive-sign-in = Se connecter avec Google
drive-opening = Ouverture depuis Google Drive…
drive-saving = Enregistrement de « { $name } » dans Google Drive…
drive-saved = Enregistré dans Google Drive
drive-read-only = « { $name } » est en lecture seule dans Google Drive
drive-read-only-about = Enregistrer crée votre propre copie dans Google Drive ; Télécharger en garde une sur cet appareil.
drive-open-failed = Impossible d’ouvrir le fichier depuis Google Drive
drive-save-failed = Impossible d’enregistrer « { $name } » dans Google Drive
drive-not-pdf = « { $name } » n’est pas un PDF.
drive-unreachable = Impossible de joindre Google Drive
drive-try-again = Réessayer
drive-menu-save = Enregistrer (Drive)
drive-menu-save-as = Enregistrer sous (Drive)…
drive-menu-download = Télécharger…
drive-save-as-title = Enregistrer comme nouveau fichier dans Google Drive
drive-save-as-about = Le nouveau PDF va dans votre Google Drive, et cet onglet travaille désormais dessus.
drive-save-as-name = Nom du fichier
drive-disconnect = Déconnecter Google Drive
drive-disconnected = Google Drive déconnecté

web-files-stay-local = Vos fichiers restent sur cet appareil.
web-open-from-drive = Ouvrir depuis Google Drive
web-save-to-drive = Enregistrer dans Google Drive
web-privacy = Confidentialité
web-privacy-about = Les PDF que vous ouvrez et votre position de lecture sont conservés uniquement sur cet appareil, dans le stockage de votre navigateur, pour une réouverture rapide, jusqu’à ce que vous les supprimiez ou que le navigateur les efface pour libérer de l’espace. Vous pouvez les effacer dans les Réglages. Seuls les fichiers que vous choisissez de partager ou d’envoyer vers Google Drive quittent votre navigateur.
web-markup-and-edit = Annoter et modifier
web-save-copy = Enregistrer une copie
web-arrange-pages = Réorganiser les pages
web-export-reduce = Exporter ou réduire la taille du fichier
web-no-outline = Ce document n’a pas de plan.
web-return-to-pdf = Revenir au PDF
web-clear-recents = Effacer les fichiers récents
web-move-earlier = Déplacer plus tôt
web-move-later = Déplacer plus tard
web-export-plain-text = Texte brut
web-export-markdown = Markdown
web-ocr-about = Téléchargez les modèles de reconnaissance si nécessaire et reconnaissez les pages numérisées sur cet appareil.
web-redact-about-properties = Le texte correspondant dans les propriétés du document, les signets et les annotations est également supprimé.
web-previous = Précédent
web-next = Suivant
web-recent-files = Fichiers récents
web-remove-recent = Retirer { $name } des fichiers récents
web-release-scope = Nouveautés de toutes les applications. Les fonctions varient selon l’appareil.

## What's new
whats-new = Nouveautés
whats-new-in = Nouveautés de la version { $version }
now-using = Vous utilisez maintenant la version { $version }
see-whats-new = Voir les nouveautés

## P0 engine tools: properties inspector, permissions, flatten, image export, split/merge, trim margins, snapshot

# File menu and Start screen: combine several PDF files into one document.
merge-pdfs = Fusionner des PDF…
# File menu: make a new PDF from image files.
create-pdf-from-images = Créer un PDF à partir d’images…
# Start screen drop zone hint: people can drop PDFs or image files; $keys is the shortcut (⌘O).
start-drop-hint-media = Déposez des PDF ou des images ici, ou appuyez sur { $keys }
# File -> Export submenu: save pages as PNG, JPEG or WebP images.
export-page-images = Images…
# Command palette and dialog title for export-page-images.
export-as-images = Exporter les pages en images
# Page thumbnail context menu: export selected pages as images.
page-export-as-images = Exporter en images…
# File -> Export submenu: extract embedded images from the PDF.
export-embedded-images = Images intégrées…
# Command palette and dialog title for export-embedded-images.
export-as-embedded-images = Exporter les images intégrées
# Edit menu: select every odd-numbered page in the Pages panel.
select-odd-pages = Sélectionner les pages impaires
# Edit menu: select every even-numbered page in the Pages panel.
select-even-pages = Sélectionner les pages paires
# Edit menu: reverse the order of selected pages or all pages.
reverse-pages = Inverser l’ordre des pages
# Page thumbnail context menu: reverse the selected pages.
page-reverse = Inverser
# Edit menu and Pages menu: split the PDF into separate files.
split-pdf = Diviser…
# Command palette: open the Split dialog.
split-pdf-long = Diviser le PDF
# Edit menu and Document menu: permanently bake form fields and annotations into page content.
flatten-forms-and-markup = Aplatir les formulaires et les annotations…
# Edit menu and page context menu: drag a rectangle to copy or save a PNG of part of a page.
take-snapshot = Prendre un instantané
# Command palette: open Properties on Info with Remove all metadata checked.
remove-metadata-cmd = Supprimer toutes les métadonnées…
# Command palette: open Encrypt in Restrictions only mode.
restrict-permissions-cmd = Restreindre les autorisations…
# Crop bar button and Command palette: crop every page in scope to its drawn content.
crop-trim-margins = Rogner les marges
# Tooltip for crop-trim-margins.
crop-trim-margins-help = Rognent chaque page à son contenu dessiné
# Command palette: open Properties on the Security tab.
show-security = Afficher la sécurité
# Command palette: open Properties on the Fonts tab.
show-fonts = Afficher les polices
# Command palette: open Properties on the Attachments tab.
show-attachments = Afficher les pièces jointes
# Command palette: open Properties on the Page boxes tab.
show-page-boxes = Afficher les boîtes de page

# Properties inspector tabs.
props-tab-info = Infos
props-tab-security = Sécurité
props-tab-fonts = Polices
props-tab-attachments = Pièces jointes
props-tab-boxes = Boîtes de page
# Properties -> Info: checkbox to clear all Info fields and remove the XMP packet.
props-strip-metadata = Supprimer toutes les métadonnées, XMP compris
# Helper text under props-strip-metadata.
props-strip-metadata-note = Efface les champs ci-dessus (saisissez ceux que vous souhaitez conserver) et supprime l’application, le producteur, les dates et le paquet XMP.
# Properties -> Info: primary button label when props-strip-metadata is checked.
props-remove-metadata-btn = Supprimer les métadonnées
# Properties -> Info facts labels.
meta-words = Mots
meta-characters = Caractères
meta-counting = Comptage…
meta-tagged = Balisé
meta-language = Langue
meta-pdfa = PDF/A
meta-fast-web-view = Affichage web rapide
meta-yes = Oui
meta-no = Non
# Hint pill after stripping metadata.
props-metadata-removed = Métadonnées supprimées

# Properties -> Security tab.
sec-not-protected = Non protégé
sec-not-protected-about = Tout le monde peut l’ouvrir, l’imprimer, le copier et le modifier.
sec-encryption = Chiffrement
sec-password-to-open = Mot de passe pour l’ouvrir
sec-encrypted-metadata = Métadonnées chiffrées
sec-what-people-can-do = Ce que l’on peut faire
sec-honour-note = Les applications décident si elles respectent ces restrictions.
sec-change-protection = Modifier la protection…

# Properties -> Fonts tab.
fonts-summary = { $total ->
    [one] { $total } police
    [many] { $total } de polices
   *[other] { $total } polices
}
fonts-summary-unembedded = { $total ->
    [one] { $total } police · { $unembedded } non intégrée
    [many] { $total } de polices · { $unembedded } non intégrées
   *[other] { $total } polices · { $unembedded } non intégrées
}
fonts-embedded-subset = Sous-ensemble intégré
fonts-embedded = Intégrée
fonts-not-embedded = Non intégrée
fonts-pages = Pages { $pages }
fonts-page = Page { $page }
fonts-empty-title = Aucune police
fonts-empty-about = Ses pages ne contiennent pas de texte, ou uniquement des images.

# Properties -> Attachments tab.
attach-empty-title = Aucune pièce jointe pour l’instant
attach-empty-about = Les fichiers joints ici voyagent à l’intérieur du PDF.
attach-add = Ajouter une pièce jointe…
attach-save = Enregistrer la pièce jointe…
attach-remove = Supprimer la pièce jointe
attach-on-page = Page { $page }
attach-added-date = Ajoutée le { $date }
attach-removed-hint = « { $name } » supprimée
attach-saved-hint = « { $name } » enregistrée
attach-save-failed = Impossible d’enregistrer « { $name } »
attach-add-failed = Impossible de joindre « { $name } »

# Properties -> Page boxes tab.
boxes-page = Page
boxes-of = sur { $total }
boxes-prev-page = Page précédente
boxes-next-page = Page suivante
boxes-size = Taille
boxes-orientation = Orientation
boxes-portrait = Portrait
boxes-landscape = Paysage
boxes-square = Carré
boxes-rotation = Rotation
boxes-media = Zone de média
boxes-crop = Zone de recadrage
boxes-trim = Zone de rognage
boxes-bleed = Zone de fond perdu
boxes-art = Zone de contenu
boxes-at = à { $x }, { $y }
boxes-same-as-crop = Identique à la zone de recadrage
boxes-same-as-media = Identique à la zone de média
boxes-sizes-heading = Tailles dans ce document
boxes-pages-range = Pages { $range } · { $desc }
boxes-page-single = Page { $page } · { $desc }

# Encrypt dialog: modes and granular permissions.
enc-protection = Protection
enc-mode-open = Mot de passe pour l’ouvrir
enc-mode-restrict = Restrictions seules
enc-restrict-about = Tout le monde peut l’ouvrir. Modifier ce qu’il autorise nécessite le mot de passe des autorisations.
enc-restrict-toggle = Restreindre ce que l’on peut faire
enc-owner-password = Mot de passe des autorisations
enc-owner-verify = Vérifier le mot de passe des autorisations
enc-allow-heading = Autoriser à
enc-perm-print = Imprimer
enc-perm-print-hq = Imprimer en haute qualité
enc-perm-copy = Copier le texte et les images
enc-perm-modify = Modifier le contenu
enc-perm-annotate = Ajouter des commentaires
enc-perm-fill = Remplir les formulaires
enc-perm-assemble = Insérer, faire pivoter et supprimer des pages
enc-perm-accessibility = Lire avec des lecteurs d’écran
enc-encrypt-metadata = Chiffrer aussi les métadonnées
enc-restrict-button = Restreindre les autorisations
enc-err-same-password = Utilisez un mot de passe différent de celui qui permet de l’ouvrir.
enc-err-nothing-restricted = Rien n’est restreint. Décochez ce que les utilisateurs ne doivent pas pouvoir faire.

# Flatten forms and markup dialog.
flatten-title = Aplatir les formulaires et les annotations dans « { $name } » ?
flatten-about = Ils font désormais partie de la page : ils ne sont plus remplissables ni modifiables. L’annulation fonctionne jusqu’à l’enregistrement.
flatten-forms-check = { $count ->
    [one] Aplatir le champ de formulaire ({ $count })
    [many] Aplatir les champs de formulaire ({ $count })
   *[other] Aplatir les champs de formulaire ({ $count })
}
flatten-markup-check = { $count ->
    [one] Aplatir le commentaire et l’annotation ({ $count })
    [many] Aplatir les commentaires et les annotations ({ $count })
   *[other] Aplatir les commentaires et les annotations ({ $count })
}
flatten-scripts-warn = Ce formulaire exécute des scripts (calculs, vérifications). Une fois les champs aplatis, ils ne les exécutent plus.
flatten-signed-warn = Ses signatures numériques ne seront plus valides.
flatten-btn-both = Aplatir les formulaires et les annotations
flatten-btn-forms = Aplatir les champs de formulaire
flatten-btn-markup = Aplatir les annotations
flatten-choose-one = Choisissez ce qu’il faut aplatir.
flatten-done-both = { $forms } champs et { $markup } commentaires aplatis
flatten-done-forms = { $count ->
    [one] { $count } champ de formulaire aplati
    [many] { $count } de champs de formulaire aplatis
   *[other] { $count } champs de formulaire aplatis
}
flatten-done-markup = { $count ->
    [one] { $count } commentaire aplati
    [many] { $count } de commentaires aplatis
   *[other] { $count } commentaires aplatis
}

# Export pages as images & embedded images dialogs.
img-export-format = Format
img-export-resolution = Résolution
img-export-quality = Qualité
img-export-webp-note = Les images WebP sont enregistrées sans perte.
img-export-summary-each = { $count ->
    [one] { $count } image · { $w } × { $h } px
    [many] { $count } d’images · { $w } × { $h } px chacune
   *[other] { $count } images · { $w } × { $h } px chacune
}
img-export-summary-first = { $count } images · { $w } × { $h } px pour la page { $page }
img-export-size-warn = La page { $page } fait { $w } × { $h } px ; cela peut prendre un certain temps.
img-export-btn-one = Exporter l’image…
img-export-btn-many = Exporter { $count } images…
img-export-folder-title = Choisir un dossier pour les images
img-export-progress = Exportation de la page { $current } sur { $total }…
img-export-replace-title = { $count ->
    [one] Remplacer { $count } image dans « { $folder } » ?
    [many] Remplacer { $count } d’images dans « { $folder } » ?
   *[other] Remplacer { $count } images dans « { $folder } » ?
}
img-export-replace-about = Les fichiers existants portant le même nom seront écrasés.
img-export-replace-btn = Remplacer les images
img-export-done = { $count ->
    [one] { $count } image exportée
    [many] { $count } d’images exportées
   *[other] { $count } images exportées
}
img-export-show-folder = Afficher dans le dossier
img-export-failed = Impossible d’exporter les images
img-export-try-again = Réessayer

embed-format-original = Original
embed-skip-small = Ignorer les images de moins de 32 × 32 px
embed-counting = Comptage des images…
embed-summary = { $images ->
    [one] { $images } image sur { $pages } pages
    [many] { $images } d’images sur { $pages } pages
   *[other] { $images } images sur { $pages } pages
}
embed-summary-one-page = { $images ->
    [one] { $images } image sur 1 page
    [many] { $images } d’images sur 1 page
   *[other] { $images } images sur 1 page
}
embed-empty = Aucune image sur ces pages
embed-all-pages-btn = Exporter depuis toutes les pages
embed-export-failed = Impossible d’exporter les images intégrées

# Split PDF dialog.
split-title = Diviser « { $name } »
split-mode = Diviser
split-mode-count = Par nombre de pages
split-mode-at = Aux pages
split-mode-bookmarks = Par signets
split-pages-per-file = Pages par fichier
split-start-at = Commencer un nouveau fichier à
split-start-at-placeholder = 5, 9, 14
split-err-count = Saisissez un nombre compris entre 1 et { $max }
split-err-pages = Saisissez des numéros de page compris entre 2 et { $max }
split-err-bookmarks = Ce document ne contient aucun signet de premier niveau.
split-unsaved-note = Inclut vos modifications non enregistrées.
split-btn = { $count ->
    [one] Diviser en { $count } fichier…
    [many] Diviser en { $count } de fichiers…
   *[other] Diviser en { $count } fichiers…
}
split-folder-title = Choisir un dossier pour les PDF divisés
split-replace-title = { $count ->
    [one] Remplacer { $count } fichier dans « { $folder } » ?
    [many] Remplacer { $count } de fichiers dans « { $folder } » ?
   *[other] Remplacer { $count } fichiers dans « { $folder } » ?
}
split-replace-btn = Remplacer les fichiers
split-done = { $count ->
    [one] Divisé en { $count } fichier
    [many] Divisé en { $count } de fichiers
   *[other] Divisé en { $count } fichiers
}
split-failed = Impossible de diviser le document

# Merge PDFs dialog & Create PDF from images.
merge-title = Fusionner des PDF
merge-this-document = { $name } (ce document)
merge-pages-count = { $count ->
    [one] { $count } page
    [many] { $count } de pages
   *[other] { $count } pages
}
merge-remove-file = Retirer de la liste
merge-add-files = Ajouter des fichiers…
merge-total = { $files } fichiers · { $pages } pages
merge-btn = Fusionner { $count } fichiers
merge-err-need-two = Ajoutez un autre fichier à fusionner.
merge-failed = Impossible de fusionner les PDF
merge-picker-title = Choisir des PDF à fusionner
images-to-pdf-picker-title = Choisir des images pour un nouveau PDF
images-to-pdf-done = { $count ->
    [one] PDF créé à partir de { $count } image
    [many] PDF créé à partir de { $count } d’images
   *[other] PDF créé à partir de { $count } images
}

# Trim margins (auto-crop).
trim-done = { $count ->
    [one] { $count } page rognée
    [many] { $count } de pages rognées
   *[other] { $count } pages rognées
}
trim-done-skipped = { $count ->
    [one] { $count } page rognée · { $skipped } sans rien à rogner
    [many] { $count } de pages rognées · { $skipped } sans rien à rogner
   *[other] { $count } pages rognées · { $skipped } sans rien à rogner
}
trim-nothing = Rien à rogner sur ces pages

# Snapshot (region screenshot capture).
snapshot-prompt = Faites glisser pour capturer une zone
snapshot-save = Enregistrer…
snapshot-copy = Copier
snapshot-close = Fermer
snapshot-copied = Image de { $w } × { $h } px copiée
snapshot-saved = Instantané enregistré
snapshot-copy-failed = Impossible de copier l’image
snapshot-save-failed = Impossible d’enregistrer l’instantané
snapshot-dpi-72 = 72 dpi
snapshot-dpi-144 = 144 dpi
snapshot-dpi-288 = 288 dpi

flatten-title-forms = Aplatir les champs de formulaire dans « { $name } » ?
flatten-title-markup = Aplatir les annotations dans « { $name } » ?
embed-empty-all = Ce PDF ne contient aucune image intégrée.


## P1 vector/object-level PDF tools: impose, margins, size analyzer, watermarks, header/footer, colour spaces, greyscale, PDF/A, linearization

# File menu: export an archival PDF/A-2b copy.
save-as-pdfa = Enregistrer au format PDF/A…
# Edit menu: arrange multiple pages per sheet or make a saddle-stitch booklet.
arrange-on-sheets = Disposer sur des feuilles…
# Edit menu: inspect and remove watermarks or stamps.
remove-watermarks = Supprimer les filigranes…
# Edit menu and Pages menu: add 6-slot running headers and footers.
header-footer = Ajouter un en-tête et un pied de page…
# Edit menu: convert pages to true vector and image greyscale.
convert-to-greyscale = Convertir en niveaux de gris…
# Command palette: open Arrange on sheets in Booklet mode.
make-booklet-cmd = Créer un livret…
# Command palette: open Page size in Margins mode.
add-margins-cmd = Ajouter des marges…
# Command palette: open Reduce file size showing the breakdown.
show-size-breakdown = Afficher la répartition de la taille du fichier
# Command palette: open Reduce file size with Fast web view checked.
save-fast-web-view-copy = Enregistrer une copie en affichage web rapide…
# Command palette: open Properties -> Pages scrolled to colour spaces.
show-colour-spaces = Afficher les espaces colorimétriques
# Command palette: open Properties -> Pages scrolled to annotation counts.
show-annotation-counts = Afficher le nombre d’annotations

# Command palette search keywords (not shown as titles; comma-separated synonyms).
kw-arrange = n-up, 2-up, 4-up, pages par feuille, imposition, livret, piqûre à cheval
kw-margins = agrandir la page, fond perdu, zone de page
kw-greyscale = niveaux de gris, noir et blanc, monochrome
kw-fast-web = linéariser, linéarisation, optimiser pour le web
kw-pdfa = archive, archivage, PDF/A-2b, long terme
kw-watermarks = supprimer un filigrane, tampon, texte en arrière-plan
kw-header-footer = en-tête courant, pied de page, date, numéro de page
kw-size = analyser, pourquoi si volumineux, espace utilisé

# Arrange on sheets (N-up and booklet) dialog.
impose-title = Disposer sur des feuilles
impose-mode = Disposition
impose-mode-nup = Pages par feuille
impose-mode-booklet = Livret
impose-per-sheet = Pages par feuille
impose-binding = Reliure
impose-binding-left = Bord gauche
impose-binding-right = Bord droit
impose-sheet = Feuille
impose-orientation = Orientation
impose-orient-portrait = Portrait
impose-orient-landscape = Paysage
impose-booklet-orient-note = Feuilles paysage, deux pages côte à côte.
impose-order = Ordre
impose-order-row-ltr = De gauche à droite, puis vers le bas
impose-order-col-ltr = Vers le bas, puis de gauche à droite
impose-order-row-rtl = De droite à gauche, puis vers le bas
impose-booklet-padding = { $blanks ->
    [one] Pages : { $pages } · Feuilles : { $sheets } · { $blanks } page blanche à la fin.
    [many] Pages : { $pages } · Feuilles : { $sheets } · { $blanks } de pages blanches à la fin.
   *[other] Pages : { $pages } · Feuilles : { $sheets } · { $blanks } pages blanches à la fin.
}
impose-gutter = Gouttière
impose-margin = Marge
impose-auto-rotate = Faire pivoter les pages pour qu’elles tiennent
impose-pages = Pages
impose-scope-all = Toutes les pages
impose-scope-selected = { $count ->
    [one] Page sélectionnée ({ $count })
    [many] Pages sélectionnées ({ $count })
   *[other] Pages sélectionnées ({ $count })
}
impose-scope-range = Pages…
impose-sheet-of = Feuille { $current } sur { $total }
impose-prev-sheet = Feuille précédente
impose-next-sheet = Feuille suivante
impose-foot-nup = { $sheets ->
    [one] { $pages } pages sur 1 feuille ({ $paper }, { $orient }). Annuler les remet en place.
    [many] { $pages } pages sur { $sheets } feuilles ({ $paper }, { $orient }). Annuler les remet en place.
   *[other] { $pages } pages sur { $sheets } feuilles ({ $paper }, { $orient }). Annuler les remet en place.
}
impose-foot-booklet = { $sheets ->
    [one] { $pages } pages sur 1 feuille, imprimées recto verso. Retournez sur le bord court.
    [many] { $pages } pages sur { $sheets } feuilles, imprimées recto verso. Retournez sur le bord court.
   *[other] { $pages } pages sur { $sheets } feuilles, imprimées recto verso. Retournez sur le bord court.
}
impose-btn-nup = Disposer les pages
impose-btn-booklet = Créer le livret
impose-err-number = Saisissez un nombre, 0 ou plus.
impose-err-tight = Les marges ne laissent pas de place aux pages. Réduisez-les.
impose-done-nup = { $pages } pages disposées sur { $sheets } feuilles
impose-done-booklet = Livret créé sur { $sheets } feuilles
impose-failed = Impossible de disposer les pages

# Page size dialog: Add margins mode.
size-mode-paper = Format du papier
size-mode-margins = Marges
margin-top = Haut
margin-bottom = Bas
margin-left = Gauche
margin-right = Droite
margin-link = Identiques sur les quatre côtés
margin-content = Contenu
margin-keep = Conserver en place
margin-centre = Centrer sur la page
margin-foot-same = { $count ->
    [one] 1 page passe de { $from } à { $to }.
    [many] { $count } de pages passent de { $from } à { $to }.
   *[other] { $count } pages passent de { $from } à { $to }.
}
margin-foot-mixed = Ajoute des marges à { $count } pages.
margin-btn = Ajouter des marges
margin-err-number = Saisissez un nombre pour chaque côté, 0 ou plus.
margin-err-too-large = Les pages ne peuvent pas dépasser 5 080 × 5 080 mm.
margin-err-zero = Saisissez une marge pour au moins un côté.
margin-done = { $count ->
    [one] Marges ajoutées à { $count } page
    [many] Marges ajoutées à { $count } de pages
   *[other] Marges ajoutées à { $count } pages
}

# Reduce file size: Size breakdown & Fast web view.
size-heading = Contenu de ce fichier
size-readout = { $category } : { $size }, { $share } % du fichier
size-bar-now = Actuel
size-bar-copy = Copie
size-col-category = Catégorie
size-col-size = Taille
size-col-share = Part
size-col-copy = Copie
size-cat-images = Images
size-cat-fonts = Polices
size-cat-content = Flux de contenu
size-cat-metadata = Métadonnées et XMP
size-cat-attachments = Pièces jointes
size-cat-annots = Annotations et formulaires
size-cat-structure = Structure
size-none = Aucun
size-bytes-tip = { $bytes } octets
size-superseded = Inclut { $size } de { $updates } enregistrements précédents, que chaque niveau supprime.
size-reading = Lecture du fichier…
size-failed = Impossible de lire le contenu de ce fichier.
reduce-linearize = Affichage web rapide
reduce-linearize-help = La première page s’affiche avant l’arrivée du reste du fichier.

# Remove watermarks dialog.
wm-title = Supprimer les filigranes
wm-select-all = Tout sélectionner
wm-selected-count = { $selected } sur { $total }
wm-kind-annotation = Annotation de filigrane
wm-kind-marked = Filigrane marqué
wm-kind-layer = Calque de filigrane
wm-kind-stamp = Annotation de tampon
wm-kind-artwork = Motif répété
wm-places = { $count ->
    [one] { $count } emplacement
    [many] { $count } d’emplacements
   *[other] { $count } emplacements
}
wm-scanning = Recherche de filigranes · page { $current } sur { $total }
wm-empty-title = Aucun filigrane trouvé
wm-empty-about = Recherche sur toutes les pages ({ $pages }) : annotations de filigrane et de tampon, filigranes marqués, calques de filigrane et motifs pâles répétés.
wm-empty-add = Ajouter un filigrane…
wm-scan-failed = Impossible de rechercher les filigranes
wm-foot = { $count ->
    [one] Supprime { $count } filigrane sur { $pages } pages. Annuler le rétablit.
    [many] Supprime { $count } de filigranes sur { $pages } pages. Annuler les rétablit.
   *[other] Supprime { $count } filigranes sur { $pages } pages. Annuler les rétablit.
}
wm-foot-none = Cochez les filigranes à supprimer.
wm-btn = { $count ->
    [one] Supprimer { $count } filigrane
    [many] Supprimer { $count } de filigranes
   *[other] Supprimer { $count } filigranes
}
wm-done = { $count ->
    [one] { $count } filigrane supprimé
    [many] { $count } de filigranes supprimés
   *[other] { $count } filigranes supprimés
}
wm-failed = Impossible de supprimer les filigranes

# Add header and footer (6-slot mode in Stamps dialog).
hf-title = Ajouter un en-tête et un pied de page
hf-about = Du texte en haut et en bas de chaque page.
hf-position = Position
hf-words-at = Texte { $slot }
hf-chip-date = Date
hf-chip-page = Page
hf-chip-pages = Pages
hf-chip-title = Titre
hf-chip-filename = Nom du fichier
hf-chip-tip = Insère { $token } : { $example }
hf-font = Police
hf-font-sans = Sans empattements
hf-font-serif = Avec empattements
hf-font-mono = Monospace
hf-font-other = Autre police…
hf-size = Taille
hf-date-style = Style de date
hf-from-edge = Depuis le bord
hf-skip-first = Exclure la première page
hf-err-unknown-macro = Impossible de remplacer « { $token } ». Utilisez l’un des boutons ci-dessous.
hf-err-empty = Saisissez du texte dans au moins un emplacement.
hf-foot = { $count ->
    [one] Sur { $count } page.
    [many] Sur { $count } de pages.
   *[other] Sur { $count } pages.
}
hf-btn = Ajouter un en-tête et un pied de page
hf-done = { $count ->
    [one] En-tête et pied de page ajoutés à { $count } page
    [many] En-tête et pied de page ajoutés à { $count } de pages
   *[other] En-tête et pied de page ajoutés à { $count } pages
}

# Properties -> Pages tab: Colour spaces & Annotation counts.
props-tab-pages = Pages
props-colour-label = Couleur
props-annots-label = Annotations
props-colour-heading = Couleur dans ce document
props-colour-convert = Convertir en niveaux de gris…
props-colour-col-space = Espace colorimétrique
props-colour-col-pages = Pages
props-colour-col-used = Utilisé pour
props-colour-output-intent = Intention de sortie
props-colour-none = Aucun
props-colour-images = { $count ->
    [one] Images ({ $count })
    [many] Images ({ $count })
   *[other] Images ({ $count })
}
props-colour-text-drawings = texte, dessins
props-annots-heading = Annotations dans ce document
props-annots-col-type = Type
props-annots-col-count = Nombre
props-annots-empty = Aucune annotation

# Save as PDF/A dialog.
pdfa-title = Enregistrer au format PDF/A
pdfa-about = Une copie d’archivage de « { $name } ».
pdfa-standard = Norme
pdfa-standard-value = PDF/A-2b
pdfa-fonts-ok = { $count ->
    [one] { $count } police est intégrée
    [many] Les { $count } de polices sont intégrées
   *[other] Les { $count } polices sont intégrées
}
pdfa-fonts-none = Aucune police à intégrer
pdfa-fonts-missing = { $count ->
    [one] « { $font } » n’est ni intégrée ni présente sur cet ordinateur. Installez-la, puis vérifiez à nouveau.
    [many] { $count } de polices ne sont ni intégrées ni présentes sur cet ordinateur ({ $font }). Installez-les, puis vérifiez à nouveau.
   *[other] { $count } polices ne sont ni intégrées ni présentes sur cet ordinateur ({ $font }). Installez-les, puis vérifiez à nouveau.
}
pdfa-check-again = Vérifier à nouveau
pdfa-colour = Ajoute une intention de sortie sRGB
pdfa-colour-kept = Conserve l’intention de sortie existante
pdfa-transparency = La transparence est conservée (autorisée en PDF/A-2)
pdfa-scripts-remove = { $count ->
    [one] 1 script sera supprimé
    [many] { $count } de scripts seront supprimés
   *[other] { $count } scripts seront supprimés
}
pdfa-scripts-none = Aucun script
pdfa-attachments-remove = { $count ->
    [one] 1 pièce jointe non compatible PDF/A sera supprimée
    [many] { $count } de pièces jointes non compatibles PDF/A seront supprimées
   *[other] { $count } pièces jointes non compatibles PDF/A seront supprimées
}
pdfa-attachments-none = Aucune pièce jointe à supprimer
pdfa-password = La copie n’a pas de mot de passe
pdfa-metadata = Le paquet XMP est écrit
pdfa-signed-warn = Les signatures numériques ne resteront pas valides dans la copie d’archivage.
pdfa-btn = Enregistrer la copie PDF/A…
pdfa-saved = « { $name } » enregistré
pdfa-failed = Impossible d’enregistrer la copie PDF/A

# Convert to greyscale dialog.
grey-title = Convertir en niveaux de gris
grey-include-markup = Inclure aussi les annotations et les champs de formulaire
grey-summary = { $pages ->
    [one] Modifie { $images } images et { $spaces } espaces colorimétriques sur 1 page. Le texte reste du texte sélectionnable.
    [many] Modifie { $images } images et { $spaces } espaces colorimétriques sur { $pages } pages. Le texte reste du texte sélectionnable.
   *[other] Modifie { $images } images et { $spaces } espaces colorimétriques sur { $pages } pages. Le texte reste du texte sélectionnable.
}
grey-btn = Convertir en niveaux de gris
grey-done = { $count ->
    [one] { $count } page convertie en niveaux de gris
    [many] { $count } de pages converties en niveaux de gris
   *[other] { $count } pages converties en niveaux de gris
}
grey-failed = Impossible de convertir en niveaux de gris
grey-already = Ces pages sont déjà en niveaux de gris.
## Standards and accessibility inspector & guided repair (#417)

# File menu: open the standards and accessibility inspector dialog.
check-accessibility = Vérifier les normes et l’accessibilité…
# Command palette: open the standards dialog directly on the Repair pane.
repair-accessibility = Réparer l’accessibilité…
# Command palette keywords for check-accessibility.
check-accessibility-words = accessibilité, a11y, pdf/ua, pdf/a, wcag, balisé, balises, structure, normes, conformité, verapdf, lecteur d’écran, inspecteur, vérifier
# Command palette keywords for repair-accessibility.
repair-accessibility-words = texte alternatif, texte de remplacement, corriger les balises, baliser le pdf, langue, titre, décoratif, décorative, artefact, accessibilité, réparer, wcag, pdf/ua, pdf/a, a11y, verapdf
# Dialog title for check-accessibility.
a11y-title = Vérifier les normes et l’accessibilité
# Segmented pane labels inside the dialog.
a11y-pane-findings = Constats
a11y-pane-repair = Réparation
# Section headers inside Findings.
a11y-sec-claims = Déclarations
a11y-sec-doc = Document et métadonnées
a11y-sec-fonts = Polices et texte
a11y-sec-structure = Structure
a11y-sec-person = Vérification humaine
# Section summary: how many checks failed in this section.
a11y-sec-fails = { $fail } sur { $total } échouent
a11y-sec-all-pass = Tous les { $total } passent
# Head strip states.
a11y-checking-pages = Vérification de { $pages } pages…
a11y-head-fails = { $fail ->
    [one] 1 contrôle échoue · { $review } à vérifier par une personne
    [many] { $fail } de contrôles échouent · { $review } à vérifier par une personne
   *[other] { $fail } contrôles échouent · { $review } à vérifier par une personne
}
a11y-head-claim-fails = { $fail ->
    [one] Déclare { $claim }, mais 1 contrôle échoue
    [many] Déclare { $claim }, mais { $fail } de contrôles échouent
   *[other] Déclare { $claim }, mais { $fail } contrôles échouent
}
a11y-head-all-pass = Réussit tous les { $pass } contrôles · { $review } à vérifier par une personne
a11y-head-repaired = Corrigé { $fixed } des { $before } contrôles en échec. Il en reste { $remaining } en échec.
a11y-head-repaired-all = Tous les { $fixed } contrôles en échec ont été corrigés.
a11y-head-undone = La réparation a été annulée.
# Claims section text.
a11y-claims-note = Ce que le fichier déclare respecter. Une déclaration ne vaut pas preuve : les contrôles ci-dessous vérifient ce qui peut l’être ici.
a11y-not-claimed = Non déclaré
a11y-claimed = { $standard } déclaré
a11y-checking = Vérification…
a11y-fixed-now = Corrigé
a11y-needs-person = À vérifier
a11y-go-to-page = Aller à la page { $page }
a11y-show-all = Afficher les { $count }
a11y-back-to-check = Retour au contrôle
a11y-jump-pill = Page { $page }, { $item }
# Repair pane head strip & automatic fixes.
a11y-repair-head = { $auto ->
    [one] Corrige 1 contrôle en échec. { $guided } en attente de votre saisie.
    [many] Corrige { $auto } de contrôles en échec. { $guided } en attente de votre saisie.
   *[other] Corrige { $auto } contrôles en échec. { $guided } en attente de votre saisie.
}
a11y-repair-signed-warn = La réparation modifie le document signé : ses signatures indiqueront qu’il a été modifié.
a11y-auto = Corriger la structure et les métadonnées
a11y-auto-note = Ne modifie pas l’apparence des pages et n’écrit jamais de texte alternatif.
a11y-what-changes = Ce qui change ({ $count })
a11y-chg-mark-tagged = Marquer le document comme balisé
a11y-chg-display-title = Afficher le titre à la place du nom du fichier
a11y-chg-tabs = { $count ->
    [one] Définir l’ordre de tabulation selon la structure sur 1 page
    [many] Définir l’ordre de tabulation selon la structure sur { $count } de pages
   *[other] Définir l’ordre de tabulation selon la structure sur { $count } pages
}
a11y-chg-xmp = Copier le titre et la langue dans les métadonnées XMP
a11y-chg-build-tree = Construire l’arbre de structure à partir de la mise en page
a11y-chg-repair-tree = Réparer l’arbre parent de la structure
a11y-chg-tag-text = { $count ->
    [one] Baliser 1 segment de texte non balisé dans l’ordre de lecture
    [many] Baliser { $count } de segments de texte non balisés dans l’ordre de lecture
   *[other] Baliser { $count } segments de texte non balisés dans l’ordre de lecture
}
a11y-chg-artifacts = { $count ->
    [one] Marquer 1 élément graphique non balisé comme décoratif
    [many] Marquer { $count } d’éléments graphiques non balisés comme décoratifs
   *[other] Marquer { $count } éléments graphiques non balisés comme décoratifs
}
a11y-chg-link-annots = Relier { $links } liens et { $forms } champs de formulaire à la structure
a11y-chg-headings = { $count ->
    [one] Renuméroter 1 niveau de titre sauté
    [many] Renuméroter { $count } de niveaux de titre sautés
   *[other] Renuméroter { $count } niveaux de titre sautés
}
# Guided fixes: title, language, figures.
a11y-guided-title = Titre du document
a11y-use-heading = Utiliser « { $text } »
a11y-title-empty-err = Saisissez un titre ou laissez le champ vide.
a11y-guided-lang = Langue du document
a11y-lang-placeholder = p. ex. en-US
a11y-lang-invalid = « { $tag } » n’est pas une étiquette de langue. Les étiquettes utilisent des traits d’union, comme fr-FR.
a11y-lang-unknown = Étiquette de langue peu courante. Elle sera écrite telle que saisie.
a11y-figures-heading = Figures sans texte alternatif ({ $count })
a11y-figure-label = Page { $page } · figure { $index }
a11y-figure-placeholder = Décrivez ce que montre cette figure
a11y-decorative = Décorative
a11y-decorative-note = Les lecteurs d’écran l’ignoreront.
a11y-alt-weak = Décrivez ce que montre la figure, pas le fait que c’en soit une image.
# Repair pane actions & empty/error states.
a11y-apply = { $count ->
    [one] Appliquer 1 correction
    [many] Appliquer { $count } de corrections
   *[other] Appliquer { $count } corrections
}
a11y-apply-step = Cochez une correction ou décrivez une figure pour appliquer.
a11y-repaired = { $count ->
    [one] Accessibilité réparée : 1 contrôle corrigé
    [many] Accessibilité réparée : { $count } de contrôles corrigés
   *[other] Accessibilité réparée : { $count } contrôles corrigés
}
a11y-repair-failed = Impossible de réparer l’accessibilité
a11y-nothing-title = Rien à réparer
a11y-nothing-about = Tous les contrôles qui peuvent être corrigés ici réussissent.
a11y-show-findings = Afficher les constats
a11y-perms-blocked = Les autorisations de ce fichier n’autorisent aucune modification.
a11y-check-failed-title = Impossible de vérifier ce fichier
a11y-check-failed-about = Sa structure n’a pas pu être lue.
a11y-check-again = Vérifier à nouveau
# Properties -> Info: Standards summary row.
props-standards = Normes
props-standards-check = Vérifier…
props-standards-summary-fails = { $fail ->
    [one] { $claim } · { $tagged } · 1 contrôle échoue
    [many] { $claim } · { $tagged } · { $fail } de contrôles échouent
   *[other] { $claim } · { $tagged } · { $fail } contrôles échouent
}
props-standards-summary-pass = { $claim } · { $tagged } · réussit { $pass } contrôles
props-standards-none-claimed = Aucune déclaration
props-standards-tagged = balisé
props-standards-not-tagged = non balisé
a11y-title-placeholder = Ajoutez un titre au document

switch-vertical-tabs = Passer aux onglets verticaux
switch-horizontal-tabs = Passer aux onglets horizontaux
collapse-tab-rail = Réduire la barre d’onglets verticale
expand-tab-rail = Développer la barre d’onglets verticale
tabs-on-top = Onglets en haut
tabs-on-side = Onglets sur le côté
tab-position = Position des onglets
new-tab-group = Nouveau groupe d’onglets
add-new-tab-group = Ajouter à un nouveau groupe
add-to-group = Ajouter au groupe
remove-from-group = Retirer du groupe
collapse-tab-group = Réduire le groupe
expand-tab-group = Développer le groupe
rename-tab-group = Renommer le groupe…
change-group-color = Changer la couleur
ungroup-tabs = Dégrouper
close-tab-group = Fermer le groupe
open-in-group = Ouvrir dans le groupe
# Desktop: the + on a tab group's chip, a new tab (the start screen) in that group.
new-tab-in-group = Nouvel onglet dans le groupe
tab-group-name = Nom du groupe
resize-tab-rail = Redimensionner la barre d’onglets verticale
group-teal = Bleu sarcelle
group-blue = Bleu
group-purple = Violet
group-pink = Rose
group-red = Rouge
group-orange = Orange
group-yellow = Jaune
group-green = Vert
plugins-title = Plugins
plugins-about = Les plugins s’exécutent localement. Activer un plugin accorde les autorisations listées ci-dessous.
plugins-import = Importer un plugin…
plugins-invalid = Impossible d’importer ce plugin. Vérifiez son format, sa taille et son identifiant.
plugins-fault = Ce plugin s’est arrêté. Vérifiez ses autorisations avant de réessayer.
plugins-disabled = Désactivé
plugins-enabled = Activé
plugins-running = En cours
plugins-reload = Recharger le plugin
plugins-remove = Supprimer le plugin
plugins-run = Exécuter la commande
plugins-read = Lire les détails du document et la sélection
plugins-edit = Proposer des modifications à confirmer
plugins-ui = Afficher les contrôles
plugins-shader = Afficher une surface d’encre
plugins-gpu = Utiliser des graphismes hors écran
plugins-storage = Conserver les réglages locaux
plugins-preview = Dessiner un aperçu
plugins-busy = L’aperçu est encore en cours de rendu. Réessayez dans un instant.
plugins-style = Style de signature
plugins-standard = Standard
plugins-output = Générer du texte à copier ou à enregistrer
plugins-save-text = Enregistrer le texte…
plugins-save-failed = Impossible d’enregistrer ce texte. Choisissez un autre fichier et réessayez.
plugins-import-hint = Choisissez un seul paquet TOML, ou sélectionnez ensemble plugin.toml, main.js et un shade.wgsl facultatif.
plugins-result = Résultat du plugin
plugins-truncated = Seule la première partie de la sélection est incluse.
plugins-apply = Appliquer les modifications
plugins-ocr = Reconnaître le texte
plugins-image = Enregistrer l’image…
plugins-go = Aller à la page
plugins-cancel = Annuler
plugins-stale = La page a changé. Relancez le plugin.
plugins-failed = Impossible d’appliquer les modifications. Vérifiez la page et réessayez.
plugins-replay = Relancer
plugins-hand = Écriture manuscrite
plugins-material = Encre
plugins-color = Couleur
plugins-annotations-read = Lire les annotations
plugins-outline-read = Lire le plan
plugins-page-text = Lire le texte de la page
plugins-links-resolve = Résoudre les liens
plugins-page-preview = Lire un aperçu de page
plugins-export-text = Générer du texte à copier ou à enregistrer
plugins-export-image = Exporter une image
plugins-metadata-propose = Proposer des modifications de métadonnées à confirmer
plugins-ocr-request = Demander une reconnaissance de texte
plugins-page-shader = Appliquer un ombrage à une page
plugins-pdf-query = Interroger les détails d’une page PDF
plugins-page-overlay = Dessiner des superpositions sur la page
plugins-vector-recipe = Proposer des graphiques vectoriels à confirmer
plugins-table-compute = Calculer des tableaux à partir du contenu de la page
plugins-image-failed = Impossible d’enregistrer cette image. Choisissez un autre fichier et réessayez.
plugins-ocr-failed = Le texte de cette page n’a pas pu être reconnu. Réessayez.
sign-material = Type d’encre
sign-plain = Simple
sign-blood = Sang liquide
sign-watercolor = Aquarelle
sign-fountain = Stylo-plume
sign-ballpoint = Stylo à bille
sign-handwriting = Écriture
sign-slash = Paraphe
sign-cursive = Exécutif
sign-print = Italique
sign-loose = Délié
sign-vintage = Rétro
sign-replay = Rejouer
sign-ink-error = Impossible de générer l’effet d’encre. Choisissez « Standard » à la place.

cert-command = Signer avec un certificat…
cert-title = Signer avec un certificat
cert-about = Signez une copie de « { $name } ». L’original reste inchangé.
cert-source = Source du certificat
cert-file = Fichier PKCS#12
cert-card = Carte ou jeton
cert-private = Déverrouiller les certificats privés
cert-token-hint = Choisissez un jeton pour déverrouiller ses certificats. Vous devrez peut-être saisir à nouveau votre code PIN au moment de signer.
cert-pin-needed = Saisissez le code PIN du jeton.
cert-bad-url = Saisissez une URL HTTP ou HTTPS sans identifiant ni mot de passe.
cert-open-failed = Impossible d’ouvrir le certificat de signature. Vérifiez le fichier et le mot de passe.
cert-module = Choisissez une bibliothèque PKCS#11 de confiance fournie avec votre carte ou jeton. Elle s’exécutera sur cet ordinateur.
cert-pick = Certificat
cert-issuer = Délivré par { $issuer } · Expire le { $date }
cert-pin = Code PIN du jeton
cert-field = Champ de signature
cert-new = Créer un champ
cert-root = Choisir une racine de confiance pour l’horodatage…
cert-save = Signer et enregistrer…
cert-filename = { $name } signé.pdf
cert-failure = Impossible de signer la copie. { $error }
cert-reason = Motif (facultatif)
cert-location = Lieu (facultatif)
cert-details = Afficher les informations du signataire sur la page
cert-artwork = Image de signature
cert-no-art = Aucune
cert-add-time = Ajouter un horodatage de confiance
cert-server = Serveur d’horodatage
cert-custom = Serveur personnalisé…
cert-url = URL du serveur d’horodatage
cert-no-eligible = Aucun certificat de signature approprié n’a été trouvé. Choisissez un certificat valide qui autorise la signature de documents.
cert-store-empty = Aucun certificat de signature trouvé
cert-keychain-hint = Créez ou importez un certificat de signature dans Trousseaux d’accès, puis relancez la recherche.
cert-windows-hint = Importez un certificat de signature avec sa clé privée dans le magasin Personnel, puis relancez la recherche.
cert-open-keychain = Ouvrir Trousseaux d’accès
cert-open-windows = Ouvrir le Gestionnaire de certificats
cert-check-again = Relancer la recherche
cert-store-failed = Impossible d’ouvrir le gestionnaire de certificats. Essayez de l’ouvrir manuellement.
cert-changed = Le document a été modifié. Rouvrez la boîte de dialogue de signature pour le vérifier.
cert-encrypted = Un PDF protégé par mot de passe ne peut pas être signé. Supprimez son mot de passe, puis signez une copie.
cert-about-field = Signez le champ « { $field } » dans une copie de « { $name } ».
cert-time-privacy = Le serveur reçoit une empreinte de la signature et, pour un horodatage d’archivage, une empreinte du document. Le PDF reste sur cet appareil.

signatures-title = Signatures
signature-details = Détails de la signature
signature-view-cert = Afficher le certificat
signature-view-version = Afficher la version signée
signature-version = Version signée
signature-checking = Vérification des signatures…
signature-empty = Ce document ne contient aucune signature.
signature-read-failed = Impossible de vérifier les signatures. Rouvrez le PDF enregistré et réessayez.
signature-changed = Le document contient des modifications non enregistrées. Rouvrez une copie enregistrée pour vérifier ses signatures.
signature-preview-failed = Impossible d’afficher la version signée.
signature-intact = Le contenu signé est intact
signature-tampered = Le contenu signé a été modifié
signature-invalid = Échec de la vérification de la signature
signature-unsupported = Signature non prise en charge
signature-later = Il existe des révisions ultérieures
signature-latest = Aucune révision ultérieure
signature-coverage-unknown = On ignore quelles révisions la signature couvre
signature-signer = Signataire
signature-pdf-time = Heure indiquée dans le PDF
signature-cms-time = Heure déclarée par le signataire
signature-time = Heure de signature
signature-timestamp = Horodatage
signature-provider = Prestataire d’horodatage
signature-verified-time = Heure vérifiée
signature-absent = Aucun horodatage
signature-verified = Vérifié
signature-failed = Échec
signature-unknown = Inconnu
signature-unchecked = Non vérifié
signature-not-supported = Non pris en charge
signature-valid-at-timestamp = Valide à l’heure de l’horodatage
signature-valid-at-signing = Valide à l’heure déclarée
signature-valid-now = Valide actuellement
signature-permitted = Autorise la signature de documents
signature-trust = Confiance accordée au signataire
signature-trusted = De confiance
signature-untrusted = Non approuvé
signature-root = Choisir un certificat racine de confiance…
signature-root-hint = Choisissez un certificat racine de confiance au format PEM pour cette vérification uniquement. Les paramètres de confiance du système resteront inchangés.
signature-root-failed = Impossible de lire le certificat racine. Choisissez un certificat au format PEM.
signature-revocation = Révocation
signature-issuer = Émetteur
signature-serial = Numéro de série
signature-start = Valide à partir du
signature-end = Expire le
signature-fingerprint = Empreinte SHA-256
signature-embedded = Certificats intégrés
signature-yes = Oui
signature-no = Non
signature-reason = Motif
signature-location = Lieu
signature-contact = Contact

sig-panel-view = Voir les signatures
sig-panel-compare = Comparer les versions
sig-panel-current = Version actuelle
sig-panel-missing = Page absente de cette version
sig-panel-bytes = Plages d’octets
sig-panel-changes = Modifications autorisées
sig-panel-none = Aucune
sig-panel-forms = Remplir des formulaires et signer
sig-panel-notes = Remplir des formulaires, signer et annoter
sig-panel-system = Vérifié avec une racine du système.
sig-panel-explicit = Vérifié avec la racine sélectionnée.
sig-panel-usage = Le certificat ne permet pas de signer des documents.
sig-panel-expired = Un certificat de la chaîne a expiré.
sig-panel-future = Un certificat de la chaîne n’est pas encore valide.
sig-panel-self = Le certificat est autosigné.
sig-panel-roots = Aucune racine système n’est disponible.
sig-panel-invalid = Impossible de vérifier la chaîne de certificats.
sig-panel-root = Le certificat racine n’est pas de confiance.
sig-panel-intermediate = Il manque un certificat intermédiaire.
sig-panel-issuer = L’émetteur est inconnu.

web-sign-verify = Vérifier les signatures
web-sign-save = Signer et télécharger…
web-sign-key = Choisir la clé privée…
web-sign-pem = Si le fichier PEM ne contient pas de clé privée, choisissez un fichier de clé distinct.
web-sign-invisible = Signer sans marque visible
web-sign-local = La signature s’effectue dans ce navigateur. Le PDF et la clé privée restent sur cet appareil.

cert-sign-new-local = Local
cert-sign-new-signer = Signataire local
cert-sign-new-local-hint = Créez un certificat de test autosigné pour cette copie uniquement. Les autres utilisateurs ne lui feront pas automatiquement confiance.
cert-sign-new-local-cert = Certificat local autosigné
cert-sign-new-generate = Créer le certificat
cert-sign-new-formats = Choisissez un fichier PKCS#12, PEM ou DER. Pour les formats PEM et DER, vous pouvez choisir une clé privée distincte.
cert-sign-new-key = Choisir une clé privée distincte…
cert-sign-new-kind = Type de signature
cert-sign-new-approve = Approuver le document
cert-sign-new-lock = Certifier : aucune modification (P1)
cert-sign-new-forms = Certifier : autoriser formulaires et signatures (P2)
cert-sign-new-notes = Certifier : formulaires, signatures et commentaires (P3)
cert-sign-new-crls = Ajouter des listes de révocation…
cert-sign-new-lt = Pour la validation à long terme, ajoutez les listes DER à jour des chaînes du signataire et de l’autorité d’horodatage.
cert-sign-new-archive = Ajouter un horodatage d’archivage
cert-sign-new-name-limit = Saisissez un nom de 45 caractères maximum.
cert-sign-new-crl-limit = Choisissez jusqu’à 64 listes de révocation, pour un total de 32 Mio maximum.

sig-panel-trailing = Des données non vérifiées suivent la version signée
sig-panel-forbidden = Les modifications ultérieures ne sont pas autorisées
sig-panel-permitted = Les modifications ultérieures sont autorisées
sig-panel-unclear = Impossible de confirmer si les modifications ultérieures sont autorisées
sig-panel-good = Non révoqué
sig-panel-revoked = Révoqué
sig-panel-ltv = Validation à long terme
sig-panel-root-hint = Choisissez une racine PEM ou DER de confiance pour cette vérification uniquement. Les réglages du système ne changeront pas.

web-sign-format = Fichier PEM ou DER

sig-diff-revisions = Révisions ultérieures
sig-diff-fields = Champs modifiés
sig-diff-locked = Champs verrouillés modifiés
sig-diff-content = Contenu de page
sig-diff-evidence = Données de validation
sig-diff-other = Autres modifications

synctex-section = SyncTeX
synctex-enabled = Intégration SyncTeX
synctex-enabled-about = Permet aux éditeurs LaTeX d’aller vers une ligne de ce PDF et de revenir au code source.
synctex-editor = Éditeur TeX
synctex-editor-about = Ouvre la ligne source derrière un point de la page.
synctex-editor-args = Arguments de l’éditeur
synctex-editor-args-about = %file, %line et %column désignent la source ; %file doit être un argument à part entière.
synctex-jump-to-source = Aller à la source TeX
synctex-no-editor = Impossible d’ouvrir la source : aucun éditeur TeX n’est choisi.
synctex-editor-failed = Impossible d’ouvrir la source dans votre éditeur TeX.
synctex-no-match = Aucune source TeX ne correspond à cet endroit de la page.
synctex-editor-choose = Choisir…
synctex-editor-other = Autre…
synctex-editor-program = Programme de l’éditeur
synctex-editor-program-about = Son nom, ou son chemin.
synctex-choose-editor = Choisir l’éditeur
synctex-confirm-title = Ouvrir { $name } dans votre éditeur TeX ?
synctex-confirm-body = { $name } se trouve hors du dossier de ce document.
synctex-confirm-open = Ouvrir dans l’éditeur
