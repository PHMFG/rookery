use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, HeadlessAppContext, InputEvent, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, NoopTextSystem, px, size,
};
use image::{ImageFormat, Rgb, RgbImage};
use rookery_tokens::{Brand, Color, ColorMode};
use rookery_ui::{Acervo, Mosaico, Movimento, Quadro, Selecao, Vista, iniciar, trocar_movimento};

use crate::painter::PintorDeFotos;

const MUITO: Duration = Duration::from_secs(3);
const VISTAS: [Vista; 3] = [Vista::Mosaico, Vista::Grade, Vista::Lista];
const MOVIMENTOS: [Movimento; 2] = [Movimento::Reduzido, Movimento::Completo];

struct Coloridas {
    fotos: Vec<u8>,
}

impl Coloridas {
    fn novas(fotos: impl IntoIterator<Item = u8>) -> Arc<Self> {
        Arc::new(Self {
            fotos: fotos.into_iter().collect(),
        })
    }
}

impl Acervo for Coloridas {
    fn total(&self) -> usize {
        self.fotos.len()
    }

    fn quadro(&self, indice: usize) -> Quadro {
        Quadro {
            largura: 1.0,
            altura: 1.0,
            cor: Color::hex(u32::from(self.fotos[indice]) << 16),
        }
    }

    fn miniatura(&self, indice: usize) -> Option<Vec<u8>> {
        let mut dados = Cursor::new(Vec::new());
        RgbImage::from_pixel(8, 8, Rgb([self.fotos[indice], 0, 0]))
            .write_to(&mut dados, ImageFormat::Png)
            .ok()?;
        Some(dados.into_inner())
    }
}

struct Prova {
    cx: HeadlessAppContext,
    mosaico: Entity<Mosaico>,
    janela: AnyWindowHandle,
}

impl Prova {
    fn nova(fotos: impl IntoIterator<Item = u8>, vista: Vista, movimento: Movimento) -> Self {
        let mut cx =
            HeadlessAppContext::with_platform(Arc::new(NoopTextSystem), Arc::new(()), || {
                Ok(Some(Box::new(PintorDeFotos::default())))
            });
        cx.update(|cx| {
            iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
            trocar_movimento(cx, movimento);
        });
        let janela = cx
            .open_window(size(px(600.0), px(400.0)), |_, cx| {
                cx.new(|cx| {
                    let mut mosaico = Mosaico::novo(Coloridas::novas(fotos), cx);
                    mosaico.trocar_vista(vista, cx);
                    mosaico
                })
            })
            .expect("a janela sem tela abre");
        let mosaico = cx
            .update_window(janela.into(), |raiz, _, _| raiz.downcast::<Mosaico>())
            .expect("a janela está aberta")
            .expect("a raiz da janela é o mosaico");
        let mut prova = Self {
            cx,
            mosaico,
            janela: janela.into(),
        };
        prova.esperar();
        prova
    }

    fn esperar(&mut self) {
        for _ in 0..3 {
            self.cx.run_until_parked();
            self.cx.advance_clock(MUITO);
            self.cx
                .update_window(self.janela, |_, janela, _| janela.refresh())
                .expect("a janela está aberta");
        }
        self.cx.run_until_parked();
    }

    fn mudar(&mut self, mudanca: impl FnOnce(&mut Mosaico, &mut Context<Mosaico>)) {
        self.cx.update(|cx| self.mosaico.update(cx, mudanca));
        self.esperar();
    }

    fn mudar_e_clicar_antes_do_desenho(
        &mut self,
        indice: usize,
        mudanca: impl FnOnce(&mut Mosaico, &mut Context<Mosaico>),
    ) -> Vec<usize> {
        let mosaico = &self.mosaico;
        self.cx
            .update_window(self.janela, |_, janela, cx| {
                let foto = mosaico.read(cx).foto(indice);
                let position = foto.expect("o item está na tela").origem().center();
                mosaico.update(cx, mudanca);
                let aperta = MouseDownEvent {
                    position,
                    modifiers: Modifiers::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                    first_mouse: false,
                };
                let solta = MouseUpEvent {
                    position,
                    modifiers: Modifiers::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                };
                janela.dispatch_event(aperta.to_platform_input(), cx);
                janela.dispatch_event(solta.to_platform_input(), cx);
                mosaico.read(cx).selecao().indices().collect()
            })
            .expect("a janela está aberta")
    }

