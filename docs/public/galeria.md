Mostra as peças do Rookery funcionando juntas e mede a memória e a velocidade.

Para ler o código de um app pequeno, veja o guia `exemplo.md`. O código da galeria é maior, porque também mede e desenha as imagens da documentação.

`cargo run --release -p galeria` abre a janela. Na primeira vez, cria uma biblioteca de teste com 100 mil itens na pasta temporária do sistema.

- **Mosaico:** a biblioteca inteira, em mosaico, em grade ou em lista, com o tamanho das miniaturas ajustável. O campo de busca entende a linguagem do Rookery, como `gato tipo:imagem estrelas:5`.
- **Peças:** cada peça da interface, no claro e no escuro.
- **Movimentos:** os 32 movimentos do livro, um por quadro. "Repetir" mostra de novo; nos que respondem à mão, o quadro diz o que fazer. `--movimentos` abre direto nessa vista.
- **Imagem:** uma imagem com zoom e duas anotações. O botão Anotar e um clique na imagem põem mais uma. `--imagem` abre direto nessa vista.
- **Moldura:** a barra lateral, a placa e o inspetor se arrumando pela largura da janela.

A tela acompanha o que outro programa grava. Com a janela aberta, rode em outro terminal:

```bash
cargo run --release -p galeria -- --so-criar --pasta "$TMPDIR/rookery-galeria/biblioteca" --itens 100300
```

`cargo xtask medir` monta o `.app` nessa mesma pasta, rola a tela sozinho, troca o tema, recarrega as fotos e muda de vista por uns 35 segundos, e mostra os números. Deixe a janela na frente enquanto ele roda: fora de foco, a GPUI desenha no máximo 30 quadros por segundo.

`cargo test -p galeria --test theme -- --conferir` abre uma janela do macOS que nunca aparece na tela, troca a aparência do app e confere se o tema acompanha.

`cargo test -p galeria --test portraits -- --retratar` desenha as peças em imagens, sem abrir janela. Na pasta `tiras`, cada movimento vira uma tira de quadros, no claro e no escuro. Para fazer só algumas, diga parte do nome: `TIRA=salto`.

`cargo test --profile rapido -p galeria --test portraits -- --cronometrar` mede, também sem janela, quanto o processador gasta para montar cada quadro dos movimentos maiores.

`-- --cronometrar-visor`, no mesmo comando, abre duas imagens grandes, compara o tamanho real com o original, ponto por ponto, e mede o tempo e a memória do zoom.

O app de teste não usa a pasta Documentos. O macOS veria cada compilação como um app novo e pediria permissão de novo.
