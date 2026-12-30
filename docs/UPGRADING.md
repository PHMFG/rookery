# From 0.4 to 0.5.0

## What an app has to change

| Before | Now | What to do |
| :- | :- | :- |
| `items.0`, in `DraggedItems` | `items.selection()` | The positions from the start of the drag could belong to other items if the list changed. `selection` gives the right ones, or none |
| `rookery_macos::Failure` | Two new variants: `NotDrawable` and `NotPlayable` | A `match` that lists every variant, with no `_`, has to include them. Only the 3D model and the video return them |
| `Breakpoint::from_width(width)` | `Breakpoint::of(window)` | It looks at the width of the window by itself |
| `tokens::Borders` | A new field: `panel` | Only code that builds a `Borders` by itself has to include it. `None` is a panel without an outline, as before |

## What works in another way

- **Return and Space in the `Mosaic` act only on a selected item**, and once each time the key is pressed. Before, with nothing selected, they opened the first photo on the screen. The focus ring and the screen reader now say the same: with nothing selected, the focus is on the whole mosaic. Taking an item out of the selection with Command-click moves the focus to the closest one that is still selected.
- **`NavItem::on_receive` isn't called when there is nothing to receive**, such as when the list changed during the drag and nothing was selected again.
- **A file dropped right after a key arrives.** An app with a `Stage` that sent the mouse movement again by itself can take that out.
- **`Mosaic::set_view` keeps a selected item on the screen.** Before, the item could leave it, because each view fits a different number of items. An app that called `reveal` after `set_view` for this doesn't need it anymore. If it still does, the way back to the previous view stays exact.
- **`Mosaic::scroll_to` counts right after the view, the list, or the columns change, and before the first draw.** Before, it was ignored, or went to the start. An app that waited for the draw to call it doesn't have to wait anymore.
- **`Mosaic::scroll_offset` and `max_scroll` already answer for the new view** right after the change, before the next draw. Each call in that moment computes the layout, which takes about 1 ms with 100,000 items.
- **`WindowFrame` moves the focus.** When the sidebar or the inspector opens over the panel, focus goes inside it, and when it closes, focus returns to where it was. An app that handled `actions::Close` at the root only to close the sidebar can take that out.
- **`MosaicEvent::MenuRequested` also comes from the keyboard,** with Shift-F10 or Control-Return. An app that opens the menu at the point of the event has nothing to change.
- **`restore`, `repair`, `rebuild_thumbnails`, and `rebuild_text_index` refuse a library made or updated by a newer version of Rookery.** They return `AppTooOld`, the same answer as opening a library that needs a newer app, and change nothing. The `rookery restore`, `rookery repair`, and `rookery rebuild` commands end with code 5. Before, `restore` put the backup over it, and `repair` did the same when the database was damaged. The other two rebuilt it in the old way, if the older version could open it. A program made with 0.4 or earlier still does that, so update every app and the `rookery` program.
- **`SuggestField` doesn't send `Confirmed` when Return comes right after choosing an option.** Before, the name of the option came as if it were new text, and an app that creates something in `Confirmed` made a duplicate. `Chosen` already said which option it was. The `Dialog` around the field still confirms.
- **The keyboard doesn't leave an open `Dialog`.** When the element with the focus went away, such as a button of its content, the keys reached the window behind it. Now the focus goes to the dialog.
- **"Increase contrast" of macOS changes the interface.** Weak text and thin borders become easier to see, and the panels get an outline. An app that compares images of its screens can call `set_contrast` with `Contrast::Standard`, so that they don't depend on the Mac.
- **⌘+, ⌘−, and ⌘0 change the size of the text** everywhere but on an open image, where they still change the zoom. An app that used them for something else, with a key bound to its own action, keeps its action, but should choose another key.
- **A measure written with `px` doesn't follow the size of the text.** The components do. Change the measures of the app's own screens to `scaled`: at 100%, nothing changes.
- **A 3D model has holes only where it asks for them.** Before, any part with a texture less than half opaque got holes in its preview. A thumbnail that a library already keeps doesn't change by itself.

## What is new

**In the interface**, explained in the `ui.md` guide:

- `Mosaic::with_live_cards` puts content that moves in the place of the photo under the pointer, such as a video. `LiveCard` says when it is ready.
- `TileSource::icon` gives an icon to an item without an image, in the mosaic and in the row of thumbnails.
- `ThumbnailRow` shows the neighbors of the open photo.
- `NumberedMark` is the mark of a note on an image.
- `Modal` is a dialog with the size and the content you choose.
- `read_clipboard` brings an image copied together with text. The `example.md` guide shows how to paste it into a library.
- `set_contrast` fixes the contrast, and `Theme::with_more_contrast`, in the tokens, gives the colors.
- The text size goes from 100% to 200%, with the whole interface. `set_text_size` changes it, `on_text_size` tells the app, which keeps the choice, and `scaled` makes the measures of the app follow.
- The `OpenItemMenu` action opens the menu of the selected item from the keyboard.

**In the library**, explained in the `store.md` guide:

- `Library::add_bytes` and `Library::prepare_bytes` add an item from what is in memory, without a temporary file.
- `Names::bytes` gives the file size of each item of a list, in the same reading as the names.
- `Library::rename_document` and `Reader::documents_of` keep up with the documents of an app that use items.

**For ordinary files**, explained in the `files.md` guide, the new `files` module comes turned on:

- `files::write` replaces a file only if it still has the content the app read, and answers `Error::Changed` if another program saved it in the meantime. `files::read` gives the content with its `Revision`.
- `FolderWatcher` says what changed in a folder and in the ones inside it, no matter which program made the change.
- `History` keeps the versions of each file, with the author of each change, and has undo and a Trash. Undoing the change of one author never covers what someone else did later.

**In video, sound, and 3D**, explained in the `macos.md` and `preview.md` guides:

- `MovieFile` and `Movie`, in the `rookery-macos` package, play a video or a sound, as frames for the window.
- `movie_frames`, in the same package, gives still frames of a video, each at its exact moment.
- `ModelRenderer`, in the same package, draws a 3D model with the graphics card, and `Block` holds its data in memory that goes back to macOS at once.
- `preview::Model` opens a 3D model that can be drawn more than once, or stopped halfway. The memory of a large one goes back to macOS after its preview.

**In the command line of an app**, explained in the `cli.md` guide:

- The name of a `Subcommand` can have two words, such as `db query`.
- `Invocation::values` returns every value of an option typed more than once.

**In the command line**, explained in the `cli.md` guide, the name of a `Subcommand` can have two words, such as `db query`, and `Invocation::values` returns every value of an option typed more than once.

**To measure an app**, the new `rookery-measure` package says how long each frame takes and how much memory is in use, in the app's own window. The `measure.md` guide explains it.

# From 0.4.0 to 0.4.1

Nothing public was removed or renamed, and a library made with 0.3 or 0.4 opens as it is. An app doesn't have to change to compile.

## What works in another way

- **`Library::open`, `Reader::open`, and `Reader::watcher` answer `LostJournal` or `ReplacedDatabase` while someone still has the library open from before.** In 0.4.0 they could open it and damage the database, or answer `disk I/O error`. To open the library again, drop the `Library`, every `Reader`, and every `Watcher` first, in every app that uses it.
- **The changes made before `LostJournal` are saved when a `Library` or a waiting `Watcher` notices it.** In 0.4.0 they were lost if the app quit with a `Reader` or a `Watcher` open. With only a `Reader` open, they're saved when it's dropped.
- **`Watcher::wait` answers `LostJournal` in about a second, even if nobody writes.** An app that ignores the errors of `wait` stops following the library without saying so. The `example.md` guide shows what to do.
- **`Library::open` no longer creates an empty database** if another program deletes `rookery.db` at that moment. It answers `LostDatabase`.
- **The advice of `LostJournal` no longer says that quitting saves the changes.** It asks the person to check what is in the library.

## What is new

`Watcher::stopper` returns a `Stopper`, which ends a wait from any thread. Use it when the app quits.

## A limit