    fn trocar_acervo(&mut self, fotos: impl IntoIterator<Item = u8>) {
        let mosaico = self.mosaico.clone();
        self.cx
            .update_window(self.janela, |_, janela, cx| {
                mosaico.update(cx, |mosaico, cx| {
                    mosaico.trocar_acervo(Coloridas::novas(fotos), janela, cx);
                });
            })
            .expect("a janela está aberta");
        self.esperar();
    }

    fn na_tela(&mut self) -> Vec<u8> {
        let tela = self
            .cx
            .capture_screenshot(self.janela)
            .expect("o pintor desenha a cena");
        let escala = tela.width() as f32 / 600.0;
        let mosaico = &self.mosaico;
        self.cx.update(|cx| {
            (0..)
                .map_while(|indice| mosaico.read(cx).foto(indice))
                .map(|foto| foto.origem().center())
                .filter(|meio| meio.y < px(400.0))
                .map(|meio| {
                    let ponto = |lugar| (f32::from(lugar) * escala) as u32;
                    tela.get_pixel(ponto(meio.x), ponto(meio.y)).0[0]
                })
                .collect()
        })
    }
}

fn conferir(certas: &[u8], provar: impl Fn(Vista, Movimento) -> Vec<u8>) {
    let combinacoes = VISTAS
        .into_iter()
        .flat_map(|vista| MOVIMENTOS.map(|movimento| (vista, movimento)));
    let erradas: Vec<String> = combinacoes
        .filter_map(|(vista, movimento)| {
            let achadas = provar(vista, movimento);
            (achadas != certas).then(|| format!("{vista:?} {movimento:?}: {achadas:?}"))
        })
        .collect();
    assert!(
        erradas.is_empty(),
        "o certo é {certas:?}, e apareceu {erradas:#?}"
    );
}

#[test]
fn excluir_um_deixa_cada_foto_no_proprio_item() {
    conferir(&[2, 3, 4], |vista, movimento| {
        let mut prova = Prova::nova(1..=4, vista, movimento);
        assert_eq!(prova.na_tela(), [1, 2, 3, 4]);
        prova.mudar(|mosaico, cx| {
            mosaico.excluir(&Selecao::so(0), Coloridas::novas(2..=4), cx);
        });
        prova.na_tela()
    });
}

#[test]
fn excluir_mais_do_que_a_animacao_mostra_deixa_cada_foto_no_proprio_item() {
    conferir(&[1, 15, 16, 17], |vista, movimento| {
        let mut prova = Prova::nova(1..=17, vista, movimento);
        prova.mudar(|mosaico, cx| {
            let ficam = Coloridas::novas([1, 15, 16, 17]);
            mosaico.excluir(&Selecao::da_faixa(1..14), ficam, cx);
        });
        prova.na_tela()
    });
}

#[test]
fn rearrumar_deixa_cada_foto_no_proprio_item() {
    conferir(&[4, 9, 1, 2], |vista, movimento| {
        let mut prova = Prova::nova(1..=4, vista, movimento);
        prova.mudar(|mosaico, cx| {
            let antes = [Some(3), None, Some(0), Some(1)];
            mosaico.rearrumar(Coloridas::novas([4, 9, 1, 2]), move |novo| antes[novo], cx);
        });
        prova.na_tela()
    });
}

#[test]
fn excluir_logo_depois_de_mudar_a_coluna_deixa_cada_foto_no_proprio_item() {
    conferir(&[2, 3, 4], |vista, movimento| {
        let mut prova = Prova::nova(1..=4, vista, movimento);
        prova.mudar(|mosaico, cx| {
            mosaico.trocar_coluna(150.0, cx);
            mosaico.excluir(&Selecao::so(0), Coloridas::novas(2..=4), cx);
        });
        prova.na_tela()
    });
}

