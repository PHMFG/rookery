use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AsyncWindowContext, Context, Entity, WeakEntity, Window};
use rookery_tokens::ColorMode;
use rookery_ui::{ComTema, Mosaico, Movimento, trocar_modo, trocar_movimento};

use crate::window::Galeria;

const MEGA: f64 = 1024.0 * 1024.0;
const MENOR_PARTE: f64 = 2.0;
const DESCANSO: Duration = Duration::from_secs(3);
const PASSO_DA_ESPERA: Duration = Duration::from_millis(2);
const LIMITE_DA_ESPERA: Duration = Duration::from_secs(10);

struct Rolagem {
    nome: &'static str,
    pontos_por_segundo: f64,
    duracao: Duration,
}

const ROLAGENS: [Rolagem; 3] = [
    Rolagem {
        nome: "devagar",
        pontos_por_segundo: 1_500.0,
        duracao: Duration::from_secs(4),
    },
    Rolagem {
        nome: "rápido",
        pontos_por_segundo: 12_000.0,
        duracao: Duration::from_secs(4),
    },
    Rolagem {
        nome: "arrastando a barra",
        pontos_por_segundo: 400_000.0,
        duracao: Duration::from_secs(4),
    },
];

struct Ensaio {
    nome: &'static str,
    vezes: usize,
    cada: Duration,
    agir: fn(&mut Galeria, &mut Window, &mut Context<Galeria>),
}

const ENSAIOS: [Ensaio; 3] = [
    Ensaio {
        nome: "movimento: anoitecer na janela inteira",
        vezes: 4,
        cada: Duration::from_millis(1_300),
        agir: |_, _, cx| {
            let outro = match cx.tema().mode {
                ColorMode::Light => ColorMode::Dark,
                ColorMode::Dark => ColorMode::Light,
            };
            trocar_modo(cx, outro);
        },
    },
    Ensaio {
        nome: "movimento: chegada das fotos",
        vezes: 3,
        cada: Duration::from_millis(1_800),
        agir: Galeria::procurar,
    },
    Ensaio {
        nome: "movimento: formação, do mosaico para a lista e de volta",
        vezes: 4,
        cada: Duration::from_millis(1_000),
        agir: Galeria::alternar_vista,
    },
];

#[derive(Default)]
struct Quadros {
    ultimo: Option<Instant>,
    intervalos: Vec<f64>,
    visiveis: usize,
    prontas: usize,
    fora_de_foco: usize,
}

struct Memoria {
    agora: f64,
    pico: f64,
    partes: Vec<(String, f64)>,
}

pub(crate) fn iniciar(
    mosaico: Entity<Mosaico>,
    abertura: Instant,
    janela: &mut Window,
    cx: &mut Context<Galeria>,
) {
    let primeira = Rc::new(RefCell::new(None));
    let anotar = Rc::clone(&primeira);
    janela.on_next_frame(move |_, _| *anotar.borrow_mut() = Some(abertura.elapsed()));
    cx.spawn_in(janela, async move |galeria, cx| {
        medir(&mosaico, abertura, &primeira, cx).await;
        for ensaio in &ENSAIOS {
            ensaiar(ensaio, &galeria, &mosaico, cx).await;
        }
        contar("depois dos movimentos", &mosaico, cx).await;
        let _app_fechou = cx.update(|_, cx| cx.quit());
    })
    .detach();
}

async fn medir(
    mosaico: &Entity<Mosaico>,
    abertura: Instant,
    primeira: &RefCell<Option<Duration>>,
    cx: &mut AsyncWindowContext,
) {
    esperar_imagens(mosaico, cx).await;
    let completa = abertura.elapsed();
    if let Some(primeira) = *primeira.borrow() {
        println!("janela na tela        {:>7.0} ms", milissegundos(primeira));
    }
    println!("miniaturas na tela    {:>7.0} ms", milissegundos(completa));
    cx.background_executor().timer(DESCANSO).await;
    contar("parado", mosaico, cx).await;
    for rolagem in &ROLAGENS {
        rolar(rolagem, mosaico, cx).await;
        contar(rolagem.nome, mosaico, cx).await;
    }
    let _janela_fechou = cx.update(|_, cx| {
        mosaico.update(cx, |mosaico, cx| mosaico.rolar_ate(0.0, cx));
    });
    esperar_imagens(mosaico, cx).await;
    cx.background_executor().timer(DESCANSO).await;
    contar("de volta ao começo", mosaico, cx).await;
}

