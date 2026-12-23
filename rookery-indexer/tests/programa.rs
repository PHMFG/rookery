use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use rookery_indexer::{
    Achado, Cliente, Conteudo, Erro, Falha, Identidade, Novo, Onde, Situacao, Vetor,
};
use serde_json::{Value, json};
use tempfile::TempDir;

const PROGRAMA: &str = env!("CARGO_BIN_EXE_rookery-indexer-falso");
const DESCANSO: Duration = Duration::from_secs(20);
const PACIENCIA: Duration = Duration::from_secs(30);

struct Oficina {
    pasta: TempDir,
    biblioteca: PathBuf,
}

impl Oficina {
    fn nova() -> Self {
        Self::em("biblioteca")
    }

    fn em(nome: &str) -> Self {
        let pasta = tempfile::tempdir().expect("a pasta temporária pode ser criada");
        let biblioteca = pasta.path().join(nome);
        fs::create_dir(&biblioteca).expect("a biblioteca de teste pode ser criada");
        let oficina = Self { pasta, biblioteca };
        fs::create_dir(oficina.modelo()).expect("o modelo de teste pode ser criado");
        oficina
    }

    fn modelo(&self) -> PathBuf {
        self.pasta.path().join("modelo")
    }

    fn cliente(&self) -> Cliente {
        Cliente::novo(&self.biblioteca, self.modelo())
            .com_programa(PROGRAMA)
            .com_descanso(DESCANSO)
    }

    fn passos_por_item(&self, passos: usize) {
        fs::write(self.modelo().join("passos"), passos.to_string())
            .expect("o modelo de teste pode ser mudado");
    }

