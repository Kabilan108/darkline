# Português (Brasil): the interface translated from en.ftl (crates/i18n).

language-name = Português (Brasil)
open = Abrir…
open-recent = Abrir recentes
close-tab = Fechar aba
cancel = Cancelar
close = Fechar
copy-as-markdown = Copiar como Markdown
copy = Copiar
select-all = Selecionar tudo
fit-width = Ajustar à largura
fit-page = Ajustar à página
zoom-percent = { $percent }%
reveal-finder = Mostrar no Finder
reveal-explorer = Mostrar no Explorador de Arquivos
reveal-folder = Mostrar na pasta
done = OK
open-a-pdf = Abrir um PDF
tab-opening = Abrindo
tab-failed = Falha ao abrir
tab-edited = Editado
tab-attention = Requer atenção
tabs = Abas
main-menu = Menu principal
close-other-tabs = Fechar outras abas
close-tabs-right = Fechar abas à direita
duplicate-tab = Duplicar aba
mute-tab = Silenciar aba
unmute-tab = Reativar som da aba
sidebar = Barra lateral
goto-of = de { $count }
go-to-page-help = Ir para página
zoom-out-help = Diminuir zoom
zoom = Zoom
zoom-in-help = Aumentar zoom
find = Localizar
find-invalid = Padrão inválido
find-no-matches = Sem resultados
find-hit-page = página { $page }
previous-match = Ocorrência anterior
next-match = Próxima ocorrência
replace-with = Substituir por
replace-match = Substituir
replace-all = Substituir tudo
replace-done = Substituídas: { $count }
replace-refused = Não substituídas: { $count }
replace-failed = Não foi possível substituir
replace-toggle = Substituir
replace-menu = Substituir…
replace-skipped-layout = { $count ->
    [one] { $count } ocorrência não pôde ser substituída sem mudar o layout da linha
   *[other] { $count } ocorrências não puderam ser substituídas sem mudar o layout das linhas
}
replace-skipped-lines = { $count ->
    [one] { $count } ocorrência ocupa duas linhas
   *[other] { $count } ocorrências ocupam duas linhas
}
replace-skipped-styles = { $count ->
    [one] { $count } ocorrência mistura estilos de texto
   *[other] { $count } ocorrências misturam estilos de texto
}
replace-skipped-text = { $count ->
    [one] { $count } ocorrência está em um texto que ainda não pode ser editado
   *[other] { $count } ocorrências estão em um texto que ainda não pode ser editado
}
replace-skipped-other = { $count ->
    [one] { $count } ocorrência não pôde ser substituída de forma limpa
   *[other] { $count } ocorrências não puderam ser substituídas de forma limpa
}
replace-pages = { $count ->
    [one] página { $pages }
   *[other] páginas { $pages }
}
outline = Tópicos
add-bookmark = Adicionar favorito
generate-outline = Gerar tópicos
filter = Filtrar
filter-outline-label = Filtrar os tópicos
outline-no-matches = Nenhuma entrada corresponde.
outline-looking = Procurando títulos…
outline-empty = Nenhum favorito. Adicione um para a página em exibição ({ $keys }) ou gere tópicos a partir dos títulos.
collapse = Recolher
expand = Expandir
outline-row-matches = Corresponde
recent = Recentes
start-drop-hint = Solte arquivos aqui ou pressione { $keys }
start-scan = Digitalizar…
start-new-blank = Documento em branco
start-try-sample = Experimentar o exemplo
start-drop-pdfs = Solte PDFs aqui
start-open-another = Abrir outro
start-or-press = ou pressione { $keys }
start-more-recent = { $count ->
    [one] Mais { $count } em Abrir recentes
   *[other] Mais { $count } em Abrir recentes
}
start-recent-detail = { $folder } · { $pages } págs.
start-recent-pages = { $count ->
    [one] { $count } página
   *[other] { $count } páginas
}
cant-open = Não é possível abrir { $name }
open-missing = O arquivo não está mais lá. Ele pode ter sido movido, renomeado ou apagado.
open-denied = Você não tem permissão para ler este arquivo.
open-folder = Isto é uma pasta, não um PDF.
open-empty = O arquivo está vazio.
open-not-pdf = Este arquivo não é um PDF.
open-damaged = O arquivo está danificado e não pode ser reparado.
open-truncated = O arquivo está cortado: nenhuma das páginas está na parte que existe.
open-unreadable = Não foi possível ler o arquivo.
open-details = Detalhes
open-hide-details = Ocultar detalhes
open-in-split-view = Abrir em visualização dividida
choose-a-document = Escolher um documento
this-document = Este documento
swap-sides = Trocar os lados
stack-top-and-bottom = Um acima do outro
side-by-side = Lado a lado
separate-views = Visualizações separadas
close-left-pane = Fechar painel esquerdo
close-right-pane = Fechar painel direito
close-top-pane = Fechar painel superior
close-bottom-pane = Fechar painel inferior
split-right-ahead = { $count ->
    [one] A direita está { $count } página à frente
    [many] A direita está { $count } de páginas à frente
   *[other] A direita está { $count } páginas à frente
}
split-left-ahead = { $count ->
    [one] A esquerda está { $count } página à frente
    [many] A esquerda está { $count } de páginas à frente
   *[other] A esquerda está { $count } páginas à frente
}
split-bottom-ahead = { $count ->
    [one] A parte inferior está { $count } página à frente
    [many] A parte inferior está { $count } de páginas à frente
   *[other] A parte inferior está { $count } páginas à frente
}
split-top-ahead = { $count ->
    [one] A parte superior está { $count } página à frente
    [many] A parte superior está { $count } de páginas à frente
   *[other] A parte superior está { $count } páginas à frente
}
split-pane-of = { $n } de 2
split-other-pane = Mostrar o outro painel
compare-with = Comparar com…
compare = Comparar
compare-with-current-tab = Comparar com a aba atual
stop-comparing = Parar de comparar
next-change = Próxima alteração
previous-change = Alteração anterior
change-n-of = { $n } de { $count }
changes-count = { $count ->
    [one] { $count } alteração
    [many] { $count } de alterações
   *[other] { $count } alterações
}
no-differences = Sem diferenças
comparing = Comparando…
comparing-percent = Comparando… { $percent }%
little-in-common = Estes documentos têm pouco em comum
changes = Alterações
changes-kinds = Adicionado: { $added } · Apagado: { $deleted } · Alterado: { $changed } · Movido: { $moved }
old-side = Antigo
new-side = Novo
synced-by-content = Sincronizado pelo conteúdo
only-in-new = Somente no novo
not-in-new = Ausente no novo
page-moved = Movida
page-changed = Página alterada
page-only-in-new = Página somente no novo
page-not-in-new = Página ausente no novo
drawing-changed = Desenho alterado
field-changed = { $name }: “{ $old }” → “{ $new }”
comment-changed = Alteração em { $name }
words-replaced = “{ $old }” → “{ $new }”
words-moved = “{ $text }” movido
words-added = { $count ->
    [one] { $count } palavra adicionada
    [many] { $count } de palavras adicionadas
   *[other] { $count } palavras adicionadas
}
words-added-text = “{ $text }” adicionado
words-deleted = { $count ->
    [one] { $count } palavra apagada
    [many] { $count } de palavras apagadas
   *[other] { $count } palavras apagadas
}
words-deleted-text = “{ $text }” apagado
change-map-page = Página { $page } · { $count ->
    [one] { $count } alteração
    [many] { $count } de alterações
   *[other] { $count } alterações
}
settings = Ajustes
troubleshooting = Solução de problemas
debug-logs = Logs de depuração
debug-logs-about = Mais detalhes no log, para ajudar a encontrar um problema
log-file = Arquivo de log
log-not-written = Não gravado: não há pasta de logs
menu-file = Arquivo
menu-edit = Editar
menu-view = Visualizar
menu-bookmarks = Favoritos
menu-window = Janela
save = Salvar
save-as = Salvar como…
save-repaired-copy = Salvar cópia reparada…
reduce-file-size = Reduzir tamanho do arquivo…
encrypt = Criptografar…
properties = Propriedades…
save-as-pdf = Salvar como PDF…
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
export-pages-current = Página atual
export-pages-range = Intervalo
export-range = Páginas a exportar
export-range-example = 1-5, 8
export-range-invalid = { $count ->
    [one] Digite páginas como 1-5, 8 (o documento tem { $count } página).
    [many] Digite páginas como 1-5, 8 (o documento tem { $count } de páginas).
   *[other] Digite páginas como 1-5, 8 (o documento tem { $count } páginas).
}
export-images = Salvar imagens em uma pasta ao lado
export-page-marks = Marcar onde as páginas começam
export-front-matter = Adicionar as informações do documento no topo
export-layout = Layout
export-layout-paragraphs = Parágrafos
export-layout-lines = Linhas como na página
export-layout-keep = Manter layout
export-form-feeds = Separar páginas com avanço de formulário
export-sheets = Planilhas
export-sheets-table = Por tabela
export-sheets-page = Por página
export-sheets-document = Uma planilha
export-ocr = Reconhecer texto em páginas digitalizadas
export-button = Exportar…
export-working = Exportando…
export-failed = Não foi possível exportar: { $error }
settings-menu = Ajustes…
undo = Desfazer
redo = Refazer
rotate-left = Girar à esquerda
rotate-right = Girar à direita
duplicate-pages = Duplicar páginas
delete-pages = Apagar páginas
insert-blank-page = Inserir página em branco
insert-from-file = Inserir página do arquivo…
extract-pages = Extrair páginas…
crop = Recortar…
page-size = Tamanho da página…
sign = Assinar…
stamp = Marca d'água…
number-pages = Numerar páginas…
add-image = Adicionar imagem…
find-menu = Localizar…
find-next = Localizar seguinte
find-previous = Localizar anterior
zoom-in = Aumentar zoom
zoom-out = Diminuir zoom
automatic-layout = Layout automático
single-page = Página única
two-pages = Duas páginas
page-grid = Grade de páginas
cover-page-alone = Capa isolada
right-to-left = Da direita para a esquerda
go-to-page = Ir para página…
back = Voltar
forward = Avançar
toggle-sidebar = Mostrar/ocultar barra lateral
pages = Páginas
customize-toolbar = Personalizar barra de ferramentas…
split-view = Visualização dividida
toggle-split-view = Mostrar/ocultar visualização dividida
close-pane = Fechar painel
sync-scrolling = Sincronizar rolagem
match-pages = Igualar páginas
rename-bookmark = Renomear favorito
delete-bookmark = Apagar favorito
delete-bookmarks = { $count ->
    [one] Apagar { $count } favorito
   *[other] Apagar { $count } favoritos
}
set-bookmark-to-current-view = Definir favorito para a visualização atual
indent-bookmark = Recuar favorito
outdent-bookmark = Retirar recuo do favorito
expand-all = Expandir tudo
collapse-all = Recolher tudo
filter-outline = Filtrar tópicos
generate-outline-from-contents = Gerar tópicos a partir do sumário
generate-outline-from-headings = Gerar tópicos a partir dos títulos
use-generated-outline = Usar tópicos gerados
discard-generated-outline = Descartar tópicos gerados
show-next-tab = Mostrar próxima aba
show-previous-tab = Mostrar aba anterior
exit = Sair
quit = Sair
tools-add = Adicionar { $name }
reset-to-default = Restaurar padrões
page-layout = Layout da página
pages-per-row = Páginas por linha
pages-per-row-auto = Automático
colour = Cor
colour-yellow = Amarelo
colour-green = Verde
colour-blue = Azul
colour-purple = Roxo
colour-red = Vermelho
colour-black = Preto
colour-white = Branco
markup-highlight = Realce
markup-underline = Sublinhar
markup-strike-through = Rasurado
markup-note = Nota
markup-rectangle = Retângulo
markup-ellipse = Elipse
markup-fill = Preenchimento
markup-fill-none = Nenhum
markup-arrow = Seta
markup-line = Linha
markup-line-width = Espessura da linha
markup-redact = Tarja
markup-edit-text = Editar texto
markup-text-size = Tamanho
markup-text-font = Fonte
markup-text-box = Caixa de texto
markup-move-left = Mover para a esquerda
markup-move-right = Mover para a direita
markup-move-up = Mover para cima
markup-move-down = Mover para baixo
markup-delete-note = Apagar nota
page-n = Página { $n }
page-failed = Não foi possível mostrar esta página
page-incomplete = Não foi possível desenhar a página inteira. Tente uma resolução menor.
pages-duplicate = Duplicar
pages-delete = Apagar
pages-extract = Extrair…
pages-field = Páginas
scope-this-page = Esta página
scope-all = Todas
scope-odd = Ímpares
scope-even = Pares
scope-range = Intervalo
crop-apply-to = Aplicar a
crop-misses-pages = A caixa não abrange essas páginas
crop-needs-box = Primeiro, arraste uma caixa na página
crop-note = Oculta o que está fora da caixa. Tarja remove o conteúdo.
crop-fit-to-content = Ajustar ao conteúdo
crop-reset = Redefinir recorte
crop-button = Recortar
crop-button-help = Return. Oculta o que está fora da caixa; Tarja remove o conteúdo
page-size-title = Tamanho da página
page-size-about = Coloca as páginas em outro papel. Ao ajustar para caber, tudo permanece; ao manter o tamanho, o que ultrapassar a nova borda fica oculto.
page-size-size = Tamanho
paper-letter = Carta
paper-legal = Ofício
paper-custom = Personalizado
page-size-width = Largura
page-size-height = Altura
page-size-unit = Unidade
page-size-content = Conteúdo
page-size-scale-to-fit = Ajustar para caber
page-size-keep-centred = Manter tamanho, centralizado
page-size-note = { $count ->
    [one] Em { $count } página. Cada página mantém sua orientação.
    [many] Em { $count } de páginas. Cada página mantém sua orientação.
   *[other] Em { $count } páginas. Cada página mantém sua orientação.
}
page-size-invalid = Digite uma largura e uma altura entre ¼ de polegada e 200 polegadas
page-size-change = Alterar tamanho
save-changes = Salvar alterações em “{ $name }”?
save-changes-about = As alterações serão perdidas se não forem salvas.
dont-save = Não salvar
file-changed = Outro aplicativo alterou “{ $name }”
file-changed-about = Suas alterações não salvas ainda estão aqui. Salve uma cópia para manter as duas versões ou salve mesmo assim para substituir a versão do outro aplicativo pela sua.
save-copy = Salvar uma cópia…
save-anyway = Salvar mesmo assim
discard-changes = Descartar alterações
file-missing = “{ $name }” foi movido ou excluído. Suas alterações não salvas ainda estão aqui: salve uma cópia para mantê-las.
journal-failed = O armazenamento está cheio, então as alterações não salvas não podem ser mantidas em segurança. Libere espaço.
password-changes-body = “{ $name }” foi movido ou excluído, mas suas alterações não salvas foram mantidas. Digite a senha para recuperá-las.
save-as-title = Salvar como
save-repaired-copy-title = Salvar cópia reparada
repaired-copy-name = { $name } (reparado).pdf
repaired-notice = Este arquivo estava danificado. O { $app } o reparou para visualização; o arquivo no disco não foi alterado.
insert-dialog-title = Inserir páginas de
extract-dialog-title = Extrair páginas para
extract-file-name = { $name } (páginas).pdf
add-image-title = Adicionar imagem
images-filter = Imagens
untitled = Sem título
untitled-n = Sem título { $n }
cant-edit = Não é possível editar { $name }: { $error }
cant-show-edit = Não é possível mostrar a edição: { $error }
needs-a-page = Um documento precisa de pelo menos uma página
cant-insert = Não é possível inserir { $name }: { $error }
cant-save = Não é possível salvar { $name }: { $error }
save-as-open-elsewhere = ele está aberto em outra aba com alterações não salvas
not-saved-appended = Não salvo: { $name } teria recebido um acréscimo, em vez de ser reescrito
not-saved-doesnt-open = Não salvo: o resultado não abre ({ $error })
not-saved-page-count = { $got ->
    [one] Não salvo: o resultado tem { $got } página em vez de { $want }
    [many] Não salvo: o resultado tem { $got } de páginas em vez de { $want }
   *[other] Não salvo: o resultado tem { $got } páginas em vez de { $want }
}
not-saved-redactions = { $count ->
    [one] Não salvo: { $count } caractere permanece sob as tarjas (“{ $sample }”)
    [many] Não salvo: { $count } de caracteres permanecem sob as tarjas (“{ $sample }”)
   *[other] Não salvo: { $count } caracteres permanecem sob as tarjas (“{ $sample }”)
}
not-saved-unchecked = Não salvo: não foi possível verificar o resultado ({ $error })
cant-read = Não é possível ler { $name }: { $error }
cant-add = Não é possível adicionar { $name }: { $error }
cant-add-images = Não é possível adicionar as imagens: { $error }
cant-make-from-images = Não é possível criar um documento com as imagens: { $error }
outline-still-reading = Os tópicos ainda estão sendo lidos; tente novamente em instantes.
outline-no-contents = Não foram encontradas páginas de sumário com links para criar os tópicos.
outline-no-headings = Não foram encontrados títulos para criar os tópicos.
outline-cant-make = Não é possível criar os tópicos: { $error }
apply = Aplicar
size-mb = { $size } MB
size-kb = { $size } KB
size-bytes = { $count ->
    [one] { $count } byte
    [many] { $count } de bytes
   *[other] { $count } bytes
}
month-1 = jan.
month-2 = fev.
month-3 = mar.
month-4 = abr.
month-5 = mai.
month-6 = jun.
month-7 = jul.
month-8 = ago.
month-9 = set.
month-10 = out.
month-11 = nov.
month-12 = dez.
date = { $day } de { $month } de { $year }
date-time = { $date }, { $time }
reduce-title = Reduzir tamanho do arquivo
reduce-about = Uma cópia menor de “{ $name }”, verificada para abrir com todas as páginas.
reduce-lossless = Sem perdas
reduce-balanced = Equilibrado
reduce-smallest = Mínimo
reduce-compression = Compressão
reduce-lossless-about = Os fluxos são empacotados e recomprimidos; as páginas ficam exatamente iguais.
reduce-balanced-about = Também: imagens com mais de 150 dpi são reduzidas e salvas como JPEG, o que é bom para leitura e impressão.
reduce-smallest-about = Também: imagens com mais de 72 dpi são reduzidas e salvas como JPEG com qualidade menor, para a tela.
reduce-working = Calculando o tamanho…
reduce-cant = Não é possível comprimir: { $error }
reduce-no-smaller = Tamanho atual: { $size }; comprimir não o deixaria menor.
reduce-smaller = { $before } → { $after }, { $percent }% menor
reduce-target = Tamanho-alvo
reduce-target-about = A cópia mais fina que cabe abaixo do tamanho escolhido: as imagens são reduzidas e salvas como JPEG só o necessário, nunca abaixo de 72 dpi.
reduce-target-sizes = Tamanho máximo
reduce-target-other = Outro tamanho
reduce-target-invalid = Digite um tamanho como 2 MB ou 500 KB
reduce-target-met = { $before } → { $after }, { $percent }% menor, abaixo de { $target }
reduce-target-already = Tamanho atual: { $size }; já está abaixo de { $target }.
reduce-target-missed = A menor cópia legível tem { $after }, ainda acima de { $target }
reduce-signed = Reduzir remove a assinatura digital; “Salvar cópia” mantém o arquivo assinado.
reduce-unsaved-kept = Suas alterações não salvas são gravadas junto com ela.
reduce-save-copy = Salvar cópia…
reduce-save-title = Salvar cópia reduzida
reduce-file-name = { $name } (reduzido).pdf
result-page-count = { $got ->
    [one] o resultado tem { $got } página em vez de { $want }
    [many] o resultado tem { $got } de páginas em vez de { $want }
   *[other] o resultado tem { $got } páginas em vez de { $want }
}
result-doesnt-open = o resultado não abre ({ $error })
cant-write = Não é possível gravar { $name }: { $error }
not-saved = Não salvo: { $error }
encrypt-title = Criptografar “{ $name }”
encrypt-about = Qualquer pessoa que o abrir precisará da senha (AES-256). Uma senha esquecida não pode ser recuperada.
encrypt-button = Criptografar
password = Senha
password-verify = Verificar
password-dialog-about = “{ $name }” precisa de uma senha para abrir. Digite uma nova para alterá-la, ou remova-a para que qualquer pessoa possa abri-lo.
password-change = Alterar senha
password-remove = Remover senha
password-needed = Digite uma senha.
passwords-differ = As senhas não coincidem.
password-locked = { $name } está bloqueado
password-agent-waiting = { $agent } está esperando para abri-lo. Sua senha fica no { $app }.
password-didnt-work = Essa senha não funcionou
password-show = Mostrar senha
password-hide = Ocultar senha
password-unlock = Desbloquear
password-protected-about = Digite a senha dele para abri-lo.
properties-title = Propriedades
meta-title = Título
meta-author = Autor
meta-subject = Assunto
meta-keywords = Palavras-chave
meta-application = Aplicativo
meta-producer = Produtor
meta-created = Criado
meta-modified = Modificado
meta-pdf-version = Versão do PDF
meta-size = Tamanho
meta-password-yes = Sim (AES)
meta-password-none = Nenhuma
number-pages-title = Numerar páginas
number-pages-about = Números de página, ou números Bates para documentos jurídicos, desenhados nas páginas.
stamp-title = Marca d'água
stamp-about = Uma marca d'água sobre as páginas ou um carimbo em uma borda.
stamp-add = Adicionar marca d'água
stamp-style = Estilo
stamp-format = Formato
stamp-position = Posição
stamp-size = Tamanho
stamp-opacity = Opacidade
stamp-text = Texto
stamp-prefix = Prefixo
stamp-start-at = Iniciar em
stamp-digits = Dígitos
stamp-page-numbers = Números de página
stamp-bates = Bates
stamp-watermark = Marca d'água
stamp-stamp = Carimbo
stamp-format-page = Página { $n }
stamp-format-of = { $n } de { $pages }
stamp-text-help = Os códigos { $page }, { $pages } e { $file } são preenchidos.
at-top-left = Superior esquerdo
at-top = Superior
at-top-right = Superior direito
at-left = Esquerda
at-centre = Centro
at-right = Direita
at-bottom-left = Inferior esquerdo
at-bottom = Inferior
at-bottom-right = Inferior direito
stamp-all-pages = Todas as páginas
stamp-selected-pages = { $count ->
    [one] Página selecionada
    [many] { $count } de páginas selecionadas
   *[other] { $count } páginas selecionadas
}
stamp-preview = Visualização
stamp-on-pages = { $count ->
    [one] Em { $count } página.
    [many] Em { $count } de páginas.
   *[other] Em { $count } páginas.
}
stamp-start-invalid = O campo Iniciar em aceita um número inteiro.
stamp-digits-invalid = O número de dígitos deve ser de 1 a 12.
stamp-text-needed = Digite o texto do carimbo.
stamp-source = Origem da marca d'água
stamp-image-title = Escolher uma imagem
stamp-image-needed = Primeiro, escolha uma imagem.
stamp-rotation = Rotação
stamp-behind = Atrás do conteúdo da página
clear = Limpar
sign-help = Assinar
sign-signatures = Assinaturas
sign-click-where = Clique onde a assinatura será colocada
sign-signature-n = Assinatura { $n }
sign-place = Colocar na página
sign-delete = Apagar assinatura
sign-create = Criar assinatura…
sign-new-title = Nova assinatura
sign-new-about = Desenhe, digite ou use uma foto da assinatura. Ela é colocada na página como você vê aqui.
sign-from = Origem da assinatura
sign-draw = Desenhar
sign-type = Digitar
sign-image = Imagem
sign-here = Assine aqui
sign-pad = Área de assinatura
sign-typed-empty = Seu nome, como assinatura
sign-image-empty = Uma foto ou digitalização da sua assinatura em papel claro
sign-ink = Tinta
sign-name = Nome
sign-your-name = Seu nome
sign-image-note = O papel é removido; só a tinta é aplicada.
sign-choose-image = Escolher imagem…
sign-choose-image-title = Escolher uma imagem de assinatura
sign-kept-here = Mantida apenas neste computador.
sign-save = Salvar assinatura
sign-need-drawing = Primeiro, desenhe sua assinatura na caixa.
sign-need-name = Primeiro, digite seu nome.
sign-need-image = Primeiro, escolha uma foto da sua assinatura.
sign-no-folder = Não há uma pasta para manter assinaturas neste computador.
sign-cant-keep = Não é possível manter a assinatura: { $error }
sign-cant-use = Não é possível usar { $name }: { $error }
redact-drag = Arraste para marcar uma área
redact-marked = { $count ->
    [one] { $count } área marcada
    [many] { $count } de áreas marcadas
   *[other] { $count } áreas marcadas
}
redact-mark-hit = Marcar
redact-mark-hit-help = Marcar a ocorrência atual
redact-mark-all = Marcar todas ({ $count })
redact-mark-all-help = Marcar todas as ocorrências
redact-apply-ellipsis = Aplicar tarjas…
redact-confirm = { $count ->
    [one] Aplicar { $count } tarja?
    [many] Aplicar { $count } de tarjas?
   *[other] Aplicar { $count } tarjas?
}
redact-about = O texto, os pixels da imagem e as anotações sob as áreas marcadas são removidos e cobertos de preto. Depois que você salvar, eles somem do arquivo; até lá, Desfazer os traz de volta.
redact-apply = Aplicar tarjas
form-certified = Este documento é certificado: preencher o formulário pode invalidar a certificação
form-certified-locked = Este documento é certificado contra qualquer alteração: preencher o formulário invalida a certificação
redact-pictures = Onde algo não puder ser removido com exatidão, essa parte da página vira uma imagem.
redact-hidden = { $count ->
    [one] Um favorito ou uma propriedade do documento também contém o texto marcado.
    [many] { $count } de favoritos ou propriedades do documento também contêm o texto marcado.
   *[other] { $count } favoritos ou propriedades do documento também contêm o texto marcado.
}
redact-remove-hidden = Remover também desses locais
redact-not-applied = Não aplicado.
redact-not-applied-because = Não aplicado: { $error }
redact-unchecked = Não aplicado: não foi possível verificar o resultado ({ $error }).
redact-left = { $count ->
    [one] Não aplicado: não foi possível remover { $count } caractere sob as marcas (“{ $sample }”). O texto pode ter sido desenhado de um modo que o tarjamento ainda não consegue reescrever.
    [many] Não aplicado: não foi possível remover { $count } de caracteres sob as marcas (“{ $sample }”). O texto pode ter sido desenhado de um modo que o tarjamento ainda não consegue reescrever.
   *[other] Não aplicado: não foi possível remover { $count } caracteres sob as marcas (“{ $sample }”). O texto pode ter sido desenhado de um modo que o tarjamento ainda não consegue reescrever.
}
text-cant-set = Não é possível compor o texto: nem { $font } nem as fontes padrão têm { $chars }
text-box-cant-set = Não é possível compor o texto: nenhuma fonte deste computador tem { $chars }
text-substituted = Não há { $chars } na fonte { $font } incorporada; em vez disso, o texto foi composto em { $other }.
text-embedded = Fonte { $font } (incorporada)
text-not-embedded = Fonte { $font } (não incorporada: os leitores desenham as próprias fontes)
text-past-edge = Passa da borda do texto ao redor
text-click-block-mac = Clique em um parágrafo ou linha para mudar o texto; com ⌥, só uma linha
text-click-block = Clique em um parágrafo ou linha para mudar o texto; com { $alt }, só uma linha
text-line-only = Alterado linha por linha: { $why }
text-split = Dividir antes desta linha
text-join = Juntar com o próximo
text-wont-fit = Não cabe no espaço abaixo
text-fit = Ajustar ({ $size } pt)
text-fit-none = Nem um décimo menor cabe
text-overlap = Deixar sobrepor
text-close-up = Fechar o espaço
signed-notice = Assinaturas digitais detectadas, mas não verificadas. Editar o conteúdo das páginas as invalida.
signed-save-about = Salvar estas alterações invalidará as assinaturas digitais. Salve uma cópia para manter o original assinado.
signed-copy-name = { $name } (cópia).pdf
ok = OK
saved-at = Salvo às { $time }
window-title-edited = { $name } — Editado — { $app }
save-failed = Não foi possível salvar “{ $name }”
save-failed-about = O arquivo está como estava, e suas alterações ainda estão aqui (e são mantidas caso o aplicativo feche). Tente de novo ou salve uma cópia em outro lugar.
recovery-title = Restaurar alterações não salvas?
recovery-about = O { $app } foi encerrado antes que estas alterações fossem salvas. Restaurar abre as alterações sem salvar, para revisar, desfazer ou salvar; os arquivos não são alterados até você salvar.
recovery-changes-from = { $count ->
    [one] { $count } alteração de { $time }
    [many] { $count } de alterações de { $time }
   *[other] { $count } alterações de { $time }
}
recovery-restore = Restaurar
recovery-restore-anyway = Restaurar mesmo assim
recovery-discard = Descartar
recovery-file-changed = O arquivo mudou desde então. Algumas alterações podem não se aplicar mais a ele.
recovery-file-missing = O arquivo foi movido ou excluído.
recovery-partial-title = Algumas alterações não puderam ser restauradas
recovery-failed-title = Não foi possível restaurar as alterações
recovery-reason-page = a página { $page } não existe mais
recovery-reason-gone = uma nota, imagem, texto ou campo que elas alteram não está mais no arquivo
recovery-reason-changed = o arquivo mudou depois que elas foram feitas
recovery-reason-unreadable = o arquivo não pode ser aberto
recovery-own-changes = O arquivo { $name } tem alterações próprias: salve-as ou descarte-as e depois restaure as outras
recovery-cant = Não é possível restaurar as alterações de { $name }: { $error }
recovery-none-apply = Nenhuma das alterações se aplica a { $name } como está agora
recovery-none-apply-because = Nenhuma das alterações se aplica a { $name } como está agora ({ $error })
recovery-some-apply = { $all ->
    [one] Restaurada { $done } de { $all } alteração: o restante não se aplica ao arquivo como está agora ({ $error })
    [many] Restauradas { $done } de { $all } de alterações: o restante não se aplica ao arquivo como está agora ({ $error })
   *[other] Restauradas { $done } de { $all } alterações: o restante não se aplica ao arquivo como está agora ({ $error })
}
ocr-preparing = Preparando o reconhecimento de texto (primeira execução)…
ocr-running = Reconhecendo texto…
ocr-failed = Não foi possível reconhecer o texto desta página
ocr-web-downloading = Baixando o reconhecimento de texto
ocr-web-downloading-size = Baixando o reconhecimento de texto { $loaded } / { $total }
ocr-web-recognising = Reconhecendo a página { $done } de { $total }
ocr-web-preparing = Preparando o PDF pesquisável · { $done } de { $total }
ocr-web-saving = Salvando o PDF pesquisável
ocr-web-download-failed = Não foi possível baixar o reconhecimento de texto
ocr-web-offline = Verifique sua conexão com a internet e tente de novo.
ocr-web-damaged = Um arquivo chegou danificado.
ocr-web-page-failed = Não foi possível ler esta página
ocr-web-save-failed = Não foi possível salvar o PDF pesquisável
ocr-web-find = Reconhecer texto
ocr-recognize-all = Reconhecer todas as páginas
ocr-recognize-page = Reconhecer texto nesta página
ocr-save-searchable = Salvar PDF pesquisável…
ocr-models-row-title = Modelos de reconhecimento
ocr-models-download = Baixar
ocr-models-try-again = Tentar de novo
ocr-models-ready = Baixado
ocr-models-percent = { $percent }%
ocr-models-downloading = Obtendo o reconhecimento de texto… { $percent }%
ocr-models-failed = Não foi possível baixar o reconhecimento de texto: { $reason }. Tente de novo em Ajustes.
ocr-models-row-failed = Não foi possível baixar: { $reason }.
ocr-models-offline = sem conexão com a internet
ocr-models-stopped = o download parou (curl { $code })
ocr-models-no-curl = o curl não está instalado
ocr-models-damaged = um arquivo chegou danificado
link-not-opened = Link { $address } (não aberto)
open-dialog-title = Abrir PDF
key-ctrl = Ctrl
key-alt = Alt
print-orientation = Escolher a orientação de impressão
print-orientation-about = O modo automático gira cada página para ajustá-la ao papel. Alterar a orientação na janela de impressão desativa esse modo para esta impressão.
print-auto-orientation = Escolher a orientação de impressão automaticamente
print-preparing = Preparando para imprimir…
print-refused = Este documento não permite impressão
print-unavailable = A impressão ainda não está disponível neste sistema; use Salvar como PDF
print-no-dialog = Não há caixa de diálogo de impressão nesta área de trabalho: salve como PDF e imprima esse arquivo
print-no-portal = Sem caixa de diálogo de impressão (portal da área de trabalho)
print-failed = Falha na impressão
print-failed-about = Verifique a impressora e tente de novo, ou salve como PDF
cant-print = Não é possível imprimir { $name }
print-document = Documento
print-save-title = Salvar como PDF
print-file-name = { $name } (impressão).pdf
print-same-file = Escolha outro nome: esse é o próprio documento
print-cant-save = Não é possível salvar { $name } como PDF
print-markups = Comentários e marcações
print-as-image = Imprimir como imagem
print-on = Ativado
print-off = Desativado
general = Geral
language = Idioma
language-about = Os menus, botões e mensagens do app
# Settings > General: saves edits to the file they came from once editing pauses (off by default).
auto-save = Salvar alterações automaticamente
auto-save-about = Alguns segundos depois que você para de editar, as alterações são salvas no arquivo. Documentos novos, PDFs assinados e tarjas continuam esperando por Salvar.
language-system = Padrão do sistema
language-system-is = Padrão do sistema ({ $name })
cut = Recortar
paste = Colar
learn-spelling = Aprender ortografia
no-guesses = Nenhuma sugestão encontrada
spellcheck = Verificar ortografia
spellcheck-languages = Idiomas da verificação ortográfica
minimize = Minimizar
maximize = Maximizar
restore = Restaurar
window-zoom = Zoom
bring-all-to-front = Trazer tudo para a frente
start-dictation = Iniciar ditado…
emoji-and-symbols = Emoji e símbolos
about-app = Sobre o { $app }
services = Serviços
hide-app = Ocultar { $app }
hide-others = Ocultar outros
show-all = Mostrar tudo
quit-app = Encerrar { $app }
more-nested-lines = { $count ->
    [one] mais { $count } linha aninhada
    [many] mais { $count } de linhas aninhadas
   *[other] mais { $count } linhas aninhadas
}
open-link = Abrir link
copy-link = Copiar link
save-image-as = Salvar imagem como…
copy-image = Copiar imagem
copy-image-address = Copiar endereço da imagem
sounds = Sons
sounds-play = Reproduzir sons
sounds-play-about = Sons curtos e discretos em poucos momentos.
sounds-agent = Agente assume ou devolve o controle
sounds-agent-about = Notas ascendentes quando um agente começa a trabalhar em uma janela; descendentes quando termina ou é interrompido.
sounds-beep = Bipes de scripts
sounds-beep-about = O som de alerta do sistema quando um script de um documento pede um bipe.
scripts-setting = Executar scripts de documentos
scripts-setting-about = Formulários podem conferir o que você digita, calcular totais e fazer perguntas. Os scripts rodam isolados: não acessam seus arquivos, e uma impressão ou um link sempre pede sua confirmação antes.
scripts-off-notice = Este documento tem scripts, e os scripts de documentos estão desativados, então alguns campos podem não responder.
scripts-stopped-notice = Os scripts deste documento estão parados, então alguns campos podem não responder.
scripts-failed-notice = Os scripts deste documento pararam: um deles demorou demais ou usou memória demais.
scripts-turn-on = Ativar
script-alert-title = Mensagem de “{ $file }”
script-response-title = “{ $file }” pergunta
script-from-document = Deste documento — não de { $app }
script-password-hint = Sua resposta vai para o script deste documento, não para { $app }.
script-continue = Continuar
script-dont-continue = Não continuar
scripts-stop = Parar scripts
script-answer = Sua resposta
scripts-paused = Este documento abriu diálogos demais, então seus scripts foram pausados.
scripts-resume = Retomar
script-link-title = Abrir { $host }?
script-link-about = Os scripts deste documento querem abrir { $link }.
# Under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
script-link-leak-warning = Este endereço inclui texto do seu formulário ({ $fields }). Abri-lo compartilhará esses dados com { $host }.
script-link-refused = Este documento tentou abrir um link que não é um endereço da web ou de e-mail. Ele não foi aberto.
script-reset-title = Limpar os campos do formulário?
script-reset-about = Os scripts deste documento pediram para limpar o que foi preenchido. Você pode desfazer isso.
script-reset = Limpar campos
script-launch-refused = Este documento tentou abrir outro arquivo ou aplicativo. Ele não foi aberto.
action-submit-auto-refused = Este documento tentou enviar o formulário para { $host } automaticamente. Nada foi enviado.
action-submit-http-refused = Este documento tentou enviar o formulário para { $host } sem criptografia. Nada foi enviado.
action-submit-private-refused = Este documento tentou enviar o formulário para um endereço local ou privado ({ $host }). Nada foi enviado.
action-submit-scheme-refused = Este documento tentou enviar o formulário para um endereço não compatível. Nada foi enviado.
submit-title = Enviar formulário para { $host }?
submit-about = Este documento quer enviar os dados do formulário para { $url }.
submit-fields-heading = Campos a enviar ({ $format })
submit-fields-empty = Nenhum campo preenchido.
submit-whole-heading = O que é enviado
submit-whole-pdf = O documento inteiro (PDF)
submit-format-html = Formulário HTML
submit-format-fdf = FDF
submit-format-xfdf = XFDF
submit-send = Enviar formulário
submit-sending = Enviando formulário para { $host }…
submit-sent = Formulário enviado para { $host } (HTTP { $status }).
submit-http-error = Não foi possível enviar o formulário para { $host }. O servidor retornou HTTP { $status }.
submit-network-error = Não foi possível enviar o formulário para { $host }. Verifique sua conexão e tente novamente.
submit-private-error = O formulário não foi enviado para { $host }. O endereço aponta para uma rede local ou privada.
submit-web-cors-error = Não foi possível confirmar se { $host } recebeu o formulário. Este site não permite envios de formulário a partir de um navegador.
field-invalid = Este campo não aceita o que foi digitado. Altere ou pressione Esc para voltar.
shortcuts-title = Atalhos de teclado
shortcuts-search = Pesquisar atalhos
shortcuts-no-match = Nenhum comando corresponde.
shortcuts-reset-all = Restaurar tudo
shortcuts-reset-one = Restaurar padrões
shortcuts-type = Digite um atalho
shortcuts-none = Nenhum
shortcuts-row-label = Atalho para { $command }: { $keys }
shortcuts-set-by-macos = Definido pelo macOS
shortcuts-click-to-change = Clique e digite o novo atalho
shortcuts-hint = { $esc } cancela, { $backspace } limpa
shortcuts-swap = Trocar
shortcuts-bad-key = Use uma letra, um dígito ou uma tecla de função: esta tecla digita um caractere que só existe em alguns teclados.
shortcuts-add-mods-mac = Adicione ⌘, ⌃ ou ⌥.
shortcuts-add-mods = Adicione { $ctrl } ou { $alt }.
shortcuts-taken-system = { $keys } é do sistema ({ $owner }).
shortcuts-taken-command = { $keys } é o atalho de { $command }, em { $scope }. Trocar?
shortcuts-moves-around = { $keys } serve para se mover pela janela (Esc, Tab, F6), então não pode ser um atalho.
previous-shortcut = Atalho anterior
next-shortcut = Próximo atalho
show-tab-n = Mostrar aba { $n }
show-last-tab = Mostrar última aba
sys-windows-itself = Windows
sys-the-desktop = a área de trabalho
sys-hide = Ocultar
sys-minimize-all = Minimizar tudo
sys-spotlight = Spotlight
sys-input-sources = Fontes de entrada
sys-app-switcher = Alternador de aplicativos
sys-window-switcher = Alternador de janelas
sys-force-quit = Forçar encerramento
sys-screenshot = Captura de tela
sys-log-out = Encerrar sessão
sys-lock-screen = Bloquear tela
sys-full-screen = Tela cheia
sys-dock = Dock
sys-voiceover = VoiceOver
sys-task-switcher = Alternador de tarefas
sys-windows = Windows
sys-close-window = Fechar janela
sys-window-menu = Menu Janela
sys-start = Iniciar
sys-task-manager = Gerenciador de Tarefas
sys-windows-security = Segurança do Windows
sys-context-menu = Menu de contexto
sys-system-areas = Áreas do sistema
sys-unmaximize = Restaurar
sys-move-window = Mover janela
sys-resize-window = Redimensionar janela
sys-power-off = Desligar
sys-terminal = Terminal
sys-workspaces = Áreas de trabalho
about-tagline = Um leitor de PDF rápido, gratuito e nativo.
about-version = Versão { $version }
about-copy-version = Copiar versão
about-copied = Copiado
about-built-on = { $count ->
    [one] Feito com hayro, vello, Rune e mais um crate de código aberto.
    [many] Feito com hayro, vello, Rune e mais { $count } de crates de código aberto.
   *[other] Feito com hayro, vello, Rune e mais { $count } crates de código aberto.
}
about-website = Site
about-source = Código-fonte
about-licence = Licença
about-acknowledgements = Agradecimentos
about-icon = Ícone do { $app }
about-licence-text = O { $app } é software livre, sob a licença MIT ou Apache 2.0, à sua escolha.
about-crates = { $count ->
    [one] Feito com um crate de código aberto, sob sua própria licença:
    [many] Feito com { $count } de crates de código aberto, cada um sob sua própria licença:
   *[other] Feito com { $count } crates de código aberto, cada um sob sua própria licença:
}
about-back = Sobre
check-for-updates = Verificar atualizações
restart-to-update = Reiniciar para atualizar
updates = Atualizações
updates-app-version = { $app } { $version }
updates-about = As novas versões são baixadas em segundo plano e instaladas ao reiniciar.
updates-web-about = As novas versões são baixadas em segundo plano; Atualizar agora recarrega a página com a nova versão e antes pergunta o que fazer com as alterações não salvas.
updates-checking = Verificando atualizações…
updates-current = O { $app } está atualizado.
updates-downloading = Baixando a versão { $version }…
updates-percent = { $percent }%
updates-ready-title = Uma nova versão do { $app } está pronta
updates-out-title = Uma nova versão do { $app } está disponível
updates-read-only = A versão { $version } está disponível. O { $app } não pode se substituir no local onde está: baixe a nova versão e mova-a para Aplicativos.
updates-not-installed = A versão { $version } está disponível. Esta cópia não foi instalada pelo instalador do { $app }, portanto não pode se substituir: baixe a nova versão.
updates-switch = A versão { $version } é a mais recente do canal { $channel }. Ao mudar, ela será baixada agora e instalada quando você reiniciar.
updates-switch-to = Mudar para { $channel } { $version }
updates-failed-title = Não foi possível verificar atualizações
updates-failed = Não foi possível verificar atualizações: { $error }
updates-web-incomplete = a nova versão não foi baixada por completo
updates-try-again = Tentar de novo
updates-source = Esta cópia foi compilada a partir do código-fonte, portanto não verifica atualizações.
updates-disabled = As atualizações estão desativadas nesta execução.
updates-managed = As atualizações deste computador são gerenciadas pela sua organização.
update-channel = Canal de atualização
update-channel-about = O canal Estável recebe versões testadas. O canal Dev recebe cada alteração assim que ela é incorporada, várias vezes ao dia.
update-channel-stable = Estável
update-channel-dev = Dev
update-now = Atualizar agora
download-update = Baixar atualização
updates-downloading-short = Baixando a atualização…
updates-downloading-percent = Baixando { $percent }%
updates-available = A versão { $version } está disponível.
updates-ready-quit = A versão { $version } será instalada ao encerrar ou reiniciar o app. Os documentos abertos serão reabertos.
updates-ready-ask = A versão { $version } está pronta. Reinicie o app para instalá-la; os documentos abertos serão reabertos.
updates-ready-now = A versão { $version } será instalada agora. Os documentos abertos serão reabertos.
updates-ready-unsaved = A versão { $version } será instalada assim que as alterações forem salvas. Os documentos abertos serão reabertos.
updates-download-auto = Baixar atualizações automaticamente
updates-download-auto-about = Com esta opção desativada, o app avisa quando houver uma nova versão, e ela só é baixada quando você escolher Atualizar agora.
updates-install = Instalar atualizações
updates-install-about = Alterações não salvas nunca são perdidas: o app pede para salvá-las antes.
updates-install-quit = Ao encerrar ou reiniciar
updates-install-ask = Perguntar
updates-install-now = Imediatamente, se tudo estiver salvo
scan-new = Novo a partir do scanner…
scan-insert = Inserir do scanner…
scan-row = Digitalização
scan-scanner = Scanner
scan-add-address = Adicionar por endereço…
scan-source = Origem
scan-feeder = Alimentador
scan-glass = Vidro
scan-two-sided = Frente e verso
scan-options = Opções de digitalização
scan-button = Digitalizar
scan-next-page = Digitalizar próxima página
scan-stop = Parar
scan-continue = Continuar
scan-try-again = Tentar de novo
scan-done = Concluído
scan-back-sides = Digitalizar versos
scan-back-sides-hint = Versos? Vire a pilha do jeito que ela saiu.
scan-backs-reversed = Versos invertidos
scan-rescan-last = Digitalizar a última página novamente
scan-looking = Procurando scanners…
scan-connecting = Conectando…
scan-warming-up = Aquecendo…
scan-paper-loaded = Papel carregado
scan-feeder-empty = Alimentador vazio
scan-on-glass = Coloque a página no vidro
scan-next-on-glass = Coloque a próxima página no vidro
scan-scanning-page = Digitalizando a página { $page }
scan-size = { $count ->
    [one] Uma página · { $size }
    [many] { $count } de páginas · { $size }
   *[other] { $count } páginas · { $size }
}
scan-none-found = Nenhum scanner encontrado
scan-help = Não encontra seu scanner?
scan-help-title = Não encontra seu scanner?
scan-help-on = Ele está ligado e nesta rede? Se for um scanner USB: está conectado?
scan-help-driver = A maioria dos scanners de rede não precisa de driver. Scanners de documentos (ScanSnap, fi, Canon DR) precisam do driver do fabricante.
scan-help-address = Ou adicione-o pelo endereço exibido no painel dele ou na lista do seu roteador.
scan-help-looking = Ainda procurando: um scanner que aparecer será selecionado automaticamente.
scan-address-title = Endereço do scanner
scan-address-hint = O endereço IP ou URL dele, como aparece no painel ou no seu roteador.
scan-address-add = Adicionar
scan-address-failed = Nenhum scanner responde nesse endereço.
scan-jam = Papel atolado. Remova-o, recoloque o restante e pressione Continuar.
scan-jam-after = Papel atolado após a página { $page }. Remova-o, recoloque o restante e pressione Continuar.
scan-double-feed = Duas folhas podem ter sido puxadas juntas após a página { $page }.
scan-cover-open = A tampa do scanner está aberta.
scan-no-paper = O alimentador está vazio.
scan-in-use = Scanner em uso por outra sessão ({ $owner }).
scan-busy = O scanner está ocupado.
scan-offline = { $name } não está respondendo.
scan-failed = A digitalização parou: { $reason }
scan-count = { $fronts } frentes, { $backs } versos: confira a ordem.
scan-replaces = A próxima digitalização substitui a página { $page }.
scan-replaces-pages = A próxima digitalização substitui as páginas { $first } e { $last }.
scan-blanks = { $count ->
    [one] Uma página em branco removida
    [many] { $count } de páginas em branco removidas
   *[other] { $count } páginas em branco removidas
}
scan-restore = Restaurar
scan-untitled = Digitalização { $date } { $time }
scan-saving-waits = { $count ->
    [one] Reconhecendo texto antes de salvar · falta uma página
    [many] Reconhecendo texto antes de salvar · faltam { $count } de páginas
   *[other] Reconhecendo texto antes de salvar · faltam { $count } páginas
}
scan-colour = Cor
scan-colour-auto = Automático
scan-colour-colour = Colorido
scan-colour-grey = Tons de cinza
scan-colour-bw = P&B
scan-paper = Tamanho do papel
scan-paper-auto = Automático
scan-paper-a4 = A4
scan-paper-letter = Carta
scan-paper-legal = Ofício
scan-resolution = Resolução
scan-dpi = { $dpi } dpi
scan-straighten = Endireitar e recortar
scan-upright = Corrigir a orientação das páginas
scan-remove-blank = Remover páginas em branco
scan-recognize = Reconhecer texto
scan-keep-images = Manter as imagens do scanner
scan-remembered = Memorizado para { $name }
rescan-pages = { $count ->
    [one] Digitalizar página novamente
    [many] Digitalizar { $count } de páginas novamente
   *[other] Digitalizar { $count } páginas novamente
}
insert-after-page = Inserir após a página { $page }
insert-before-page = Inserir antes da página { $page }
insert-between = Inserir entre { $before } e { $after }
insert-blank = Página em branco
insert-file = Do arquivo…
insert-scanner = Do scanner…
scope-selected = { $count ->
    [one] Selecionada
   *[other] { $count } selecionadas
}
pages-interleave = Intercalar
pages-interleave-reversed = Intercalar (versos invertidos)
pages-deinterleave = Desintercalar
sys-working = Trabalhando
sys-needs-attention = Requer atenção
sys-unread = Não lido
sys-failed = Falhou
sys-loading = Carregando
sys-search = Pesquisar
sys-search-named = Pesquisar { $name }
sys-zoom-to-fit = Ajustar para caber
key-shift = Shift
key-super = Super
key-win = Win
key-space = Espaço
key-return = Return
key-tab = Tab
key-esc = Esc
key-backspace = Backspace
key-delete = Delete
key-insert = Insert
key-home = Home
key-end = End
key-page-up = Page Up
key-page-down = Page Down
key-left = Seta para a esquerda
key-right = Seta para a direita
key-up = Seta para cima
key-down = Seta para baixo
mobile-open-a-pdf = Abrir um PDF
mobile-nothing-to-read = Nada para ler ainda
mobile-nothing-to-read-body-scan = Abra um PDF ou digitalize um documento em papel. O que você abrir fica aqui, na página em que parou.
mobile-try-sample = Experimentar um exemplo
mobile-default-offer = Abra PDFs de outros apps com o { $app }
mobile-set-up = Configurar
mobile-recent = Recentes
mobile-scans = Digitalizações
mobile-password-protected = Protegido por senha
mobile-settings = Ajustes
mobile-general = Geral
mobile-appearance = Aparência
mobile-appearance-system = Sistema
mobile-appearance-light = Claro
mobile-appearance-dark = Escuro
mobile-theme-colour = Cor do tema
mobile-theme-colour-black-and-white = Preto e branco
mobile-theme-colour-verdigris = Azinhavre
mobile-theme-colour-harbor = Porto
mobile-theme-colour-lagoon = Lagoa
mobile-theme-colour-sage = Sálvia
mobile-theme-colour-lavender = Lavanda
mobile-theme-colour-rose = Rosa
mobile-theme-colour-clay = Argila
mobile-theme-colour-slate = Ardósia
mobile-theme-colour-heather = Urze
mobile-default-reader = Leitor de PDF padrão
mobile-default-reader-is = O { $app } abre arquivos PDF.
mobile-default-reader-other = Outro app abre arquivos PDF. Abra os ajustes dele e limpe os padrões.
mobile-default-reader-ask = O Android pergunta qual app abre arquivos PDF.
mobile-reading = Leitura
mobile-dim-pages-dark = Escurecer páginas no modo escuro
mobile-dim-pages-about = Reduz o brilho do papel branco.
mobile-fit = Ajuste
mobile-fit-width-choice = Largura
mobile-fit-page-choice = Página
mobile-keep-screen-on = Manter a tela ligada
mobile-saved-signatures = Assinaturas salvas
mobile-signatures-kept = { $count ->
    [one] { $count } salva neste dispositivo
    [many] { $count } salvas neste dispositivo
   *[other] { $count } salvas neste dispositivo
}
mobile-no-signatures = Nenhuma ainda. As assinaturas que você salvar ao assinar aparecem aqui.
mobile-sounds = Sons e resposta tátil
mobile-play-sounds = Reproduzir sons
mobile-play-sounds-about = Sons curtos e discretos. O modo silencioso os desativa.
mobile-sound-page-added = Página adicionada pela captura automática
mobile-sound-page-added-about = Uma nota suave quando uma página é capturada sem toque.
mobile-haptics = Resposta tátil
mobile-haptics-about = Toques sentidos quando uma página é digitalizada ou movida.
mobile-storage = Armazenamento
mobile-page-images = Imagens de páginas e miniaturas
mobile-troubleshooting = Solução de problemas
mobile-debug-logs = Logs de depuração
mobile-debug-logs-about = Mais detalhes no log, para ajudar a encontrar um problema
mobile-share-log = Compartilhar arquivo de log
mobile-log-empty = Nada registrado ainda. Ative os Logs de depuração e tente novamente.
mobile-about = Sobre
mobile-version = Versão
mobile-licences = Licenças de código aberto
mobile-licence-text = O { $app } é software livre, sob a licença MIT ou Apache 2.0, à sua escolha.
mobile-crates = { $count ->
    [one] Feito com um crate de código aberto, sob sua própria licença:
    [many] Feito com { $count } de crates de código aberto, cada um sob sua própria licença:
   *[other] Feito com { $count } crates de código aberto, cada um sob sua própria licença:
}
mobile-recent-meta = Página { $page } de { $count }
mobile-page-count = { $count ->
    [one] { $count } página
    [many] { $count } de páginas
   *[other] { $count } páginas
}
mobile-just-now = Agora mesmo
mobile-remove-recent = Remover dos recentes
mobile-removed-recent = Removido dos recentes
mobile-scan-deleted = Digitalização apagada
mobile-rename = Renomear…
mobile-rename-title = Renomear
mobile-file-name = Nome
mobile-name-empty = Digite um nome.
mobile-name-characters = Um nome não pode conter { $chars }.
mobile-name-taken = Já existe um arquivo chamado “{ $name }”.
mobile-name-taken-title = “{ $name }” já existe
mobile-name-taken-about = Substituir ou manter ambos?
mobile-replace = Substituir
mobile-keep-both = Manter ambos
mobile-cant-rename = Não é possível renomear este arquivo
mobile-cant-rename-about = O local onde ele está armazenado não permite renomeá-lo. Em vez disso, salve uma cópia com um novo nome.
mobile-remove = Remover
mobile-tab-recents = Recentes
mobile-tab-all-pdfs = Todos os PDFs
mobile-scans-empty = Os documentos que você digitalizar e salvar como PDF aparecem aqui.
mobile-clear-search = Limpar pesquisa
mobile-search-results = { $count ->
    [one] { $count } PDF encontrado
    [many] { $count } de PDFs encontrados
   *[other] { $count } PDFs encontrados
}
mobile-all-pdfs-about = Veja todos os PDFs deste dispositivo ou só os de uma pasta que você escolher.
mobile-all-pdfs-about-ios = O iOS só deixa um app ver as pastas que você escolhe. Adicione uma para listar os PDFs dela aqui.
mobile-all-pdfs-list-all = Listar todos os PDFs
mobile-all-pdfs-add-folder = Adicionar pasta
mobile-all-pdfs-folders = Pastas…
mobile-all-pdfs-folders-title = Pastas
mobile-all-pdfs-folders-about = Os PDFs delas aparecem aqui. Remover uma pasta a tira desta lista; os arquivos continuam onde estão.
mobile-all-pdfs-search = Pesquisar PDFs
mobile-all-pdfs-sort = Classificar
mobile-sort-name = Nome
mobile-sort-date = Data de modificação
mobile-sort-size = Tamanho
mobile-sort-folder = Pasta
mobile-sort-ascending = Crescente
mobile-sort-descending = Decrescente
mobile-all-pdfs-none = Nenhum PDF encontrado.
mobile-all-pdfs-no-match = Nenhum PDF corresponde a “{ $query }”.
mobile-more = Mais
mobile-back = Voltar
mobile-search = Pesquisar
mobile-search-hint = Pesquisar no documento
mobile-close-search = Fechar pesquisa
mobile-previous-match = Ocorrência anterior
mobile-next-match = Próxima ocorrência
mobile-match-count = { $current } de { $count }
mobile-no-matches = Sem resultados
mobile-replace-toggle = Substituir
mobile-replace-with = Substituir por
mobile-replace-match = Substituir
mobile-replace-all = Substituir tudo
mobile-replaced = { $count ->
    [one] Substituída: { $count }
   *[other] Substituídas: { $count }
}
mobile-not-replaced = { $count ->
    [one] Não substituída: { $count }
   *[other] Não substituídas: { $count }
}
mobile-show-details = Mostrar detalhes
mobile-replace-skipped-layout = { $count ->
    [one] { $count } ocorrência não pôde ser substituída sem mudar o layout da linha
   *[other] { $count } ocorrências não puderam ser substituídas sem mudar o layout das linhas
}
mobile-replace-skipped-lines = { $count ->
    [one] { $count } ocorrência ocupa duas linhas
   *[other] { $count } ocorrências ocupam duas linhas
}
mobile-replace-skipped-styles = { $count ->
    [one] { $count } ocorrência mistura estilos de texto
   *[other] { $count } ocorrências misturam estilos de texto
}
mobile-replace-skipped-text = { $count ->
    [one] { $count } ocorrência está em um texto que ainda não pode ser editado
   *[other] { $count } ocorrências estão em um texto que ainda não pode ser editado
}
mobile-replace-skipped-other = { $count ->
    [one] { $count } ocorrência não pôde ser substituída de forma limpa
   *[other] { $count } ocorrências não puderam ser substituídas de forma limpa
}
mobile-replace-pages = { $count ->
    [one] página { $pages }
   *[other] páginas { $pages }
}
mobile-replace-menu = Substituir…
mobile-searching = Pesquisando…
mobile-finding = Localizando…
mobile-contents = Sumário
mobile-pages = Páginas
mobile-outline = Tópicos
mobile-page-of = { $page } / { $count }
mobile-page-of-count = Página { $page } de { $count }
mobile-page = Página { $page }
mobile-go-to-page = Ir para página
mobile-go = Ir
mobile-done = Concluído
mobile-ok = OK
mobile-page-number = Número da página, de 1 a { $count }
mobile-share = Compartilhar
mobile-copy = Copiar
mobile-opening = Abrindo “{ $name }”…
mobile-cant-open = Não é possível abrir “{ $name }”
mobile-cant-open-body = { $reason }. Abra-o novamente a partir do local onde está armazenado ou abra outro arquivo.
mobile-open-another = Abrir outro arquivo
mobile-gone = Talvez tenha sido movido ou apagado, ou o app de origem não permite mais a leitura
mobile-document = Documento
mobile-error-encrypted = Está criptografado de uma forma que este app não consegue abrir.
mobile-error-io = Não foi possível ler o arquivo.
mobile-error-invalid = Não é um PDF que este app consiga ler.
mobile-error-other = Ocorreu um erro ao ler o arquivo ({ $error }).
mobile-password-title = “{ $name }” está protegido
mobile-password-body = Digite a senha para abri-lo.
mobile-password = Senha
mobile-password-empty = Digite a senha
mobile-password-wrong = Essa senha não o abriu. Tente novamente.
mobile-open = Abrir
mobile-language = Idioma
mobile-dark-pages = Páginas escuras
mobile-dark-pages-about = Mostre texto claro em papel escuro sem alterar o arquivo.
use-dark-pages = Usar páginas escuras
dark-pages-default = Páginas escuras por padrão
mobile-dim-pages = Escurecer páginas
mobile-matches = Resultados
mobile-show-matches = Mostrar todos os resultados
mobile-from = De { $place }
mobile-open-location = Abrir local
mobile-print = Imprimir
mobile-next-page = Próxima página
mobile-previous-page = Página anterior
mobile-fit-page = Ajustar à página
mobile-fit-width = Ajustar à largura
mobile-choose-again = Escolher o arquivo novamente
mobile-try-again = Tentar novamente
mobile-moved = Não está mais onde estava. Abra-o novamente a partir do app Arquivos.
mobile-find = Localizar…
mobile-find-next = Localizar seguinte
mobile-find-previous = Localizar anterior
mobile-zoom-in = Aumentar zoom
mobile-zoom-out = Diminuir zoom
mobile-show-sidebar = Mostrar barra lateral
mobile-hide-sidebar = Ocultar barra lateral
mobile-resize-sidebar = Redimensionar barra lateral
mobile-open-in-new-window = Abrir em nova janela
mobile-move-to-new-window = Mover para nova janela
mobile-move-tab-left = Mover para a esquerda
mobile-move-tab-right = Mover para a direita
mobile-look-up = Pesquisar
mobile-select-all = Selecionar tudo
mobile-link-to-page = Link para a página { $page }
mobile-link-to-site = Link para { $site }
mobile-print-dialog = Imprimir…
mobile-copy-page-text = Copiar texto da página
mobile-export-to-word = Exportar para o Word
mobile-share-pages = Compartilhar páginas…
mobile-export-to-excel = Exportar para o Excel
mobile-show-in-files = Mostrar no app Arquivos
mobile-in-folder = Em “{ $folder }”
mobile-match-total = { $count ->
    [one] { $count } ocorrência
    [many] { $count } de ocorrências
   *[other] { $count } ocorrências
}
mobile-open-from-files = Abrir do app Arquivos…
mobile-no-access = Talvez este app não possa mais lê-lo nesse local. Abra-o novamente a partir do app Arquivos.
mobile-damaged = Está danificado ou não é um PDF.
mobile-truncated = Está cortado: nenhuma das páginas está na parte que existe.
mobile-highlight = Realce
mobile-underline = Sublinhar
mobile-strike-through = Rasurado
mobile-strike = Rasurado
mobile-ink = Caneta
mobile-note = Nota
mobile-rectangle = Retângulo
mobile-arrow = Seta
mobile-text-box = Caixa de texto
mobile-text-unsupported = Este texto usa letras que nenhuma fonte deste dispositivo consegue mostrar.
mobile-colour = Cor
mobile-colour-yellow = Amarelo
mobile-colour-green = Verde
mobile-colour-blue = Azul
mobile-colour-purple = Roxo
mobile-colour-red = Vermelho
mobile-colour-black = Preto
mobile-undo = Desfazer
mobile-redo = Refazer
mobile-edit-text = Editar texto
mobile-delete = Apagar
mobile-search-text-and-commands = Pesquisar texto e comandos
mobile-commands = Comandos
mobile-add-note = Adicionar nota
mobile-add-text-box = Adicionar caixa de texto
mobile-add-image = Adicionar imagem…
mobile-rotate-left = Girar à esquerda
mobile-rotate-right = Girar à direita
mobile-extract-pages = Extrair páginas…
mobile-delete-pages = Apagar páginas
mobile-duplicate-pages = Duplicar páginas
mobile-page-no-text = Nenhum texto nesta página
mobile-text-options = Opções de texto
mobile-text-size = Tamanho do texto
mobile-size-from-system = O tamanho parte do tamanho de texto do sistema
mobile-serif = Serifa
mobile-sans = Sem serifa
mobile-theme-auto = Auto
mobile-sepia = Sépia
mobile-figure-page = Figura, página { $page }
mobile-table-page = Tabela, página { $page }
mobile-as-text = Como texto
mobile-as-on-page = Como na página
mobile-show-on-page = Mostrar na página
mobile-footnote = Nota de rodapé { $n }
mobile-no-headings = Nenhum título encontrado
mobile-reading-mode = Modo de leitura
mobile-page-form = Esta página é um formulário: preencha-o na página
mobile-insert-blank-page = Inserir página em branco
mobile-stamp = Carimbo
mobile-add-stamp = Adicionar carimbo
mobile-watermark = Marca d'água
mobile-stamp-text = Texto
mobile-stamp-text-help = Os códigos { $number }, { $total } e { $file } são preenchidos.
mobile-stamp-text-needed = Digite o texto do carimbo.
mobile-stamp-position = Posição
mobile-at-top-left = Superior esquerdo
mobile-at-top = Superior
mobile-at-top-right = Superior direito
mobile-at-left = Esquerda
mobile-at-centre = Centro
mobile-at-right = Direita
mobile-at-bottom-left = Inferior esquerdo
mobile-at-bottom = Inferior
mobile-at-bottom-right = Inferior direito
mobile-stamp-size = Tamanho
mobile-stamp-opacity = Opacidade
mobile-stamp-all-pages = Todas as páginas
mobile-stamp-selected-pages = { $count ->
    [one] { $count } página selecionada
    [many] { $count } de páginas selecionadas
   *[other] { $count } páginas selecionadas
}
mobile-stamp-cant-set = Alguns destes caracteres não podem ser carimbados: a fonte do carimbo só tem letras da Europa Ocidental.
mobile-go-to-page-number = Ir para a página { $page }
mobile-repaired-notice = Este arquivo estava danificado. O { $app } o reparou para visualização; o arquivo no disco não foi alterado.
mobile-edited = Editado
mobile-save-failed = Não foi possível salvar “{ $name }”
mobile-save-failed-about = O arquivo está como estava, e suas alterações ainda estão aqui (e são mantidas caso o aplicativo feche). Tente de novo ou salve uma cópia em outro lugar.
mobile-discard = Descartar
mobile-text = Texto
mobile-add = Adicionar
mobile-save-read-only = Não é possível alterá-lo nesse local. Salve uma cópia para manter suas alterações; enquanto isso, elas ficam guardadas aqui.
mobile-leave-anyway = Sair mesmo assim
mobile-sign = Assinar
mobile-signatures = Assinaturas
mobile-sign-new = Nova assinatura
mobile-sign-new-about = Desenhe, digite ou use uma foto da assinatura. Ela é colocada na página como você vê aqui.
mobile-sign-draw = Desenhar
mobile-sign-type = Digitar
mobile-sign-image = Imagem
mobile-sign-here = Assine aqui
mobile-sign-pad = Área de assinatura
mobile-sign-ink = Tinta
mobile-sign-your-name = Seu nome
mobile-sign-image-note = O papel é removido; só a tinta é aplicada.
mobile-sign-save = Salvar assinatura
mobile-sign-need-drawing = Primeiro, desenhe sua assinatura no quadro.
mobile-sign-need-name = Primeiro, digite seu nome.
mobile-sign-need-image = Primeiro, escolha uma imagem da sua assinatura.
mobile-sign-delete = Apagar assinatura
mobile-clear = Limpar
mobile-sign-kept = Ficam apenas neste dispositivo.
mobile-sign-from-photos = Do app Fotos
mobile-sign-from-files = Do app Arquivos
mobile-signature-n = Assinatura { $n }
mobile-delete-signature = Apagar assinatura
mobile-kept-on-device = Ficam apenas neste dispositivo.
mobile-new-signature = Nova assinatura
mobile-signature-from = Origem da assinatura
mobile-draw = Desenhar
mobile-type = Digitar
mobile-image = Imagem
mobile-sign-name = Nome
mobile-your-name = Seu nome
mobile-signature-pad = Área de assinatura
mobile-typed-empty = Seu nome, como assinatura
mobile-image-empty = Uma foto ou digitalização da sua assinatura em papel claro
mobile-image-note = O papel é removido; só a tinta é aplicada.
mobile-choose-image = Escolher imagem…
mobile-save-signature = Salvar assinatura
mobile-not-a-picture = Não é possível ler essa imagem. Tente outra.
mobile-form-certified = Este documento é certificado: preencher o formulário pode invalidar a certificação
mobile-form-certified-locked = Este documento é certificado contra qualquer alteração: preencher o formulário invalida a certificação
mobile-previous-field = Campo anterior
mobile-next-field = Próximo campo
mobile-choice-other = Outro
mobile-scan-document = Digitalizar um documento
mobile-scan-pages = Digitalizar páginas
mobile-scan-new-pdf = Novo PDF em Digitalizações
mobile-scan-after-page = Após a página { $page } · { $name }
mobile-close = Fechar
mobile-torch = Lanterna
mobile-capture-page = Capturar página
mobile-auto = Auto
mobile-auto-capture = Captura automática
mobile-on = Ativado
mobile-off = Desativado
mobile-line-up-page = Enquadre a página
mobile-hold-steady = Mantenha firme
mobile-page-found = Página encontrada
mobile-move-closer = Aproxime-se
mobile-pages-captured = { $count ->
    [one] { $count } página capturada
    [many] { $count } de páginas capturadas
   *[other] { $count } páginas capturadas
}
mobile-keep-scanning = Continuar digitalizando
mobile-crop = Recortar
mobile-rotate = Girar
mobile-retake = Tirar de novo
mobile-text-mode = Texto
mobile-colour-mode = Cor
mobile-add-pages = { $count ->
    [one] Adicionar { $count } página a { $name }
    [many] Adicionar { $count } de páginas a { $name }
   *[other] Adicionar { $count } páginas a { $name }
}
mobile-save-as-pdf = Salvar como PDF
mobile-scanned-page = Página { $page }, digitalizada, { $size }
mobile-reset = Redefinir
mobile-pages-added = { $count ->
    [one] { $count } página adicionada
    [many] { $count } de páginas adicionadas
   *[other] { $count } páginas adicionadas
}
mobile-unfinished-scan = Digitalização inacabada
mobile-scan-for = { $count ->
    [one] { $count } página para { $name }
    [many] { $count } de páginas para { $name }
   *[other] { $count } páginas para { $name }
}
mobile-resume-scan = Retomar digitalização
mobile-camera-off = O acesso à câmera está desativado. Ative-o nas Configurações.
mobile-open-settings = Abrir configurações
mobile-camera-failed = Não foi possível usar a câmera. Tente novamente.
mobile-scan-not-saved = { $count ->
    [one] Não foi possível salvar. { $count } página mantida.
    [many] Não foi possível salvar. Suas { $count } de páginas foram mantidas.
   *[other] Não foi possível salvar. Suas { $count } páginas foram mantidas.
}
mobile-getting-ocr = Baixando o reconhecimento de texto · { $percent }%
mobile-scan-untitled = Digitalização { $date } { $time }
mobile-page-not-kept = Não foi possível manter essa página. Libere espaço e tire de novo.
mobile-camera-usage = Para digitalizar páginas em PDFs. As fotos ficam no app.
mobile-corner-top-left = Canto superior esquerdo
mobile-corner-top-right = Canto superior direito
mobile-corner-bottom-right = Canto inferior direito
mobile-corner-bottom-left = Canto inferior esquerdo
mobile-scan-write-failed = Não foi possível salvar. Verifique o espaço neste dispositivo e tente novamente.

