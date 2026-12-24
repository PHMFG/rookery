# Dependências

Tudo o que o Rookery usa de fora, o que resolve e por que não vale escrever em casa. `cargo xtask documentacao` recusa uma dependência que não está aqui.

| Pacote | O que resolve | Por que não em casa |
| :- | :- | :- |
| `gpui`, `gpui_platform` | Desenha a interface na placa de vídeo, em Rust | É o motor de um editor inteiro. Está preso em uma versão exata, porque ainda muda muito |
| `rusqlite` | O banco da biblioteca, com pesquisa por texto e desfazer | O SQLite é o banco mais testado que existe. Vai embutido, para ser igual em todos os Macs |
| `image` | Abre e reduz JPEG, PNG, WebP e GIF | Ler arquivo de imagem com erro é fonte de falha de segurança |
| `moxcms` | Converte para sRGB a foto que vem em outro perfil de cor, como o Display P3 do iPhone | Já vinha com a `image`, que lê o perfil do arquivo e não o aplica. São muitos tipos de perfil, e ler um arquivo estragado é fonte de falha. Só no pacote `rookery-preview` |
| `gif` | Grava os movimentos animados da documentação, guardando só o que mudou em cada quadro | Já vinha com a `image`, que não deixa escolher isso. Só no gravador de imagens da `galeria` |
| `blake3` | A impressão digital de cada arquivo | Criptografia não se escreve em casa |
| `rustix` | Espaço livre no disco, gravação firme e troca atômica | Evita `unsafe` no nosso código |
| `uuid` | Identificadores que nunca se repetem, em ordem de criação | Pequeno e padrão |
| `unicode-normalization` | Tira o acento para a pesquisa | As tabelas do Unicode mudam todo ano |
| `serde`, `serde_json` | Pesquisas salvas, relatos e respostas da CLI em JSON | Padrão em Rust |
| `ureq` | Baixa a versão nova por HTTPS | HTTPS tem casos demais |
| `rustls` | O servidor de mentira dos testes de atualização | Só nos testes |
| `minisign-verify` | Confere a assinatura de uma versão nova | Criptografia não se escreve em casa. Não traz nada junto |
| `minisign` | Gera a chave e assina uma versão | Só na ferramenta de publicação e nos testes |
| `zip` | Abre o pacote da versão nova | Recusa caminhos e atalhos feitos para enganar |
| `semver` | Diz qual versão é maior | Regra pública, com detalhes fáceis de errar |
| `jiff` | O dia no relógio da pessoa, para o "Depois" | Fuso e horário de verão |
| `candle-core`, `candle-nn` | Rodam o modelo da pesquisa por significado na placa de vídeo do Mac | São a base de contas para redes neurais em Rust. Só entram no programa `rookery-indexer`, nunca no app |
| `objc2` | Solta a memória da placa de vídeo depois de cada leitura | Fala com o macOS sem `unsafe` nosso. Só no programa `rookery-indexer` |
| `objc2-app-kit` | Lê o ajuste "Reduzir movimento" do macOS | É a única função que o sistema oferece para isso, e o pacote já vinha com a `gpui`. A chamada é segura: nada de `unsafe` nosso |
| `objc2-quick-look-thumbnailing`, `objc2-pdf-kit` | A prévia de HEIC, vídeo e PDF, e o texto do PDF | Os decodificadores já estão no macOS e são atualizados com ele. Só no pacote `rookery-macos` |
| `block2`, `objc2-foundation`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-uniform-type-identifiers` | Os tipos que as chamadas acima pedem | Vêm junto com elas. Só no pacote `rookery-macos` |
| `imagesize` | A medida de uma foto HEIC, AVIF ou TIFF sem abrir a imagem | São muitos formatos, e não traz nada junto |
| `base64` | A textura escrita dentro de um arquivo glTF | Já vinha com outros pacotes |
| `sha2` | Confere se os arquivos do modelo são os publicados | O modelo é publicado com essa soma. Criptografia não se escreve em casa |
| `tempfile` | Pastas que somem sozinhas | Nos testes |
