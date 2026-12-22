Mostra as peças do Rookery funcionando e mede a memória e a velocidade.

`cargo run --release -p galeria` abre a janela. Na primeira vez, cria uma biblioteca de teste com 100 mil itens na pasta temporária do sistema.

`cargo xtask medir` monta o `.app` nessa mesma pasta, rola a tela sozinho por uns 20 segundos e mostra os números. Deixe a janela na frente enquanto ele roda: fora de foco, a GPUI desenha no máximo 30 quadros por segundo.

O app de teste não usa a pasta Documentos. O macOS veria cada compilação como um app novo e pediria permissão de novo.