## Agents working in the window (OpenCode, and other apps through MCP).

agents-undo-title = Desfazer { $agent }: { $label }
agents-working = { $agent } está trabalhando em { $document }
agents-stopped = Você interrompeu { $agent }. As alterações foram mantidas.
agents-stop = Parar
agents-resume = Retomar
agents-undo-changes = Desfazer as alterações
agents-step-reading = Lendo
agents-step-marking = Marcando
agents-step-redacting = Aplicando tarjas
agents-step-turning = Girando páginas
agents-step-arranging = Organizando páginas
agents-step-writing = Escrevendo
agents-in-document = Trabalhando em { $document }
agents-waiting-password = Aguardando a senha
agents-stopped-step = Parado
agents-failed = Não foi possível concluir
agents-dismiss = Dispensar
agents-said = { $agent }: { $step }
agents-section = Agentes
agents-opencode = OpenCode
agents-beta = Beta
agents-opencode-about = Permita que o agente do OpenCode trabalhe nesta janela: abrir, ler, indicar trechos, realçar e salvar. Você vê o que ele faz e pode interrompê-lo.
agents-opencode-connected = Conectado. O agente do OpenCode pode trabalhar nesta janela.
agents-opencode-not-running = Conectado. O OpenCode não está em execução; o agente poderá trabalhar aqui assim que ele for iniciado.
agents-opencode-too-old = Esta versão do OpenCode ({ $version }) ainda não pode se conectar a apps. Atualize para a versão 2.3.1 ou posterior.
agents-opencode-not-installed = O OpenCode não está instalado. Com ele, o agente pode trabalhar com seus PDFs nesta janela.
agents-opencode-not-ours = O endereço registrado pelo OpenCode não pertence a um OpenCode executado pelo seu usuário, então nada é enviado a ele.
agents-connect = Conectar
agents-disconnect = Desconectar
agents-get-opencode = Obter o OpenCode
agents-update-opencode = Atualizar o OpenCode
agents-local = Outros apps
agents-local-switch = Permitir que outros apps controlem o { $app } (MCP)
agents-local-about = Permita que outros apps controlem o { $app } (MCP): Claude, Cursor, Codex e outros o iniciam como servidor, com “Copiar configuração”.
agents-local-connected = Apps conectados: { $count }
agents-copy-setup = Copiar configuração
agents-copy-claude = Para Claude Desktop
agents-copy-cursor = Para Cursor
agents-copy-codex = Para Codex
agents-copy-json = Como JSON
agents-working-now = { $agent } está trabalhando agora.
agents-local-off-error = O servidor MCP do { $app } está desativado. Ative “Permitir que outros apps controlem o { $app }” nos Ajustes do { $app }, em Agentes, e tente novamente.
agents-local-not-listening = O { $app } não iniciou o servidor MCP a tempo. Abra o { $app }, verifique os Ajustes, em Agentes, e tente novamente.
agents-offer-title = Usar o { $app } com o OpenCode
agents-offer-about = O OpenCode está neste computador. Conecte-o, e o agente poderá abrir, ler e realçar seus PDFs nesta janela enquanto você acompanha.
agents-connecting = Conectando ao OpenCode…
agents-connecting-about = Procurando o OpenCode neste computador.
agents-connected-title = Tudo pronto
agents-connected-about = Agora você pode conversar com o OpenCode e deixar que ele controle o { $app }.
agents-connect-failed = Não foi possível conectar ao OpenCode
agents-opencode-not-started = O OpenCode não está em execução. Inicie-o e ele se conectará sozinho, ou tente de novo.
agents-connect-silent = O OpenCode não respondeu. Verifique se ele está em execução e tente de novo.
agents-open-settings = Abrir configurações
agents-try-again = Tentar de novo
agents-stop-menu = Parar o agente
agents-resume-menu = Retomar o agente
setup-title = Instalador do { $name }
setup-tagline = Um leitor de PDF rápido
desktop-generic-name = Leitor de PDF
setup-install = Instalar
setup-uninstall = Desinstalar
setup-try-again = Tentar de novo
setup-close = Fechar
setup-closing = Fechando o { $name }…
setup-installing = Instalando… { $percent }%
setup-finishing = Preparando o { $name }…
setup-checking = O Windows está verificando o { $name } (só desta vez)…
setup-removing = Removendo o { $name }…
setup-uninstall-note = Seus ajustes e documentos são mantidos.
setup-removed = O { $name } foi removido. Seus ajustes são mantidos.
setup-still-running = O { $name } ainda está aberto. Feche-o e tente de novo.
setup-empty = Este instalador não contém nenhum app. Baixe-o novamente.
setup-failed = Não foi possível instalar: { $reason }
setup-remove-failed = Não foi possível removê-lo: { $reason }
default-app = Leitor de PDF padrão
default-app-is = O { $name } abre arquivos PDF.
default-app-other = Outro app abre arquivos PDF.
default-app-other-windows = Outro app abre arquivos PDF. Só você pode mudar isso, nas configurações do Windows.
default-app-set = Definir como padrão
default-app-choose = Em Aplicativos padrão, escolha o { $name } para arquivos .pdf.
default-app-failed = Não foi possível tornar o { $name } o leitor de PDF: { $reason }
default-app-toast = Abrir PDFs com o { $name }
default-app-toast-about = Os arquivos PDF agora abrem em outro app.
ocr-models = Reconhecimento de texto
ocr-models-about = Lê digitalizações melhor. 31 MB, baixados quando necessário pela primeira vez.
all-commands = Todos os comandos…
mark-up = Marcação
draw = Desenhar
text-box = Adicionar texto
add-text-box = Adicionar caixa de texto
add-note = Adicionar nota
more = Mais
more-add = Adicionar
more-document = Documento
tool-options = Opções de { $name }
pen = Caneta
show-tool-labels = Mostrar nomes das ferramentas
large-toolbar-icons = Ícones grandes
search-commands = Pesquisar comandos
no-commands = Nenhum comando corresponde
rotate = Girar
tools-add-help = Arraste para a barra de ferramentas ou clique para adicionar { $name }
tools-customize-note = Arraste ferramentas para a barra ou para fora dela.
pages-selected = { $count ->
    [one] { $count } página
    [many] { $count } de páginas
   *[other] { $count } páginas
}
mobile-manual = Manual
mobile-scan-page-added = Página { $page } adicionada
mobile-move-left = Mover para a esquerda
mobile-move-right = Mover para a direita
mobile-delete-page = Apagar página
mobile-straightening = Endireitando…
mobile-scan-size = { $size } · pesquisável
mobile-scan-size-unsearchable = { $size } · não pesquisável
mobile-scan-unread = Não foi possível baixar o reconhecimento de texto, então esta digitalização não será pesquisável. Conecte-se à internet e tente novamente.
mobile-colour-mode-label = Modo de cor
mobile-tip-dark = Mais luz ajuda
mobile-tip-dark-action = Ligar a lanterna
mobile-tip-dark-no-torch = Procure mais luz
mobile-tip-moving = Mantenha o celular parado
mobile-tip-contrast = Tente uma superfície mais escura
mobile-tip-partial = Afaste-se um pouco
agents-opencode-server-old = O OpenCode foi atualizado ({ $installed }), mas o servidor em segundo plano dele ainda executa a versão antiga ({ $running }). Reinicie o servidor para se conectar; as sessões abertas do OpenCode serão reconectadas.
agents-restart-server = Reiniciar o servidor do OpenCode
agents-updating-opencode = Atualizando o OpenCode…
agents-restarting-server = Reiniciando o servidor do OpenCode…
agents-update-failed = Não foi possível atualizar o OpenCode: { $reason }
agents-restart-failed = Não foi possível reiniciar o servidor do OpenCode: { $reason }

