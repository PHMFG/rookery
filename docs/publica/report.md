Guarda, no próprio Mac, o ponto em que um app caiu. Nada é enviado.

```no_run
use rookery_report::{Identidade, instalar, pasta_do_usuario};

let identidade = Identidade {
    app: "galeria".into(),
    versao: env!("CARGO_PKG_VERSION").into(),
};
if let Some(pasta) = pasta_do_usuario() {
    instalar(identidade, pasta);
}
```

Chame `instalar` na primeira linha do app. Cada relato tem a versão, o arquivo e a linha do código e a sequência de funções. A mensagem da queda fica de fora, porque pode citar o nome de um arquivo da pessoa. Ficam guardados os dez últimos, e `ler` devolve todos, do mais novo para o mais antigo.

`tentar` roda um trecho que pode cair sem levar o app junto, como abrir uma imagem estragada, e responde `None`. Uma queda dentro dele não vira relato.

```
use rookery_report::tentar;

assert_eq!(tentar(|| 2 + 2), Some(4));
```
