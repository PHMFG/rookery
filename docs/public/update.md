Procura uma versão nova do app no GitHub, baixa, confere quem assinou, troca o `.app` e abre a versão nova.

Cada app informa o endereço, a própria versão e a chave pública, mais a pasta onde o pacote guarda o que precisa lembrar.

```no_run
use std::ops::ControlFlow;
use std::time::SystemTime;

use rookery_update::{UpdateSettings, UpdateStage, Updater, Error, Trigger, UpdateCheck};

fn ao_abrir() -> Result<(), Error> {
    let ajustes = UpdateSettings {
        url: "https://github.com/dono/projeto",
        version: env!("CARGO_PKG_VERSION"),
        key: option_env!("CHAVE_DE_ATUALIZACAO").unwrap_or_default(),
    };
    let atualizador = Updater::new(&ajustes, "/pasta/do/app/atualizacao")?;
    let _pagina_que_estava_aberta = atualizador.take_message()?;
    atualizador.remove_leftovers()?;

    if let UpdateCheck::New(novidade) = atualizador.find(Trigger::OnLaunch, SystemTime::now())? {
        println!("{}: {}", novidade.version(), novidade.release_notes());
        let pronta = atualizador.download(&novidade, |andamento| {
            if let UpdateStage::Downloading { received: recebidos, total } = andamento {
                println!("{recebidos} de {total}");
            }
            ControlFlow::Continue(())
        })?;
        pronta.swap()?.reopen("pagina:42")?;
    }
    Ok(())
}
```

Todas as funções esperam o disco ou a internet. Chame em segundo plano, nunca na linha que desenha a tela. O pacote não conhece a interface.

## O que o app faz

| Quando | O que chamar |
| :- | :- |
| Ao abrir | `take_message`, para voltar à página de antes. Depois `remove_leftovers` e `find(Trigger::OnLaunch, …)` |
| A cada meia hora, com o app aberto | `find(Trigger::Scheduled, …)`. O pacote só usa a internet se a última procura tiver 23 horas |
| Clique em "Depois" | `postpone`. O aviso não volta até o dia virar no relógio da pessoa |
| Clique em "Atualizar e reabrir" | `download`, gravar o que a pessoa estava escrevendo, `swap`, `reopen` e fechar o app |

A novidade que `find` entrega diz a versão em `version`, o que mudou em `release_notes` e quantos bytes vão ser baixados em `size`.

`reopen` só agenda. A versão nova abre quando o app atual fechar, de qualquer jeito que ele feche.

`find` responde `NoResponse` quando não há internet, e isso não é um erro. Se ela devolver `Err`, registre no diagnóstico e não mostre à pessoa. Um `Err` de `download`, `swap` ou `reopen` aparece na tela: o texto do erro diz o que aconteceu, e `next_step` diz o próximo passo.

Para cancelar, devolva `ControlFlow::Break(())` no acompanhamento. Se a internet tiver parado, o cancelamento leva até 10 segundos.

## O que é conferido

1. O anúncio foi assinado com a chave do app. Sem isso, nada do que ele diz é usado.
2. A versão do anúncio é a da etiqueta do GitHub e é maior que a atual. Uma versão antiga, mesmo assinada, é recusada.
3. O arquivo tem o tamanho e a impressão digital que o anúncio diz.
4. O `.zip` tem só um `.app`, sem caminho nem atalho que saia dele.
5. O app novo tem o mesmo identificador do atual e a versão anunciada.
6. Se o app atual tem assinatura da Apple, o novo tem que estar inteiro e ser da mesma equipe.

Rascunhos e versões de teste são ignorados, tanto pela marca do GitHub quanto pelo número, como `1.0.0-beta.1`.

## A troca

A versão nova é montada em uma pasta escondida ao lado do app e gravada no disco. Então as duas trocam de lugar em uma operação só do macOS. Se o Mac desligar no meio, no lugar do app está a versão antiga ou a nova, inteira. A antiga só é apagada por `remove_leftovers`, na abertura seguinte.

Isso só existe em discos APFS, o padrão do Mac. Em outro formato, o pacote recusa a troca e não muda nada.

## Preparar uma versão

Uma vez, gere o par de chaves em uma pasta fora de qualquer repositório:

```bash
cargo xtask chave PASTA
```

- A **chave privada** fica protegida por senha. Guarde a chave e a senha em **dois lugares**. Se elas se perderem, os apps instalados não aceitam mais versões novas.
- A **chave pública** entra na montagem do app. No exemplo acima, ela vem da variável `CHAVE_DE_ATUALIZACAO`, para não ficar no repositório.

A cada versão, com o `.app` já assinado e aprovado pela Apple:

```bash
cargo xtask assinar Exemplo.app PASTA/atualizacao.key novidades.md PASTA_NOVA
```

O comando cria o `.zip`, o anúncio `atualizacao.json` e a assinatura `atualizacao.json.minisig`. Antes de assinar, ele abre o `.zip` com as mesmas regras do app.

O comando usa duas funções deste pacote, que também servem para outra ferramenta de publicação: `package` faz o `.zip`, e `describe` escreve o anúncio que vai ser assinado. `Updater::for_app` aponta para um `.app` que não é o que está rodando, para testar a troca.

Ponha os três arquivos na publicação do GitHub, com a etiqueta `v` mais a versão, como `v0.4.1`. Enquanto faltar o anúncio ou a assinatura, os apps continuam vendo a versão anterior. Um arquivo publicado nunca é trocado: se algo deu errado, publique a versão seguinte.