mobile-pen = Caneta
mobile-highlight-hint = Arraste sobre o texto para realçá-lo
mobile-note-hint = Toque onde a nota vai ficar
mobile-text-box-hint = Toque onde o texto vai ficar
mobile-nothing-to-undo = Nada para desfazer
mobile-text-line-only = Alterado linha por linha: { $why }
mobile-text-one-line = Editar só uma linha
mobile-text-split = Dividir antes desta linha
mobile-text-join = Juntar com o próximo
mobile-text-wont-fit = Não cabe no espaço abaixo
mobile-text-fit = Ajustar ({ $size } pt)
mobile-text-fit-none = Nem um décimo menor cabe
mobile-text-overlap = Deixar sobrepor
mobile-text-close-up = Fechar o espaço
mobile-text-saved-signed = Salvo como atualização
mobile-text-saved-signed-about = O arquivo é assinado, então o texto substituído continua no histórico.
mobile-text-not-editable = Este texto não pode ser editado
mobile-text-substituted = { $count ->
    [one] { $count } caractere não está em { $font }: é composto em { $other }
    [many] { $count } de caracteres não estão em { $font }: são compostos em { $other }
   *[other] { $count } caracteres não estão em { $font }: são compostos em { $other }
}
mobile-text-cant-set = { $count ->
    [one] { $count } caractere não pode ser composto: nem { $font } nem as fontes padrão o têm
    [many] { $count } de caracteres não podem ser compostos: nem { $font } nem as fontes padrão os têm
   *[other] { $count } caracteres não podem ser compostos: nem { $font } nem as fontes padrão os têm
}
mobile-select = Selecionar
mobile-select-pages = Selecionar páginas
mobile-insert-after-page = Inserir após a página { $page }
mobile-blank-page = Página em branco
mobile-insert-file = Do arquivo…
mobile-select-page-range = Selecionar as páginas { $from }–{ $to }
mobile-select-one-page = Selecionar a página { $page }
mobile-extract = Extrair
mobile-extract-more = Extrair…
mobile-extracted-name = { $count ->
    [one] { $name }, página { $pages }
    [many] { $name }, páginas { $pages }
   *[other] { $name }, páginas { $pages }
}
mobile-extracted = “{ $name }” salvo
mobile-keep-one-page = Um documento precisa ter pelo menos uma página
mobile-couldnt-change-pages = Não foi possível alterar as páginas
mobile-couldnt-delete-pages = Não é possível apagar todas as páginas
mobile-couldnt-add-file = Não foi possível adicionar “{ $name }”
mobile-couldnt-save-pages = Não foi possível salvar as páginas
mobile-couldnt-share-pages = Não foi possível compartilhar as páginas
mobile-couldnt-export = Não foi possível exportar o documento
mobile-couldnt-keep-text-box = Não foi possível manter a caixa de texto
mobile-as-it-was = O documento continua como estava. Tente novamente.
mobile-tool-options = Opções de { $name }
mobile-restored-first = As alterações da última vez foram restauradas. Tente de novo.
mobile-insert-failed = Não foi possível adicionar páginas de “{ $name }”
mobile-details = Detalhes

