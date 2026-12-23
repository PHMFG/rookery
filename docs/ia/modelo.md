---
name: rookery
description: Monta apps em Rust para macOS com o Rookery, a base com janela, peças de interface, mosaico, biblioteca de arquivos, pesquisa, linha de comando e atualização. Use quando o projeto depende do pacote `rookery`, ou quando pedirem um app, uma tela ou uma CLI feita com o Rookery.
---

# Montar um app com o Rookery

O Rookery é uma biblioteca em Rust, só para macOS, feita sobre a GPUI. Os nomes das peças e das funções são em português: `Botao`, `Campo`, `ao_clicar`.

## Como trabalhar

1. Crie os arquivos de "Começar um app", mais abaixo, e rode `cargo check`. A primeira vez demora alguns minutos.
2. Ache a pasta dos guias. Eles vêm junto com a dependência, na mesma versão que o app usa:

   ```bash
   cargo metadata --format-version 1 | grep -o '[^"]*/rookery/Cargo.toml' | head -1 | sed 's|rookery/Cargo.toml|docs/publica|'
   ```

3. Leia `exemplo.md` inteiro. É um app completo, com leitura fora da linha da tela, busca, mosaico e prévia. Parta dele quando o pedido for parecido.
4. Antes de usar uma parte, leia inteiro o guia dela, na tabela abaixo.
5. Para conferir um nome, um tipo ou a lista de um `enum`, abra `referencia/` com o mesmo nome do guia, como `referencia/ui.md`. Ela sai do código e tem tudo o que o app pode usar. Não invente nome de função.
6. Rode `cargo check` a cada parte pronta, e não só no fim.

Sem a dependência baixada, leia os mesmos guias em {{endereco}}.

## Os guias

{{guias}}

Nos guias, cada pacote aparece com o próprio nome. No app, tudo vem por `rookery`: `rookery_ui::Botao` vira `rookery::ui::Botao`, e `rookery_store::Biblioteca` vira `rookery::store::Biblioteca`.

Nos exemplos, uma linha que começa com `# ` faz parte do código. Ao copiar, tire o `# `.

## O pacote `rookery`

{{comecar}}
