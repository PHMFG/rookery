use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use rookery_indexer::Cliente;
use rookery_search::{
    Achado, Falta, Modo, Pesquisa, Resultado, ler, parecidos, pesquisar, por_em_dia,
};
use rookery_store::{Autor, Biblioteca, ItemId, Leitor};
use tempfile::TempDir;

const PROGRAMA: &str = env!("CARGO_BIN_EXE_rookery-indexer-falso");
const PACIENCIA: Duration = Duration::from_secs(30);
const VERDE: [u8; 3] = [10, 200, 10];
const VERMELHO: [u8; 3] = [200, 10, 10];

struct Cena {
    raiz: TempDir,
    biblioteca: Biblioteca,
    indice: Cliente,
}

impl Cena {
    fn nova() -> Self {
        let raiz = tempfile::tempdir().expect("a pasta é criada");
        let pasta = raiz.path().join("biblioteca");
        let modelo = raiz.path().join("modelo");
        fs::create_dir(&modelo).expect("o modelo de teste é criado");
        let biblioteca = Biblioteca::abrir_ou_criar(&pasta, Autor::tela("teste"))
            .expect("a biblioteca é criada");
        let indice = Cliente::novo(&pasta, &modelo)
            .com_programa(PROGRAMA)
            .com_descanso(Duration::from_secs(5));
        Self {
            raiz,
            biblioteca,
            indice,
        }
    }

    fn modelo(&self) -> PathBuf {
        self.raiz.path().join("modelo")
    }

    fn foto(&mut self, nome: &str, cor: [u8; 3], largura: u32) -> ItemId {
        let origem = self.raiz.path().join(nome);
        RgbImage::from_pixel(largura, 48, Rgb(cor))
            .save(&origem)
            .expect("a imagem é escrita");
        self.biblioteca
            .guardar(&origem)
            .expect("a imagem é guardada")
            .item()
    }

    fn leitor(&self) -> Leitor {
        self.biblioteca.leitor().expect("a leitura abre")
    }

    fn em_dia(&self) {
        por_em_dia(&self.leitor(), &self.indice, None).expect("o índice recebe os itens");
        let fim = Instant::now() + PACIENCIA;
        while self.indice.situacao().expect("o programa responde").na_fila > 0 {
            assert!(Instant::now() < fim, "a fila demorou demais");
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn procurar(&self, escrito: &str) -> Resultado {
        let escrito = ler(escrito, &[]).expect("a busca é lida");
        pesquisar(
            &self.leitor(),
            &self.indice,
            &escrito,
            &Pesquisa {
                modo: Modo::Significado,
                ..Pesquisa::default()
            },
        )
        .expect("a busca responde")
    }

    fn itens(&self, achados: &[Achado]) -> Vec<ItemId> {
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

    fn leituras(&self) -> usize {
        fs::read_to_string(self.modelo().join("leituras"))
            .unwrap_or_default()
            .lines()
            .count()
    }
}

#[test]
fn a_foto_sem_nome_e_achada_pelo_que_mostra() {
    let mut cena = Cena::nova();
    let gato = cena.foto("IMG_0042.png", VERDE, 64);
    let carro = cena.foto("IMG_0043.png", VERMELHO, 64);
    cena.em_dia();
    assert_eq!(cena.itens(&cena.procurar("gatos").achados), [gato]);
    assert_eq!(cena.itens(&cena.procurar("automóvel").achados), [carro]);
    let so_carros = cena.procurar("gatos -formato:png");
    assert!(so_carros.achados.is_empty());
}

#[test]
fn parecidos_usa_o_que_ja_foi_lido() {
    let mut cena = Cena::nova();
    let gato = cena.foto("um.png", VERDE, 64);
    let outro_gato = cena.foto("dois.png", VERDE, 80);
    cena.foto("carro.png", VERMELHO, 64);
    cena.em_dia();
    let antes = cena.leituras();
    let resultado = parecidos(&cena.leitor(), &cena.indice, gato, &Pesquisa::default()).unwrap();
    assert_eq!(cena.itens(&resultado.achados), [outro_gato]);
    assert_eq!(cena.leituras(), antes);
}

#[test]
fn parecidos_le_na_hora_o_item_que_ainda_esta_fora_do_indice() {
    let mut cena = Cena::nova();
    let gato = cena.foto("um.png", VERDE, 64);
    cena.em_dia();
    let novo = cena.foto("dois.png", VERDE, 80);
    let resultado = parecidos(&cena.leitor(), &cena.indice, novo, &Pesquisa::default()).unwrap();
    assert_eq!(cena.itens(&resultado.achados), [gato]);
}

#[test]
fn sem_o_modelo_a_falta_e_dita_e_o_texto_continua() {
    let mut cena = Cena::nova();
    let gato = cena.foto("gatos.png", VERDE, 64);
    fs::remove_dir(cena.modelo()).unwrap();
    let resultado = cena.procurar("gatos");
    assert!(matches!(resultado.sem_significado, Some(Falta::SemModelo)));
    assert_eq!(cena.itens(&resultado.achados), [gato]);
}
