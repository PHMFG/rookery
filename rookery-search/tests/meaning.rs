use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use image::{Rgb, RgbImage};
use rookery_search::{
    Falta, Indice, Leitura, Modo, Motivo, ParaLer, Pesquisa, Resultado, Semelhante, ler, parecidos,
    pesquisar, por_em_dia, porque,
};
use rookery_store::{Autor, Biblioteca, ItemId, Leitor, Ordenacao, Ponto};
use tempfile::TempDir;

#[derive(Default)]
struct Falso {
    lidos: RefCell<BTreeMap<[u8; 16], Vec<Leitura>>>,
    semelhancas: RefCell<BTreeMap<[u8; 16], f32>>,
    enviados: Cell<usize>,
    sem_modelo: bool,
}

impl Falso {
    fn diz(&self, item: ItemId, semelhanca: f32) {
        self.semelhancas
            .borrow_mut()
            .insert(item.bytes(), semelhanca);
    }

    fn em_ordem(&self, quantos: usize, entre: Option<&[ItemId]>) -> Vec<Semelhante> {
        let mut achados: Vec<Semelhante> = self
            .semelhancas
            .borrow()
            .iter()
            .map(|(item, semelhanca)| Semelhante {
                item: ItemId::dos_bytes(*item),
                semelhanca: *semelhanca,
            })
            .filter(|achado| entre.is_none_or(|entre| entre.contains(&achado.item)))
            .collect();
        achados.sort_by(|um, outro| outro.semelhanca.total_cmp(&um.semelhanca));
        achados.truncate(quantos);
        achados
    }
}

impl Indice for Falso {
    fn procurar(
        &self,
        _frase: &str,
        quantos: usize,
        entre: Option<&[ItemId]>,
    ) -> Result<Vec<Semelhante>, Falta> {
        if self.sem_modelo {
            return Err(Falta::SemModelo);
        }
        Ok(self.em_ordem(quantos, entre))
    }

    fn parecidos(&self, _com: &ParaLer, quantos: usize) -> Result<Vec<Semelhante>, Falta> {
        Ok(self.em_ordem(quantos, None))
    }

    fn faltam(&self, itens: &[ItemId]) -> Result<Vec<ItemId>, Falta> {
        let lidos = self.lidos.borrow();
        Ok(itens
            .iter()
            .filter(|item| !lidos.contains_key(&item.bytes()))
            .copied()
            .collect())
    }

    fn guardar(&self, novos: &[ParaLer]) -> Result<(), Falta> {
        self.enviados.set(self.enviados.get() + novos.len());
        for novo in novos {
            let mut lidos = self.lidos.borrow_mut();
            let partes = lidos.entry(novo.item.bytes()).or_default();
            partes.retain(|parte| e_texto(parte) != e_texto(&novo.leitura));
            partes.push(novo.leitura.clone());
        }
        Ok(())
    }

    fn esquecer_descricao(&self, itens: &[ItemId]) -> Result<(), Falta> {
        for item in itens {
            if let Some(partes) = self.lidos.borrow_mut().get_mut(&item.bytes()) {
                partes.retain(|parte| !e_texto(parte));
            }
        }
        Ok(())
    }

    fn esquecer(&self, itens: &[ItemId]) -> Result<(), Falta> {
        let mut lidos = self.lidos.borrow_mut();
        for item in itens {
            lidos.remove(&item.bytes());
        }
        Ok(())
    }
}

const fn e_texto(leitura: &Leitura) -> bool {
    matches!(leitura, Leitura::Texto { .. })
}

const PESQUISA: Pesquisa = Pesquisa {
    modo: Modo::Tudo,
    ordenacao: Ordenacao::MaisNovos,
    quantos: 10,
    parecido: 0.5,
    pouco_parecido: 0.3,
};

struct Cena {
    raiz: TempDir,
    biblioteca: Biblioteca,
    indice: Falso,
    gato_escrito: ItemId,
    foto: ItemId,
    praia: ItemId,
    nota: ItemId,
}

impl Cena {
    fn nova() -> Self {
        let raiz = tempfile::tempdir().expect("a pasta é criada");
        let mut biblioteca =
            Biblioteca::abrir_ou_criar(raiz.path().join("biblioteca"), Autor::tela("teste"))
                .expect("a biblioteca é criada");
        let gato_escrito = foto(&mut biblioteca, raiz.path(), "gato na rua.png", 10);
        let dsc = foto(&mut biblioteca, raiz.path(), "DSC_0042.png", 90);
        let praia = foto(&mut biblioteca, raiz.path(), "praia.png", 170);
        let origem = raiz.path().join("receita.txt");
        std::fs::write(&origem, "bolo").expect("o arquivo é escrito");
        let nota = biblioteca
            .guardar(&origem)
            .expect("o arquivo é guardado")
            .item();
        let indice = Falso::default();
        indice.diz(gato_escrito, 0.9);
        indice.diz(dsc, 0.8);
        indice.diz(praia, 0.4);
        indice.diz(nota, 0.1);
        Self {
            raiz,
            biblioteca,
            indice,
            gato_escrito,
            foto: dsc,
            praia,
            nota,
        }
    }