async fn esperar_imagens(mosaico: &Entity<Mosaico>, cx: &mut AsyncWindowContext) {
    let inicio = Instant::now();
    while inicio.elapsed() < LIMITE_DA_ESPERA {
        let contagem = cx.update(|_, cx| mosaico.read(cx).contagem());
        if contagem.is_ok_and(|c| c.visiveis > 0 && c.visiveis == c.visiveis_prontas) {
            return;
        }
        cx.background_executor().timer(PASSO_DA_ESPERA).await;
    }
    println!("as miniaturas não chegaram em {LIMITE_DA_ESPERA:?}");
}

async fn rolar(rolagem: &Rolagem, mosaico: &Entity<Mosaico>, cx: &mut AsyncWindowContext) {
    let quadros = Rc::new(RefCell::new(Quadros::default()));
    let _janela_fechou = cx.update(|janela, _| {
        avancar(
            mosaico.clone(),
            Rc::clone(&quadros),
            rolagem.pontos_por_segundo,
            Instant::now() + rolagem.duracao,
            janela,
        );
    });
    cx.background_executor().timer(rolagem.duracao).await;
    relatar(rolagem.nome, &mut quadros.borrow_mut());
}

fn avancar(
    mosaico: Entity<Mosaico>,
    quadros: Rc<RefCell<Quadros>>,
    velocidade: f64,
    fim: Instant,
    janela: &mut Window,
) {
    janela.on_next_frame(move |janela, cx| {
        let agora = Instant::now();
        let anterior = quadros.borrow_mut().ultimo.replace(agora);
        if let Some(anterior) = anterior {
            let passou = agora - anterior;
            quadros.borrow_mut().intervalos.push(milissegundos(passou));
            if !janela.is_window_active() {
                quadros.borrow_mut().fora_de_foco += 1;
            }
            mosaico.update(cx, |mosaico, cx| {
                let contagem = mosaico.contagem();
                quadros.borrow_mut().visiveis += contagem.visiveis;
                quadros.borrow_mut().prontas += contagem.visiveis_prontas;
                let posicao = mosaico.rolagem() + velocidade * passou.as_secs_f64();
                let volta = if posicao >= mosaico.rolagem_maxima() {
                    0.0
                } else {
                    posicao
                };
                mosaico.rolar_ate(volta, cx);
            });
        }
        if agora < fim {
            avancar(mosaico, quadros, velocidade, fim, janela);
        }
    });
}

async fn ensaiar(
    ensaio: &Ensaio,
    galeria: &WeakEntity<Galeria>,
    mosaico: &Entity<Mosaico>,
    cx: &mut AsyncWindowContext,
) {
    let quadros = Rc::new(RefCell::new(Quadros::default()));
    let duracao = ensaio.cada * ensaio.vezes as u32;
    let _janela_fechou = cx.update(|janela, cx| {
        trocar_movimento(cx, Movimento::Completo);
        assistir(
            mosaico.clone(),
            Rc::clone(&quadros),
            Instant::now() + duracao,
            janela,
        );
    });
    for _ in 0..ensaio.vezes {
        let _janela_fechou = galeria.update_in(cx, ensaio.agir);
        cx.background_executor().timer(ensaio.cada).await;
    }
    relatar(ensaio.nome, &mut quadros.borrow_mut());
}

