---
name: rookery
description: Monta apps em Rust para macOS com o Rookery, a base com janela, peças de interface, mosaico, biblioteca de arquivos, pesquisa, linha de comando e atualização. Use quando o projeto depende do pacote `rookery`, ou quando pedirem um app, uma tela ou uma CLI feita com o Rookery.
---

# Montar um app com o Rookery

O Rookery é uma biblioteca em Rust, só para macOS, feita sobre a GPUI. Os nomes das peças e das funções são em português: `Button`, `TextField`, `ao_clicar`.

Esta skill é da versão {{versao}} do Rookery. Se o app usa outra, valem os guias que vêm com a dependência dele.

## Como trabalhar

1. Crie os arquivos de "Começar um app", mais abaixo, e rode `cargo check`. A primeira vez demora alguns minutos.
2. Ache a pasta dos guias. Eles vêm junto com a dependência, na mesma versão que o app usa:

   ```bash
   cargo metadata --format-version 1 | grep -o '[^"]*/rookery/Cargo.toml' | head -1 | sed 's|rookery/Cargo.toml|{{pasta}}|'
   ```

3. Leia `exemplo.md` inteiro. É um app completo, com leitura e gravação fora da linha da tela, busca, mosaico, prévia e lixeira. Parta dele quando o pedido for parecido.
4. Antes de usar uma parte, leia inteiro o guia dela, na tabela abaixo.
5. Para conferir um nome, um tipo ou a lista de um `enum`, abra `{{referencia}}/` com o mesmo nome do guia, como `{{referencia}}/ui.md`. Ela sai do código e traz os nomes públicos com os tipos. Não invente nome de função.
6. Rode `cargo check` a cada parte pronta, e não só no fim.
7. Teste o que a pessoa faz na tela e olhe uma foto de cada tela, no claro e no escuro. Compilar não prova que a tela está certa. O guia `testes.md` traz o código pronto.

Sem a dependência baixada, leia os mesmos guias em {{endereco}}.

## Os guias

{{guias}}

Nos guias, cada pacote aparece com o próprio nome. No app, tudo vem por `rookery`: `rookery_ui::Button` vira `rookery::ui::Button`, e `rookery_store::Library` vira `rookery::store::Library`.

Nos exemplos, uma linha que começa com `# ` faz parte do código. Ao copiar, tire o `# `.

## O pacote `rookery`

{{comecar}}