    fn leitor(&self) -> Leitor {
        self.biblioteca.leitor().expect("a leitura abre")
    }

    fn procurar(&self, escrito: &str, modo: Modo) -> Resultado {
        let leitor = self.leitor();
        let escrito = ler(escrito, &[]).expect("a busca é lida");
        pesquisar(
            &leitor,
            &self.indice,
            &escrito,
            &Pesquisa { modo, ..PESQUISA },
        )
        .expect("a busca responde")
    }

    fn itens(&self, achados: &[rookery_search::Achado]) -> Vec<ItemId> {
        let leitor = self.leitor();
        achados
            .iter()
            .map(|achado| {
                leitor
                    .identificador(achado.entrada.ordem)
                    .expect("o item existe")
            })
            .collect()
    }
}

fn foto(biblioteca: &mut Biblioteca, raiz: &Path, nome: &str, tom: u8) -> ItemId {
    let origem = raiz.join(nome);
    RgbImage::from_pixel(30, 20, Rgb([tom, 80, 120]))
        .save(&origem)
        .expect("a imagem é escrita");
    biblioteca
        .guardar(&origem)
        .expect("a imagem é guardada")
        .item()
}

#[test]
fn significado_acha_o_que_o_nome_nao_diz_sem_repetir_o_que_o_nome_disse() {
    let cena = Cena::nova();
    let tudo = cena.procurar("gato", Modo::Tudo);
    assert_eq!(cena.itens(&tudo.achados), [cena.gato_escrito, cena.foto]);
    assert_eq!(cena.itens(&tudo.menos_parecidos), [cena.praia]);
    assert_eq!(tudo.achados[0].semelhanca, None);
    assert_eq!(tudo.achados[1].semelhanca, Some(0.8));
    let texto = cena.procurar("gato", Modo::Texto);
    assert_eq!(cena.itens(&texto.achados), [cena.gato_escrito]);
    let significado = cena.procurar("gato", Modo::Significado);
    assert_eq!(
        cena.itens(&significado.achados),
        [cena.gato_escrito, cena.foto]
    );
    assert_eq!(significado.achados[0].semelhanca, Some(0.9));
}

#[test]
fn o_que_nao_existe_na_biblioteca_nao_finge_ter_sido_achado() {
    let cena = Cena::nova();
    for item in [cena.gato_escrito, cena.foto, cena.praia, cena.nota] {
        cena.indice.diz(item, 0.12);
    }
    let resultado = cena.procurar("foguete", Modo::Tudo);
    assert!(resultado.achados.is_empty() && resultado.menos_parecidos.is_empty());
}

#[test]
fn filtros_e_lixeira_valem_tambem_para_o_significado() {
    let mut cena = Cena::nova();
    cena.biblioteca.etiquetar(&[cena.foto], &["casa"]).unwrap();
    let com_filtro = cena.procurar("gato tag:casa", Modo::Tudo);
    assert_eq!(cena.itens(&com_filtro.achados), [cena.foto]);
    assert!(com_filtro.menos_parecidos.is_empty());
    let sem = cena.procurar("gato -tag:casa", Modo::Tudo);
    assert_eq!(cena.itens(&sem.achados), [cena.gato_escrito]);
    cena.biblioteca.mandar_para_lixeira(&[cena.foto]).unwrap();
    let depois = cena.procurar("gato", Modo::Significado);
    assert_eq!(cena.itens(&depois.achados), [cena.gato_escrito]);
}

#[test]
fn sem_o_modelo_texto_e_filtros_continuam_e_a_falta_e_dita() {
    let mut cena = Cena::nova();
    cena.indice.sem_modelo = true;
    for modo in [Modo::Tudo, Modo::Significado] {
        let resultado = cena.procurar("gato", modo);
        assert_eq!(cena.itens(&resultado.achados), [cena.gato_escrito]);
        assert!(matches!(resultado.sem_significado, Some(Falta::SemModelo)));
    }
    for escrito in ["gato", "tipo:imagem", ""] {
        assert!(
            cena.procurar(escrito, Modo::Texto)
                .sem_significado
                .is_none()
        );
    }
    assert_eq!(cena.procurar("tipo:imagem", Modo::Tudo).achados.len(), 3);
}

#[test]
fn parecidos_nao_traz_o_proprio_item() {
    let cena = Cena::nova();
    let resultado = parecidos(&cena.leitor(), &cena.indice, cena.foto, &PESQUISA).unwrap();
    assert_eq!(cena.itens(&resultado.achados), [cena.gato_escrito]);
    assert_eq!(cena.itens(&resultado.menos_parecidos), [cena.praia]);
}