Update every app that uses the same library. An app made with 0.4.0 or earlier doesn't notice the others, and can still damage the database, or lose the last changes of both, if `rookery.db-wal` is deleted while two of them have the library open.

# From 0.3.0 to 0.4.0

Nothing public was removed or renamed. A library made with 0.3 opens as it is. An app has to change only what is in the first part.

## What an app has to change

Three variants are new. A `match` that lists every variant of `store::Error` or `store::Problem`, with no `_`, has to include them:

| New | When it comes | What to do |
| :- | :- | :- |
| `Error::ReplacedDatabase { path }` | Another file took the place of `rookery.db` while the library was open | Show it, drop the `Library` and every `Reader`, and open the library again |
| `Error::LostJournal { path }` | `rookery.db-wal` was deleted while the library was open | Show it, stop writing, and close the app the normal way, which saves the earlier changes |
| `Problem::UnreadableOriginal { fingerprint, items, path, reason }` | The original exists, but can't be read now | Show the `reason`, and check again later |

## What works in another way

- **Every write can answer that the database is gone.** Besides the two new errors, it can return `Error::LostDatabase` and `Error::LibraryNotFound`. Before, it returned `Ok`, and the change was lost. `Library::reader` can return the four too, and `Library::prepare` can return `ReplacedDatabase`. An app that goes on to the next file after an error should stop at these four.
- **`check` and `repair` don't mark an original that can't be read now.** Before, it was marked as altered, or as missing if its folder had no permission.
- **`preview::open` returns photos opened by macOS at full size.** HEIC, AVIF, TIFF, PSD, BMP, and RAW returned `Failure::NoPreview` when asked for above about 2,400 pixels. Now they come out as large as `side` allows, and a photo of 48 megapixels takes 195 MB. Pass `u32::MAX` only for the photo the person opened.
- **What macOS draws comes out at 4,096 pixels at most**, such as a PDF or a video. Before, `side` had no limit, and one too large returned `Failure::NoPreview`. Now it comes out smaller.
- **`Mosaic::reveal` counts right after the view or the list changes.** Before, it did nothing until the next draw. An app that waited for the draw to call it doesn't have to wait anymore.
- **In the `rookery` program**, `check --json` has the problem `file_unreadable`, with `path` and `reason`, and `repair --json` has the list `unreadable`. With a file like that, `repair` ends with code 1. The new database errors end with the same code as `LostDatabase`.

## What is new

`macos::open_photo` opens a photo with all its pixels, and returns a `macos::Photo`.

# From 0.2.0 to 0.3.0

In 0.3.0 every name is in English: code, guides, texts on screen, search words, and names on disk. What the functions do is the same, except for what is in this first part. There is also a new component, `SuggestField`, and VoiceOver now reads each notice once.

## Before you change the version