#[test]
fn excluir_com_a_janela_sem_desenhar_deixa_cada_foto_no_proprio_item() {
    conferir(&[2, 3, 4], |vista, movimento| {
        let mut prova = Prova::nova(1..=4, vista, movimento);
        prova.mudar(|mosaico, cx| {
            mosaico.excluir(&Selecao::so(0), Coloridas::novas(2..=4), cx);
            cx.background_executor().advance_clock(MUITO);
        });
        prova.na_tela()
    });
}

#[test]
fn excluir_antes_de_trocar_a_vista_deixa_cada_foto_no_proprio_item() {
    conferir(&[2, 3, 4], |vista, movimento| {
        let mut prova = Prova::nova(1..=4, vista, movimento);
        prova.mudar(|mosaico, cx| {
            mosaico.excluir(&Selecao::so(0), Coloridas::novas(2..=4), cx);
            let outra = match vista {
                Vista::Lista => Vista::Mosaico,
                Vista::Mosaico => Vista::Grade,
                Vista::Grade => Vista::Lista,
            };
            mosaico.trocar_vista(outra, cx);
        });
        prova.na_tela()
    });
}

#[test]
fn farejar_deixa_cada_foto_no_proprio_item() {
    conferir(&[2, 4, 6], |vista, movimento| {
        let mut prova = Prova::nova(1..=6, vista, movimento);
        prova.mudar(|mosaico, cx| {
            let combinam = Coloridas::novas([2, 4, 6]);
            mosaico.farejar(combinam, |novo| Some(novo * 2 + 1), cx);
        });
        prova.na_tela()
    });
}

#[test]
fn trocar_o_acervo_deixa_cada_foto_no_proprio_item() {
    conferir(&[7, 8, 1], |vista, movimento| {
        let mut prova = Prova::nova(1..=4, vista, movimento);
        prova.trocar_acervo([7, 8, 1]);
        prova.na_tela()
    });
}

#[test]
fn excluir_duas_vezes_antes_do_desenho_deixa_cada_foto_no_proprio_item() {
    conferir(&[4, 5], |vista, movimento| {
        let mut prova = Prova::nova(1..=5, vista, movimento);
        prova.mudar(|mosaico, cx| {
            mosaico.excluir(&Selecao::da_faixa(0..2), Coloridas::novas(3..=5), cx);
            mosaico.excluir(&Selecao::so(0), Coloridas::novas(4..=5), cx);
        });
        prova.na_tela()
    });
}

#[test]
fn excluir_e_farejar_antes_do_desenho_deixa_cada_foto_no_proprio_item() {
    conferir(&[3, 5], |vista, movimento| {
        let mut prova = Prova::nova(1..=5, vista, movimento);
        prova.mudar(|mosaico, cx| {
            mosaico.excluir(&Selecao::da_faixa(0..2), Coloridas::novas(3..=5), cx);
            mosaico.farejar(Coloridas::novas([3, 5]), |novo| Some(novo * 2), cx);
        });
        prova.na_tela()
    });
}

#[test]
fn foto_espera_o_desenho_depois_de_trocar_a_lista() {
    for movimento in MOVIMENTOS {
        let mut prova = Prova::nova(1..=5, Vista::Mosaico, movimento);
        prova.mudar(|mosaico, cx| {
            mosaico.excluir(&Selecao::da_faixa(0..2), Coloridas::novas(3..=5), cx);
            assert!((0..5).all(|indice| mosaico.foto(indice).is_none()));
        });
        assert_eq!(prova.na_tela(), [3, 4, 5], "{movimento:?}");
    }
}

#[test]
fn clique_antes_do_desenho_nao_escolhe_outro_item() {
    for (vista, movimento) in VISTAS
        .into_iter()
        .flat_map(|vista| MOVIMENTOS.map(|movimento| (vista, movimento)))
    {
        let mut prova = Prova::nova(1..=5, vista, movimento);
        let escolhidos = prova.mudar_e_clicar_antes_do_desenho(1, |mosaico, cx| {
            mosaico.excluir(&Selecao::so(0), Coloridas::novas(2..=5), cx);
        });
        assert!(
            escolhidos.is_empty() || escolhidos == [0],
            "{vista:?} {movimento:?}: o clique foi na foto 2 e escolheu {escolhidos:?}"
        );
    }
}