#[test]
fn a_explicacao_diz_de_onde_veio() {
    let mut cena = Cena::nova();
    cena.biblioteca
        .etiquetar(&[cena.praia], &["Gatos do mar"])
        .unwrap();
    cena.biblioteca.anotar(cena.nota, "para o gato").unwrap();
    let escrito = ler("GATO", &[]).unwrap();
    let motivo = |item| porque(&cena.leitor().ficha(item).unwrap(), &escrito);
    assert_eq!(motivo(cena.gato_escrito), Motivo::Nome);
    assert_eq!(motivo(cena.praia), Motivo::Etiqueta("Gatos do mar".into()));
    assert_eq!(motivo(cena.nota), Motivo::Nota);
    assert_eq!(motivo(cena.foto), Motivo::Conteudo);
}

#[test]
fn a_palavra_que_so_esta_na_anotacao_traz_a_foto_e_explica_por_que() {
    let mut cena = Cena::nova();
    let canto = Ponto::novo(0.9, 0.1).unwrap();
    cena.biblioteca
        .criar_anotacao(cena.foto, canto, "Aqui aparece a gralha")
        .unwrap();
    let achados = cena.procurar("gralha", Modo::Texto).achados;
    assert_eq!(cena.itens(&achados), [cena.foto]);
    let ficha = cena.leitor().ficha(cena.foto).unwrap();
    let escrito = ler("GRALHA", &[]).unwrap();
    assert_eq!(porque(&ficha, &escrito), Motivo::Anotacao);
}

#[test]
fn indice_fica_em_dia_lendo_so_o_que_mudou() {
    let mut cena = Cena::nova();
    let em_dia = |cena: &Cena, desde| {
        cena.indice.enviados.set(0);
        let ate = por_em_dia(&cena.leitor(), &cena.indice, desde).unwrap();
        (ate, cena.indice.enviados.get())
    };
    let (ate, enviados) = em_dia(&cena, None);
    assert_eq!(enviados, 4);
    assert_eq!(em_dia(&cena, None), (ate, 0));
    assert_eq!(em_dia(&cena, Some(ate)), (ate, 0));
    cena.biblioteca.renomear(cena.foto, "gata.png").unwrap();
    let (ate, enviados) = em_dia(&cena, Some(ate));
    assert_eq!(enviados, 0);
    cena.biblioteca
        .renomear(cena.nota, "Bolo de fubá.txt")
        .unwrap();
    let (ate, enviados) = em_dia(&cena, Some(ate));
    assert_eq!(enviados, 1);
    assert_eq!(
        cena.indice.lidos.borrow()[&cena.nota.bytes()],
        [Leitura::Texto {
            titulo: "Bolo de fubá".into(),
            texto: String::new(),
            arquivo: Some(cena.leitor().original(cena.nota).unwrap()),
        }]
    );
    let nova = cena.raiz.path().join("nova.png");
    RgbImage::from_pixel(8, 8, Rgb([1, 2, 3]))
        .save(&nova)
        .unwrap();
    let nova = Biblioteca::preparar(cena.biblioteca.pasta(), &nova).unwrap();
    cena.biblioteca.trocar_conteudo(cena.foto, &nova).unwrap();
    let (ate, enviados) = em_dia(&cena, Some(ate));
    assert_eq!(enviados, 1);
    cena.biblioteca.mandar_para_lixeira(&[cena.praia]).unwrap();
    let (ate, enviados) = em_dia(&cena, Some(ate));
    assert_eq!((enviados, cena.indice.lidos.borrow().len()), (0, 4));
    cena.biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    let (_, enviados) = em_dia(&cena, Some(ate));
    assert_eq!((enviados, cena.indice.lidos.borrow().len()), (0, 3));
}

#[test]
fn etiqueta_em_foto_manda_so_a_descricao_e_tirar_a_etiqueta_a_esquece() {
    let mut cena = Cena::nova();
    let ate = por_em_dia(&cena.leitor(), &cena.indice, None).unwrap();
    let foto = cena.foto.bytes();
    let partes = |cena: &Cena| cena.indice.lidos.borrow()[&foto].clone();
    assert!(matches!(partes(&cena)[..], [Leitura::Imagem(_)]));
    cena.indice.enviados.set(0);
    cena.biblioteca
        .etiquetar(&[cena.foto], &["bicho de estimação"])
        .unwrap();
    let ate = por_em_dia(&cena.leitor(), &cena.indice, Some(ate)).unwrap();
    assert_eq!(cena.indice.enviados.get(), 1);
    assert_eq!(
        partes(&cena)[1],
        Leitura::Texto {
            titulo: "DSC_0042".into(),
            texto: "bicho de estimação".into(),
            arquivo: None,
        }
    );
    cena.biblioteca
        .tirar_etiqueta(&[cena.foto], "bicho de estimação")
        .unwrap();
    por_em_dia(&cena.leitor(), &cena.indice, Some(ate)).unwrap();
    assert!(matches!(partes(&cena)[..], [Leitura::Imagem(_)]));
}