reading-mode = Modo de leitura
reading-bigger = Texto maior
reading-smaller = Texto menor
reading-read = Ler
reading-text-and-theme = Tamanho do texto e tema
reading-points = { $size } pt
reading-serif = Com serifa
reading-sans = Sem serifa
reading-face = Fonte
reading-theme = Tema
reading-theme-auto = Automático
reading-theme-light = Claro
reading-theme-sepia = Sépia
reading-theme-dark = Escuro
theme-colour = Cor do tema
theme-colour-about = Botões principais, chaves e caixas de seleção, além do foco, da seleção, da página atual e da ferramenta ativa, nesta cor.
theme-colour-named = Cor do tema: { $colour }
theme-colour-black-and-white = Preto e branco
theme-colour-verdigris = Azinhavre
theme-colour-harbor = Porto
theme-colour-lagoon = Lagoa
theme-colour-sage = Sálvia
theme-colour-lavender = Lavanda
theme-colour-rose = Rosa
theme-colour-clay = Argila
theme-colour-slate = Ardósia
theme-colour-heather = Urze
reading-figure-page = Figura, página { $page }
reading-table-page = Tabela, página { $page }
reading-footnote = Nota { $mark }
reading-show-on-page = Mostrar na página
reading-page-form = Esta página é um formulário: preencha-o na página
reading-page-no-text = Nenhum texto nesta página
reading-as-text = Como texto
reading-as-on-page = Como na página
reading-contents = Sumário
reading-no-headings = Nenhum título encontrado
reading-finding-headings = Procurando os títulos
mobile-export = Exportar
mobile-export-menu = Exportar…
mobile-export-word = Word
mobile-export-word-about = Títulos, listas, tabelas e figuras, prontos para editar.
mobile-export-excel = Excel
mobile-export-excel-about = Cada tabela em sua própria planilha.
mobile-save-to-files = Salvar em Arquivos…
mobile-exporting = Exportando…
mobile-export-failed = Não foi possível exportar: { $error }
mobile-export-cant-write = Não foi possível exportar: o arquivo não pôde ser gravado.
mobile-export-no-tables = Nenhuma tabela encontrada neste documento.
mobile-open-image = Abrir imagem
mobile-image-position = Imagem { $n } de { $count } · página { $page }
mobile-image-next = Próxima imagem
mobile-image-previous = Imagem anterior
mobile-image-save = Salvar imagem…
mobile-image-copy = Copiar imagem
mobile-image-file-name = { $name } imagem { $n }
mobile-image-copied = Copiada
mobile-image-save-failed = Não foi possível salvar a imagem