- **A library made with 0.1 or 0.2 does not open in 0.3.** Every function returns `Error::MadeByTestVersion`, and nothing in the folder is changed. Open it with Rookery 0.2.0, and add the files again to a new library.
- **Remove the `rookery` program of 0.2.0 before you use 0.3.** It still accepts restoring an old backup over a 0.3 library, because it does not look at the format. An app made with 0.2.0 can do the same. If it happened, see [Undo a restore made with 0.2.0](#undo-a-restore-made-with-020).
- **An app made with 0.2.0 does not find an update made with 0.3.0**, because the file it looks for has another name.
- **The search only understands English words**, such as `type:image` and `until:yesterday`. The Portuguese ones are now ordinary text.

### Undo a restore made with 0.2.0

The originals stay in place, and the 0.3 database is kept in the folder `copias/` of the library. What an open app wrote after the restore is lost.

1. Close the apps that use the library.
2. In the library folder, move `rookery.db`, `rookery.db-wal`, and `rookery.db-shm` to another folder, if they are there. Do not delete them yet.
3. Copy `copias/antes-de-voltar-….db`, the one from the time of the restore, to `rookery.db`.
4. Run `rookery check`, with the program of 0.3. When it says that everything is all right, you can delete what you moved.

The restore also leaves a folder `originais/`, with the files of the old backup. Rookery 0.3 does not use it.

## Outside the code

| 0.2.0 | 0.3.0 |
| :- | :- |
| `docs/publica/` | `docs/public/` |
| `docs/publica/referencia/` | `docs/public/reference/` |
| `docs/ia/SKILL.md` | `docs/ai/SKILL.md` |
| `exemplo.md`, `galeria.md`, `testes.md` | `example.md`, `gallery.md`, `testing.md` |
| `CHAVE_DE_ATUALIZACAO`, in the example of the update guide | `UPDATE_KEY` |
| `atualizacao.json`, `atualizacao.json.minisig` | `update.json`, `update.json.minisig` |
| `atualizacao.key` | `update.key`. A key that you already have works under any name |
| `cargo xtask verificar`, `comentarios`, `documentacao`, `ia` | `cargo xtask verify`, `comments`, `docs`, `ai` |
| `cargo xtask testar-apps`, `medir`, `quedas` | `cargo xtask test-apps`, `measure`, `crashes` |
| `cargo xtask chave`, `assinar` | `cargo xtask key`, `sign` |

The commands and options of the `rookery` program are the same, and so are the names in its `--json` answers. There is one new exit code: 11, `made_by_test_version`.

## Files of a library

| 0.2.0 | 0.3.0 |
| :- | :- |
| `rookery.db` | same name, with tables and columns in English |
| `miniaturas.db` | `thumbnails.db` |
| `vetores.db` | `vectors.db` |
| `originais/` | `originals/` |
| `copias/` | `backups/` |
| `Application Support/Rookery/biblioteca.json` | `library.json` |
| `Application Support/Rookery/quedas/` | `crashes/` |

An app reads a library through `rookery::store`, never through these files.

# Names in the code

The tables have the public modules, types, functions, fields, and variants of each part. The last column has what is inside a type or a module. What is not here did not change its name, except for the names of function parameters, which an app does not write.

## `rookery::cli`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `contar` | `pluralize` | |
| `criar_amostra` | `create_sample` | |
| `escrever_bytes` | `format_bytes` | |
| `escrever_numero` | `format_number` | |
| `tabela` | `table` | |
| `Argumento` | `Argument` | `nome` → `name`, `obrigatorio` → `required`, `resumo` → `summary` |
| `Codigo` | `Code` | `Certo` → `Success`, `ProblemasEncontrados` → `ProblemsFound`, `UsoErrado` → `UsageError`, `BibliotecaNaoEncontrada` → `LibraryNotFound`, `BibliotecaEmUso` → `LibraryInUse`, `AppAntigo` → `AppTooOld`, `DiscoCheio` → `DiskFull`, `Arquivo` → `File`, `Banco` → `Database`, `NaoExiste` → `NotFound`, `Conflito` → `Conflict`, `numero` → `number`, `nome` → `name`, `quando` → `meaning` |
| `Comando` | `Subcommand` | `nome` → `name`, `resumo` → `summary`, `argumentos` → `arguments`, `opcoes` → `options`, `exemplos` → `examples`, `fazer` → `run` |
| `Falha` | `Failure` | `codigo` → `code`, `mensagem` → `message`, `proximo` → `next_step`, `nova` → `new` |
| `Opcao` | `CommandOption` | `nome` → `name`, `valor` → `value`, `resumo` → `summary` |
| `Pedido` | `Invocation` | `argumento` → `argument`, `tem` → `has`, `valor` → `value`, `numero` → `number`, `efeito` → `effect`, `biblioteca` → `library`, `progresso` → `progress` |
| `Programa` | `Program` | `nome` → `name`, `versao` → `version`, `resumo` → `summary`, `comandos` → `commands`, `rodar` → `run` |
| `Resposta` | `Reply` | `dados` → `data`, `texto` → `text`, `codigo` → `code`, `certa` → `ok`, `com_codigo` → `with_code` |

## `rookery::indexer`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `NUMEROS` | `DIMENSIONS` | |
| `conferir_modelo` | `verify_model` | |
| `programa` | `run_program` | |
| `Achado` | `Match` | `semelhanca` → `similarity` |
| `Cliente` | `Client` | `novo` → `new`, `com_programa` → `with_program`, `aquecer` → `warm_up`, `vetor_da_frase` → `phrase_vector`, `vetor_do_conteudo` → `content_vector`, `vetor_guardado` → `stored_vector`, `pesquisar` → `search`, `proximos` → `nearest`, `indexar` → `index`, `esquecer` → `forget`, `esquecer_descricao` → `forget_description`, `faltam` → `missing`, `situacao` → `status`, `conferir_modelo` → `verify_model`, `com_descanso` → `with_idle_timeout`, `com_prazo` → `with_timeout` |
| `Conteudo` | `Content` | `Imagem` → `Image`, `Texto` → `Text`, `Documento` → `Document` |
| `Danificado` | `DamagedItem` | `motivo` → `reason` |
| `Erro` | `Error` | `Programa` → `Program`, `Prazo` → `Timeout`, `Parou` → `Stopped`, `Arquivo` → `File`, `Conversa` → `Connection` |
| `Falha` | `Failure` | `SemModelo` → `ModelMissing`, `Modelo` → `Model`, `Ilegivel` → `Unreadable`, `Banco` → `Database`, `Pedido` → `Request`, `Versao` → `Version` |
| `Identidade` | `ItemKey` |  |
| `Imagem` | `DecodedImage` | `abrir` → `open`, `cores` → `colors` |
| `Leitor` | `Embedder` | `ler_frase` → `embed_phrase`, `ler_texto` → `embed_text`, `ler_imagem` → `embed_image` |
| `Modelo` | `Model` | `abrir` → `open`, `sem_centros` → `without_centers` |
| `Novo` | `NewItem` | `conteudo` → `content` |
| `Onde` | `Candidates` | `EmTudo` → `All`, `Entre` → `Only` |
| `Situacao` | `IndexStatus` | `prontos` → `ready`, `na_fila` → `queued`, `danificados` → `damaged` |
| `Vetor` | `Vector` | `novo` → `new`, `semelhanca` → `similarity`, `unitario` → `unit` |

Fields inside the variants:

| Type in 0.2.0 | Variant | Fields |
| :- | :- | :- |
| `Conteudo` | `Texto` → `Text` | `titulo` → `title`, `texto` → `text` |
| `Conteudo` | `Documento` → `Document` | `titulo` → `title`, `texto` → `text`, `arquivo` → `file` |
| `Erro` | `Arquivo` → `File` | `caminho` → `path`, `causa` → `cause` |
| `Falha` | `Versao` → `Version` | `programa` → `program` |

## `rookery::macos`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `desenhar` | `draw` | |
| `pintar` | `paint` | |
| `texto_do_pdf` | `pdf_text` | |
| `Falha` | `Failure` | `SemPrevia` → `NoPreview`, `Demorou` → `TimedOut` |
| `Pintura` | `Bitmap` | `largura` → `width`, `altura` → `height` |

## `rookery::preview`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `abrir` | `open` | |
| `Desenho` | `Drawing` | `imagem` → `image`, `largura` → `width`, `altura` → `height` |
| `Falha` | `Failure` | `SemPrevia` → `NoPreview`, `Danificado` → `Damaged` |

## `rookery::report`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `instalar` | `install` | |
| `ler` | `read_reports` | |
| `pasta_do_usuario` | `user_folder` | |
| `tentar` | `catch_panic` | |
| `Identidade` | `AppIdentity` | `versao` → `version` |
| `Relato` | `CrashReport` | `versao` → `version`, `em` → `at`, `arquivo` → `file`, `linha` → `line`, `funcoes` → `functions` |

## `rookery::search`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `ler` | `parse` | |
| `parecidos` | `similar` | |
| `pesquisar` | `search` | |
| `por_em_dia` | `bring_up_to_date` | |
| `porque` | `match_reason` | |
| `Achado` | `SearchMatch` | `entrada` → `entry`, `semelhanca` → `similarity` |
| `Aviso` | `SearchNotice` | `escrito` → `source`, `dica` → `hint` |
| `Escrito` | `ParsedSearch` | `filtros` → `filters`, `palavras` → `words`, `frase` → `phrase`, `lugar` → `place`, `avisos` → `notices`, `so_filtros` → `filters_only`, `com_palavras` → `with_words` |
| `Falta` | `Unavailable` | `SemModelo` → `ModelMissing`, `Parado` → `Stopped`, `Biblioteca` → `Library` |
| `Filtro` | `Filter` | `escrito` → `source`, `regras` → `rules` |
| `Indice` | `SemanticIndex` | `procurar` → `search`, `parecidos` → `similar`, `faltam` → `missing`, `guardar` → `store`, `esquecer` → `forget`, `esquecer_descricao` → `forget_description` |
| `Leitura` | `Reading` | `Imagem` → `Image`, `Texto` → `Text` |
| `Modo` | `SearchMode` | `Texto` → `Text`, `Significado` → `Meaning`, `Tudo` → `Everything` |
| `Motivo` | `MatchReason` | `Nome` → `Name`, `Etiqueta` → `Tag`, `Nota` → `Note`, `Anotacao` → `Annotation`, `Conteudo` → `Content` |
| `ParaLer` | `ToRead` | `leitura` → `reading` |
| `Pesquisa` | `Search` | `modo` → `mode`, `ordenacao` → `sort`, `quantos` → `limit`, `parecido` → `similar`, `pouco_parecido` → `weak_similarity` |
| `Resultado` | `SearchResults` | `achados` → `matches`, `menos_parecidos` → `less_similar`, `sem_significado` → `semantic_unavailable` |
| `Semelhante` | `SimilarItem` | `semelhanca` → `similarity` |

Fields inside the variants:

| Type in 0.2.0 | Variant | Fields |
| :- | :- | :- |
| `Leitura` | `Texto` → `Text` | `titulo` → `title`, `texto` → `text`, `arquivo` → `file` |

## `rookery::store`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `LADO_DA_MINIATURA` | `THUMBNAIL_SIZE` | |
| `PRAZO_DA_LIXEIRA` | `TRASH_RETENTION` | |
| `consertar` | `repair` | |
| `dia_escrito` | `format_day` | |
| `em_paralelo` | `in_parallel` | |
| `em_uso` | `in_use` | |
| `examinar` | `check` | |
| `restaurar` | `restore` | |
| `simplificar` | `fold_text` | |
| `Acao` | `ChangeKind` | `Guardou` → `Added`, `FoiParaLixeira` → `Trashed`, `Voltou` → `Restored`, `Mudou` → `Changed`, `Organizou` → `Organized`, `Apagou` → `Deleted`, `Trocou` → `Replaced`, `Restaurou` → `RolledBack` |
| `Ajustes` | `UserSettings` | `do_usuario` → `for_user`, `em` → `at`, `biblioteca` → `library`, `lembrar` → `remember` |
| `Anotacao` | `Annotation` | `ponto` → `point`, `texto` → `text`, `criada_em` → `created_at` |
| `AnotacaoId` | `AnnotationId` | `dos_bytes` → `from_bytes` |
| `Autor` | `Author` | `tela` → `screen`, `manutencao` → `maintenance` |
| `Avaliacao` | `Rating` | `NENHUMA` → `NONE`, `MAIOR` → `MAX`, `nova` → `new`, `estrelas` → `stars` |
| `Biblioteca` | `Library` | `criar_anotacao` → `create_annotation`, `mudar_anotacao` → `edit_annotation`, `mover_anotacao` → `move_annotation`, `apagar_anotacao` → `delete_annotation`, `abrir` → `open`, `abrir_ou_criar` → `open_or_create`, `pasta` → `folder`, `leitor` → `reader`, `preparar` → `prepare`, `guardar` → `add`, `registrar` → `add_prepared`, `mandar_para_lixeira` → `move_to_trash`, `trazer_da_lixeira` → `restore_from_trash`, `original` → `original_path`, `copiar_o_dia` → `back_up_today`, `copiar_tudo` → `back_up_to`, `guardar_dado` → `set_data`, `apagar_dado` → `delete_data`, `dizer_usos` → `set_usages`, `pasta_do_app` → `app_folder`, `com_efeito` → `with_effect`, `esvaziar_lixeira` → `empty_trash`, `renomear` → `rename`, `renomear_varios` → `rename_many`, `anotar` → `set_note`, `avaliar` → `set_rating`, `dizer_de_onde_veio` → `set_source_url`, `trocar_conteudo` → `replace_content`, `etiquetar` → `add_tags`, `tirar_etiqueta` → `remove_tag`, `renomear_etiqueta` → `rename_tag`, `criar_pasta` → `create_folder`, `renomear_pasta` → `rename_folder`, `mover_pasta` → `move_folder`, `apagar_pasta` → `delete_folder`, `trazer_pasta` → `restore_folder`, `por_na_pasta` → `add_to_folder`, `tirar_da_pasta` → `remove_from_folder`, `salvar_consulta` → `save_query`, `apagar_consulta` → `delete_query`, `refazer_miniaturas` → `rebuild_thumbnails`, `refazer_busca` → `rebuild_text_index`, `preparar_repetidos` → `prepare_duplicates`, `juntar` → `merge_duplicates`, `desfazer` → `undo`, `refazer` → `redo` |
| `BibliotecaId` | `LibraryId` | `dos_bytes` → `from_bytes` |
| `Conserto` | `RepairReport` | `exame` → `check`, `copia` → `backup`, `volta` → `recovery`, `miniaturas_de_lado` → `set_aside_thumbnails`, `miniaturas_salvas` → `rescued_thumbnails`, `ficaram` → `remaining` |
| `Consulta` | `Query` | `regras` → `rules`, `juncao` → `combine`, `lugar` → `place`, `ordenacao` → `sort`, `com` → `with` |
| `ConsultaId` | `QueryId` | `dos_bytes` → `from_bytes` |
| `ConsultaSalva` | `SavedQuery` | `nome` → `name`, `consulta` → `query` |
| `CopiaDoBanco` | `DatabaseBackup` | `caminho` → `path`, `feita_em` → `created_at`, `itens` → `items` |
| `Copiado` | `CopySummary` | `originais` → `originals`, `faltando` → `missing`, `alterados` → `altered` |
| `Efeito` | `Effect` | `Gravar` → `Apply`, `Simular` → `DryRun` |
| `Endereco` | `LibraryLocation` | `biblioteca` → `library`, `caminho` → `path` |
| `Entrada` | `ItemEntry` | `ordem` → `sequence`, `largura` → `width`, `altura` → `height`, `cor` → `color`, `tipo` → `kind`, `situacao` → `condition` |
| `Erro` | `Error` | `Banco` → `Database`, `Arquivo` → `File`, `AppAntigo` → `AppTooOld`, `FormatoAntigo` → `OutdatedFormat`, `BibliotecaNaoEncontrada` → `LibraryNotFound`, `BancoPerdido` → `LostDatabase`, `CopiaDentroDaBiblioteca` → `BackupInsideLibrary`, `CopiaIlegivel` → `UnreadableBackup`, `PastaOcupada` → `FolderNotEmpty`, `BibliotecaEmUso` → `LibraryInUse`, `DiscoCheio` → `DiskFull`, `OriginalSumiu` → `MissingOriginal`, `ItemInexistente` → `ItemNotFound`, `PastaInexistente` → `FolderNotFound`, `EtiquetaInexistente` → `TagNotFound`, `AnotacaoInexistente` → `AnnotationNotFound`, `PastaDentroDela` → `FolderInsideItself`, `NomeVazio` → `EmptyName`, `AnotacaoVazia` → `EmptyAnnotation`, `MudouDepois` → `ChangedSince`, `NadaParaDesfazer` → `NothingToUndo`, `ConsultaIlegivel` → `UnreadableQuery`, `o_que_houve` → `what_happened`, `proximo_passo` → `next_step` |
| `Etiqueta` | `Tag` | `nome` → `name`, `itens` → `items` |
| `EtiquetaId` | `TagId` | `dos_bytes` → `from_bytes` |
| `Exame` | `CheckReport` | `problemas` → `problems`, `itens` → `items`, `originais` → `originals`, `tudo_bem` → `is_ok` |
| `Ficha` | `ItemDetails` | `ordem` → `sequence`, `nome` → `name`, `nota` → `note`, `avaliacao` → `rating`, `endereco` → `source_url`, `tipo` → `kind`, `formato` → `format`, `situacao` → `condition`, `largura` → `width`, `altura` → `height`, `cores` → `colors`, `guardado_em` → `added_at`, `guardado_por` → `added_by`, `lixeira_em` → `trashed_at`, `etiquetas` → `tags`, `pastas` → `folders`, `usos` → `usages`, `anotacoes` → `annotations`, `versoes` → `versions` |
| `Formato` | `Format` | `atual` → `current`, `minimo` → `minimum` |
| `Gesto` | `OperationKind` | `Guardar` → `Add`, `MandarParaLixeira` → `MoveToTrash`, `TrazerDaLixeira` → `RestoreFromTrash`, `Renomear` → `Rename`, `Anotar` → `SetNote`, `Avaliar` → `SetRating`, `TrocarConteudo` → `ReplaceContent`, `Etiquetar` → `AddTags`, `TirarEtiqueta` → `RemoveTag`, `RenomearEtiqueta` → `RenameTag`, `CriarPasta` → `CreateFolder`, `MudarPasta` → `EditFolder`, `ApagarPasta` → `DeleteFolder`, `TrazerPasta` → `RestoreFolder`, `PorNaPasta` → `AddToFolder`, `TirarDaPasta` → `RemoveFromFolder`, `SalvarConsulta` → `SaveQuery`, `ApagarConsulta` → `DeleteQuery`, `Consertar` → `Repair`, `Juntar` → `Merge`, `CriarAnotacao` → `CreateAnnotation`, `MudarAnotacao` → `EditAnnotation`, `ApagarAnotacao` → `DeleteAnnotation` |
| `Guardado` | `Added` | `Novo` → `New`, `Repetido` → `Duplicate` |
| `Impressao` | `Fingerprint` |  |
| `ItemId` | same | `dos_bytes` → `from_bytes` |
| `Juncao` | `Combine` | `Todas` → `All`, `Qualquer` → `Any` |
| `Leitor` | `Reader` | `anotacoes` → `annotations`, `copia_de_outra_biblioteca` → `backup_from_another_library`, `abrir` → `open`, `pasta` → `folder`, `vigia` → `watcher`, `quantos` → `total`, `contar` → `count`, `procurar` → `find`, `percorrer` → `for_each`, `identificadores` → `item_ids`, `entrada` → `entry`, `entradas_de` → `entries_for`, `miniatura` → `thumbnail`, `identificador` → `item_id`, `original` → `original_path`, `ficha` → `details`, `usos` → `usages`, `pastas` → `folders`, `achar_pasta` → `find_folder`, `etiquetas` → `tags`, `consultas_salvas` → `saved_queries`, `dado` → `data`, `historico` → `history`, `mudancas_desde` → `changes_since`, `ultima_mudanca` → `last_change`, `nomes` → `names`, `procurar_com_nomes` → `find_with_names`, `repetidos` → `duplicates`, `resumo` → `summary` |
| `Limpeza` | `CleanupSummary` | `itens` → `items`, `em_uso` → `in_use`, `originais` → `originals` |
| `Lugar` | `Place` | `Biblioteca` → `Library`, `Lixeira` → `Trash` |
| `MiniaturasSalvas` | `RescuedThumbnails` | `pasta` → `folder`, `quantas` → `count` |
| `Mudanca` | `Change` | `numero` → `number`, `acao` → `kind` |
| `Nomes` | `Names` | `quantos` → `total`, `nome` → `name`, `formato` → `format` |
| `Operacao` | `Operation` | `numero` → `number`, `porta` → `channel`, `gesto` → `kind`, `em` → `at`, `desfeita` → `undone`, `itens` → `items` |
| `Ordem` | `Sequence` |  |
| `Ordenacao` | `SortOrder` | `MaisNovos` → `Newest`, `MaisAntigos` → `Oldest`, `Nome` → `Name`, `Maiores` → `Largest`, `MelhorAvaliados` → `TopRated` |
| `Pasta` | `Folder` | `mae` → `parent`, `nome` → `name`, `itens` → `items` |
| `PastaId` | `FolderId` | `dos_bytes` → `from_bytes` |
| `Periodo` | `Period` | `inicio` → `start`, `fim` → `end`, `ler` → `parse` |
| `Ponto` | `Spot` | `novo` → `new` |
| `Porta` | `Channel` | `Tela` → `Screen`, `Manutencao` → `Maintenance` |
| `Preparado` | `PreparedFile` | `tem_miniatura` → `has_thumbnail` |
| `Problema` | `Problem` | `BancoDanificado` → `DamagedDatabase`, `RecomecouVazia` → `RestartedEmpty`, `FormatoAntigo` → `OutdatedFormat`, `OriginalSumiu` → `MissingOriginal`, `OriginalAlterado` → `AlteredOriginal`, `OriginalVoltou` → `ReturnedOriginal`, `ArquivoSemRegistro` → `UnregisteredFile`, `EntradaAbandonada` → `AbandonedImport`, `MiniaturasDanificadas` → `DamagedThumbnails`, `MiniaturaFaltando` → `MissingThumbnail`, `MiniaturaSolta` → `OrphanThumbnail`, `BuscaDesatualizada` → `StaleTextIndex`, `tem_conserto` → `is_repairable` |
| `Progresso` | `ProgressFn` |  |
| `Quais` | `ThumbnailScope` | `Faltando` → `Missing`, `Todas` → `All` |
| `Referencia` | `Usage` | `documento` → `document` |
| `Regra` | `Rule` | `Texto` → `Text`, `Frase` → `Phrase`, `Tipo` → `FileKind`, `Formato` → `Format`, `Etiqueta` → `Tag`, `EtiquetaSemAcento` → `TagIgnoringAccents`, `SemEtiqueta` → `Untagged`, `Pasta` → `Folder`, `SemPasta` → `Unfiled`, `AvaliacaoMinima` → `MinRating`, `PertoDaCor` → `NearColor`, `BytesDesde` → `BytesAtLeast`, `BytesAte` → `BytesAtMost`, `GuardadoDesde` → `AddedSince`, `GuardadoAte` → `AddedUntil`, `Nao` → `Not`, `Todas` → `All`, `Alguma` → `Any` |
| `Repeticao` | `Similarity` | `Iguais` → `Identical`, `Parecidos` → `Similar` |
| `Repetidos` | `Duplicates` | `repeticao` → `similarity`, `itens` → `items` |
| `Resumo` | `Summary` | `formato` → `format`, `itens` → `items`, `na_lixeira` → `trashed`, `pastas` → `folders`, `etiquetas` → `tags`, `originais` → `originals`, `bytes_do_banco` → `database_bytes`, `bytes_das_miniaturas` → `thumbnail_bytes`, `por_tipo` → `by_kind` |
| `Rigor` | `CheckDepth` | `Rapido` → `Quick`, `Completo` → `Full` |
| `Situacao` | `Condition` | `Inteiro` → `Intact`, `SemPrevia` → `NoPreview`, `Danificado` → `Damaged`, `Sumiu` → `Missing`, `Alterado` → `Altered` |
| `Tipo` | `FileKind` | `Outro` → `Other`, `Imagem` → `Image`, `Fonte` → `Font`, `Modelo3d` → `Model3d`, `Documento` → `Document`, `da_extensao` → `from_extension` |
| `Tom` | `Tone` | `cor` → `color`, `parte` → `share` |
| `Vigia` | `Watcher` | `esperar` → `wait` |
| `Visita` | `AppVisit` | `formato` → `format`, `visto_em` → `seen_at`, `consegue_abrir` → `can_open` |
| `Volta` | `Recovery` | `Copia` → `Backup`, `CopiaVazia` → `EmptyBackup`, `BancoNovo` → `NewDatabase` |

Fields inside the variants:

| Type in 0.2.0 | Variant | Fields |
| :- | :- | :- |
| `Erro` | `Arquivo` → `File` | `caminho` → `path`, `causa` → `cause` |
| `Erro` | `AppAntigo` → `AppTooOld` | `biblioteca` → `library` |
| `Erro` | `FormatoAntigo` → `OutdatedFormat` | `biblioteca` → `library` |
| `Erro` | `BibliotecaNaoEncontrada` → `LibraryNotFound` | `caminho` → `path` |
| `Erro` | `BancoPerdido` → `LostDatabase` | `caminho` → `path` |
| `Erro` | `CopiaIlegivel` → `UnreadableBackup` | `caminho` → `path` |
| `Erro` | `PastaOcupada` → `FolderNotEmpty` | `caminho` → `path` |
| `Erro` | `DiscoCheio` → `DiskFull` | `faltam` → `missing` |
| `Problema` | `RecomecouVazia` → `RestartedEmpty` | `copia` → `backup` |
| `Problema` | `FormatoAntigo` → `OutdatedFormat` | `versao` → `version` |
| `Problema` | `OriginalSumiu` → `MissingOriginal` | `impressao` → `fingerprint`, `itens` → `items`, `marcado` → `marked` |
| `Problema` | `OriginalAlterado` → `AlteredOriginal` | `impressao` → `fingerprint`, `itens` → `items`, `marcado` → `marked` |
| `Problema` | `OriginalVoltou` → `ReturnedOriginal` | `impressao` → `fingerprint` |
| `Problema` | `ArquivoSemRegistro` → `UnregisteredFile` | `caminho` → `path` |
| `Problema` | `EntradaAbandonada` → `AbandonedImport` | `caminho` → `path` |
| `Problema` | `MiniaturaFaltando` → `MissingThumbnail` | `impressao` → `fingerprint` |
| `Problema` | `MiniaturaSolta` → `OrphanThumbnail` | `impressao` → `fingerprint` |

## `rookery::tokens`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `FAMILIA` | `FAMILY` | |
| `altura`, a module | `height` | `CONTROLE` → `CONTROL`, `CONTROLE_GRANDE` → `CONTROL_LARGE`, `ICONE` → `ICON` |
| `celula`, a module | `cell` | `MOVIMENTO` → `MOTION`, `ICONE` → `ICON` |
| `curva`, a module | `curve` | `FREADA` → `EASE_OUT`, `ARRANCADA` → `EASE_IN`, `MOLA` → `SPRING`, `MOLA_CURTA` → `SPRING_SHORT` |
| `espaco`, a module | `space` | `E2` → `S2`, `E4` → `S4`, `E8` → `S8`, `E12` → `S12`, `E16` → `S16`, `E24` → `S24`, `E32` → `S32` |
| `frente`, a module | `front` | `PEQUENA` → `SMALL`, `MEDIA` → `MEDIUM`, `JANELA` → `WINDOW` |
| `neutro`, a module | `neutral` | same names |
| `raio`, a module | `radius` | `CELULA` → `CELL`, `CONTROLE` → `CONTROL`, `FLUTUANTE` → `FLOATING`, `PAINEL` → `PANEL`, `JANELA` → `WINDOW` |
| `tempo`, a module | `duration` | `BATIDA` → `BEAT`, `TEXTO` → `TEXT`, `RESPOSTA` → `RESPONSE`, `DESLIZE` → `SLIDE`, `TROCA` → `SWAP`, `AVISO` → `NOTICE`, `CONTEUDO` → `CONTENT`, `TRAVESSIA` → `CROSSING`, `MARCA` → `BRAND`, `ESPERA` → `WAIT` |
| `texto`, a module | `text` | `MARCA_GRANDE` → `BRAND_LARGE`, `MARCA_MEDIA` → `BRAND_MEDIUM`, `MARCA_PEQUENA` → `BRAND_SMALL`, `TITULO_GRANDE` → `TITLE_LARGE`, `TITULO_MEDIO` → `TITLE_MEDIUM`, `TITULO_PEQUENO` → `TITLE_SMALL`, `CORPO_GRANDE` → `BODY_LARGE`, `CORPO_MEDIO` → `BODY_MEDIUM`, `ROTULO_MEDIO` → `LABEL_MEDIUM`, `ROTULO_PEQUENO` → `LABEL_SMALL` |
| `traco`, a module | `stroke` | `FINO` → `THIN`, `MARCA` → `BRAND` |
| `Acento` | `Accent` | `fundo` → `background`, `sobre` → `on_accent` |
| `Bordas` | `Borders` | `sutil` → `subtle`, `forte` → `strong`, `amostra` → `swatch` |
| `Chassi` | `Chrome` | `fundo` → `background`, `texto` → `text`, `texto_medio` → `text_medium`, `contorno` → `outline`, `ativo` → `active`, `ativo_contagem` → `active_count` |
| `Cor` | `Color` | `contraste` → `contrast`, `com_opacidade` → `with_opacity` |
| `Curva` | `Curve` |  |
| `Estilo` | `TypeStyle` | `tamanho` → `size`, `peso` → `weight`, `linha` → `line_height`, `entre_letras` → `letter_spacing` |
| `Fundos` | `Backgrounds` | `painel` → `panel`, `recuo` → `inset`, `controle` → `control`, `controle_hover` → `control_hover`, `flutuante` → `floating`, `inverso` → `inverse`, `veu` → `veil` |
| `Marca` | `Brand` | `acento_no_claro` → `accent_light`, `acento_no_escuro` → `accent_dark`, `texto_no_claro` → `text_light`, `texto_no_escuro` → `text_dark`, `suave_no_claro` → `soft_light`, `suave_no_escuro` → `soft_dark`, `chassi_claro` → `chrome_light`, `chassi_escuro` → `chrome_dark` |
| `Modo` | `ColorMode` | `Claro` → `Light`, `Escuro` → `Dark` |
| `Selo` | `Badge` | `fundo` → `background`, `texto` → `text` |
| `Sinais` | `Signals` | `erro` → `error` |
| `Tema` | `Theme` | `modo` → `mode`, `fundo` → `background`, `texto` → `text`, `borda` → `border`, `selo` → `badge`, `sinal` → `signal`, `acento` → `accent`, `acento_hover` → `accent_hover`, `sobre_acento` → `on_accent`, `texto_acento` → `accent_text`, `suave` → `soft`, `chassi` → `chrome`, `novo` → `new` |
| `Textos` | `TextColors` | `forte` → `strong`, `medio` → `medium`, `fraco` → `weak`, `inverso` → `inverse` |

## `rookery::ui`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `acompanhar_sistema` | `follow_system` | |
| `iniciar` | `init` | |
| `migrar` | `fly_to` | |
| `tinta` | `to_hsla` | |
| `trocar_aspecto` | `set_appearance` | |
| `trocar_glifo` | `set_glyph` | |
| `trocar_marca` | `set_brand` | |
| `trocar_modo` | `set_color_mode` | |
| `trocar_movimento` | `set_motion` | |
| `acoes`, a module | `actions` | `Procurar` → `Find`, `Colar` → `PasteText`, `Copiar` → `CopyText`, `Desfazer` → `Undo`, `EscolherTudo` → `SelectAll`, `Recortar` → `CutText`, `Refazer` → `Redo`, `Avancar` → `FocusNext`, `Confirmar` → `Confirm`, `Fechar` → `Close`, `Voltar` → `FocusPrevious` |
| `Abas` | `Tabs` | `novas` → `new`, `aba` → `tab`, `ao_escolher` → `on_choose` |
| `Abertura` | `Reveal` | `nova` → `new`, `cabeca` → `head` |
| `Acervo` | `TileSource` | `quadro` → `tile`, `miniatura` → `thumbnail`, `nome` → `name`, `formato` → `format`, `selo` → `badge`, `dado` → `data` |
| `AmostraDeCor` | `ColorSwatch` | `nova` → `new` |
| `Arco` | `Arc` | `novo` → `new` |
| `AreaDeSoltar` | `DropArea` | `nova` → `new`, `aceitar` → `accept`, `ao_soltar` → `on_drop` |
| `AreaDeTexto` | `TextArea` | `nova` → `new`, `linhas` → `rows`, `exemplo` → `placeholder`, `com_texto` → `with_text`, `texto` → `text`, `trocar_texto` → `set_text`, `escolher_tudo` → `select_all`, `mostrar_erro` → `show_error`, `desativar` → `disable`, `ativar` → `enable` |
| `Aspecto` | `Appearance` | `DoSistema` → `System`, `Claro` → `Light`, `Escuro` → `Dark` |
| `Aviso` | `Notice` | `novo` → `new`, `erro` → `error`, `andamento` → `progress`, `oferecer` → `offer` |
| `Avisos` | `Notices` | `novos` → `new`, `aberto` → `is_open`, `mostrar` → `show`, `fechar` → `close` |
| `BarraDeRolagem` | `ScrollBar` | `nova` → `new`, `da_alca` → `from_handle`, `ao_rolar` → `on_scroll` |
| `Botao` | `Button` | `novo` → `new`, `destaque` → `emphasis`, `tamanho` → `size`, `icone` → `icon`, `desativado` → `disabled`, `foco` → `focus`, `ao_clicar` → `on_click` |
| `BotaoDeIcone` | `IconButton` | `novo` → `new`, `onde` → `on`, `atalho` → `shortcut`, `estado` → `state`, `brilhar` → `sparkle`, `desativado` → `disabled`, `ao_clicar` → `on_click` |
| `Busca` | `SearchBox` | `nova` → `new`, `texto` → `text`, `modo` → `mode`, `chamar` → `focus` |
| `Campo` | `TextField` | `novo` → `new`, `exemplo` → `placeholder`, `com_texto` → `with_text`, `texto` → `text`, `trocar_texto` → `set_text`, `escolher_tudo` → `select_all`, `mostrar_erro` → `show_error`, `desativar` → `disable`, `ativar` → `enable` |
| `CampoNumerico` | `NumberField` | `novo` → `new`, `numero` → `number`, `trocar_numero` → `set_number` |
| `Canto` | `SoundBars` | `novo` → `new`, `tempo` → `time` |
| `Carga` | `LoadState` | `Esperando` → `Loading`, `Pronta` → `Ready` |
| `CartaoDeItem` | `ItemCard` | `novo` → `new`, `selo` → `badge`, `estado` → `state`, `acao` → `action`, `ao_escolher` → `on_choose`, `ao_abrir` → `on_open` |
| `CartaoEmEspera` | `PlaceholderCard` | `novo` → `new`, `dizer` → `describe` |
| `Chao` | `Backdrop` | `novo` → `new`, `raio` → `radius` |
| `Chave` | `SwitchState` | `Desligada` → `Off`, `Ligada` → `On`, `outra` → `toggled` |
| `Chegada` | `PhotoReveal` | `nova` → `new`, `ordem` → `order`, `raio` → `radius` |
| `Coluna` | `ColumnState` | `Aberta` → `Open`, `Recolhida` → `Collapsed`, `outra` → `toggled` |
| `ColunaDaLista` | `ListColumn` | `nova` → `new`, `numero` → `number` |
| `ComMenu` | `MenuAnchor` | `novo` → `new` |
| `ComTema` | `ThemeExt` | `tema` → `theme` |
| `Contagem` | `TileCount` | `visiveis` → `visible`, `visiveis_prontas` → `visible_ready`, `na_memoria` → `in_memory` |
| `Deslizante` | `Slider` | `novo` → `new`, `passo` → `step`, `dizer` → `describe`, `desativado` → `disabled`, `ao_mudar` → `on_change` |
| `Destaque` | `Emphasis` | `Primario` → `Primary`, `Secundario` → `Secondary`, `Fantasma` → `Ghost` |
| `Dialogo` | `Dialog` | `novo` → `new`, `natureza` → `intent`, `conteudo` → `content`, `aberto` → `is_open`, `abrir` → `open`, `fechar` → `close` |
| `Dica` | `Tooltip` | `nova` → `new`, `atalho` → `shortcut`, `ao_passar` → `on_hover`, `espera` → `delay` |
| `Disposicao` | `TileLayout` | `calcular` → `compute`, `altura` → `height`, `na_faixa` → `in_range` |
| `Divisor` | `Divider` |  |
| `Dobra` | `Fold` | `Aberta` → `Open`, `Fechada` → `Closed`, `outra` → `toggled` |
| `Eixo` | `Axis` | `Deitado` → `Horizontal`, `EmPe` → `Vertical` |
| `Entrada` | `MenuEntry` | `Item` → `Command`, `Grupo` → `Group`, `Divisor` → `Divider` |
| `Escolheu` | `Chosen` |  |
| `Estado` | `State` | `Comum` → `Normal`, `Ativo` → `Active` |
| `Etiqueta` | `TagChip` | `nova` → `new`, `estado` → `state`, `ao_clicar` → `on_click`, `ao_remover` → `on_remove` |
| `EventoDoCampo` | `TextFieldEvent` | `Mudou` → `Changed`, `Confirmou` → `Confirmed` |
| `EventoDoMosaico` | `MosaicEvent` | `MudouSelecao` → `SelectionChanged`, `Abriu` → `Opened`, `PediuPrevia` → `PreviewRequested`, `PediuMenu` → `MenuRequested` |
| `EventoDoVisor` | `ViewerEvent` | `Clicou` → `Clicked`, `NaoAbriu` → `FailedToOpen` |
| `FechouPrevia` | `PreviewClosed` |  |
| `Fila` | `AnimatedList` | `nova` → `new`, `vao` → `gap`, `raio` → `radius`, `peca` → `child` |
| `Fio` | `Connector` | `novo` → `new`, `cor` → `color`, `ao_encostar` → `on_touch` |
| `Foto` | `Photo` | `nova` → `new`, `com_imagem` → `with_image`, `origem` → `origin`, `cor` → `color` |
| `Glifo` | `Glyph` | `TORRE` → `TOWER`, `novo` → `new` |
| `Icone` | `Icon` | `AbrirFora` → `OpenExternal`, `Acao` → `Action`, `Agenda` → `Calendar`, `Ajuda` → `Help`, `Ajustes` → `Sliders`, `Ampliar` → `Enlarge`, `Arrastar` → `Drag`, `Atualizar` → `Refresh`, `Aviso` → `Alert`, `Baixo` → `Down`, `Barra` → `Sidebar`, `Biblioteca` → `Library`, `BibliotecaCheio` → `LibraryFilled`, `Blocos` → `Blocks`, `Bloquear` → `Lock`, `Buscar` → `Search`, `Certo` → `Check`, `Cima` → `Up`, `Citacao` → `Quote`, `Codigo` → `Code`, `Conectar` → `Connect`, `Configuracoes` → `Gear`, `Conversa` → `Chat`, `ConversaCheio` → `ChatFilled`, `Copiar` → `Copy`, `Cor` → `Color`, `Desfazer` → `Undo`, `Direita` → `Right`, `Duplicado` → `Duplicate`, `Editar` → `Edit`, `Entrada` → `Inbox`, `EntradaCheio` → `InboxFilled`, `Enviar` → `Send`, `Esquerda` → `Left`, `Estrela` → `Star`, `EstrelaCheio` → `StarFilled`, `Etiqueta` → `Tag`, `EtiquetaCheio` → `TagFilled`, `Exportar` → `Export`, `Fechar` → `Close`, `FecharPequeno` → `CloseSmall`, `Filtro` → `Filter`, `Fixar` → `Pin`, `FixarCheio` → `PinFilled`, `Fonte` → `Font`, `Grade` → `Grid`, `Imagem` → `Image`, `Importar` → `Import`, `Inicio` → `Home`, `InicioCheio` → `HomeFilled`, `Linha` → `Line`, `Lista` → `List`, `Lixeira` → `Trash`, `LixeiraCheio` → `TrashFilled`, `Mais` → `Plus`, `Menos` → `Minus`, `Microfone` → `Microphone`, `Modelo` → `Model`, `Modelo3d` → `Model3d`, `Mosaico` → `Mosaic`, `Navegador` → `Browser`, `Nota` → `Note`, `NotaCheio` → `NoteFilled`, `Ocultar` → `Hide`, `Opcoes` → `Options`, `Ordem` → `Sort`, `Parar` → `Stop`, `Pasta` → `Folder`, `PastaCheio` → `FolderFilled`, `PastaInteligente` → `SmartFolder`, `Pausar` → `Pause`, `Pessoa` → `Person`, `Recente` → `Recent`, `RecenteCheio` → `RecentFilled`, `Recortar` → `Cut`, `Refazer` → `Redo`, `Semente` → `Seed`, `Significado` → `Meaning`, `Sino` → `Bell`, `SinoCheio` → `BellFilled`, `Tabela` → `Table`, `Tarefa` → `Task`, `Titulo` → `Heading`, `Tocar` → `Play`, `Ver` → `Show`, `Proprio` → `Custom`, `cheio` → `filled` |
| `Interruptor` | `Switch` | `novo` → `new`, `desativado` → `disabled`, `ao_trocar` → `on_toggle` |
| `ItemDeMenu` | `MenuCommand` | `novo` → `new`, `icone` → `icon`, `atalho` → `shortcut`, `natureza` → `intent`, `marcado` → `checked`, `desativado` → `disabled`, `ao_escolher` → `on_choose` |
| `ItemDeNavegacao` | `NavItem` | `novo` → `new`, `contagem` → `count`, `nivel` → `level`, `estado` → `state`, `ao_clicar` → `on_click`, `ao_soltar` → `on_drop`, `ao_receber` → `on_receive` |
| `ItensArrastados` | `DraggedItems` |  |
| `Lado` | `Side` | `Esquerda` → `Left`, `Direita` → `Right`, `Cima` → `Up`, `Baixo` → `Down` |
| `Legenda` | `Captions` | `Oculta` → `Hidden`, `Visivel` → `Visible` |
| `LinhaDeAjuste` | `SettingRow` | `nova` → `new`, `ajuda` → `help`, `desativada` → `disabled`, `ao_trocar` → `on_toggle` |
| `Lugar` | `TileRect` | `indice` → `index`, `topo` → `top`, `largura` → `width`, `altura` → `height` |
| `MarcaDeSelecao` | `Checkbox` | `nova` → `new`, `desativada` → `disabled`, `ao_marcar` → `on_toggle` |
| `Marcacao` | `CheckState` | `Vazia` → `Empty`, `Parcial` → `Partial`, `Marcada` → `Checked`, `seguinte` → `next` |
| `Medidor` | `Meter` | `novo` → `new`, `ao_mudar` → `on_change` |
| `Menu` | `PopupMenu` | `novo` → `new`, `trocar_entradas` → `set_entries`, `aberto` → `is_open`, `abrir` → `open`, `abrir_em` → `open_at`, `fechar` → `close`, `alternador` → `toggler` |
| `ModoDeBusca` | `SearchBoxMode` | `Texto` → `Text`, `Inteligente` → `Smart` |
| `Moldura` | `WindowFrame` | `nova` → `new`, `na_barra` → `in_sidebar`, `ferramenta` → `tool`, `inspetor` → `inspector`, `por_cima` → `overlay`, `coluna_lateral` → `sidebar_column`, `coluna_do_inspetor` → `inspector_column`, `ao_recolher` → `on_collapse` |
| `Mosaico` | `Mosaic` | `com_acoes` → `with_actions`, `mostrar_colunas` → `show_columns`, `novo` → `new`, `arrastar_arquivos` → `drag_files`, `trocar_coluna` → `set_column_width`, `coluna` → `column_width`, `vista` → `view`, `trocar_vista` → `set_view`, `mostrar_legendas` → `show_captions`, `esperar` → `show_waiting`, `selecao` → `selection`, `trocar_selecao` → `set_selection`, `revelar` → `reveal`, `foto` → `photo`, `contagem` → `count`, `rolagem` → `scroll_offset`, `rolagem_maxima` → `max_scroll`, `rolar_ate` → `scroll_to`, `trocar_acervo` → `set_source`, `rearrumar` → `rearrange`, `excluir` → `remove`, `farejar` → `highlight_matches` |
| `Movimento` | `Motion` | `DoSistema` → `System`, `Completo` → `Full`, `Reduzido` → `Reduced` |
| `Murmurio` | `Murmuration` | `novo` → `new` |
| `Natureza` | `Intent` | `Comum` → `Normal`, `Apagar` → `Destructive` |
| `Ninhada` | `Brood` | `nova` → `new` |
| `NivelDaBarra` | `SidebarLevel` | `Primeiro` → `First`, `Segundo` → `Second` |
| `Onde` | `Host` | `Painel` → `Panel`, `Chassi` → `Chrome`, `Placa` → `Plate` |
| `Palco` | `Stage` | `novo` → `new` |
| `Paleta` | `Palette` | `nova` → `new` |
| `Placa` | `Plate` | `nova` → `new`, `no_canto` → `in_corner`, `acao` → `action` |
| `PontoDaImagem` | `ImagePoint` |  |
| `PorCima` | `Overlay` | `Nada` → `Nothing`, `Barra` → `Sidebar`, `Inspetor` → `Inspector` |
| `Preso` | `Attached` | `novo` → `new` |
| `Previa` | `Preview` | `nova` → `new`, `aberta` → `is_open`, `abrir` → `open`, `trocar_imagem` → `set_image`, `fechar` → `close` |
| `Procurou` | `Searched` | `texto` → `text`, `modo` → `mode` |
| `Progresso` | `ProgressBar` | `novo` → `new` |
| `Propriedade` | `PropertyRow` | `nova` → `new` |
| `Quadro` | `Tile` | `largura` → `width`, `altura` → `height`, `cor` → `color` |
| `Quebra` | `Breakpoint` | `Compacta` → `Compact`, `Estreita` → `Narrow`, `Media` → `Medium`, `Larga` → `Wide`, `da_largura` → `from_width` |
| `Ramo` | `Branch` | `novo` → `new` |
| `Resposta` | `DialogAnswer` | `Confirmou` → `Confirmed`, `Cancelou` → `Canceled` |
| `Rolagem` | `ScrollMetrics` | `posicao` → `position`, `visivel` → `visible` |
| `Segmentado` | `SegmentedControl` | `novo` → `new`, `opcao` → `option`, `opcao_com_icone` → `option_with_icon`, `desativado` → `disabled`, `ao_escolher` → `on_choose` |
| `Selecao` | `Selection` | `nenhuma` → `none`, `so` → `only`, `da_faixa` → `from_range`, `vazia` → `is_empty`, `quantos` → `len`, `contem` → `contains`, `faixas` → `ranges`, `juntar` → `add_range`, `tirar` → `remove` |
| `Seletor` | `Select` | `novo` → `new`, `exemplo` → `placeholder`, `escolhida` → `chosen`, `escolher` → `choose`, `mostrar_erro` → `show_error`, `desativar` → `disable`, `ativar` → `enable` |
| `Som` | `Playback` | `Tocando` → `Playing`, `Parado` → `Paused` |
| `SuperficieFlutuante` | `FloatingSurface` | `nova` → `new`, `desdobrar` → `unfold` |
| `Tamanho` | `ButtonSize` | `Medio` → `Medium`, `Grande` → `Large` |
| `Tecer` | `Weave` | `novo` → `new`, `raio` → `radius`, `fundo` → `background` |
| `Texto` | `Label` | `novo` → `new`, `mudo` → `silent`, `cor` → `color`, `cortado` → `truncated`, `cortado_no_meio` → `truncated_middle` |
| `TituloDeGrupo` | `GroupTitle` | `novo` → `new`, `onde` → `on` |
| `Trilha` | `Breadcrumbs` | `nova` → `new`, `anterior` → `ancestor` |
| `Trinado` | `TypingDots` | `novo` → `new` |
| `TrocouNumero` | `NumberChanged` |  |
| `Vazio` | `EmptyState` | `novo` → `new`, `acao` → `action` |
| `Visor` | `ImageViewer` | `novo` → `new`, `com_fundo` → `with_background`, `prender` → `attach`, `mostrar` → `show`, `tirar` → `clear`, `trocar_zoom` → `set_zoom`, `mostrar_inteira` → `fit`, `na_tela` → `on_screen`, `na_imagem` → `on_image`, `deslizante` → `zoom_slider` |
| `Vista` | `ViewMode` | `Mosaico` → `Mosaic`, `Grade` → `Grid`, `Lista` → `List` |

## `rookery::update`

| 0.2.0 | 0.3.0 | Inside it |
| :- | :- | :- |
| `NOME_DA_ASSINATURA` | `SIGNATURE_NAME` | |
| `NOME_DO_ANUNCIO` | `MANIFEST_NAME` | |
| `descrever` | `describe` | |
| `empacotar` | `package` | |
| `Ajustes` | `UpdateSettings` | `endereco` → `url`, `versao` → `version`, `chave` → `key` |
| `Andamento` | `UpdateStage` | `Baixando` → `Downloading`, `Extraindo` → `Extracting`, `Conferindo` → `Verifying`, `Gravando` → `Installing` |
| `Atualizador` | `Updater` | `novo` → `new`, `do_app` → `for_app`, `procurar` → `find`, `adiar` → `postpone`, `baixar` → `download`, `limpar_sobras` → `remove_leftovers`, `receber_texto` → `take_message` |
| `Erro` | `Error` | `EnderecoInvalido` → `InvalidUrl`, `VersaoInvalida` → `InvalidVersion`, `ChaveInvalida` → `InvalidKey`, `ForaDeUmApp` → `NotInsideApp`, `PastaProvisoria` → `TempFolder`, `AppMudouDeLugar` → `AppMoved`, `EmAndamento` → `AlreadyRunning`, `Cancelada` → `Canceled`, `SemResposta` → `NoResponse`, `Recusado` → `Rejected`, `RespostaGrande` → `ResponseTooLarge`, `AnuncioIlegivel` → `UnreadableManifest`, `AssinaturaInvalida` → `InvalidSignature`, `VersaoDiferente` → `VersionMismatch`, `DownloadCortado` → `DownloadCutShort`, `PacoteAdulterado` → `TamperedPackage`, `PacoteInvalido` → `InvalidPackage`, `OutroApp` → `DifferentApp`, `OutroDesenvolvedor` → `DifferentDeveloper`, `SeloQuebrado` → `BrokenSeal`, `DiscoSemTroca` → `DiskWithoutSwap`, `NaoReabriu` → `DidNotReopen`, `Programa` → `Program`, `Arquivo` → `File`, `o_que_fazer` → `next_step` |
| `Novidade` | `Release` | `versao` → `version`, `novidades` → `release_notes`, `tamanho` → `size` |
| `Ocasiao` | `Trigger` | `AoAbrir` → `OnLaunch`, `DeRotina` → `Scheduled` |
| `Procura` | `UpdateCheck` | `Nova` → `New`, `EmDia` → `UpToDate`, `Adiada` → `Postponed`, `CedoDemais` → `TooSoon`, `SemResposta` → `NoResponse` |
| `Pronta` | `Ready` | `trocar` → `swap` |
| `Trocada` | `Swapped` | `reabrir` → `reopen` |

Fields inside the variants:

| Type in 0.2.0 | Variant | Fields |
| :- | :- | :- |
| `Andamento` | `Baixando` → `Downloading` | `recebidos` → `received` |
| `Erro` | `Recusado` → `Rejected` | `codigo` → `code` |
| `Erro` | `RespostaGrande` → `ResponseTooLarge` | `limite` → `limit` |
| `Erro` | `VersaoDiferente` → `VersionMismatch` | `esperada` → `expected`, `recebida` → `received` |
| `Erro` | `DownloadCortado` → `DownloadCutShort` | `recebidos` → `received`, `esperados` → `expected` |
| `Erro` | `OutroApp` → `DifferentApp` | `esperado` → `expected`, `recebido` → `received` |
| `Erro` | `Programa` → `Program` | `nome` → `name`, `causa` → `cause` |
| `Erro` | `Arquivo` → `File` | `caminho` → `path`, `causa` → `cause` |
