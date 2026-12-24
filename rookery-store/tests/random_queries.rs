mod common;

use std::collections::{BTreeSet, HashMap};

use common::{abrir, guardar_texto, pasta, texto};
use rookery_store::{
    Anotacao, Avaliacao, Biblioteca, Consulta, Ficha, ItemId, Juncao, Leitor, Lugar, Ordenacao,
    PastaId, Ponto, Regra, Tipo, simplificar,
};
use rusqlite::Connection;

const PEDACOS: [&str; 34] = [
    "a",
    "ab",
    "abc",
    "ção",
    "É",
    "céu",
    "\"",
    "\"\"",
    "'",
    "%",
    "_",
    "%%%",
    "a_c",
    "*",
    "^",
    "(",
    ")",
    "AND",
    "OR",
    "NOT",
    "NEAR",
    "-",
    "🐱",
    "🐱🐶",
    "🐱🐶🐭",
    "👨‍👩‍👧",
    "日本",
    "日本語",
    "Σίσυφος",
    "ß",
    "İstanbul",
    "\\",
    "col:um",
    "  ",
];
const ETIQUETAS: [&str; 6] = ["Céu", "ceu", "mar aberto", "🐱", "50%", "a\"b"];
const EXTENSOES: [&str; 5] = ["txt", "jpg", "mp4", "", "GLB"];

struct Acaso(u64);

impl Acaso {
    fn ate(&mut self, fim: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % fim
    }

    fn frase(&mut self, pedacos: usize) -> String {
        (0..1 + self.ate(pedacos))
            .map(|_| {
                let espaco = if self.ate(2) == 0 { " " } else { "" };
                format!("{}{espaco}", PEDACOS[self.ate(PEDACOS.len())])
            })
            .collect()
    }

    fn regra(&mut self, pastas: &[PastaId], fundo: usize) -> Regra {
        let varias = |acaso: &mut Self| {
            (0..acaso.ate(4))
                .map(|_| acaso.regra(pastas, fundo - 1))
                .collect()
        };
        match self.ate(if fundo == 0 { 13 } else { 19 }) {
            0 | 1 => Regra::Texto(self.frase(3)),
            2 => Regra::Frase(self.frase(3)),
            3 => Regra::Tipo(Tipo::TODOS[self.ate(7)]),
            4 => Regra::Formato(EXTENSOES[self.ate(5)].to_owned()),
            5 => {
                let nome = ETIQUETAS[self.ate(6)].to_owned();
                if self.ate(2) == 0 {
                    Regra::Etiqueta(nome)
                } else {
                    Regra::EtiquetaSemAcento(nome)
                }
            }
            6 => Regra::SemEtiqueta,
            7 => Regra::Pasta(pastas[self.ate(pastas.len())]),
            8 => Regra::SemPasta,
            9 => Regra::AvaliacaoMinima(
                Avaliacao::nova(self.ate(6) as u8).expect("o teste prepara o que precisa"),
            ),
            10 => Regra::BytesDesde([0, 2, 5, u64::MAX][self.ate(4)]),
            11 => Regra::BytesAte([0, 2, 5, u64::MAX][self.ate(4)]),
            12 => Regra::GuardadoAte(i64::MAX),
            13..=15 => Regra::Nao(Box::new(self.regra(pastas, fundo - 1))),
            16 => Regra::Todas(varias(self)),
            _ => Regra::Alguma(varias(self)),
        }
    }
}

fn dentro_de(pasta: PastaId, alvo: PastaId, maes: &HashMap<PastaId, Option<PastaId>>) -> bool {
    let mut atual = Some(pasta);
    for _ in 0..=maes.len() {
        match atual {
            Some(presente) if presente == alvo => return maes.contains_key(&alvo),
            Some(presente) => atual = maes.get(&presente).copied().flatten(),
            None => return false,
        }
    }
    false
}