    fn anotados(&self, nome: &str) -> Vec<String> {
        fs::read_to_string(self.modelo().join(nome))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn aberto(&self) -> bool {
        File::open(self.biblioteca.join("indexador.trava"))
            .is_ok_and(|trava| trava.try_lock().is_err())
    }

    fn derrubar(&self) {
        let aberturas = self.anotados("aberturas");
        let processo = aberturas.last().expect("o programa abriu o modelo");
        let saida = Command::new("kill")
            .args(["-9", processo])
            .status()
            .expect("o kill existe");
        assert!(saida.success());
        esperar("o programa cair", || !self.aberto());
    }

    fn imagem(&self, nome: &str, cor: [u8; 3]) -> Conteudo {
        let caminho = self.pasta.path().join(nome);
        RgbImage::from_pixel(64, 48, Rgb(cor))
            .save_with_format(&caminho, ImageFormat::Png)
            .expect("a imagem de teste pode ser gravada");
        Conteudo::Imagem(caminho)
    }
}

impl Drop for Oficina {
    fn drop(&mut self) {
        if self.aberto()
            && let Some(processo) = self.anotados("aberturas").last()
        {
            let _ja_saiu = Command::new("kill").args(["-9", processo]).status();
        }
    }
}

fn esperar(o_que: &str, mut chegou: impl FnMut() -> bool) {
    let fim = Instant::now() + PACIENCIA;
    while !chegou() {
        assert!(Instant::now() < fim, "demorou demais: {o_que}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn esperar_a_fila(cliente: &Cliente) -> Situacao {
    let mut ultima = None;
    esperar("a fila acabar", || {
        let situacao = cliente.situacao().expect("o programa responde");
        let acabou = situacao.na_fila == 0;
        ultima = Some(situacao);
        acabou
    });
    ultima.expect("a situação foi lida")
}

fn item(numero: u32) -> Identidade {
    Identidade::from(u128::from(numero).to_be_bytes())
}

fn texto(numero: u32, texto: &str) -> Novo {
    Novo {
        item: item(numero),
        conteudo: Conteudo::Texto {
            titulo: None,
            texto: texto.into(),
        },
    }
}

fn itens(achados: &[Achado]) -> Vec<Identidade> {
    achados.iter().map(|achado| achado.item).collect()
}

fn perguntar(ligacao: &mut UnixStream, mensagem: &Value) -> Value {
    let mensagem = mensagem.to_string();
    let tamanho = u32::try_from(mensagem.len()).expect("a mensagem de teste é pequena");
    ligacao
        .write_all(&tamanho.to_le_bytes())
        .and_then(|()| ligacao.write_all(mensagem.as_bytes()))
        .expect("o programa recebe a mensagem");
    let mut tamanho = [0; 4];
    ligacao
        .read_exact(&mut tamanho)
        .expect("o programa responde");
    let mut resposta = vec![0; u32::from_le_bytes(tamanho) as usize];
    ligacao
        .read_exact(&mut resposta)
        .expect("a resposta vem inteira");
    serde_json::from_slice(&resposta).expect("a resposta é um json")
}

#[test]
fn acha_textos_e_imagens_pelo_sentido() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    cliente
        .indexar(&[
            texto(1, "gato"),
            texto(2, "carro"),
            Novo {
                item: item(3),
                conteudo: oficina.imagem("verde.png", [10, 200, 10]),
            },
            Novo {
                item: item(4),
                conteudo: oficina.imagem("azul.png", [10, 10, 200]),
            },
        ])
        .unwrap();
    let situacao = esperar_a_fila(&cliente);
    assert_eq!((situacao.prontos, situacao.danificados.len()), (4, 0));

    let achados = cliente.pesquisar("felino", 2, Onde::EmTudo).unwrap();
    let mut gatos = itens(&achados);
    gatos.sort_unstable();
    assert_eq!(gatos, [item(1), item(3)]);
    assert!(achados[0].semelhanca > 0.9);

    let so_dois = Onde::Entre(vec![item(2), item(4)]);
    let achados = cliente.pesquisar("areia", 10, so_dois).unwrap();
    assert_eq!(itens(&achados), [item(4), item(2)]);

    let vetor: Vetor = cliente.vetor_da_frase("automóvel").unwrap();
    let achados = cliente.proximos(vetor, 1, Onde::EmTudo).unwrap();
    assert_eq!(itens(&achados), [item(2)]);

    let guardado = cliente.vetor_guardado(item(4)).unwrap().unwrap();
    let achados = cliente.proximos(guardado, 1, Onde::EmTudo).unwrap();
    assert_eq!(itens(&achados), [item(4)]);
    assert_eq!(cliente.vetor_guardado(item(9)).unwrap(), None);

    cliente.esquecer(&[item(2)]).unwrap();
    let achados = cliente.pesquisar("carro", 10, Onde::EmTudo).unwrap();
    assert!(!itens(&achados).contains(&item(2)));
}

#[test]
fn tres_programas_ao_mesmo_tempo_abrem_o_modelo_uma_vez() {
    let oficina = Oficina::nova();
    thread::scope(|linhas| {
        for _ in 0..3 {
            linhas.spawn(|| {
                let cliente = oficina.cliente();
                for _ in 0..20 {
                    cliente.vetor_da_frase("gato").unwrap();
                }
            });
        }
    });
    assert_eq!(oficina.anotados("aberturas").len(), 1);
}

#[test]
fn pedido_seguinte_religa_o_programa_que_caiu() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    cliente.vetor_da_frase("gato").unwrap();
    oficina.derrubar();
    cliente.vetor_da_frase("gato").unwrap();
    assert_eq!(oficina.anotados("aberturas").len(), 2);
}

#[test]
fn a_fila_continua_depois_de_uma_queda() {
    let oficina = Oficina::nova();
    oficina.passos_por_item(5);
    let cliente = oficina.cliente();
    let novos: Vec<_> = (0..30).map(|n| texto(n, "gato")).collect();
    cliente.indexar(&novos).unwrap();
    esperar("alguns itens prontos", || {
        cliente.situacao().unwrap().prontos >= 3
    });
    oficina.derrubar();
    let situacao = esperar_a_fila(&cliente);
    assert_eq!((situacao.prontos, situacao.danificados.len()), (30, 0));
    assert!(oficina.anotados("leituras").len() < 35);
}

#[test]
fn arquivo_danificado_e_marcado_e_os_outros_seguem() {
    let oficina = Oficina::nova();
    let quebrada = oficina.pasta.path().join("quebrada.png");
    fs::write(&quebrada, b"\x89PNG\r\n\x1a\n quebrada").unwrap();
    let cliente = oficina.cliente();
    cliente
        .indexar(&[
            texto(1, "gato"),
            Novo {
                item: item(2),
                conteudo: Conteudo::Imagem(quebrada),
            },
            texto(3, "carro"),
        ])
        .unwrap();
    let situacao = esperar_a_fila(&cliente);
    assert_eq!(situacao.prontos, 2);
    assert_eq!(situacao.danificados.len(), 1);
    assert_eq!(situacao.danificados[0].item, item(2));
    assert!(!situacao.danificados[0].motivo.is_empty());
}

#[test]
fn item_que_derruba_o_programa_nao_prende_a_fila() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    cliente
        .indexar(&[texto(1, "gato"), texto(2, "carro"), texto(3, "derrubar")])
        .unwrap();
    let situacao = esperar_a_fila(&cliente);
    assert_eq!(situacao.prontos, 2);
    assert_eq!(situacao.danificados.len(), 1);
    assert_eq!(situacao.danificados[0].item, item(3));
}