fn assistir(
    mosaico: Entity<Mosaico>,
    quadros: Rc<RefCell<Quadros>>,
    fim: Instant,
    janela: &mut Window,
) {
    janela.on_next_frame(move |janela, cx| {
        let agora = Instant::now();
        let contagem = mosaico.read(cx).contagem();
        let anterior = quadros.borrow_mut().ultimo.replace(agora);
        if let Some(anterior) = anterior {
            let mut quadros = quadros.borrow_mut();
            quadros.intervalos.push(milissegundos(agora - anterior));
            quadros.visiveis += contagem.visiveis;
            quadros.prontas += contagem.visiveis_prontas;
            quadros.fora_de_foco += usize::from(!janela.is_window_active());
        }
        if agora < fim {
            assistir(mosaico, quadros, fim, janela);
        }
    });
}

fn relatar(nome: &str, quadros: &mut Quadros) {
    let intervalos = &mut quadros.intervalos;
    intervalos.sort_by(f64::total_cmp);
    let Some(maior) = intervalos.last() else {
        return println!("{nome}: nenhum quadro foi desenhado");
    };
    let fatia = |parte: f64| intervalos[(intervalos.len() as f64 * parte) as usize];
    println!(
        "{nome}: {} quadros, meio {:.1} ms, 95% até {:.1} ms, 99% até {:.1} ms, pior {maior:.1} ms",
        intervalos.len(),
        fatia(0.5),
        fatia(0.95),
        fatia(0.99),
    );
    println!(
        "{nome}: {:.1}% das imagens já estavam prontas ao aparecer",
        100.0 * quadros.prontas as f64 / quadros.visiveis.max(1) as f64
    );
    if quadros.fora_de_foco > 0 {
        println!(
            "{nome}: {} quadros com a janela fora de foco, onde o limite é 30 por segundo",
            quadros.fora_de_foco
        );
    }
}

async fn contar(nome: &str, mosaico: &Entity<Mosaico>, cx: &mut AsyncWindowContext) {
    let memoria = cx.background_executor().spawn(async { memoria() }).await;
    let imagens = cx
        .update(|_, cx| mosaico.read(cx).contagem().na_memoria)
        .unwrap_or_default();
    let Some(memoria) = memoria else {
        return println!("{nome}: o comando footprint não respondeu");
    };
    println!(
        "{nome}: {:.1} MB, pico {:.1} MB, {imagens} miniaturas abertas",
        memoria.agora, memoria.pico
    );
    for (parte, tamanho) in memoria.partes {
        println!("    {tamanho:>5.1} MB  {parte}");
    }
}

fn memoria() -> Option<Memoria> {
    let saida = Command::new("/usr/bin/footprint")
        .args(["--format", "bytes", &std::process::id().to_string()])
        .output()
        .ok()?;
    let texto = String::from_utf8_lossy(&saida.stdout).into_owned();
    Some(Memoria {
        agora: campo(&texto, "phys_footprint:")?,
        pico: campo(&texto, "phys_footprint_peak:")?,
        partes: texto.lines().filter_map(parte).collect(),
    })
}

fn campo(texto: &str, nome: &str) -> Option<f64> {
    let (_, resto) = texto.split_once(nome)?;
    let bytes: f64 = resto.split_whitespace().next()?.parse().ok()?;
    Some(bytes / MEGA)
}

fn parte(linha: &str) -> Option<(String, f64)> {
    let palavras: Vec<&str> = linha.split_whitespace().collect();
    let [sujo, "B", _, "B", _, "B", _, nome @ ..] = palavras.as_slice() else {
        return None;
    };
    let tamanho = sujo.parse::<f64>().ok()? / MEGA;
    (tamanho >= MENOR_PARTE).then(|| (nome.join(" "), tamanho))
}

fn milissegundos(tempo: Duration) -> f64 {
    tempo.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn categoria_pequena_fica_fora_do_relato() {
        let grande = "33554432 B  0 B  0 B  21  IOSurface";
        assert_eq!(parte(grande), Some(("IOSurface".to_owned(), 32.0)));
        assert_eq!(parte("4096 B  0 B  0 B  1  Foundation"), None);
        assert_eq!(parte("Dirty Clean Reclaimable Regions Category"), None);
    }
}
