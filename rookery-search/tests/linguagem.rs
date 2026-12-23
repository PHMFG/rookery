use std::fs;
use std::path::Path;

use rookery_search::{Escrito, ler};
use rookery_store::{Autor, Avaliacao, Biblioteca, ItemId, Lugar, Pasta, Periodo, Regra, Tipo};

fn sem_pastas(escrito: &str) -> Escrito {
    ler(escrito, &[]).expect("a leitura funciona")
}

fn regras(escrito: &str) -> Vec<Regra> {
    let lido = sem_pastas(escrito);
    assert_eq!(lido.avisos, [], "{escrito}");
    lido.com_palavras().regras
}

#[test]
fn filtros_em_portugues_e_em_ingles_dizem_o_mesmo() {
    for (portugues, ingles) in [
        ("tipo:imagem", "type:image"),
        ("Etiqueta:rua", "tag:rua"),
        ("cor:azul", "color:blue"),
        ("avaliação:4", "rating:4"),
        ("maior:2mb", "larger:2mb"),
        ("menor:2mb", "smaller:2mb"),
        ("desde:2026", "since:2026"),
        ("até:hoje", "until:today"),
        ("sem:etiqueta", "without:tag"),
        ("formato:PNG", "format:png"),
    ] {
        assert_eq!(regras(portugues), regras(ingles), "{portugues}");
        assert_eq!(regras(portugues).len(), 1, "{portugues}");
    }
}

#[test]
fn palavras_filtros_e_negacoes_se_separam() {
    let lido = sem_pastas(r#"gato "ao sol" tipo:foto -tag:rua -cachorro"#);
    assert_eq!(lido.frase, "gato ao sol");
    assert_eq!(
        lido.palavras,
        [Regra::Texto("gato".into()), Regra::Frase("ao sol".into())]
    );
    assert_eq!(
        lido.so_filtros().regras,
        [
            Regra::Tipo(Tipo::Imagem),
            Regra::Nao(Box::new(Regra::EtiquetaSemAcento("rua".into()))),
            Regra::Nao(Box::new(Regra::Texto("cachorro".into()))),
        ]
    );
    assert_eq!(lido.filtros[1].escrito, "-tag:rua");
}

#[test]
fn dia_vira_comeco_e_fim() {
    let dia = Periodo::ler("2026-12-22").unwrap().unwrap();
    assert_eq!(
        regras("dia:2026-12-22"),
        [
            Regra::GuardadoDesde(dia.inicio),
            Regra::GuardadoAte(dia.fim)
        ]
    );
    assert!(matches!(
        &regras("-dia:hoje")[..],
        [Regra::Nao(dentro)] if matches!(&**dentro, Regra::Todas(duas) if duas.len() == 2)
    ));
}

#[test]
fn valor_que_nao_existe_vira_aviso_e_nao_filtra() {
    for errado in [
        "tipo:gato",
        "cor:azulado",
        "estrelas:9",
        "maior:grande",
        "desde:amanhã",
        "sem:nada",
        "em:casa",
        "pasta:Nenhuma",
        "tag:",
    ] {
        let lido = sem_pastas(errado);
        assert_eq!(lido.avisos.len(), 1, "{errado}");
        assert_eq!(lido.avisos[0].escrito, errado);
        assert!(!lido.avisos[0].dica.is_empty());
        assert_eq!(lido.com_palavras().regras, [], "{errado}");
    }
}

#[test]
fn o_que_so_parece_filtro_e_procurado_como_texto() {
    assert_eq!(regras("12:30"), [Regra::Texto("12:30".into())]);
    assert_eq!(regras("https://exemplo.com").len(), 1);
}

#[test]
fn lixeira_e_um_lugar() {
    assert_eq!(sem_pastas("em:lixeira").lugar, Lugar::Lixeira);
    assert_eq!(sem_pastas("gato").lugar, Lugar::Biblioteca);
}

struct Acervo {
    biblioteca: Biblioteca,
    itens: Vec<ItemId>,
}

fn acervo(raiz: &Path) -> Acervo {
    let mut biblioteca = Biblioteca::abrir_ou_criar(raiz.join("biblioteca"), Autor::tela("teste"))
        .expect("a biblioteca é criada");
    let itens = ["Gato preto.txt", "Gata ao Sol.md", "Pássaro.txt"]
        .iter()
        .map(|nome| {
            let origem = raiz.join(nome);
            fs::write(&origem, nome.repeat(40)).expect("o arquivo é escrito");
            biblioteca
                .guardar(&origem)
                .expect("o arquivo é guardado")
                .item()
        })
        .collect();
    Acervo { biblioteca, itens }
}

#[test]
fn a_busca_escrita_acha_o_que_deve_na_biblioteca() {
    let raiz = tempfile::tempdir().unwrap();
    let Acervo {
        mut biblioteca,
        itens,
    } = acervo(raiz.path());
    let viagem = biblioteca.criar_pasta("Viagem", None).unwrap();
    let italia = biblioteca.criar_pasta("Itália", Some(viagem)).unwrap();
    let outra = biblioteca.criar_pasta("Itália", None).unwrap();
    biblioteca.por_na_pasta(&itens[..1], italia).unwrap();
    biblioteca.por_na_pasta(&itens[1..2], outra).unwrap();
    biblioteca.etiquetar(&itens[..2], &["arte de rua"]).unwrap();
    biblioteca
        .avaliar(&itens[2..], Avaliacao::nova(4).unwrap())
        .unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let pastas: Vec<Pasta> = leitor.pastas().unwrap();
    for (escrito, esperado) in [
        ("gat", vec![1, 0]),
        ("gato preto", vec![0]),
        ("preto gato", vec![0]),
        (r#""preto gato""#, vec![]),
        ("passaro", vec![2]),
        ("-gato", vec![2, 1]),
        (r#"tag:"Arte de Rua" formato:md"#, vec![1]),
        ("tag:“arte de rua” -formato:.md", vec![0]),
        ("pasta:viagem", vec![0]),
        ("pasta:viagem/italia", vec![0]),
        ("sem:pasta", vec![2]),
        ("sem:etiqueta estrelas:4", vec![2]),
        ("estrelas:5", vec![]),
        ("dia:hoje", vec![2, 1, 0]),
        ("-dia:hoje", vec![]),
        ("até:ontem", vec![]),
        ("maior:500b menor:1kb", vec![1, 0]),
        ("tipo:imagem", vec![]),
        ("", vec![2, 1, 0]),
    ] {
        let lido = ler(escrito, &pastas).unwrap();
        assert_eq!(lido.avisos, [], "{escrito}");
        let achados = leitor.identificadores(&lido.com_palavras()).unwrap();
        let esperado: Vec<ItemId> = esperado.iter().map(|qual| itens[*qual]).collect();
        assert_eq!(achados, esperado, "{escrito}");
    }
}