#[test]
fn frase_que_derruba_o_programa_vira_erro_e_nao_repeticao_sem_fim() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    let erro = cliente.vetor_da_frase("derrubar").unwrap_err();
    assert!(matches!(erro, Erro::Parou(_)), "{erro}");
    cliente.vetor_da_frase("gato").unwrap();
}

#[test]
fn pesquisa_nao_espera_o_item_que_esta_sendo_indexado() {
    let oficina = Oficina::nova();
    oficina.passos_por_item(150);
    let cliente = oficina.cliente();
    cliente
        .indexar(&[texto(1, "gato"), texto(2, "gato"), texto(3, "gato")])
        .unwrap();
    esperar("a leitura começar", || {
        !oficina.anotados("leituras").is_empty()
    });
    let comeco = Instant::now();
    cliente.pesquisar("gato", 5, Onde::EmTudo).unwrap();
    assert!(comeco.elapsed() < Duration::from_millis(700));
    assert_eq!(cliente.situacao().unwrap().prontos, 0);
}

#[test]
fn fecha_sozinho_depois_do_descanso_e_volta_quando_chamado() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente().com_descanso(Duration::from_secs(1));
    cliente.indexar(&[texto(1, "gato")]).unwrap();
    esperar_a_fila(&cliente);
    let endereco = oficina.biblioteca.join("indexador.sock");
    assert!(oficina.aberto() && endereco.exists());
    esperar("o programa fechar", || !oficina.aberto());
    assert!(!endereco.exists());
    let achados = cliente.pesquisar("gato", 1, Onde::EmTudo).unwrap();
    assert_eq!(itens(&achados), [item(1)]);
}

#[test]
fn biblioteca_em_caminho_comprido_funciona() {
    let oficina = Oficina::em(&"comprida".repeat(20));
    let cliente = oficina.cliente().com_descanso(Duration::from_secs(1));
    cliente.vetor_da_frase("gato").unwrap();
    assert!(oficina.aberto());
    assert!(!oficina.biblioteca.join("indexador.sock").exists());
    esperar("o programa fechar", || !oficina.aberto());
}

#[test]
fn copia_da_biblioteca_tem_o_proprio_programa() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    cliente.indexar(&[texto(1, "gato")]).unwrap();
    esperar_a_fila(&cliente);
    let copia = oficina.pasta.path().join("cópia");
    fs::create_dir(&copia).unwrap();
    fs::copy(
        oficina.biblioteca.join("indexador.trava"),
        copia.join("indexador.trava"),
    )
    .unwrap();
    let da_copia = Cliente::novo(&copia, oficina.modelo())
        .com_programa(PROGRAMA)
        .com_descanso(Duration::from_secs(1));
    assert_eq!(da_copia.situacao().unwrap().prontos, 0);
}

#[test]
fn todo_pedido_tem_prazo() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente().com_prazo(Duration::from_millis(500));
    let comeco = Instant::now();
    let erro = cliente.vetor_da_frase("travar").unwrap_err();
    assert!(matches!(erro, Erro::Prazo), "{erro}");
    assert!(comeco.elapsed() < Duration::from_secs(3));
}