settings-file = Arquivo de ajustes
settings-file-about = Seus ajustes e atalhos, em um arquivo que você pode editar, guardar como backup ou copiar para outro computador.
settings-file-import = Importar…
settings-file-export = Exportar…
settings-file-import-title = Importar ajustes
settings-file-export-title = Exportar ajustes
settings-file-import-failed = Não foi possível ler { $file } ({ $why }), então nada foi importado.
settings-file-export-failed = Não foi possível exportar os ajustes: { $why }
settings-file-no-folder = Este computador não tem uma pasta para ajustes.
settings-storage-unavailable = Os ajustes não serão mantidos
settings-storage-unavailable-about = O armazenamento do navegador está cheio ou desativado. As alterações ficam até você fechar esta aba; exporte os ajustes para guardar uma cópia.
settings-file-broken = Não foi possível ler { $file } ({ $why }). Até ser corrigido, valem os padrões e as alterações não são salvas.
settings-file-version = { $file } indica a versão { $version }; esta versão do app lê a versão 1.
settings-file-unknown = { $key } não é um ajuste; fica como está.
settings-file-not-number = { $key } deve ser um número inteiro; é ignorado.
settings-file-not-text = { $key } deve ser um texto entre aspas; é ignorado.
settings-file-not-switch = { $key } deve ser true ou false; é ignorado.
settings-file-not-list = { $key } deve ser uma lista de textos entre aspas; é ignorado.
settings-file-not-shortcut = { $key }: “{ $keys }” não é um atalho; é ignorado.
settings-file-not-command = { $key } não é um comando; fica como está.

scope-field = Campos de texto
scope-menu = Menus e popovers
scope-modal = Diálogos e Ajustes
scope-selection = Seleção e barra lateral
scope-tool = Ferramentas
scope-document = Documento
scope-global = Geral
sys-help = Ajuda
sys-spaces = Mesas
sys-mission-control = Mission Control
sys-keyboard-access = Navegação pelo teclado
sys-unicode-input = Entrada Unicode
scroll-up = Rolar para cima
scroll-down = Rolar para baixo
scroll-left = Rolar para a esquerda
scroll-right = Rolar para a direita
previous-screen = Tela anterior
next-screen = Próxima tela
next-screen-or-pan = Próxima tela, ou mover segurando
first-page = Primeira página
last-page = Última página
page-above = Página acima
page-below = Página abaixo
page-left = Página à esquerda
page-right = Página à direita
open-the-page = Ir para a página
select-page-before = Selecionar a página anterior
select-page-after = Selecionar a próxima página
add-page-before = Adicionar a página anterior
add-page-after = Adicionar a próxima página
select-all-pages = Selecionar todas as páginas
fold-or-parent = Recolher, ou ir para o item acima
unfold-or-child = Expandir, ou ir para o primeiro item dentro
fold-all-inside = Recolher tudo dentro
unfold-all-inside = Expandir tudo dentro
add-entry-above = Adicionar o item anterior
add-entry-below = Adicionar o próximo item
delete-selected = Apagar a seleção
remove-last-mark = Remover a última marca
previous-choice = Opção anterior
next-choice = Próxima opção
choose = Escolher
first-match = Ir para o primeiro resultado
finish-editing = Terminar a edição
next-field = Próximo campo
previous-field = Campo anterior
press-field = Acionar o campo
previous-command = Comando anterior
next-command = Próximo comando
run-command = Executar o comando
previous-settings-page = Página de Ajustes anterior
next-settings-page = Próxima página de Ajustes
remove-tool = Remover a ferramenta
move-tool-left = Mover a ferramenta para a esquerda
move-tool-right = Mover a ferramenta para a direita
stop-scanning = Parar de digitalizar
close-about = Fechar Sobre
previous-page = Página anterior
next-page = Próxima página
rescan-selected-pages = Digitalizar de novo as páginas selecionadas

scope-image-viewer = Visualizador de imagens
reading-open-image = Abrir imagem
image-left = Imagem à esquerda
image-right = Imagem à direita
image-next = Próxima imagem
image-previous = Imagem anterior
image-first = Primeira imagem
image-last = Última imagem
image-fit = Ajustar imagem
image-save = Salvar imagem…
image-copy = Copiar imagem
image-position = Imagem { $n } de { $count } · página { $page }
image-file-name = { $name } imagem { $n }
image-saved = Salva
image-copied = Copiada
image-save-failed = Não foi possível salvar a imagem
shortcuts-or = ou
shortcuts-altgr = Ctrl+Alt digita caracteres em muitos teclados (AltGr): use Ctrl+Shift, ou Alt sozinho.
shortcuts-option-types = ⌥ sozinho digita um caractere: adicione ⌘ ou ⌃.
shortcuts-set-by-windows = Definido pelo Windows
swap-shortcuts = Trocar atalhos
selection-menu = Mostrar o menu da seleção

suggested-outline = Estrutura sugerida
suggested-outline-entries = { $count ->
    [one] { $count } item
   *[other] { $count } itens
}
suggested-outline-kept = { $count ->
    [one] { $kept } de { $count } item
   *[other] { $kept } de { $count } itens
}
outline-source = Criada a partir de
outline-source-headings = Títulos
outline-source-contents = Sumário
outline-replaces = Substitui a estrutura atual ({ $count })
use-outline = Usar estrutura
outline-none-kept = Nenhum item marcado.
keep-all-entries = Marcar todos os itens
outline-replaced = Estrutura substituída.
outline-added = Estrutura adicionada.
notes = Notas
next-note = Próxima nota
previous-note = Nota anterior
show-notes = Mostrar notas
search-notes = Buscar nas notas
notes-empty = As notas que você adicionar aparecem aqui.
notes-no-match = Nenhuma nota corresponde a “{ $query }”.
clear-search = Limpar busca
note-replies = { $count ->
    [one] { $count } resposta
   *[other] { $count } respostas
}
note-marker = Nota: { $text }
comment-marker = Comentário sobre “{ $quote }”: { $text }
mobile-notes = Notas
mobile-show-notes = Mostrar notas
mobile-search-notes = Buscar nas notas
mobile-notes-empty = As notas que você adicionar aparecem aqui.
mobile-notes-no-match = Nenhuma nota corresponde a “{ $query }”.
mobile-note-replies = { $count ->
    [one] { $count } resposta
   *[other] { $count } respostas
}
mobile-note-marker = Nota: { $text }
mobile-comment-marker = Comentário sobre “{ $quote }”: { $text }
stamps = Carimbo
stamps-help = Colocar um carimbo na página
stamps-library = Carimbos
stamps-standard = Padrão
stamps-mine = Meus
stamps-new = Novo carimbo…
stamps-click-where = Clique onde o carimbo será colocado ou pressione Enter para o centro da página
stamps-named = Carimbo: { $words }
stamps-place = Colocar na página
stamp-approved = Aprovado
stamp-rejected = Rejeitado
stamp-draft = Rascunho
stamp-final = Final
stamp-confidential = Confidencial
stamp-received = Recebido
stamp-reviewed = Revisado
stamp-for-comment = Para comentários
stamps-new-title = Novo carimbo
stamps-new-about = Palavras com a data, seu nome ou a página preenchidos ao colocar, ou uma imagem, como o selo da empresa.
stamps-from = Origem do carimbo
stamps-text = Texto
stamps-image = Imagem
stamps-words = Palavras
stamps-words-empty = Pago
stamps-add = Adicionar
stamps-field-date = Data
stamps-field-name = Nome
stamps-field-page = Página
stamps-border = Borda
stamps-border-none = Nenhuma
stamps-border-box = Caixa
stamps-border-double = Dupla
stamps-choose-file = Escolher arquivo…
stamps-choose-title = Escolher uma imagem de carimbo
stamps-background = Fundo
stamps-background-remove = Remover
stamps-background-keep = Manter
stamps-opacity = Opacidade
stamps-name = Nome
stamps-image-empty = Uma página PNG, JPEG ou PDF, ou uma imagem que você copiou
stamps-save = Salvar carimbo
stamps-need-words = Primeiro, digite as palavras do carimbo.
stamps-need-image = Primeiro, escolha ou cole uma imagem.
stamps-no-image = Não há imagem na área de transferência.
stamps-cant-use = Não é possível usar { $name }: { $error }
stamps-cant-keep = Não é possível manter o carimbo: { $error }
stamps-turn = Girar 90°
stamps-opacity-menu = Opacidade…
stamps-save-mine = Salvar nos meus carimbos
stamps-repeat-all = Repetir em todas as páginas
stamps-apply-all = Aplicar a todas as páginas…
stamps-saved = Salvo nos seus carimbos.
stamps-settings = Carimbos
stamps-your-name = Seu nome
stamps-your-name-about = Os carimbos padrão o trazem junto com a data.
stamps-file = Seus carimbos
stamps-file-about = Mantenha-os em um arquivo para usar em outro computador ou celular.
stamps-export = Exportar…
stamps-import = Importar…
stamps-export-title = Exportar seus carimbos
stamps-import-title = Importar carimbos
stamps-file-filter = Carimbos
stamps-exported = Seus carimbos estão em { $name }.
stamps-imported = { $count ->
    [one] { $count } carimbo importado.
    [many] { $count } de carimbos importados.
   *[other] { $count } carimbos importados.
}
stamps-cant-file = Não é possível fazer isso: { $error }
picked-grow = Aumentar o carimbo selecionado
picked-shrink = Diminuir o carimbo selecionado
stamps-turn-right = Girar o carimbo 15° no sentido horário
stamps-turn-left = Girar o carimbo 15° no sentido anti-horário
stamps-place-middle = Colocar o carimbo no centro da página
mobile-stamps = Carimbo
mobile-stamps-title = Carimbos
mobile-stamps-mine = Seus carimbos
mobile-stamps-standard = Padrão
mobile-stamps-new = Novo
mobile-stamps-new-from = Novo carimbo de
mobile-stamps-photos = Fotos
mobile-stamps-camera = Câmera
mobile-stamps-files = Arquivos
mobile-stamps-paste = Colar
mobile-stamps-text = Texto
mobile-stamps-new-title = Novo carimbo
mobile-stamps-words = Palavras
mobile-stamps-words-empty = Pago
mobile-stamps-add = Adicionar
mobile-stamps-field-date = Data
mobile-stamps-field-name = Nome
mobile-stamps-field-page = Página
mobile-stamps-border = Borda
mobile-stamps-border-none = Nenhuma
mobile-stamps-border-box = Caixa
mobile-stamps-border-double = Dupla
mobile-stamps-name = Nome
mobile-stamps-save = Salvar carimbo
mobile-stamps-need-words = Primeiro, digite as palavras do carimbo.
mobile-stamps-no-image = Não há imagem para colar.
mobile-stamps-cant-use = Não é possível usar esta imagem: { $error }
mobile-stamps-delete = Apagar carimbo
mobile-stamp-approved = Aprovado
mobile-stamp-rejected = Rejeitado
mobile-stamp-draft = Rascunho
mobile-stamp-final = Final
mobile-stamp-confidential = Confidencial
mobile-stamp-received = Recebido
mobile-stamp-reviewed = Revisado
mobile-stamp-for-comment = Para comentários
mobile-stamps-named = Carimbo: { $words }
mobile-stamps-turn = Girar 90°
mobile-stamps-turn-right = Girar no sentido horário
mobile-stamps-turn-left = Girar no sentido anti-horário
mobile-stamps-opacity = Opacidade
mobile-stamps-save-mine = Salvar nos meus carimbos
mobile-stamps-saved = Salvo nos seus carimbos
mobile-stamps-move-up = Mover para cima
mobile-stamps-move-down = Mover para baixo
mobile-stamps-bigger = Aumentar
mobile-stamps-smaller = Diminuir
mobile-stamps-settings = Carimbos
mobile-stamps-your-name-about = Os carimbos padrão o trazem junto com a data.
mobile-stamps-export = Exportar carimbos
mobile-stamps-import = Importar carimbos
mobile-stamps-imported = { $count ->
    [one] { $count } carimbo importado.
    [many] { $count } carimbos importados.
   *[other] { $count } carimbos importados.
}
mobile-stamps-cant-file = Não é possível fazer isso: { $error }
mobile-clean-margin = Limpar margem
mobile-thumb-over-text = O polegar pode estar cobrindo o texto
mobile-brush = Pincel
mobile-apply = Aplicar
mobile-text-protected = Texto protegido · 0 pixel de tinta alterado
mobile-reduce-file-size = Reduzir tamanho do arquivo…
mobile-reduce-title = Reduzir tamanho do arquivo
mobile-reduce-lossless = Sem perdas
mobile-reduce-balanced = Equilibrado
mobile-reduce-smallest = Mínimo
mobile-reduce-compression = Compressão
mobile-reduce-lossless-about = Os fluxos são empacotados e recomprimidos; as páginas ficam exatamente iguais.
mobile-reduce-balanced-about = Também: imagens com mais de 150 dpi são reduzidas e salvas como JPEG, o que é bom para leitura e impressão.
mobile-reduce-smallest-about = Também: imagens com mais de 72 dpi são reduzidas e salvas como JPEG com qualidade menor, para a tela.
mobile-reduce-working = Calculando o tamanho…
mobile-reduce-cant = Não é possível comprimir: { $error }
mobile-reduce-no-smaller = Tamanho atual: { $size }; comprimir não o deixaria menor.
mobile-reduce-smaller = { $before } → { $after }, { $percent }% menor
mobile-reduce-target = Tamanho-alvo
mobile-reduce-target-about = A cópia mais fina que cabe abaixo do tamanho escolhido: as imagens são reduzidas e salvas como JPEG só o necessário, nunca abaixo de 72 dpi.
mobile-reduce-target-sizes = Tamanho máximo
mobile-reduce-target-other = Outro tamanho
mobile-reduce-target-invalid = Digite um tamanho como 2 MB ou 500 KB
mobile-reduce-target-met = { $before } → { $after }, { $percent }% menor, abaixo de { $target }
mobile-reduce-target-already = Tamanho atual: { $size }; já está abaixo de { $target }.
mobile-reduce-target-missed = A menor cópia legível tem { $after }, ainda acima de { $target }
mobile-reduce-signed = Reduzir remove a assinatura digital; “Salvar cópia” mantém o arquivo assinado.
mobile-reduce-unsaved-kept = Suas alterações não salvas são gravadas junto com ela.
mobile-reduce-save-copy = Salvar cópia…
mobile-reduce-file-name = { $name } (reduzido).pdf
mobile-reduce-replace = Substituir o original…
mobile-reduce-replace-question = Substituir “{ $name }” pela cópia menor?
mobile-reduce-replace-button = Substituir “{ $name }”
mobile-reduce-size-mb = { $size } MB
mobile-reduce-size-kb = { $size } KB
mobile-media-play = Reproduzir
mobile-media-pause = Pausar
mobile-media-play-again = Reproduzir novamente
mobile-media-mute = Silenciar
mobile-media-unmute = Ativar som
mobile-media-fullscreen = Tela cheia
mobile-media-exit-fullscreen = Sair da tela cheia
mobile-media-close = Fechar
mobile-media-video = Vídeo
mobile-media-audio = Áudio
mobile-media-share = Salvar mídia…
mobile-media-unsupported = Não foi possível reproduzir esta mídia
mobile-media-unsupported-detail = Este formato não é compatível com este dispositivo.
mobile-media-flash = Esta mídia usa Flash, que não é compatível
mobile-media-external-title = Abrir mídia remota?
mobile-media-external-body = Este documento tem um link para mídia em { $host }.
mobile-media-external-open = Abrir no navegador
mobile-media-external-file = Esta mídia está armazenada fora do documento

scope-media = Vídeo e som
media-play = Reproduzir
media-pause = Pausar
media-play-again = Reproduzir novamente
media-play-named = Reproduzir { $title }
media-video = Vídeo
media-sound = Som
media-video-named = Vídeo: { $title }
media-sound-named = Som: { $title }
media-mute = Silenciar
media-unmute = Ativar som
media-position = Posição de reprodução
media-time = { $time } / { $length }
media-time-said = { $time } de { $length }
media-enter-full-screen = Entrar em tela cheia
media-leave-full-screen = Sair da tela cheia
media-open-floating = Abrir em uma janela flutuante
media-put-back = Colocar de volta na página
media-close-player = Fechar o reprodutor
media-cant-play = Não foi possível reproduzir este vídeo
media-cant-play-sound = Não foi possível reproduzir este som
media-cant-play-about = Este sistema não tem um reprodutor para este tipo de arquivo.
media-unsupported = Este tipo de mídia não é compatível
media-flash = Este vídeo usa Flash, que não é compatível
media-flash-about = O Flash deixou de ser reproduzido em 2020. Peça uma versão deste arquivo sem ele.
media-file-outside = Esta mídia está armazenada fora do documento
media-file-outside-about = O documento só cita o nome do arquivo, e este aplicativo não abre arquivos citados por um documento.
media-refused = Esta mídia aponta para um lugar que este aplicativo não abre
media-save = Salvar mídia…
media-save-failed = Não foi possível salvar a mídia
media-file-name = mídia
media-ask-title = Abrir mídia remota?
media-ask-body = Este documento tem um link para mídia em { $host }.
media-ask-unencrypted = O link não é criptografado: outras pessoas na rede podem ver ou alterar o que ele abre.
media-open-in-browser = Abrir no navegador
media-play-or-pause = Reproduzir ou pausar
media-seek-back = Voltar 5 segundos
media-seek-forward = Avançar 5 segundos
media-mute-or-unmute = Silenciar ou ativar som
media-play-full-screen = Reproduzir em tela cheia

