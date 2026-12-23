use crate::programa::{Argumento, Comando, OPCOES_GERAIS, Opcao, Programa};
use crate::{Codigo, tabela};

impl Programa {
    pub(crate) fn ajuda(&self) -> String {
        let comandos: Vec<_> = self
            .comandos
            .iter()
            .map(|comando| (comando.nome, comando.resumo.to_owned()))
            .collect();
        let codigos: Vec<_> = Codigo::TODOS
            .iter()
            .map(|codigo| (codigo.numero().to_string(), codigo.quando().to_owned()))
            .collect();
        let codigos: Vec<_> = codigos
            .iter()
            .map(|(numero, quando)| (numero.as_str(), quando.clone()))
            .collect();
        format!(
            "{} {}\n{}\n\nUso: {} <comando> [opções]\n\nComandos\n{}\n\nOpções de todos\n{}\n\n\
             Código de saída\n{}\n\nExemplo\n  {}\n\nVeja um comando com `{} <comando> --help`.",
            self.nome,
            self.versao,
            self.resumo,
            self.nome,
            tabela(&comandos),
            opcoes(&OPCOES_GERAIS),
            tabela(&codigos),
            self.exemplo(),
            self.nome,
        )
    }

    fn exemplo(&self) -> String {
        self.comandos
            .iter()
            .flat_map(|comando| comando.exemplos)
            .next()
            .map(|exemplo| (*exemplo).to_owned())
            .unwrap_or_default()
    }

    pub(crate) fn ajuda_do_comando(&self, comando: &Comando) -> String {
        let argumentos: String = comando.argumentos.iter().map(escrever_argumento).collect();
        let proprias = if comando.opcoes.is_empty() {
            String::new()
        } else {
            format!("\n\nOpções\n{}", opcoes(comando.opcoes))
        };
        let explicados: Vec<_> = comando
            .argumentos
            .iter()
            .map(|argumento| (argumento.nome, argumento.resumo.to_owned()))
            .collect();
        let explicados = if explicados.is_empty() {
            String::new()
        } else {
            format!("\n\nO que informar\n{}", tabela(&explicados))
        };
        format!(
            "{}\n\nUso: {} {}{argumentos} [opções]{explicados}{proprias}\n\nOpções de todos\n{}\n\nExemplos\n  {}",
            comando.resumo,
            self.nome,
            comando.nome,
            opcoes(&OPCOES_GERAIS),
            comando.exemplos.join("\n  "),
        )
    }
}

fn escrever_argumento(argumento: &Argumento) -> String {
    if argumento.obrigatorio {
        format!(" <{}>", argumento.nome)
    } else {
        format!(" [{}]", argumento.nome)
    }
}

fn opcoes(lista: &[Opcao]) -> String {
    let escritas: Vec<_> = lista
        .iter()
        .map(|opcao| {
            let valor = opcao
                .valor
                .map(|valor| format!(" <{valor}>"))
                .unwrap_or_default();
            (format!("--{}{valor}", opcao.nome), opcao.resumo.to_owned())
        })
        .collect();
    let linhas: Vec<_> = escritas
        .iter()
        .map(|(nome, resumo)| (nome.as_str(), resumo.clone()))
        .collect();
    tabela(&linhas)
}
