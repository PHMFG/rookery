Mostra as peças do Rookery funcionando juntas e mede a memória e a velocidade.

`cargo run --release -p galeria` abre a janela. Na primeira vez, cria uma biblioteca de teste com 100 mil itens na pasta temporária do sistema.

- **Mosaico:** a biblioteca inteira. O campo de busca entende a linguagem do Rookery, como `gato tipo:imagem estrelas:5`.
- **Peças:** cada peça da interface, no claro e no escuro.
- **Moldura:** a barra lateral, a placa e o inspetor se arrumando pela largura da janela.

A tela acompanha o que outro programa grava. Com a janela aberta, rode em outro terminal:

```bash
cargo run --release -p galeria -- --so-criar --pasta "$TMPDIR/rookery-galeria/biblioteca" --itens 100300
```

`cargo xtask medir` monta o `.app` nessa mesma pasta, rola a tela sozinho por uns 20 segundos e mostra os números. Deixe a janela na frente enquanto ele roda: fora de foco, a GPUI desenha no máximo 30 quadros por segundo.

`cargo test -p galeria --test retratos -- --retratar` desenha as peças em imagens, sem abrir janela.

O app de teste não usa a pasta Documentos. O macOS veria cada compilação como um app novo e pediria permissão de novo.
