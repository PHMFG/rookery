Guarda, no próprio Mac, o ponto em que um app caiu. Nada é enviado.

```no_run
use rookery_report::{AppIdentity, install, user_folder};

let identidade = AppIdentity {
    app: "galeria".into(),
    version: env!("CARGO_PKG_VERSION").into(),
};
if let Some(pasta) = user_folder() {
    install(identidade, pasta);
}
```

Chame `install` na primeira linha do app. Cada relato tem a versão, o arquivo e a linha do código e a sequência de funções. A mensagem da queda fica de fora, porque pode citar o nome de um arquivo da pessoa. Ficam guardados os dez últimos, e `read_reports` devolve todos, do mais novo para o mais antigo.

`catch_panic` roda um trecho que pode cair sem levar o app junto, como abrir uma imagem estragada, e responde `None`. Uma queda dentro dele não vira relato.

```
use rookery_report::catch_panic;

assert_eq!(catch_panic(|| 2 + 2), Some(4));
```