fn combina(regra: &Regra, ficha: &Ficha, maes: &HashMap<PastaId, Option<PastaId>>) -> bool {
    let conteudo = simplificar(&format!(
        "{}\n{}\n{}",
        ficha.nome,
        ficha.nota,
        ficha.etiquetas.join("\n")
    ));
    let tem = |trecho: &str| {
        let na_anotacao = |anotacao: &Anotacao| simplificar(&anotacao.texto).contains(trecho);
        conteudo.contains(trecho) || ficha.anotacoes.iter().any(na_anotacao)
    };
    match regra {
        Regra::Texto(texto) => simplificar(texto).split_whitespace().all(tem),
        Regra::Frase(frase) => tem(&simplificar(frase)),
        Regra::Tipo(tipo) => ficha.tipo == *tipo,
        Regra::Formato(formato) => ficha.formato == formato.to_lowercase(),
        Regra::Etiqueta(nome) => ficha
            .etiquetas
            .iter()
            .any(|etiqueta| etiqueta.to_lowercase() == nome.to_lowercase()),
        Regra::EtiquetaSemAcento(nome) => ficha
            .etiquetas
            .iter()
            .any(|etiqueta| simplificar(etiqueta) == simplificar(nome)),
        Regra::SemEtiqueta => ficha.etiquetas.is_empty(),
        Regra::Pasta(alvo) => ficha
            .pastas
            .iter()
            .any(|pasta| dentro_de(*pasta, *alvo, maes)),
        Regra::SemPasta => ficha.pastas.is_empty(),
        Regra::AvaliacaoMinima(minima) => ficha.avaliacao >= *minima,
        Regra::BytesDesde(bytes) => ficha.bytes >= *bytes,
        Regra::BytesAte(bytes) => ficha.bytes <= *bytes,
        Regra::GuardadoDesde(quando) => ficha.guardado_em >= *quando,
        Regra::GuardadoAte(quando) => ficha.guardado_em <= *quando,
        Regra::Nao(regra) => !combina(regra, ficha, maes),
        Regra::Todas(regras) => regras.iter().all(|regra| combina(regra, ficha, maes)),
        Regra::Alguma(regras) => regras.iter().any(|regra| combina(regra, ficha, maes)),
        Regra::PertoDaCor(_) => true,
    }
}

fn acervo(biblioteca: &mut Biblioteca, acaso: &mut Acaso) -> (Vec<ItemId>, Vec<PastaId>) {
    let mut pastas: Vec<PastaId> = Vec::new();
    for numero in 0..8 {
        let mae = (numero > 1).then(|| pastas[acaso.ate(pastas.len())]);
        pastas.push(
            biblioteca
                .criar_pasta(&format!("p{numero}"), mae)
                .expect("o teste prepara o que precisa"),
        );
    }
    let meio = Ponto::novo(0.5, 0.5).expect("o ponto cai na imagem");
    let itens: Vec<ItemId> = (0..40)
        .map(|numero| {
            let extensao = EXTENSOES[acaso.ate(5)];
            let item = guardar_texto(
                biblioteca,
                &format!("provisorio.{extensao}"),
                &"x".repeat(numero % 7),
            );
            let nome = acaso.frase(5);
            let _ = biblioteca.renomear(item, &nome);
            if acaso.ate(2) == 0 {
                biblioteca
                    .anotar(item, &acaso.frase(5))
                    .expect("o teste prepara o que precisa");
            }
            for _ in 0..acaso.ate(3) {
                let _ = biblioteca.criar_anotacao(item, meio, &acaso.frase(4));
                biblioteca
                    .etiquetar(&[item], &[ETIQUETAS[acaso.ate(6)]])
                    .expect("o teste prepara o que precisa");
                biblioteca
                    .por_na_pasta(&[item], pastas[acaso.ate(8)])
                    .expect("o teste prepara o que precisa");
            }
            let estrelas =
                Avaliacao::nova(acaso.ate(6) as u8).expect("o teste prepara o que precisa");
            biblioteca
                .avaliar(&[item], estrelas)
                .expect("o teste prepara o que precisa");
            item
        })
        .collect();
    let _ = biblioteca.apagar_pasta(pastas[acaso.ate(8)]);
    biblioteca
        .mandar_para_lixeira(&itens[..5])
        .expect("o teste prepara o que precisa");
    (itens, pastas)
}