mobile-media-audio = Audio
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
mobile-scene3d-error = Não foi possível abrir o modelo 3D
mobile-scene3d-reset = Redefinir vista
mobile-scene3d-views = Vistas
mobile-scene3d-default-view = Vista padrão
mobile-scene3d-render-mode = Modo de renderização
mobile-scene3d-lighting = Iluminação
mobile-scene3d-parts = Partes
mobile-scene3d-hide-part = Ocultar { $name }
mobile-scene3d-show-part = Mostrar { $name }
mobile-scene3d-show-all = Mostrar todas
mobile-scene3d-section = Seção transversal
mobile-scene3d-expand = Expandir
mobile-scene3d-restore = Mostrar na página
mobile-scene3d-solid = Sólido
mobile-scene3d-solid-wireframe = Sólido aramado
mobile-scene3d-solid-outline = Sólido com contorno
mobile-scene3d-transparent = Transparente
mobile-scene3d-transparent-wireframe = Aramado transparente
mobile-scene3d-illustration = Ilustração
mobile-scene3d-shaded-illustration = Ilustração sombreada
mobile-scene3d-wireframe = Aramado
mobile-scene3d-shaded-wireframe = Aramado sombreado
mobile-scene3d-hidden-wireframe = Aramado oculto
mobile-scene3d-vertices = Vértices
mobile-scene3d-shaded-vertices = Vértices sombreados
mobile-scene3d-bounding-box = Caixa delimitadora
mobile-scene3d-transparent-bounding-box = Caixa delimitadora transparente
mobile-scene3d-transparent-bounding-box-outline = Contorno da caixa delimitadora transparente
mobile-scene3d-light-artwork = Do arquivo
mobile-scene3d-light-cad = CAD
mobile-scene3d-light-white = Branca
mobile-scene3d-light-day = Dia
mobile-scene3d-light-night = Noite
mobile-scene3d-light-hard = Forte
mobile-scene3d-light-primary = Cores primárias
mobile-scene3d-light-blue = Azul
mobile-scene3d-light-red = Vermelha
mobile-scene3d-light-cube = Cubo
mobile-scene3d-light-headlamp = Lanterna de cabeça
mobile-scene3d-light-none = Nenhuma
mobile-scene3d-section-off = Desativada
mobile-scene3d-axis-x = X
mobile-scene3d-axis-y = Y
mobile-scene3d-axis-z = Z
mobile-scene3d-section-position = Posição
mobile-scene3d-view-n = Vista { $n }
mobile-scene3d-part-n = Parte { $n }
scope-scene3d = Modelo 3D
scene3d-badge = 3D
scene3d-open = Abrir modelo 3D
scene3d-model = Modelo 3D
scene3d-loading = Preparando modelo 3D…
scene3d-error = Não foi possível abrir o modelo 3D
scene3d-reset = Redefinir vista
scene3d-views = Vistas
scene3d-default-view = Vista padrão
scene3d-view-n = Vista { $n }
scene3d-render-mode = Modo de renderização
scene3d-solid = Sólido
scene3d-solid-wireframe = Sólido aramado
scene3d-transparent = Transparente
scene3d-illustration = Ilustração
scene3d-shaded-illustration = Ilustração sombreada
scene3d-wireframe = Aramado
scene3d-hidden-wireframe = Aramado oculto
scene3d-vertices = Vértices
scene3d-bounding-box = Caixa delimitadora
scene3d-lighting = Iluminação
scene3d-light-cad = CAD
scene3d-light-white = Branca
scene3d-light-day = Dia
scene3d-light-night = Noite
scene3d-light-headlamp = Lanterna de cabeça
scene3d-light-artwork = Do arquivo
scene3d-light-primary = Cores primárias
scene3d-light-cube = Cubo
scene3d-light-none = Nenhuma
scene3d-parts = Partes
scene3d-part-n = Parte { $n }
scene3d-hide-part = Ocultar { $name }
scene3d-show-part = Mostrar { $name }
scene3d-isolate-part = Mostrar apenas { $name }
scene3d-show-all = Mostrar todas
scene3d-section = Seção transversal
scene3d-section-off = Desativada
scene3d-axis-x = X
scene3d-axis-y = Y
scene3d-axis-z = Z
scene3d-section-position = Posição
scene3d-percent = { $n }%
scene3d-expand = Expandir
scene3d-restore = Mostrar na página
scene3d-orbit-left = Girar modelo para a esquerda
scene3d-orbit-right = Girar modelo para a direita
scene3d-orbit-up = Girar modelo para cima
scene3d-orbit-down = Girar modelo para baixo
scene3d-zoom-in = Aproximar do modelo
scene3d-zoom-out = Afastar do modelo
settings-3d-open = Abrir modelos 3D automaticamente
settings-3d-open-about = Os modelos que o documento marca para abrir com a página abrem sozinhos, um instante depois que ele é aberto. Se desativado, aguardam um clique.
settings-reopen = Reabrir documentos ao iniciar
settings-reopen-about = Reabre os documentos que ficaram abertos da última vez. Se desativado, só aparecem os arquivos que você abrir; as alterações não salvas continuam sendo oferecidas para restauração.
settings-recent-files = Lembrar arquivos recentes
settings-recent-files-about = Mostra os últimos arquivos fechados quando nenhum documento está aberto e em Abrir recentes. Se desativado, nenhum é guardado e a lista é apagada.

mobile-scripts-setting = Executar scripts de documentos
mobile-scripts-setting-about = Formulários podem conferir o que você digita, calcular totais e fazer perguntas. Os scripts rodam isolados: não acessam seus arquivos, e uma impressão ou um link sempre pede sua confirmação antes.
mobile-sounds-beep = Bipes de scripts
mobile-sounds-beep-about = O som de alerta do sistema quando um script de um documento pede um bipe.
mobile-scripts-off-notice = Este documento tem scripts, e os scripts de documentos estão desativados, então alguns campos podem não responder.
mobile-scripts-stopped-notice = Os scripts deste documento estão parados, então alguns campos podem não responder.
mobile-scripts-failed-notice = Os scripts deste documento pararam: um deles demorou demais ou usou memória demais.
mobile-scripts-turn-on = Ativar
mobile-script-alert-title = Mensagem de “{ $file }”
mobile-script-response-title = “{ $file }” pergunta
mobile-script-from-document = Deste documento — não de { $app }
mobile-script-password-hint = Sua resposta vai para o script deste documento, não para { $app }.
mobile-script-continue = Continuar
mobile-script-dont-continue = Não continuar
mobile-scripts-stop = Parar scripts
mobile-script-answer = Sua resposta
mobile-scripts-paused = Este documento abriu diálogos demais, então seus scripts foram pausados.
mobile-scripts-resume = Retomar
mobile-script-link-title = Abrir { $host }?
mobile-script-link-about = Os scripts deste documento querem abrir { $link }.
# Both apps, under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
mobile-script-link-leak-warning = Este endereço inclui texto do seu formulário ({ $fields }). Abri-lo compartilhará esses dados com { $host }.
mobile-script-open-link = Abrir link
mobile-script-link-refused = Este documento tentou abrir um link que não é um endereço da web ou de e-mail. Ele não foi aberto.
mobile-script-reset-title = Limpar os campos do formulário?
mobile-script-reset-about = Os scripts deste documento pediram para limpar o que foi preenchido. Você pode desfazer isso.
mobile-script-reset = Limpar campos
mobile-script-launch-refused = Este documento tentou abrir outro arquivo ou aplicativo. Ele não foi aberto.
mobile-action-submit-auto-refused = Este documento tentou enviar o formulário para { $host } automaticamente. Nada foi enviado.
mobile-action-submit-http-refused = Este documento tentou enviar o formulário para { $host } sem criptografia. Nada foi enviado.
mobile-action-submit-private-refused = Este documento tentou enviar o formulário para um endereço local ou privado ({ $host }). Nada foi enviado.
mobile-action-submit-scheme-refused = Este documento tentou enviar o formulário para um endereço não compatível. Nada foi enviado.
mobile-submit-title = Enviar formulário para { $host }?
mobile-submit-about = Este documento quer enviar os dados do formulário para { $url }.
mobile-submit-fields-heading = Campos a enviar ({ $format })
mobile-submit-fields-empty = Nenhum campo preenchido.
mobile-submit-whole-heading = O que é enviado
mobile-submit-whole-pdf = O documento inteiro (PDF)
mobile-submit-format-html = Formulário HTML
mobile-submit-format-fdf = FDF
mobile-submit-format-xfdf = XFDF
mobile-submit-send = Enviar formulário
mobile-submit-sending = Enviando formulário para { $host }…
mobile-submit-sent = Formulário enviado para { $host } (HTTP { $status }).
mobile-submit-http-error = Não foi possível enviar o formulário para { $host }. O servidor retornou HTTP { $status }.
mobile-submit-network-error = Não foi possível enviar o formulário para { $host }. Verifique sua conexão e tente novamente.
mobile-submit-private-error = O formulário não foi enviado para { $host }. O endereço aponta para uma rede local ou privada.
mobile-field-invalid = Este campo não aceita o que foi digitado. Altere ou toque em Cancelar para voltar ao que era.

layers = Camadas
layers-help = Mostrar ou ocultar as camadas do documento
layers-reset = Redefinir camadas
layers-reset-help = Restaurar a visibilidade padrão das camadas do documento
layer-show = Mostrar { $name }
layer-hide = Ocultar { $name }
layer-locked = Bloqueada pelo documento
layer-locked-help = { $name } está bloqueada pelo documento e não pode ser alternada
layer-unnamed = Camada { $n }
layer-radio-help = Apenas uma camada deste grupo pode ser mostrada por vez
layer-expand = Expandir { $name }
layer-collapse = Recolher { $name }
layers-empty = Este documento não tem camadas.
mobile-layers = Camadas
mobile-layers-reset = Redefinir camadas
mobile-layer-show = Mostrar { $name }
mobile-layer-hide = Ocultar { $name }
mobile-layer-locked = Bloqueada pelo documento
mobile-layer-unnamed = Camada { $n }
mobile-layer-radio-group = Apenas uma camada deste grupo pode ser mostrada por vez

## Apresentar: em tela cheia, uma página por vez.

present = Apresentar
exit-presentation = Sair da apresentação
previous-slide = Slide anterior
next-slide = Próximo slide
pause-auto-advance = Pausar o avanço automático
resume-auto-advance = Retomar o avanço automático
scope-presentation = Apresentação
fullscreen-notice = Este documento foi feito para abrir como apresentação em tela cheia.
fullscreen-notice-action = Apresentar
gotor-confirm-title = Abrir { $name }?
gotor-confirm-body-parent = { $name } está fora da pasta deste documento.
gotor-confirm-body-absolute = { $name } está em outro local deste computador.
gotor-confirm-body-symlink = { $name } aponta para um arquivo fora da pasta deste documento.
gotor-confirm-open = Abrir arquivo
gotor-sandboxed-title = Localizar { $name }
gotor-sandboxed-body = Este documento aponta para outro PDF que não está aberto. Escolha o arquivo para abri-lo.
gotor-sandboxed-body-hint = Ele se chama { $name }.
gotor-sandboxed-pick = Escolher arquivo…
gotor-not-found = Não foi possível encontrar { $name }.
gotor-blocked = Não foi possível abrir { $name }.
gotor-open-failed = Não foi possível abrir { $name }.
mobile-present = Apresentar
mobile-exit-presentation = Sair da apresentação
mobile-previous-slide = Slide anterior
mobile-next-slide = Próximo slide
mobile-pause-auto-advance = Pausar o avanço automático
mobile-resume-auto-advance = Retomar o avanço automático
mobile-fullscreen-notice = A apresentação está em andamento. Toque em Concluído para sair.
mobile-gotor-sandboxed-title = Localizar { $name }
mobile-gotor-sandboxed-body = Este documento aponta para outro PDF que não está aberto. Escolha o arquivo para abri-lo.
mobile-gotor-sandboxed-pick = Escolher arquivo…
mobile-gotor-blocked = Não foi possível abrir { $name }.

settings-active-content = Conteúdo ativo
settings-media = Áudio e vídeo
settings-media-about = Reproduzir áudio e vídeo incorporados em um PDF.
settings-3d = Modelos 3D
settings-3d-about = Abrir modelos 3D interativos incorporados em um PDF.
mobile-settings-active-content = Conteúdo ativo
mobile-settings-media = Áudio e vídeo
mobile-settings-media-about = Reproduzir áudio e vídeo incorporados em um PDF.
mobile-settings-3d = Modelos 3D
mobile-settings-3d-about = Abrir modelos 3D interativos incorporados em um PDF.

mobile-tabs = Abas
mobile-new-tab = Nova aba
mobile-close-tab = Fechar aba
mobile-close-other-tabs = Fechar outras abas
mobile-mute-tab = Silenciar aba
mobile-unmute-tab = Reativar som da aba
mobile-all-tabs = Todas as abas
mobile-recently-closed = Fechadas recentemente
mobile-reopen-closed-tab = Reabrir aba fechada
mobile-show-next-tab = Mostrar próxima aba
mobile-show-previous-tab = Mostrar aba anterior
mobile-show-tab-n = Mostrar aba { $n }
mobile-show-last-tab = Mostrar última aba
mobile-tab-of = Aba { $current } de { $count }
mobile-tab-playing = Reproduzindo
mobile-tab-muted = Sem som

## Google Drive
drive-open-title = Abrir este PDF do Google Drive?
drive-open-about = Faça login com o Google para abri-lo. O { $app } vê só os arquivos abertos ou criados com ele.
drive-save-title = Salvar “{ $name }” no Google Drive?
drive-save-about = Faça login com o Google para salvá-lo. As alterações ficam aqui até lá.
drive-sign-in = Fazer login com o Google
drive-opening = Abrindo do Google Drive…
drive-saving = Salvando “{ $name }” no Google Drive…
drive-saved = Salvo no Google Drive
drive-read-only = “{ $name }” é somente leitura no Google Drive
drive-read-only-about = Salvar cria uma cópia sua no Google Drive; Baixar guarda uma neste dispositivo.
drive-open-failed = Não foi possível abrir o arquivo do Google Drive
drive-save-failed = Não foi possível salvar “{ $name }” no Google Drive
drive-not-pdf = “{ $name }” não é um PDF.
drive-unreachable = Não foi possível acessar o Google Drive
drive-try-again = Tentar de novo
drive-menu-save = Salvar (Drive)
drive-menu-save-as = Salvar como (Drive)…
drive-menu-download = Baixar…
drive-save-as-title = Salvar como novo arquivo no Google Drive
drive-save-as-about = O novo PDF vai para o seu Google Drive, e esta aba passa a trabalhar nele.
drive-save-as-name = Nome do arquivo
drive-disconnect = Desconectar o Google Drive
drive-disconnected = Google Drive desconectado

web-files-stay-local = Seus arquivos ficam neste dispositivo.
web-open-from-drive = Abrir do Google Drive
web-save-to-drive = Salvar no Google Drive
web-privacy = Privacidade
web-privacy-about = Os PDFs que você abre e sua posição de leitura ficam salvos apenas neste dispositivo, no armazenamento do navegador, para reabertura rápida, até que você os remova ou o navegador os exclua para liberar espaço. Limpe-os em Ajustes. Apenas os arquivos que você escolher compartilhar ou enviar ao Google Drive saem do navegador.
web-markup-and-edit = Marcar e editar
web-save-copy = Salvar uma cópia
web-arrange-pages = Organizar páginas
web-export-reduce = Exportar ou reduzir o tamanho do arquivo
web-no-outline = Este documento não tem tópicos.
web-return-to-pdf = Voltar ao PDF
web-clear-recents = Limpar arquivos recentes
web-move-earlier = Mover para antes
web-move-later = Mover para depois
web-export-plain-text = Texto sem formatação
web-export-markdown = Markdown
web-ocr-about = Baixe os modelos de reconhecimento se necessário e reconheça páginas digitalizadas neste dispositivo.
web-redact-about-properties = O texto correspondente nas propriedades do documento, marcadores e anotações também é removido.
web-previous = Anterior
web-next = Próximo
web-recent-files = Arquivos recentes
web-remove-recent = Remover { $name } dos arquivos recentes
web-release-scope = Novidades de todos os aplicativos. Os recursos variam conforme o dispositivo.

## What's new
whats-new = Novidades
whats-new-in = Novidades na versão { $version }
now-using = Agora você está usando a versão { $version }
see-whats-new = Ver novidades

## P0 engine tools: properties inspector, permissions, flatten, image export, split/merge, trim margins, snapshot

# File menu and Start screen: combine several PDF files into one document.
merge-pdfs = Mesclar PDFs…
# File menu: make a new PDF from image files.
create-pdf-from-images = Criar PDF a partir de imagens…
# Start screen drop zone hint: people can drop PDFs or image files; $keys is the shortcut (⌘O).
start-drop-hint-media = Solte PDFs ou imagens aqui, ou pressione { $keys }
# File -> Export submenu: save pages as PNG, JPEG or WebP images.
export-page-images = Imagens…
# Command palette and dialog title for export-page-images.
export-as-images = Exportar páginas como imagens
# Page thumbnail context menu: export selected pages as images.
page-export-as-images = Exportar como imagens…
# File -> Export submenu: extract embedded images from the PDF.
export-embedded-images = Imagens incorporadas…
# Command palette and dialog title for export-embedded-images.
export-as-embedded-images = Exportar imagens incorporadas
# Edit menu: select every odd-numbered page in the Pages panel.
select-odd-pages = Selecionar páginas ímpares
# Edit menu: select every even-numbered page in the Pages panel.
select-even-pages = Selecionar páginas pares
# Edit menu: reverse the order of selected pages or all pages.
reverse-pages = Inverter páginas
# Page thumbnail context menu: reverse the selected pages.
page-reverse = Inverter
# Edit menu and Pages menu: split the PDF into separate files.
split-pdf = Dividir…
# Command palette: open the Split dialog.
split-pdf-long = Dividir PDF
# Edit menu and Document menu: permanently bake form fields and annotations into page content.
flatten-forms-and-markup = Achatar formulários e marcações…
# Edit menu and page context menu: drag a rectangle to copy or save a PNG of part of a page.
take-snapshot = Fazer captura
# Command palette: open Properties on Info with Remove all metadata checked.
remove-metadata-cmd = Remover todos os metadados…
# Command palette: open Encrypt in Restrictions only mode.
restrict-permissions-cmd = Restringir permissões…
# Crop bar button and Command palette: crop every page in scope to its drawn content.
crop-trim-margins = Aparar margens
# Tooltip for crop-trim-margins.
crop-trim-margins-help = Recorta cada página até o que ela desenha
# Command palette: open Properties on the Security tab.
show-security = Mostrar segurança
# Command palette: open Properties on the Fonts tab.
show-fonts = Mostrar fontes
# Command palette: open Properties on the Attachments tab.
show-attachments = Mostrar anexos
# Command palette: open Properties on the Page boxes tab.
show-page-boxes = Mostrar caixas da página

# Properties inspector tabs.
props-tab-info = Informações
props-tab-security = Segurança
props-tab-fonts = Fontes
props-tab-attachments = Anexos
props-tab-boxes = Caixas da página
# Properties -> Info: checkbox to clear all Info fields and remove the XMP packet.
props-strip-metadata = Remover todos os metadados, inclusive XMP
# Helper text under props-strip-metadata.
props-strip-metadata-note = Limpa os campos acima (digite qualquer um que queira manter) e remove o aplicativo, o produtor, as datas e o pacote XMP.
# Properties -> Info: primary button label when props-strip-metadata is checked.
props-remove-metadata-btn = Remover metadados
# Properties -> Info facts labels.
meta-words = Palavras
meta-characters = Caracteres
meta-counting = Contando…
meta-tagged = Marcado
meta-language = Idioma
meta-pdfa = PDF/A
meta-fast-web-view = Visualização rápida na web
meta-yes = Sim
meta-no = Não
# Hint pill after stripping metadata.
props-metadata-removed = Metadados removidos

# Properties -> Security tab.
sec-not-protected = Não protegido
sec-not-protected-about = Qualquer pessoa pode abrir, imprimir, copiar e alterar.
sec-encryption = Criptografia
sec-password-to-open = Senha para abrir
sec-encrypted-metadata = Metadados criptografados
sec-what-people-can-do = O que as pessoas podem fazer
sec-honour-note = Cada aplicativo decide se respeita essas restrições.
sec-change-protection = Alterar proteção…

# Properties -> Fonts tab.
fonts-summary = { $total ->
    [one] { $total } fonte
   *[other] { $total } fontes
}
fonts-summary-unembedded = { $total ->
    [one] { $total } fonte · { $unembedded } não incorporada
   *[other] { $total } fontes · { $unembedded } não incorporadas
}
fonts-embedded-subset = Subconjunto incorporado
fonts-embedded = Incorporada
fonts-not-embedded = Não incorporada
fonts-pages = Páginas { $pages }
fonts-page = Página { $page }
fonts-empty-title = Nenhuma fonte
fonts-empty-about = As páginas dele não têm texto, ou só têm imagens.

# Properties -> Attachments tab.
attach-empty-title = Nenhum anexo ainda
attach-empty-about = Arquivos anexados aqui ficam dentro do PDF.
attach-add = Adicionar anexo…
attach-save = Salvar anexo…
attach-remove = Remover anexo
attach-on-page = Na página { $page }
attach-added-date = Adicionado em { $date }
attach-removed-hint = Removido “{ $name }”
attach-saved-hint = Salvo “{ $name }”
attach-save-failed = Não foi possível salvar “{ $name }”
attach-add-failed = Não foi possível anexar “{ $name }”

# Properties -> Page boxes tab.
boxes-page = Página
boxes-of = de { $total }
boxes-prev-page = Página anterior
boxes-next-page = Próxima página
boxes-size = Tamanho
boxes-orientation = Orientação
boxes-portrait = Retrato
boxes-landscape = Paisagem
boxes-square = Quadrado
boxes-rotation = Rotação
boxes-media = Caixa de mídia
boxes-crop = Caixa de recorte
boxes-trim = Caixa de corte
boxes-bleed = Caixa de sangria
boxes-art = Caixa de arte
boxes-at = em { $x }, { $y }
boxes-same-as-crop = Igual à caixa de recorte
boxes-same-as-media = Igual à caixa de mídia
boxes-sizes-heading = Tamanhos neste documento
boxes-pages-range = Páginas { $range } · { $desc }
boxes-page-single = Página { $page } · { $desc }

