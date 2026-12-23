#[path = "../examples/estante.rs"]
#[expect(dead_code, reason = "o teste chama as funções sem passar pelo main")]
mod estante;

use std::fs;
use std::path::PathBuf;

use rookery_cli::Codigo;
use rookery_store::{Autor, Avaliacao, Biblioteca, ItemId};
use tempfile::TempDir;

struct Casa {
    raiz: TempDir,
    biblioteca: Biblioteca,
    gato: ItemId,
    carta: ItemId,
}

impl Casa {
    fn nova() -> Self {
        let raiz = tempfile::tempdir().expect("a pasta de teste é criada");
        let pasta = raiz.path().join("biblioteca");
        let mut biblioteca = Biblioteca::abrir_ou_criar(pasta, Autor::tela("estante"))
            .expect("a biblioteca é criada");
        let [gato, carta] = ["gato.txt", "carta.txt"].map(|nome| {
            let origem = raiz.path().join(nome);
            fs::write(&origem, nome).expect("o arquivo de teste é escrito");
            let guardado = biblioteca.guardar(&origem).expect("o arquivo é guardado");
            guardado.item()
        });
        biblioteca
            .etiquetar(&[gato], &["rua"])
            .and_then(|()| biblioteca.avaliar(&[gato], Avaliacao::MAIOR))
            .expect("o gato fica organizado");
        Self {
            raiz,
            biblioteca,
            gato,
            carta,
        }
    }

    fn pasta(&self) -> PathBuf {
        self.raiz.path().join("biblioteca")
    }
}

#[test]
fn a_busca_entrega_etiqueta_nota_e_caminho() {
    let casa = Casa::nova();
    let achados = estante::achados(&casa.pasta(), "tag:rua estrelas:5").expect("a busca é lida");
    let [gato] = achados.as_slice() else {
        unreachable!("só o gato tem a etiqueta");
    };
    let dados = estante::em_json(gato);
    assert_eq!(dados["name"], "gato.txt");
    assert_eq!(dados["tags"][0], "rua");
    assert_eq!(dados["rating"], 5);
    let original = dados["path"].as_str().expect("o caminho é um texto");
    assert_eq!(
        fs::read_to_string(original).ok().as_deref(),
        Some("gato.txt")
    );
}

#[test]
fn filtro_com_valor_errado_diz_o_que_escrever() {
    let casa = Casa::nova();
    let falha = estante::achados(&casa.pasta(), "tipo:nuvem").expect_err("nuvem não é um tipo");
    assert_eq!(falha.codigo, Codigo::UsoErrado);
    assert!(!falha.proximo.is_empty());
}

#[test]
fn o_terminal_ve_o_que_foi_escolhido_na_janela() {
    let mut casa = Casa::nova();
    let nenhum = estante::escolhidos(&casa.pasta()).expect("ninguém escolheu ainda");
    assert!(nenhum.is_empty());
    estante::lembrar_escolhidos(&mut casa.biblioteca, &[casa.carta, casa.gato])
        .expect("a escolha é guardada");
    let nomes: Vec<String> = estante::escolhidos(&casa.pasta())
        .expect("a escolha é lida")
        .into_iter()
        .map(|ficha| ficha.nome)
        .collect();
    assert_eq!(nomes, ["carta.txt", "gato.txt"]);
}
