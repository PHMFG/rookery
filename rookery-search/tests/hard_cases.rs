use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use image::{Rgb, RgbImage};
use rookery_search::{Falta, Indice, ParaLer, Semelhante, ler, por_em_dia};
use rookery_store::{Author, Effect, ItemId, Library, Reader, repair, restore};

#[derive(Default)]
struct Falso(RefCell<BTreeSet<[u8; 16]>>);

impl Falso {
    fn tem(&self, item: ItemId) -> bool {
        self.0.borrow().contains(&item.bytes())
    }
}

impl Indice for Falso {
    fn procurar(&self, _: &str, _: usize, _: Option<&[ItemId]>) -> Result<Vec<Semelhante>, Falta> {
        Ok(Vec::new())
    }

    fn parecidos(&self, _: &ParaLer, _: usize) -> Result<Vec<Semelhante>, Falta> {
        Ok(Vec::new())
    }

    fn faltam(&self, itens: &[ItemId]) -> Result<Vec<ItemId>, Falta> {
        Ok(itens
            .iter()
            .filter(|item| !self.tem(**item))
            .copied()
            .collect())
    }

    fn guardar(&self, novos: &[ParaLer]) -> Result<(), Falta> {
        self.0
            .borrow_mut()
            .extend(novos.iter().map(|novo| novo.item.bytes()));
        Ok(())
    }

    fn esquecer_descricao(&self, _: &[ItemId]) -> Result<(), Falta> {
        Ok(())
    }

    fn esquecer(&self, itens: &[ItemId]) -> Result<(), Falta> {
        for item in itens {
            self.0.borrow_mut().remove(&item.bytes());
        }
        Ok(())
    }
}

fn abrir(raiz: &Path) -> Library {
    Library::open_or_create(raiz, Author::screen("teste")).expect("o teste prepara o que precisa")
}

fn guardar(biblioteca: &mut Library, nome: &str) -> ItemId {
    let fora = tempfile::tempdir().expect("o teste prepara o que precisa");
    let origem = fora.path().join(nome);
    if nome.ends_with(".png") {
        RgbImage::from_pixel(64, 64, Rgb([10, 90, 200]))
            .save(&origem)
            .expect("o teste prepara o que precisa");
    } else {
        fs::write(&origem, nome).expect("o teste prepara o que precisa");
    }
    biblioteca
        .add(&origem)
        .expect("o teste prepara o que precisa")
        .item()
}

fn conserto(raiz: &Path) {
    repair(
        raiz,
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    )
    .expect("o teste prepara o que precisa");
}

#[test]
fn indice_volta_a_ter_o_que_a_copia_restaurada_trouxe() {
    let raiz = tempfile::tempdir().unwrap();
    let (dentro, copia) = (raiz.path().join("b"), raiz.path().join("c"));
    let indice = Falso::default();
    let mut biblioteca = abrir(&dentro);
    let item = guardar(&mut biblioteca, "receita.txt");
    biblioteca.back_up_to(&copia, &|_, _| {}).unwrap();
    biblioteca.move_to_trash(&[item]).unwrap();
    biblioteca.empty_trash(Duration::ZERO).unwrap();
    let visto = por_em_dia(&biblioteca.reader().unwrap(), &indice, None).unwrap();
    drop(biblioteca);
    restore(&dentro, &copia, Effect::Apply, &|_, _| {}).unwrap();
    let leitor = Reader::open(&dentro).unwrap();
    assert_eq!(leitor.total().unwrap(), 1);
    por_em_dia(&leitor, &indice, Some(visto)).unwrap();
    assert!(indice.tem(item));
}

#[test]
fn foto_perdida_que_voltou_entra_no_indice() {
    let raiz = tempfile::tempdir().unwrap();
    let indice = Falso::default();
    let mut biblioteca = abrir(raiz.path());
    let foto = guardar(&mut biblioteca, "foto.png");
    let original = biblioteca.original_path(foto).unwrap();
    drop(biblioteca);
    let guardada = fs::read(&original).unwrap();
    fs::remove_file(&original).unwrap();
    conserto(raiz.path());
    let visto = por_em_dia(&Reader::open(raiz.path()).unwrap(), &indice, None).unwrap();
    assert!(!indice.tem(foto));
    fs::write(&original, guardada).unwrap();
    conserto(raiz.path());
    por_em_dia(&Reader::open(raiz.path()).unwrap(), &indice, Some(visto)).unwrap();
    assert!(indice.tem(foto));
}

#[test]
fn pasta_com_barra_no_nome_pode_ser_procurada() {
    let raiz = tempfile::tempdir().unwrap();
    let mut biblioteca = abrir(raiz.path());
    biblioteca.create_folder("Fotos 2025/2026", None).unwrap();
    let pastas = biblioteca.reader().unwrap().folders().unwrap();
    let escrito = ler("pasta:\"Fotos 2025/2026\"", &pastas).unwrap();
    assert!(escrito.avisos.is_empty(), "{:?}", escrito.avisos);
}

#[test]
fn etiqueta_sem_acento_no_filtro_acha_a_mesma_que_a_palavra_solta() {
    let raiz = tempfile::tempdir().unwrap();
    let mut biblioteca = abrir(raiz.path());
    let item = guardar(&mut biblioteca, "a.txt");
    biblioteca.add_tags(&[item], &["Céu"]).unwrap();
    let leitor = biblioteca.reader().unwrap();
    let achar = |escrito: &str| {
        let escrito = ler(escrito, &[]).unwrap();
        (
            leitor.count(&escrito.com_palavras()).unwrap(),
            escrito.avisos,
        )
    };
    assert_eq!(achar("ceu"), (1, Vec::new()));
    assert_eq!(achar("tag:ceu"), (1, Vec::new()));
}