#[test]
fn toda_consulta_responde_o_mesmo_que_olhar_item_por_item() {
    std::thread::scope(|linhas| {
        for semente in 1..=6_u64 {
            linhas.spawn(move || {
                let dentro = pasta();
                let mut acaso = Acaso(semente.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                let mut biblioteca = abrir(dentro.path());
                let (itens, pastas) = acervo(&mut biblioteca, &mut acaso);
                let leitor = biblioteca.leitor().unwrap();
                let fichas: Vec<Ficha> = itens
                    .iter()
                    .map(|item| leitor.ficha(*item).unwrap())
                    .collect();
                let maes = leitor
                    .pastas()
                    .unwrap()
                    .iter()
                    .map(|pasta| (pasta.id, pasta.mae))
                    .collect();
                let mut parciais = 0;
                for _ in 0..2_500 {
                    let juncao = [Juncao::Todas, Juncao::Qualquer][acaso.ate(2)];
                    let lugar = [Lugar::Biblioteca, Lugar::Lixeira][usize::from(acaso.ate(5) == 0)];
                    let regras: Vec<Regra> = (0..1 + acaso.ate(3))
                        .map(|_| acaso.regra(&pastas, 3))
                        .collect();
                    let esperados: BTreeSet<[u8; 16]> = fichas
                        .iter()
                        .filter(|ficha| ficha.lixeira_em.is_some() == (lugar == Lugar::Lixeira))
                        .filter(|ficha| match juncao {
                            Juncao::Todas => regras.iter().all(|r| combina(r, ficha, &maes)),
                            Juncao::Qualquer => regras.iter().any(|r| combina(r, ficha, &maes)),
                        })
                        .map(|ficha| ficha.id.bytes())
                        .collect();
                    let consulta = Consulta {
                        regras,
                        juncao,
                        lugar,
                        ..Consulta::default()
                    };
                    let achados: BTreeSet<[u8; 16]> = leitor
                        .identificadores(&consulta)
                        .unwrap()
                        .into_iter()
                        .map(ItemId::bytes)
                        .collect();
                    assert_eq!(achados.len(), leitor.contar(&consulta).unwrap());
                    parciais += usize::from(!achados.is_empty() && achados.len() < 35);
                    if achados != esperados {
                        let nomes: Vec<_> = fichas
                            .iter()
                            .filter(|ficha| {
                                achados.contains(&ficha.id.bytes())
                                    != esperados.contains(&ficha.id.bytes())
                            })
                            .map(|ficha| (&ficha.nome, &ficha.nota, &ficha.etiquetas))
                            .collect();
                        panic!("{consulta:?}\ndiferem em {nomes:?}");
                    }
                }
                assert!(parciais > 500, "só {parciais} consultas escolheram algo");
            });
        }
    });
}

fn com_um_item() -> (tempfile::TempDir, Biblioteca, ItemId) {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "gato preto.txt", "um");
    (dentro, biblioteca, item)
}

#[test]
fn texto_colado_muito_longo_e_procurado_sem_falhar() {
    let (_dentro, biblioteca, _) = com_um_item();
    let longo = "gato preto ".repeat(1_500);
    let resposta = biblioteca
        .leitor()
        .unwrap()
        .contar(&Consulta::default().com(Regra::Texto(longo)));
    assert!(matches!(resposta, Ok(1)), "{resposta:?}");
}

#[test]
fn texto_com_caractere_nulo_nao_derruba_a_busca() {
    let (_dentro, biblioteca, _) = com_um_item();
    let resposta = biblioteca
        .leitor()
        .unwrap()
        .contar(&Consulta::default().com(Regra::Texto("gato\0preto".into())));
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn muitas_regras_e_muitos_naos_respondem() {
    let (_dentro, biblioteca, _) = com_um_item();
    let leitor = biblioteca.leitor().unwrap();
    let muitos: Vec<Regra> = (0..2_000)
        .map(|numero| Regra::Etiqueta(format!("etiqueta {numero}")))
        .collect();
    let alguma = leitor.contar(&Consulta::default().com(Regra::Alguma(muitos)));
    assert!(matches!(alguma, Ok(0)), "{alguma:?}");
}

#[test]
fn uma_pesquisa_salva_ilegivel_nao_esconde_as_outras() {
    let (dentro, mut biblioteca, _) = com_um_item();
    biblioteca
        .salvar_consulta("boa", &Consulta::default())
        .unwrap();
    Connection::open(dentro.path().join("rookery.db"))
        .unwrap()
        .execute(
            "INSERT INTO consulta_salva (id, nome, consulta)
             VALUES (randomblob(16), 'de um app mais novo', '{\"regras\":[{\"com_rosto\":1}]}')",
            [],
        )
        .unwrap();
    let resposta = biblioteca.leitor().unwrap().consultas_salvas();
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn pesquisa_salva_e_sempre_lida_de_volta() {
    let (_dentro, mut biblioteca, _) = com_um_item();
    let funda = (0..200).fold(Regra::SemPasta, |regra, _| Regra::Nao(Box::new(regra)));
    let consulta = Consulta::default().com(funda);
    if biblioteca.salvar_consulta("funda", &consulta).is_ok() {
        let resposta = biblioteca.leitor().unwrap().consultas_salvas();
        assert!(resposta.is_ok(), "{resposta:?}");
    }
}

#[test]
fn nome_com_acento_fica_no_lugar_certo_da_ordem_alfabetica() {
    let (dentro, mut biblioteca, gato) = com_um_item();
    let fora = pasta();
    let agua = biblioteca
        .guardar(&texto(fora.path(), "Água.txt", "2"))
        .unwrap()
        .item();
    let zebra = biblioteca
        .guardar(&texto(fora.path(), "zebra.txt", "3"))
        .unwrap()
        .item();
    let consulta = Consulta {
        ordenacao: Ordenacao::Nome,
        ..Consulta::default()
    };
    let ordem = Leitor::abrir(dentro.path())
        .unwrap()
        .identificadores(&consulta)
        .unwrap();
    assert_eq!(ordem, [agua, gato, zebra]);
}