#[test]
fn sem_modelo_a_resposta_e_clara_e_a_fila_espera_por_ele() {
    let oficina = Oficina::nova();
    fs::remove_dir(oficina.modelo()).unwrap();
    let cliente = oficina.cliente();
    cliente.indexar(&[texto(1, "gato")]).unwrap();
    for _ in 0..5 {
        let erro = cliente.pesquisar("gato", 1, Onde::EmTudo).unwrap_err();
        assert!(matches!(erro, Erro::Programa(Falha::SemModelo)), "{erro}");
    }
    let situacao = cliente.situacao().unwrap();
    assert_eq!((situacao.na_fila, situacao.danificados.len()), (1, 0));
    fs::create_dir(oficina.modelo()).unwrap();
    assert_eq!(esperar_a_fila(&cliente).prontos, 1);
}

#[test]
fn sem_o_programa_o_erro_diz_o_caminho() {
    let oficina = Oficina::nova();
    let cliente = oficina
        .cliente()
        .com_programa(oficina.pasta.path().join("nenhum"));
    let erro = cliente.aquecer().unwrap_err();
    assert!(matches!(erro, Erro::Arquivo { .. }), "{erro}");
}

#[test]
fn programa_que_nao_abre_conta_o_motivo() {
    let oficina = Oficina::nova();
    fs::write(oficina.biblioteca.join("vetores.db"), "x".repeat(8192)).unwrap();
    let erro = oficina.cliente().aquecer().unwrap_err();
    assert!(
        matches!(&erro, Erro::Parou(motivo) if motivo.contains("banco")),
        "{erro}"
    );
}

#[test]
fn programa_antigo_da_lugar_a_um_mais_novo() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    cliente.aquecer().unwrap();
    let mut ligacao = UnixStream::connect(oficina.biblioteca.join("indexador.sock")).unwrap();
    let resposta = perguntar(&mut ligacao, &json!({ "versao": 99, "corpo": "Novidade" }));
    assert_eq!(resposta["versao"], 1);
    assert_eq!(
        resposta["corpo"],
        json!({ "Falha": { "Versao": { "programa": 1 } } })
    );
    esperar("o programa antigo fechar", || !oficina.aberto());
    cliente.aquecer().unwrap();
}

#[test]
fn vetores_apagados_podem_ser_refeitos() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    let todos = [item(1), item(2)];
    cliente
        .indexar(&[texto(1, "gato"), texto(2, "carro")])
        .unwrap();
    esperar_a_fila(&cliente);
    assert!(cliente.faltam(&todos).unwrap().is_empty());
    oficina.derrubar();
    for resto in ["vetores.db", "vetores.db-wal", "vetores.db-shm"] {
        fs::remove_file(oficina.biblioteca.join(resto)).unwrap();
    }
    assert_eq!(cliente.faltam(&todos).unwrap(), todos);
    cliente
        .indexar(&[texto(1, "gato"), texto(2, "carro")])
        .unwrap();
    assert_eq!(esperar_a_fila(&cliente).prontos, 2);
}

#[test]
fn a_descricao_ajuda_a_achar_e_sai_sem_levar_a_imagem() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    cliente
        .indexar(&[
            Novo {
                item: item(1),
                conteudo: oficina.imagem("azul.png", [10, 10, 200]),
            },
            texto(1, "carro"),
            texto(2, "gato"),
        ])
        .unwrap();
    assert_eq!(esperar_a_fila(&cliente).prontos, 2);
    let melhor = |frase| {
        let achados = cliente.pesquisar(frase, 10, Onde::EmTudo).unwrap();
        assert_eq!(achados.len(), 2);
        achados[0]
    };
    assert_eq!(melhor("automóvel").item, item(1));
    assert_eq!(melhor("areia").item, item(1));
    cliente.esquecer_descricao(&[item(1)]).unwrap();
    assert!(melhor("automóvel").semelhanca < 0.5);
    assert_eq!(melhor("areia").item, item(1));
}

#[test]
fn o_texto_de_dentro_do_arquivo_conta() {
    let oficina = Oficina::nova();
    let cliente = oficina.cliente();
    let arquivo = oficina.pasta.path().join("notas.txt");
    fs::write(&arquivo, "gato").unwrap();
    cliente
        .indexar(&[
            Novo {
                item: item(1),
                conteudo: Conteudo::Documento {
                    titulo: None,
                    texto: String::new(),
                    arquivo,
                },
            },
            texto(2, "carro"),
        ])
        .unwrap();
    esperar_a_fila(&cliente);
    let achados = cliente.pesquisar("felino", 1, Onde::EmTudo).unwrap();
    assert_eq!(itens(&achados), [item(1)]);
}