# Encrypt dialog: modes and granular permissions.
enc-protection = Proteção
enc-mode-open = Senha para abrir
enc-mode-restrict = Somente restrições
enc-restrict-about = Qualquer pessoa pode abri-lo. Alterar o que é permitido exige a senha de permissões.
enc-restrict-toggle = Restringir o que as pessoas podem fazer
enc-owner-password = Senha de permissões
enc-owner-verify = Verificar senha de permissões
enc-allow-heading = Permitir que as pessoas
enc-perm-print = Imprimir
enc-perm-print-hq = Imprimir em alta qualidade
enc-perm-copy = Copiar texto e imagens
enc-perm-modify = Alterar conteúdo
enc-perm-annotate = Adicionar comentários
enc-perm-fill = Preencher formulários
enc-perm-assemble = Inserir, girar e apagar páginas
enc-perm-accessibility = Ler com leitores de tela
enc-encrypt-metadata = Criptografar metadados também
enc-restrict-button = Restringir permissões
enc-err-same-password = Use uma senha diferente da senha para abrir.
enc-err-nothing-restricted = Nada está restrito. Desmarque o que as pessoas não podem fazer.

# Flatten forms and markup dialog.
flatten-title = Achatar formulários e marcações em “{ $name }”?
flatten-about = Eles viram parte da página: não dá mais para preencher nem editar. Desfazer funciona até você salvar.
flatten-forms-check = { $count ->
    [one] Achatar campo de formulário ({ $count })
   *[other] Achatar campos de formulário ({ $count })
}
flatten-markup-check = { $count ->
    [one] Achatar comentário e marcação ({ $count })
   *[other] Achatar comentários e marcações ({ $count })
}
flatten-scripts-warn = Este formulário executa scripts (cálculos, verificações). Campos achatados deixam de executá-los.
flatten-signed-warn = As assinaturas digitais dele deixarão de ser válidas.
flatten-btn-both = Achatar formulários e marcações
flatten-btn-forms = Achatar campos de formulário
flatten-btn-markup = Achatar marcações
flatten-choose-one = Escolha o que achatar.
flatten-done-both = { $forms } campos e { $markup } comentários achatados
flatten-done-forms = { $count ->
    [one] { $count } campo de formulário achatado
   *[other] { $count } campos de formulário achatados
}
flatten-done-markup = { $count ->
    [one] { $count } comentário achatado
   *[other] { $count } comentários achatados
}

# Export pages as images & embedded images dialogs.
img-export-format = Formato
img-export-resolution = Resolução
img-export-quality = Qualidade
img-export-webp-note = As imagens WebP são salvas sem perdas.
img-export-summary-each = { $count ->
    [one] { $count } imagem · { $w } × { $h } px
   *[other] { $count } imagens · { $w } × { $h } px cada
}
img-export-summary-first = { $count } imagens · { $w } × { $h } px para a página { $page }
img-export-size-warn = A página { $page } tem { $w } × { $h } px; pode demorar um pouco.
img-export-btn-one = Exportar imagem…
img-export-btn-many = Exportar { $count } imagens…
img-export-folder-title = Escolha uma pasta para as imagens
img-export-progress = Exportando a página { $current } de { $total }…
img-export-replace-title = { $count ->
    [one] Substituir { $count } imagem em “{ $folder }”?
   *[other] Substituir { $count } imagens em “{ $folder }”?
}
img-export-replace-about = Os arquivos existentes com os mesmos nomes serão substituídos.
img-export-replace-btn = Substituir imagens
img-export-done = { $count ->
    [one] { $count } imagem exportada
   *[other] { $count } imagens exportadas
}
img-export-show-folder = Mostrar na pasta
img-export-failed = Não foi possível exportar as imagens
img-export-try-again = Tentar de novo

embed-format-original = Original
embed-skip-small = Ignorar imagens menores que 32 × 32 px
embed-counting = Contando imagens…
embed-summary = { $images ->
    [one] { $images } imagem em { $pages } páginas
   *[other] { $images } imagens em { $pages } páginas
}
embed-summary-one-page = { $images ->
    [one] { $images } imagem em 1 página
   *[other] { $images } imagens em 1 página
}
embed-empty = Nenhuma imagem nestas páginas
embed-all-pages-btn = Exportar de todas as páginas
embed-export-failed = Não foi possível exportar as imagens incorporadas

# Split PDF dialog.
split-title = Dividir “{ $name }”
split-mode = Dividir
split-mode-count = Por número de páginas
split-mode-at = Em páginas
split-mode-bookmarks = Por favoritos
split-pages-per-file = Páginas por arquivo
split-start-at = Iniciar um novo arquivo em
split-start-at-placeholder = 5, 9, 14
split-err-count = Digite um número de 1 a { $max }
split-err-pages = Digite números de página de 2 a { $max }
split-err-bookmarks = Este documento não tem favoritos de nível superior.
split-unsaved-note = Inclui suas alterações não salvas.
split-btn = { $count ->
    [one] Dividir em { $count } arquivo…
   *[other] Dividir em { $count } arquivos…
}
split-folder-title = Escolha uma pasta para os PDFs divididos
split-replace-title = { $count ->
    [one] Substituir { $count } arquivo em “{ $folder }”?
   *[other] Substituir { $count } arquivos em “{ $folder }”?
}
split-replace-btn = Substituir arquivos
split-done = { $count ->
    [one] Dividido em { $count } arquivo
   *[other] Dividido em { $count } arquivos
}
split-failed = Não foi possível dividir o documento

# Merge PDFs dialog & Create PDF from images.
merge-title = Mesclar PDFs
merge-this-document = { $name } (este documento)
merge-pages-count = { $count ->
    [one] { $count } página
   *[other] { $count } páginas
}
merge-remove-file = Remover da lista
merge-add-files = Adicionar arquivos…
merge-total = { $files } arquivos · { $pages } páginas
merge-btn = Mesclar { $count } arquivos
merge-err-need-two = Adicione outro arquivo para mesclar.
merge-failed = Não foi possível mesclar os PDFs
merge-picker-title = Escolha os PDFs para mesclar
images-to-pdf-picker-title = Escolha imagens para um novo PDF
images-to-pdf-done = { $count ->
    [one] PDF criado a partir de { $count } imagem
   *[other] PDF criado a partir de { $count } imagens
}

# Trim margins (auto-crop).
trim-done = { $count ->
    [one] { $count } página aparada
   *[other] { $count } páginas aparadas
}
trim-done-skipped = { $count ->
    [one] { $count } página aparada · { $skipped } sem nada para aparar
   *[other] { $count } páginas aparadas · { $skipped } sem nada para aparar
}
trim-nothing = Nada para aparar nestas páginas

# Snapshot (region screenshot capture).
snapshot-prompt = Arraste para capturar uma área
snapshot-save = Salvar…
snapshot-copy = Copiar
snapshot-close = Fechar
snapshot-copied = Imagem de { $w } × { $h } px copiada
snapshot-saved = Captura salva
snapshot-copy-failed = Não foi possível copiar a imagem
snapshot-save-failed = Não foi possível salvar a captura
snapshot-dpi-72 = 72 dpi
snapshot-dpi-144 = 144 dpi
snapshot-dpi-288 = 288 dpi
flatten-title-forms = Achatar campos de formulário em “{ $name }”?
flatten-title-markup = Achatar marcações em “{ $name }”?
embed-empty-all = Este PDF não tem imagens incorporadas.

## P1 vector/object-level PDF tools: impose, margins, size analyzer, watermarks, header/footer, colour spaces, greyscale, PDF/A, linearization

# File menu: export an archival PDF/A-2b copy.
save-as-pdfa = Salvar como PDF/A…
# Edit menu: arrange multiple pages per sheet or make a saddle-stitch booklet.
arrange-on-sheets = Organizar em folhas…
# Edit menu: inspect and remove watermarks or stamps.
remove-watermarks = Remover marcas d'água…
# Edit menu and Pages menu: add 6-slot running headers and footers.
header-footer = Adicionar cabeçalho e rodapé…
# Edit menu: convert pages to true vector and image greyscale.
convert-to-greyscale = Converter para tons de cinza…
# Command palette: open Arrange on sheets in Booklet mode.
make-booklet-cmd = Criar um livreto…
# Command palette: open Page size in Margins mode.
add-margins-cmd = Adicionar margens…
# Command palette: open Reduce file size showing the breakdown.
show-size-breakdown = Mostrar detalhamento do tamanho do arquivo
# Command palette: open Reduce file size with Fast web view checked.
save-fast-web-view-copy = Salvar cópia de visualização rápida na web…
# Command palette: open Properties -> Pages scrolled to colour spaces.
show-colour-spaces = Mostrar espaços de cor
# Command palette: open Properties -> Pages scrolled to annotation counts.
show-annotation-counts = Mostrar contagem de anotações

# Command palette search keywords (not shown as titles; comma-separated synonyms).
kw-arrange = n-up, 2-up, 4-up, páginas por folha, imposição, livreto, grampo central
kw-margins = expandir página, sangria, caixa da página
kw-greyscale = tons de cinza, escala de cinza, preto e branco, monocromático
kw-fast-web = linearizar, otimizar para web, visualização rápida
kw-pdfa = arquivar, arquivamento, PDF/A-2b, longo prazo
kw-watermarks = apagar marca d'água, carimbo, texto de fundo
kw-header-footer = cabeçalho corrido, rodapé, data, número de página
kw-size = analisar, por que tão grande, espaço usado

# Arrange on sheets (N-up and booklet) dialog.
impose-title = Organizar em folhas
impose-mode = Layout
impose-mode-nup = Páginas por folha
impose-mode-booklet = Livreto
impose-per-sheet = Páginas por folha
impose-binding = Encadernação
impose-binding-left = Borda esquerda
impose-binding-right = Borda direita
impose-sheet = Folha
impose-orientation = Orientação
impose-orient-portrait = Retrato
impose-orient-landscape = Paisagem
impose-booklet-orient-note = Folhas em paisagem, duas páginas lado a lado.
impose-order = Ordem
impose-order-row-ltr = Da esquerda para a direita, depois para baixo
impose-order-col-ltr = De cima para baixo, depois para a direita
impose-order-row-rtl = Da direita para a esquerda, depois para baixo
impose-booklet-padding = { $blanks ->
    [one] { $pages } páginas precisam de { $sheets } folhas. { $blanks } página em branco fica no final.
   *[other] { $pages } páginas precisam de { $sheets } folhas. { $blanks } páginas em branco ficam no final.
}
impose-gutter = Calha
impose-margin = Margem
impose-auto-rotate = Girar páginas para caber
impose-pages = Páginas
impose-scope-all = Todas as páginas
impose-scope-selected = { $count ->
    [one] Página selecionada ({ $count })
   *[other] Páginas selecionadas ({ $count })
}
impose-scope-range = Páginas…
impose-sheet-of = Folha { $current } de { $total }
impose-prev-sheet = Folha anterior
impose-next-sheet = Próxima folha
impose-foot-nup = { $sheets ->
    [one] { $pages } páginas em 1 folha ({ $paper }, { $orient }). Desfazer restaura as páginas.
   *[other] { $pages } páginas em { $sheets } folhas ({ $paper }, { $orient }). Desfazer restaura as páginas.
}
impose-foot-booklet = { $sheets ->
    [one] { $pages } páginas em 1 folha, impressas frente e verso. Vire na borda curta.
   *[other] { $pages } páginas em { $sheets } folhas, impressas frente e verso. Vire na borda curta.
}
impose-btn-nup = Organizar páginas
impose-btn-booklet = Criar livreto
impose-err-number = Digite um número, 0 ou mais.
impose-err-tight = As margens não deixam espaço para as páginas. Diminua as margens.
impose-done-nup = { $pages } páginas organizadas em { $sheets } folhas
impose-done-booklet = Livreto criado em { $sheets } folhas
impose-failed = Não foi possível organizar as páginas

# Page size dialog: Add margins mode.
size-mode-paper = Tamanho do papel
size-mode-margins = Margens
margin-top = Superior
margin-bottom = Inferior
margin-left = Esquerda
margin-right = Direita
margin-link = Igual em todos os lados
margin-content = Conteúdo
margin-keep = Manter no lugar
margin-centre = Centralizar na página
margin-foot-same = { $count ->
    [one] 1 página vai de { $from } a { $to }.
   *[other] { $count } páginas vão de { $from } a { $to }.
}
margin-foot-mixed = Adiciona margens a { $count } páginas.
margin-btn = Adicionar margens
margin-err-number = Digite um número para cada lado, 0 ou mais.
margin-err-too-large = As páginas não podem ser maiores que 5.080 × 5.080 mm.
margin-err-zero = Digite uma margem para pelo menos um lado.
margin-done = { $count ->
    [one] Margens adicionadas a { $count } página
   *[other] Margens adicionadas a { $count } páginas
}

# Reduce file size: Size breakdown & Fast web view.
size-heading = O que há neste arquivo
size-readout = { $category }: { $size }, { $share }% do arquivo
size-bar-now = Agora
size-bar-copy = Cópia
size-col-category = Categoria
size-col-size = Tamanho
size-col-share = Parcela
size-col-copy = Cópia
size-cat-images = Imagens
size-cat-fonts = Fontes
size-cat-content = Fluxos de conteúdo
size-cat-metadata = Metadados e XMP
size-cat-attachments = Anexos
size-cat-annots = Anotações e formulários
size-cat-structure = Estrutura
size-none = Nenhum
size-bytes-tip = { $bytes } bytes
size-superseded = Inclui { $size } de { $updates } salvamentos anteriores, que todos os níveis removem.
size-reading = Lendo o arquivo…
size-failed = Não foi possível ler o conteúdo deste arquivo.
reduce-linearize = Visualização rápida na web
reduce-linearize-help = A primeira página aparece antes de o restante do arquivo chegar.

# Remove watermarks dialog.
wm-title = Remover marcas d'água
wm-select-all = Selecionar tudo
wm-selected-count = { $selected } de { $total }
wm-kind-annotation = Anotação de marca d'água
wm-kind-marked = Marca d'água marcada
wm-kind-layer = Camada de marca d'água
wm-kind-stamp = Anotação de carimbo
wm-kind-artwork = Arte repetida
wm-places = { $count ->
    [one] { $count } local
   *[other] { $count } locais
}
wm-scanning = Procurando marcas d'água · página { $current } de { $total }
wm-empty-title = Nenhuma marca d'água encontrada
wm-empty-about = Procurou em todas as { $pages } páginas por anotações de marca d'água e de carimbo, marcas d'água marcadas, camadas de marca d'água e artes repetidas tênues.
wm-empty-add = Adicionar marca d'água…
wm-scan-failed = Não foi possível procurar marcas d'água
wm-foot = { $count ->
    [one] Remove { $count } marca d'água de { $pages } páginas. Desfazer restaura a marca d'água.
   *[other] Remove { $count } marcas d'água de { $pages } páginas. Desfazer restaura as marcas d'água.
}
wm-foot-none = Marque as marcas d'água a remover.
wm-btn = { $count ->
    [one] Remover { $count } marca d'água
   *[other] Remover { $count } marcas d'água
}
wm-done = { $count ->
    [one] { $count } marca d'água removida
   *[other] { $count } marcas d'água removidas
}
wm-failed = Não foi possível remover as marcas d'água

# Add header and footer (6-slot mode in Stamps dialog).
hf-title = Adicionar cabeçalho e rodapé
hf-about = Palavras no topo e na base de cada página.
hf-position = Posição
hf-words-at = Palavras em { $slot }
hf-chip-date = Data
hf-chip-page = Página
hf-chip-pages = Páginas
hf-chip-title = Título
hf-chip-filename = Nome do arquivo
hf-chip-tip = Insere { $token }: { $example }
hf-font = Fonte
hf-font-sans = Sem serifa
hf-font-serif = Com serifa
hf-font-mono = Monoespaçada
hf-font-other = Outra fonte…
hf-size = Tamanho
hf-date-style = Estilo da data
hf-from-edge = Distância da borda
hf-skip-first = Omitir a primeira página
hf-err-unknown-macro = “{ $token }” não pode ser preenchido. Use um dos botões abaixo.
hf-err-empty = Digite palavras em pelo menos um local.
hf-foot = { $count ->
    [one] Em { $count } página.
   *[other] Em { $count } páginas.
}
hf-btn = Adicionar cabeçalho e rodapé
hf-done = { $count ->
    [one] Cabeçalho e rodapé adicionados a { $count } página
   *[other] Cabeçalho e rodapé adicionados a { $count } páginas
}

# Properties -> Pages tab: Colour spaces & Annotation counts.
props-tab-pages = Páginas
props-colour-label = Cor
props-annots-label = Anotações
props-colour-heading = Cor neste documento
props-colour-convert = Converter para tons de cinza…
props-colour-col-space = Espaço de cor
props-colour-col-pages = Páginas
props-colour-col-used = Usado para
props-colour-output-intent = Intenção de saída
props-colour-none = Nenhum
props-colour-images = { $count ->
    [one] Imagens ({ $count })
   *[other] Imagens ({ $count })
}
props-colour-text-drawings = texto, desenhos
props-annots-heading = Anotações neste documento
props-annots-col-type = Tipo
props-annots-col-count = Contagem
props-annots-empty = Nenhuma anotação

# Save as PDF/A dialog.
pdfa-title = Salvar como PDF/A
pdfa-about = Uma cópia para arquivamento de “{ $name }”.
pdfa-standard = Padrão
pdfa-standard-value = PDF/A-2b
pdfa-fonts-ok = { $count ->
    [one] { $count } fonte incorporada
   *[other] Todas as { $count } fontes incorporadas
}
pdfa-fonts-none = Nenhuma fonte para incorporar
pdfa-fonts-missing = { $count ->
    [one] “{ $font }” não está incorporada nem instalada neste computador. Instale-a e verifique novamente.
   *[other] { $count } fontes ({ $font }) não estão incorporadas nem instaladas neste computador. Instale-as e verifique novamente.
}
pdfa-check-again = Verificar novamente
pdfa-colour = Adiciona uma intenção de saída sRGB
pdfa-colour-kept = Mantém a intenção de saída existente
pdfa-transparency = A transparência é mantida (permitida no PDF/A-2)
pdfa-scripts-remove = { $count ->
    [one] 1 script será removido
   *[other] { $count } scripts serão removidos
}
pdfa-scripts-none = Nenhum script
pdfa-attachments-remove = { $count ->
    [one] 1 anexo não compatível com PDF/A será removido
   *[other] { $count } anexos não compatíveis com PDF/A serão removidos
}
pdfa-attachments-none = Nenhum anexo para remover
pdfa-password = A cópia não tem senha
pdfa-metadata = XMP será gravado
pdfa-signed-warn = As assinaturas digitais não permanecerão válidas na cópia para arquivamento.
pdfa-btn = Salvar cópia em PDF/A…
pdfa-saved = Salvo “{ $name }”
pdfa-failed = Não foi possível salvar a cópia em PDF/A

# Convert to greyscale dialog.
grey-title = Converter para tons de cinza
grey-include-markup = Marcações e campos de formulário também
grey-summary = { $pages ->
    [one] Altera { $images } imagens e { $spaces } espaços de cor em 1 página. O texto continua selecionável.
   *[other] Altera { $images } imagens e { $spaces } espaços de cor em { $pages } páginas. O texto continua selecionável.
}
grey-btn = Converter para tons de cinza
grey-done = { $count ->
    [one] { $count } página convertida para tons de cinza
   *[other] { $count } páginas convertidas para tons de cinza
}
grey-failed = Não foi possível converter para tons de cinza
# Convert to greyscale: shown when selected pages already contain no colour.
grey-already = Estas páginas já estão em tons de cinza.
## Standards and accessibility inspector & guided repair (#417)

