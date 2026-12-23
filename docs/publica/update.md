Procura uma versão nova do app no GitHub, baixa, confere quem assinou, troca o `.app` e abre a versão nova.

Cada app informa o endereço, a própria versão e a chave pública, mais a pasta onde o pacote guarda o que precisa lembrar.

```no_run
use std::ops::ControlFlow;
use std::time::SystemTime;

use rookery_update::{Ajustes, Andamento, Atualizador, Erro, Ocasiao, Procura};

fn ao_abrir() -> Result<(), Erro> {
    let ajustes = Ajustes {
        endereco: "https://github.com/dono/projeto",
        versao: env!("CARGO_PKG_VERSION"),
        chave: option_env!("CHAVE_DE_ATUALIZACAO").unwrap_or_default(),
    };
    let atualizador = Atualizador::novo(&ajustes, "/pasta/do/app/atualizacao")?;
    let _pagina_que_estava_aberta = atualizador.receber_texto()?;
    atualizador.limpar_sobras()?;

    if let Procura::Nova(novidade) = atualizador.procurar(Ocasiao::AoAbrir, SystemTime::now())? {
        println!("{}: {}", novidade.versao(), novidade.novidades());
        let pronta = atualizador.baixar(&novidade, |andamento| {
            if let Andamento::Baixando { recebidos, total } = andamento {
                println!("{recebidos} de {total}");
            }
            ControlFlow::Continue(())
        })?;
        pronta.trocar()?.reabrir("pagina:42")?;
    }
    Ok(())
}
```

Todas as funções esperam o disco ou a internet. Chame em segundo plano, nunca na linha que desenha a tela. O pacote não conhece a interface.

## O que o app faz

| Quando | O que chamar |
| :- | :- |
| Ao abrir | `receber_texto`, para voltar à página de antes. Depois `limpar_sobras` e `procurar(Ocasiao::AoAbrir, …)` |
| A cada meia hora, com o app aberto | `procurar(Ocasiao::DeRotina, …)`. O pacote só usa a internet se a última procura tiver 23 horas |
| Clique em "Depois" | `adiar`. O aviso não volta até o dia virar no relógio da pessoa |
| Clique em "Atualizar e reabrir" | `baixar`, gravar o que a pessoa estava escrevendo, `trocar`, `reabrir` e fechar o app |

`reabrir` só agenda. A versão nova abre quando o app atual fechar, de qualquer jeito que ele feche.

`procurar` responde `SemResposta` quando não há internet, e isso não é um erro. Se ela devolver `Err`, registre no diagnóstico e não mostre à pessoa. Um `Err` de `baixar`, `trocar` ou `reabrir` aparece na tela: o texto do erro diz o que aconteceu, e `o_que_fazer` diz o próximo passo.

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

A versão nova é montada em uma pasta escondida ao lado do app e gravada no disco. Então as duas trocam de lugar em uma operação só do macOS. Se o Mac desligar no meio, no lugar do app está a versão antiga ou a nova, inteira. A antiga só é apagada por `limpar_sobras`, na abertura seguinte.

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

O comando usa duas funções deste pacote, que também servem para outra ferramenta de publicação: `empacotar` faz o `.zip`, e `descrever` escreve o anúncio que vai ser assinado. `Atualizador::do_app` aponta para um `.app` que não é o que está rodando, para testar a troca.

Ponha os três arquivos na publicação do GitHub, com a etiqueta `v` mais a versão, como `v0.4.1`. Enquanto faltar o anúncio ou a assinatura, os apps continuam vendo a versão anterior. Um arquivo publicado nunca é trocado: se algo deu errado, publique a versão seguinte.