# File menu: open the standards and accessibility inspector dialog.
check-accessibility = Verificar padrões e acessibilidade…
# Command palette: open the standards dialog directly on the Repair pane.
repair-accessibility = Corrigir acessibilidade…
# Command palette keywords for check-accessibility.
check-accessibility-words = acessibilidade, a11y, pdf/ua, pdf/a, wcag, marcado, marcada, marcações, etiquetas, tags, estrutura, padrões, normas, conformidade, verapdf, leitor de tela, inspetor, inspeção
# Command palette keywords for repair-accessibility.
repair-accessibility-words = alt text, texto alternativo, descrição alternativa, corrigir marcações, corrigir tags, marcar pdf, etiquetar pdf, idioma, título, decorativo, decorativa, artefato, wcag, pdf/ua, pdf/a, a11y, verapdf, acessibilidade, estrutura, metadados
# Dialog title for check-accessibility.
a11y-title = Verificar padrões e acessibilidade
# Segmented pane labels inside the dialog.
a11y-pane-findings = Resultados
a11y-pane-repair = Correções
# Section headers inside Findings.
a11y-sec-claims = Declarações
a11y-sec-doc = Documento e metadados
a11y-sec-fonts = Fontes e texto
a11y-sec-structure = Estrutura
a11y-sec-person = Precisa de uma pessoa
# Section summary: how many checks failed in this section.
a11y-sec-fails = { $fail } de { $total } falham
a11y-sec-all-pass = Todas as { $total } passam
# Head strip states.
a11y-checking-pages = Verificando { $pages } páginas…
a11y-head-fails = { $fail ->
    [one] 1 verificação falha · { $review } para uma pessoa revisar
   *[other] { $fail } verificações falham · { $review } para uma pessoa revisar
}
a11y-head-claim-fails = { $fail ->
    [one] Declara { $claim }, mas 1 verificação falha
   *[other] Declara { $claim }, mas { $fail } verificações falham
}
a11y-head-all-pass = Passa em todas as { $pass } verificações · { $review } para uma pessoa revisar
a11y-head-repaired = Corrigidas { $fixed } de { $before } verificações com falha. Ainda há { $remaining } com falha.
a11y-head-repaired-all = Corrigidas todas as { $fixed } verificações com falha.
a11y-head-undone = Correção desfeita.
# Claims section text.
a11y-claims-note = O que o arquivo afirma cumprir. Uma declaração não é prova: as verificações abaixo testam o que é possível testar aqui.
a11y-not-claimed = Não declarado
a11y-claimed = { $standard } declarado
a11y-checking = Verificando…
a11y-fixed-now = Corrigido agora
a11y-needs-person = Revisar
a11y-go-to-page = Ir para a página { $page }
a11y-show-all = Mostrar tudo ({ $count })
a11y-back-to-check = Voltar para a verificação
a11y-jump-pill = Página { $page }, { $item }
# Repair pane head strip & automatic fixes.
a11y-repair-head = { $auto ->
    [one] Corrige 1 verificação com falha. { $guided } precisam da sua ajuda.
   *[other] Corrige { $auto } verificações com falha. { $guided } precisam da sua ajuda.
}
a11y-repair-signed-warn = Corrigir altera o documento assinado: as assinaturas vão indicar que ele foi modificado.
a11y-auto = Corrigir estrutura e metadados
a11y-auto-note = Não altera a aparência das páginas e nunca escreve texto alternativo.
a11y-what-changes = O que muda ({ $count })
a11y-chg-mark-tagged = Definir o documento como marcado
a11y-chg-display-title = Mostrar o título em vez do nome do arquivo
a11y-chg-tabs = { $count ->
    [one] Definir a ordem de tabulação para seguir a estrutura em 1 página
   *[other] Definir a ordem de tabulação para seguir a estrutura em { $count } páginas
}
a11y-chg-xmp = Copiar o título e o idioma para os metadados XMP
a11y-chg-build-tree = Criar a árvore de estrutura a partir do layout das páginas
a11y-chg-repair-tree = Corrigir a árvore de pais da estrutura
a11y-chg-tag-text = { $count ->
    [one] Marcar 1 trecho de texto não marcado na ordem de leitura
   *[other] Marcar { $count } trechos de texto não marcados na ordem de leitura
}
a11y-chg-artifacts = { $count ->
    [one] Marcar 1 elemento gráfico não marcado como decoração
   *[other] Marcar { $count } elementos gráficos não marcados como decoração
}
a11y-chg-link-annots = Vincular { $links } links e { $forms } campos de formulário à estrutura
a11y-chg-headings = { $count ->
    [one] Renumerar 1 nível de título pulado
   *[other] Renumerar { $count } níveis de título pulados
}
# Guided fixes: title, language, figures.
a11y-guided-title = Título do documento
a11y-use-heading = Usar “{ $text }”
a11y-title-empty-err = Digite um título ou deixe o campo em branco.
a11y-guided-lang = Idioma do documento
a11y-lang-placeholder = p. ex. en-US
a11y-lang-invalid = “{ $tag }” não é uma etiqueta de idioma. As etiquetas usam hífens, como en-US.
a11y-lang-unknown = Etiqueta de idioma incomum. Será gravada como digitada.
a11y-figures-heading = Figuras sem texto alternativo ({ $count })
a11y-figure-label = Página { $page } · figura { $index }
a11y-figure-placeholder = Descreva o que esta figura mostra
a11y-decorative = Decorativa
a11y-decorative-note = Os leitores de tela vão ignorá-la.
a11y-alt-weak = Diga o que a figura mostra, não que é uma imagem.
# Repair pane actions & empty/error states.
a11y-apply = { $count ->
    [one] Aplicar 1 correção
   *[other] Aplicar { $count } correções
}
a11y-apply-step = Marque uma correção ou descreva uma figura para aplicar.
a11y-repaired = { $count ->
    [one] Acessibilidade corrigida: 1 verificação corrigida
   *[other] Acessibilidade corrigida: { $count } verificações corrigidas
}
a11y-repair-failed = Não foi possível corrigir a acessibilidade
a11y-nothing-title = Nada para corrigir
a11y-nothing-about = Todas as verificações que podem ser corrigidas aqui passam.
a11y-show-findings = Mostrar resultados
a11y-perms-blocked = As permissões deste arquivo não permitem alterações.
a11y-check-failed-title = Não foi possível verificar este arquivo
a11y-check-failed-about = Não foi possível ler a estrutura dele.
a11y-check-again = Verificar novamente
# Properties -> Info: Standards summary row.
props-standards = Padrões
props-standards-check = Verificar…
props-standards-summary-fails = { $fail ->
    [one] { $claim } · { $tagged } · 1 verificação falha
   *[other] { $claim } · { $tagged } · { $fail } verificações falham
}
props-standards-summary-pass = { $claim } · { $tagged } · passa em { $pass } verificações
props-standards-none-claimed = Nenhum declarado
props-standards-tagged = marcado
props-standards-not-tagged = não marcado
a11y-title-placeholder = Adicionar um título ao documento

switch-vertical-tabs = Alternar para abas verticais
switch-horizontal-tabs = Alternar para abas horizontais
collapse-tab-rail = Recolher barra de abas vertical
expand-tab-rail = Expandir barra de abas vertical
tabs-on-top = Abas no topo
tabs-on-side = Abas na lateral
tab-position = Posição das abas
new-tab-group = Novo grupo de abas
add-new-tab-group = Adicionar a novo grupo
add-to-group = Adicionar ao grupo
remove-from-group = Remover do grupo
collapse-tab-group = Recolher grupo
expand-tab-group = Expandir grupo
rename-tab-group = Renomear grupo…
change-group-color = Alterar cor
ungroup-tabs = Desagrupar
close-tab-group = Fechar grupo
open-in-group = Abrir no grupo
# Desktop: the + on a tab group's chip, a new tab (the start screen) in that group.
new-tab-in-group = Nova aba no grupo
tab-group-name = Nome do grupo
resize-tab-rail = Redimensionar barra de abas vertical
group-teal = Verde-azulado
group-blue = Azul
group-purple = Roxo
group-pink = Rosa
group-red = Vermelho
group-orange = Laranja
group-yellow = Amarelo
group-green = Verde
plugins-title = Plugins
plugins-about = Os plugins são executados localmente. Ativar um plugin concede as permissões listadas abaixo.
plugins-import = Importar plugin…
plugins-invalid = Não foi possível importar este plugin. Verifique o formato, o tamanho e o identificador.
plugins-fault = Este plugin parou. Revise as permissões antes de tentar novamente.
plugins-disabled = Desativado
plugins-enabled = Ativado
plugins-running = Em execução
plugins-reload = Recarregar plugin
plugins-remove = Remover plugin
plugins-run = Executar comando
plugins-read = Ler detalhes do documento e seleção
plugins-edit = Propor edições para você confirmar
plugins-ui = Mostrar controles
plugins-shader = Renderizar uma superfície de tinta
plugins-gpu = Usar gráficos fora da tela
plugins-storage = Manter configurações locais
plugins-preview = Desenhar uma prévia
plugins-busy = A prévia ainda está sendo renderizada. Tente novamente em instantes.
plugins-style = Estilo de assinatura
plugins-standard = Padrão
plugins-output = Gerar texto para você copiar ou salvar
plugins-save-text = Salvar texto…
plugins-save-failed = Não foi possível salvar este texto. Escolha outro arquivo e tente novamente.
plugins-import-hint = Escolha um único pacote TOML ou selecione plugin.toml, main.js e um shade.wgsl opcional juntos.
plugins-result = Resultado do plugin
plugins-truncated = Apenas a primeira parte da seleção é incluída.
plugins-apply = Aplicar alterações
plugins-ocr = Reconhecer texto
plugins-image = Salvar imagem…
plugins-go = Ir para a página
plugins-cancel = Cancelar
plugins-stale = A página foi alterada. Execute o plugin novamente.
plugins-failed = Não foi possível aplicar as alterações. Verifique a página e tente novamente.
plugins-replay = Executar novamente
plugins-hand = Escrita à mão
plugins-material = Tinta
plugins-color = Cor
plugins-annotations-read = Ler anotações
plugins-outline-read = Ler o sumário
plugins-page-text = Ler o texto da página
plugins-links-resolve = Resolver links
plugins-page-preview = Ler uma prévia da página
plugins-export-text = Gerar texto para você copiar ou salvar
plugins-export-image = Exportar uma imagem
plugins-metadata-propose = Propor alterações nos metadados para você confirmar
plugins-ocr-request = Solicitar reconhecimento de texto
plugins-page-shader = Sombrear uma página
plugins-pdf-query = Consultar detalhes de páginas do PDF
plugins-page-overlay = Desenhar sobreposições na página
plugins-vector-recipe = Propor gráficos vetoriais para você confirmar
plugins-table-compute = Calcular tabelas a partir do conteúdo da página
plugins-image-failed = Não foi possível salvar a imagem. Escolha outro arquivo e tente novamente.
plugins-ocr-failed = Não foi possível reconhecer o texto desta página. Tente novamente.
sign-material = Tipo de tinta
sign-plain = Simples
sign-blood = Sangue líquido
sign-watercolor = Aquarela
sign-fountain = Caneta-tinteiro
sign-ballpoint = Esferográfica
sign-handwriting = Escrita
sign-slash = Traço
sign-cursive = Executivo
sign-print = Itálico
sign-loose = Solto
sign-vintage = Vintage
sign-replay = Repetir
sign-ink-error = Não foi possível gerar o efeito de tinta. Escolha “Padrão”.

cert-command = Assinar com um certificado…
cert-title = Assinar com um certificado
cert-about = Assine uma cópia de “{ $name }”. O original permanece inalterado.
cert-source = Origem do certificado
cert-file = Arquivo PKCS#12
cert-card = Cartão ou token
cert-private = Desbloquear certificados privados
cert-token-hint = Escolha um token para desbloquear seus certificados. Talvez seja necessário digitar o PIN novamente ao assinar.
cert-pin-needed = Digite o PIN do token.
cert-bad-url = Digite uma URL HTTP ou HTTPS sem nome de usuário ou senha.
cert-open-failed = Não foi possível abrir o certificado de assinatura. Verifique o arquivo e a senha.
cert-module = Escolha uma biblioteca PKCS#11 confiável do fornecedor do cartão ou token. Ela será executada neste computador.
cert-pick = Certificado
cert-issuer = Emitido por { $issuer } · Expira em { $date }
cert-pin = PIN do token
cert-field = Campo de assinatura
cert-new = Criar um campo
cert-root = Escolher uma raiz confiável para o carimbo do tempo…
cert-save = Assinar e salvar…
cert-filename = { $name } assinado.pdf
cert-failure = Não foi possível assinar a cópia. { $error }
cert-reason = Motivo (opcional)
cert-location = Local (opcional)
cert-details = Mostrar os dados do signatário na página
cert-artwork = Imagem da assinatura
cert-no-art = Nenhuma
cert-add-time = Adicionar carimbo do tempo confiável
cert-server = Servidor de carimbo do tempo
cert-custom = Servidor personalizado…
cert-url = URL do servidor de carimbo do tempo
cert-no-eligible = Nenhum certificado de assinatura adequado foi encontrado. Escolha um certificado válido que permita assinar documentos.
cert-store-empty = Nenhum certificado de assinatura encontrado
cert-keychain-hint = Crie ou importe um certificado de assinatura no Acesso às Chaves e verifique novamente.
cert-windows-hint = Importe um certificado de assinatura com a chave privada para o repositório Pessoal e verifique novamente.
cert-open-keychain = Abrir Acesso às Chaves
cert-open-windows = Abrir Gerenciador de Certificados
cert-check-again = Verificar novamente
cert-store-failed = Não foi possível abrir o gerenciador de certificados. Tente abri-lo manualmente.
cert-changed = O documento foi alterado. Reabra a caixa de diálogo de assinatura para revisá-lo.
cert-encrypted = Não é possível assinar um PDF protegido por senha. Remova a senha e depois assine uma cópia.
cert-about-field = Assine o campo “{ $field }” em uma cópia de “{ $name }”.
cert-time-privacy = O servidor recebe um hash da assinatura e, para o carimbo de arquivamento, um hash do documento. O PDF fica neste dispositivo.

signatures-title = Assinaturas
signature-details = Detalhes da assinatura
signature-view-cert = Ver certificado
signature-view-version = Ver versão assinada
signature-version = Versão assinada
signature-checking = Verificando assinaturas…
signature-empty = Este documento não contém assinaturas.
signature-read-failed = Não foi possível verificar as assinaturas. Reabra o PDF salvo e tente novamente.
signature-changed = O documento tem alterações não salvas. Reabra uma cópia salva para verificar as assinaturas.
signature-preview-failed = Não foi possível exibir a versão assinada.
signature-intact = O conteúdo assinado está intacto
signature-tampered = O conteúdo assinado foi alterado
signature-invalid = Falha na verificação da assinatura
signature-unsupported = Assinatura não compatível
signature-later = Há revisões posteriores
signature-latest = Não há revisões posteriores
signature-coverage-unknown = Não se sabe quais revisões a assinatura abrange
signature-signer = Signatário
signature-pdf-time = Horário indicado no PDF
signature-cms-time = Horário declarado pelo signatário
signature-time = Horário da assinatura
signature-timestamp = Carimbo do tempo
signature-provider = Provedor do carimbo do tempo
signature-verified-time = Horário verificado
signature-absent = Sem carimbo do tempo
signature-verified = Verificado
signature-failed = Falha na verificação
signature-unknown = Desconhecido
signature-unchecked = Verificação não realizada
signature-not-supported = Não compatível
signature-valid-at-timestamp = Válido no horário do carimbo do tempo
signature-valid-at-signing = Válido no horário declarado
signature-valid-now = Válido agora
signature-permitted = Permite assinar documentos
signature-trust = Confiança no signatário
signature-trusted = Confiável
signature-untrusted = Não confiável
signature-root = Escolher certificado raiz confiável…
signature-root-hint = Escolha um certificado raiz confiável no formato PEM apenas para esta verificação. As configurações de confiança do sistema não serão alteradas.
signature-root-failed = Não foi possível ler o certificado raiz. Escolha um certificado no formato PEM.
signature-revocation = Revogação
signature-issuer = Emissor
signature-serial = Número de série
signature-start = Válido a partir de
signature-end = Expira em
signature-fingerprint = Impressão digital SHA-256
signature-embedded = Certificados incorporados
signature-yes = Sim
signature-no = Não
signature-reason = Motivo
signature-location = Local
signature-contact = Contato

sig-panel-view = Ver assinaturas
sig-panel-compare = Comparar versões
sig-panel-current = Versão atual
sig-panel-missing = Esta página não existe nesta versão
sig-panel-bytes = Intervalos de bytes
sig-panel-changes = Alterações permitidas
sig-panel-none = Nenhuma
sig-panel-forms = Preencher formulários e assinar
sig-panel-notes = Preencher formulários, assinar e anotar
sig-panel-system = Verificado com uma raiz do sistema.
sig-panel-explicit = Verificado com a raiz selecionada.
sig-panel-usage = O certificado não permite assinar documentos.
sig-panel-expired = Um certificado da cadeia expirou.
sig-panel-future = Um certificado da cadeia ainda não é válido.
sig-panel-self = O certificado é autoassinado.
sig-panel-roots = Não há raízes do sistema disponíveis.
sig-panel-invalid = Não foi possível verificar a cadeia de certificados.
sig-panel-root = O certificado raiz não é confiável.
sig-panel-intermediate = Falta um certificado intermediário.
sig-panel-issuer = O emissor é desconhecido.

web-sign-verify = Verificar assinaturas
web-sign-save = Assinar e baixar…
web-sign-key = Escolher chave privada…
web-sign-pem = Se o arquivo PEM não contiver a chave privada, escolha um arquivo de chave separado.
web-sign-invisible = Assinar sem marca visível
web-sign-local = A assinatura é feita neste navegador. O PDF e a chave privada permanecem neste dispositivo.

cert-sign-new-local = Local
cert-sign-new-signer = Signatário local
cert-sign-new-local-hint = Crie um certificado de teste autoassinado só para esta cópia. Outras pessoas não confiarão nele automaticamente.
cert-sign-new-local-cert = Certificado local autoassinado
cert-sign-new-generate = Criar certificado
cert-sign-new-formats = Escolha um arquivo PKCS#12, PEM ou DER. Para PEM ou DER, você pode escolher uma chave privada separada.
cert-sign-new-key = Escolher uma chave privada separada…
cert-sign-new-kind = Tipo de assinatura
cert-sign-new-approve = Aprovar o documento
cert-sign-new-lock = Certificar: nenhuma alteração (P1)
cert-sign-new-forms = Certificar: permitir formulários e assinaturas (P2)
cert-sign-new-notes = Certificar: formulários, assinaturas e comentários (P3)
cert-sign-new-crls = Adicionar listas de revogação…
cert-sign-new-lt = Para validação de longo prazo, adicione listas DER atuais das cadeias do signatário e da autoridade de carimbo do tempo.
cert-sign-new-archive = Adicionar carimbo do tempo de arquivamento
cert-sign-new-name-limit = Digite um nome com até 45 caracteres.
cert-sign-new-crl-limit = Escolha até 64 listas de revogação com um total de no máximo 32 MiB.

sig-panel-trailing = Há dados não verificados após a versão assinada
sig-panel-forbidden = As alterações posteriores não são permitidas
sig-panel-permitted = As alterações posteriores são permitidas
sig-panel-unclear = Não foi possível confirmar se as alterações posteriores são permitidas
sig-panel-good = Não revogado
sig-panel-revoked = Revogado
sig-panel-ltv = Validação de longo prazo
sig-panel-root-hint = Escolha uma raiz PEM ou DER confiável só para esta verificação. As configurações do sistema não mudarão.

web-sign-format = Arquivo PEM ou DER

sig-diff-revisions = Revisões posteriores
sig-diff-fields = Campos alterados
sig-diff-locked = Campos bloqueados alterados
sig-diff-content = Conteúdo da página
sig-diff-evidence = Dados de validação
sig-diff-other = Outras alterações

synctex-section = SyncTeX
synctex-enabled = Integração com SyncTeX
synctex-enabled-about = Permite que editores LaTeX saltem para linhas neste PDF e voltem ao código-fonte.
synctex-editor = Editor TeX
synctex-editor-about = Abre a linha de código-fonte por trás de um ponto da página.
synctex-editor-args = Argumentos do editor
synctex-editor-args-about = %file, %line e %column representam o código-fonte; %file precisa ser um argumento próprio.
synctex-jump-to-source = Ir para o código-fonte TeX
synctex-no-editor = Não foi possível abrir o código-fonte: nenhum editor de TeX foi escolhido.
synctex-editor-failed = Não foi possível abrir o código-fonte no seu editor de TeX.
synctex-no-match = Nenhum código-fonte TeX corresponde a esse ponto da página.
synctex-editor-choose = Escolher…
synctex-editor-other = Outro…
synctex-editor-program = Programa do editor
synctex-editor-program-about = O nome dele ou o caminho até ele.
synctex-choose-editor = Escolher editor
synctex-confirm-title = Abrir { $name } no seu editor de TeX?
synctex-confirm-body = { $name } está fora da pasta deste documento.
synctex-confirm-open = Abrir no editor
