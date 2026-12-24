#[allow(dead_code, unused_imports, reason = "cada programa usa uma parte")]
mod common;

use std::fs;
use std::io::{Cursor, ErrorKind, Write};
use std::ops::ControlFlow;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use common::{
    ATUAL, Bancada, IDENTIFICADOR, NOVA, Remessa, Resposta, assinar_com, montar_app, par_de_chaves,
    retratar,
};
use rookery_update::{
    Ajustes, Andamento, Atualizador, Erro, NOME_DA_ASSINATURA, NOME_DO_ANUNCIO, Ocasiao, Procura,
    descrever, empacotar,
};
use serde_json::json;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const HORA: Duration = Duration::from_secs(3600);

fn seguir(_: Andamento) -> ControlFlow<()> {
    ControlFlow::Continue(())
}

fn ao_abrir(bancada: &Bancada) -> Result<Procura, Erro> {
    bancada
        .atualizador()
        .procurar(Ocasiao::AoAbrir, SystemTime::now())
}

fn falha_ao_baixar(bancada: &Bancada) -> Erro {
    let antes = retratar(&bancada.app());
    let erro = bancada
        .atualizador()
        .baixar(&bancada.novidade(), seguir)
        .expect_err("o teste publicou um pacote ruim");
    assert_eq!(antes, retratar(&bancada.app()), "o app antigo mudou");
    assert_eq!(nomes_ao_lado_do_app(bancada), ["Exemplo.app"]);
    erro
}

fn nomes_ao_lado_do_app(bancada: &Bancada) -> Vec<String> {
    let app = bancada.app();
    let pasta = app.parent().expect("o app fica em uma pasta");
    let mut nomes: Vec<_> = fs::read_dir(pasta)
        .expect("a pasta pode ser lida")
        .map(|entrada| entrada.expect("a pasta pode ser lida").file_name())
        .map(|nome| nome.to_string_lossy().into_owned())
        .collect();
    nomes.sort();
    nomes
}

fn assinar_no_mac(app: &Path) {
    fs::copy("/usr/bin/true", app.join("Contents/MacOS/exemplo"))
        .expect("o programa do teste é copiado");
    let saida = Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(app)
        .output()
        .expect("o codesign existe no macOS");
    assert!(saida.status.success(), "o codesign não assinou");
}

enum Entrada<'a> {
    Arquivo(&'a str),
    Atalho(&'a str, &'a str),
}

fn zip_com(entradas: &[Entrada<'_>]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let ajustes = SimpleFileOptions::default();
    for entrada in entradas {
        match entrada {
            Entrada::Arquivo(nome) => {
                zip.start_file(*nome, ajustes).expect("o nome é aceito");
                zip.write_all(b"conteudo").expect("o zip cabe na memória");
            }
            Entrada::Atalho(nome, alvo) => zip
                .add_symlink(*nome, *alvo, ajustes)
                .expect("o atalho é aceito"),
        }
    }
    zip.finish().expect("o zip termina").into_inner()
}

#[test]
fn versao_nova_e_avisada_com_as_novidades() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let novidade = bancada.novidade();
    assert_eq!(novidade.versao(), NOVA);
    assert_eq!(novidade.novidades(), "Miniaturas em branco corrigidas.");
    assert!(novidade.tamanho() > 0);
}

#[test]
fn mesma_versao_nao_avisa() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(ATUAL);
    assert!(matches!(ao_abrir(&bancada), Ok(Procura::EmDia)));
}

#[test]
fn rascunho_e_versao_de_teste_nao_avisam() {
    let bancada = Bancada::nova();
    let app = bancada.fabricar(NOVA);
    bancada.publicar(Remessa {
        rascunho: true,
        ..bancada.remessa(&app, NOVA)
    });
    bancada.publicar(Remessa {
        teste: true,
        ..bancada.remessa(&app, NOVA)
    });
    bancada.publicar_versao("3.0.0-beta.1");
    assert!(matches!(ao_abrir(&bancada), Ok(Procura::EmDia)));
}

#[test]
fn sem_internet_nao_e_erro_e_a_procura_continua_pendente() {
    let bancada = Bancada::nova();
    let ajustes = Ajustes {
        endereco: "http://127.0.0.1:1",
        versao: ATUAL,
        chave: &bancada.chave_publica(),
    };
    let atualizador = Atualizador::do_app(&bancada.app(), &ajustes, bancada.estado()).unwrap();
    for ocasiao in [Ocasiao::AoAbrir, Ocasiao::DeRotina, Ocasiao::DeRotina] {
        let procura = atualizador.procurar(ocasiao, SystemTime::now());
        assert!(matches!(procura, Ok(Procura::SemResposta)));
    }
}

#[test]
fn servidor_fora_do_ar_e_como_nao_ter_internet() {
    let bancada = Bancada::nova();
    for codigo in [403, 429, 500, 503] {
        let resposta = Resposta::Codigo(codigo);
        bancada.servidor.responder("/releases", resposta);
        assert!(matches!(ao_abrir(&bancada), Ok(Procura::SemResposta)));
    }
}

#[test]
fn endereco_que_nao_existe_fica_registrado_como_erro() {
    let bancada = Bancada::nova();
    let resposta = Resposta::Codigo(404);
    bancada.servidor.responder("/releases", resposta);
    let erro = ao_abrir(&bancada).unwrap_err();
    assert!(matches!(erro, Erro::Recusado { codigo: 404 }));
}

#[test]
fn depois_silencia_ate_o_dia_seguinte() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let atualizador = bancada.atualizador();
    let clique = SystemTime::now();
    atualizador.adiar(clique).unwrap();
    let pedidos = bancada.servidor.pedidos();
    let mesmo_dia = atualizador.procurar(Ocasiao::AoAbrir, clique);
    assert!(matches!(mesmo_dia, Ok(Procura::Adiada)));
    assert_eq!(bancada.servidor.pedidos(), pedidos);
    let dois_dias_depois = clique + 48 * HORA;
    let volta = atualizador.procurar(Ocasiao::DeRotina, dois_dias_depois);
    assert!(matches!(volta, Ok(Procura::Nova(_))));
}

#[test]
fn com_o_app_aberto_procura_uma_vez_por_dia() {
    let bancada = Bancada::nova();
    let atualizador = bancada.atualizador();
    let inicio = SystemTime::now();
    let procurar = |ocasiao, passado| {
        let antes = bancada.servidor.pedidos();
        atualizador.procurar(ocasiao, inicio + passado).unwrap();
        bancada.servidor.pedidos() - antes
    };
    assert_eq!(procurar(Ocasiao::AoAbrir, Duration::ZERO), 1);
    assert_eq!(procurar(Ocasiao::DeRotina, HORA), 0);
    assert_eq!(procurar(Ocasiao::DeRotina, 22 * HORA), 0);
    assert_eq!(procurar(Ocasiao::DeRotina, 23 * HORA), 1);
    assert_eq!(procurar(Ocasiao::DeRotina, 24 * HORA), 0);
    assert_eq!(procurar(Ocasiao::AoAbrir, 24 * HORA), 1);
}

#[test]
fn relogio_que_andou_para_tras_nao_para_a_procura() {
    let bancada = Bancada::nova();
    let atualizador = bancada.atualizador();
    let adiantado = SystemTime::now() + 1000 * HORA;
    atualizador.procurar(Ocasiao::AoAbrir, adiantado).unwrap();
    let corrigido = atualizador.procurar(Ocasiao::DeRotina, SystemTime::now());
    assert!(matches!(corrigido, Ok(Procura::EmDia)));
}

#[test]
fn estado_estragado_nao_impede_a_procura() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    fs::create_dir_all(bancada.estado()).unwrap();
    fs::write(bancada.estado().join("atualizacao.json"), b"{\"proc").unwrap();
    assert_eq!(bancada.novidade().versao(), NOVA);
}

#[test]
fn anuncio_adulterado_e_recusado() {
    let bancada = Bancada::nova();
    let remessa = bancada.remessa(&bancada.fabricar(NOVA), NOVA);
    let texto = String::from_utf8(remessa.anuncio.clone()).unwrap();
    bancada.publicar(Remessa {
        anuncio: texto.replace("Miniaturas", "Atalhos").into_bytes(),
        ..remessa
    });
    let erro = ao_abrir(&bancada).unwrap_err();
    assert!(matches!(erro, Erro::AssinaturaInvalida));
}

#[test]
fn assinatura_de_outra_chave_e_recusada() {
    let bancada = Bancada::nova();
    let remessa = bancada.remessa(&bancada.fabricar(NOVA), NOVA);
    bancada.publicar(Remessa {
        assinatura: assinar_com(&par_de_chaves(), &remessa.anuncio),
        ..remessa
    });
    let erro = ao_abrir(&bancada).unwrap_err();
    assert!(matches!(erro, Erro::AssinaturaInvalida));
}

#[test]
fn versao_sem_assinatura_legivel_e_recusada() {
    let bancada = Bancada::nova();
    let remessa = bancada.remessa(&bancada.fabricar(NOVA), NOVA);
    bancada.publicar(Remessa {
        assinatura: b"\xff\x00".to_vec(),
        ..remessa
    });
    let erro = ao_abrir(&bancada).unwrap_err();
    assert!(matches!(erro, Erro::AssinaturaInvalida));
}

#[test]
fn versao_antiga_assinada_com_etiqueta_nova_e_recusada() {
    let bancada = Bancada::nova();
    let antiga = bancada.remessa(&bancada.fabricar("0.9.0"), "0.9.0");
    bancada.publicar(Remessa {
        etiqueta: format!("v{NOVA}"),
        ..antiga
    });
    let erro = ao_abrir(&bancada).unwrap_err();
    assert!(matches!(
        erro,
        Erro::VersaoDiferente { recebida, .. } if recebida.to_string() == "0.9.0"
    ));
}

#[test]
fn arquivo_publicado_em_outro_servidor_nao_e_buscado() {
    let bancada = Bancada::nova();
    let outra = Bancada::nova();
    outra.publicar_versao(NOVA);
    let arquivos = [NOME_DO_ANUNCIO, NOME_DA_ASSINATURA].map(|nome| {
        let url = format!("{}/baixar/v{NOVA}/{nome}", outra.servidor.endereco());
        json!({ "name": nome, "browser_download_url": url })
    });
    let lista = json!([{
        "tag_name": format!("v{NOVA}"),
        "draft": false,
        "prerelease": false,
        "assets": arquivos,
    }]);
    let resposta = Resposta::Corpo(lista.to_string().into_bytes());
    bancada.servidor.responder("/releases", resposta);
    let erro = ao_abrir(&bancada).unwrap_err();
    assert!(matches!(erro, Erro::AnuncioIlegivel(_)));
    assert_eq!(outra.servidor.pedidos(), 0);
}

#[test]
fn versao_antiga_publicada_de_novo_nao_avisa() {
    let bancada = Bancada::nova();
    bancada.publicar_versao("0.9.0");
    assert!(matches!(ao_abrir(&bancada), Ok(Procura::EmDia)));
}

#[test]
fn versao_assinada_de_outro_app_e_recusada() {
    let bancada = Bancada::nova();
    let outro = bancada.caminho().join("outro/Outro.app");
    montar_app(&outro, "com.exemplo.outro", NOVA);
    bancada.publicar(bancada.remessa(&outro, NOVA));
    let erro = ao_abrir(&bancada).unwrap_err();
    assert!(matches!(erro, Erro::OutroApp { .. }));
}

#[test]
fn resposta_sem_fim_e_interrompida() {
    let bancada = Bancada::nova();
    bancada.servidor.responder("/releases", Resposta::SemFim);
    let erro = ao_abrir(&bancada).unwrap_err();
    assert!(matches!(erro, Erro::RespostaGrande { .. }));
}

#[test]
fn versao_nova_fica_igual_a_que_foi_montada() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let mut etapas = Vec::new();
    let pronta = bancada
        .atualizador()
        .baixar(&bancada.novidade(), |andamento| {
            if !matches!(andamento, Andamento::Baixando { recebidos, total } if recebidos != total)
            {
                etapas.push(andamento);
            }
            ControlFlow::Continue(())
        })
        .unwrap();
    let total = bancada.novidade().tamanho();
    assert_eq!(
        etapas,
        [
            Andamento::Baixando {
                recebidos: total,
                total
            },
            Andamento::Extraindo,
            Andamento::Conferindo,
            Andamento::Gravando
        ]
    );
    assert_ne!(
        retratar(&bancada.app()),
        retratar(&bancada.fabricar_de_novo(NOVA))
    );
    pronta.trocar().unwrap();
    assert_eq!(
        retratar(&bancada.app()),
        retratar(&bancada.fabricar_de_novo(NOVA))
    );
}

#[test]
fn abertura_seguinte_apaga_o_que_sobrou() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let atualizador = bancada.atualizador();
    let pronta = atualizador.baixar(&bancada.novidade(), seguir).unwrap();
    drop(pronta.trocar().unwrap());
    assert_eq!(nomes_ao_lado_do_app(&bancada).len(), 2);
    let nova = bancada.atualizador_de(&bancada.app(), NOVA);
    nova.limpar_sobras().unwrap();
    assert_eq!(nomes_ao_lado_do_app(&bancada), ["Exemplo.app"]);
    let procura = nova.procurar(Ocasiao::AoAbrir, SystemTime::now());
    assert!(matches!(procura, Ok(Procura::EmDia)));
}

#[test]
fn pacote_adulterado_do_mesmo_tamanho_e_recusado() {
    let bancada = Bancada::nova();
    let remessa = bancada.remessa(&bancada.fabricar(NOVA), NOVA);
    let mut pacote = remessa.pacote.clone();
    let meio = pacote.len() / 2;
    pacote[meio] ^= 1;
    bancada.publicar(Remessa { pacote, ..remessa });
    let erro = falha_ao_baixar(&bancada);
    assert!(matches!(erro, Erro::PacoteAdulterado));
}

#[test]
fn download_cortado_pode_ser_tentado_de_novo() {
    let bancada = Bancada::nova();
    let remessa = bancada.remessa(&bancada.fabricar(NOVA), NOVA);
    let pacote = remessa.pacote.clone();
    let caminho = bancada.publicar(remessa);
    let cortada = Resposta::Cortada {
        inteiro: pacote.len(),
        enviado: pacote[..pacote.len() / 2].to_vec(),
    };
    bancada.servidor.responder(&caminho, cortada);
    let erro = falha_ao_baixar(&bancada);
    assert!(matches!(erro, Erro::DownloadCortado { .. }));
    let resposta = Resposta::Corpo(pacote);
    bancada.servidor.responder(&caminho, resposta);
    let atualizador = bancada.atualizador();
    let segunda = atualizador.baixar(&bancada.novidade(), seguir);
    assert!(segunda.unwrap().trocar().is_ok());
}

#[test]
fn pacote_menor_que_o_assinado_e_recusado() {
    let bancada = Bancada::nova();
    let remessa = bancada.remessa(&bancada.fabricar(NOVA), NOVA);
    let pacote = remessa.pacote[..100].to_vec();
    bancada.publicar(Remessa { pacote, ..remessa });
    let erro = falha_ao_baixar(&bancada);
    assert!(matches!(erro, Erro::DownloadCortado { .. }));
}

#[test]
fn pacote_sem_fim_para_no_tamanho_assinado() {
    let bancada = Bancada::nova();
    let caminho = bancada.publicar_versao(NOVA);
    bancada.servidor.responder(&caminho, Resposta::SemFim);
    let erro = falha_ao_baixar(&bancada);
    assert!(matches!(erro, Erro::RespostaGrande { .. }));
}

#[test]
fn cancelar_no_meio_do_download_nao_deixa_rastro() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let erro = bancada
        .atualizador()
        .baixar(&bancada.novidade(), |_| ControlFlow::Break(()))
        .unwrap_err();
    assert!(matches!(erro, Erro::Cancelada));
    assert_eq!(nomes_ao_lado_do_app(&bancada), ["Exemplo.app"]);
}

#[test]
fn zip_com_caminho_malicioso_nao_escreve_fora_da_pasta() {
    let info = "Exemplo.app/Contents/Info.plist";
    let casos = [
        zip_com(&[Entrada::Arquivo(info), Entrada::Arquivo("../fugiu")]),
        zip_com(&[
            Entrada::Arquivo(info),
            Entrada::Arquivo("Exemplo.app/../../../fugiu"),
        ]),
        zip_com(&[
            Entrada::Arquivo(info),
            Entrada::Arquivo("Exemplo.app/../fugiu"),
        ]),
        zip_com(&[Entrada::Arquivo(info), Entrada::Arquivo("/fugiu")]),
        zip_com(&[
            Entrada::Atalho("Exemplo.app/saida", "../../../.."),
            Entrada::Arquivo("Exemplo.app/saida/fugiu"),
        ]),
        zip_com(&[Entrada::Arquivo(info), Entrada::Arquivo("fugiu")]),
        zip_com(&[Entrada::Arquivo("Exemplo/fugiu")]),
        zip_com(&[]),
        b"isto nao e um zip".to_vec(),
    ];
    for (numero, pacote) in casos.into_iter().enumerate() {
        let bancada = Bancada::nova();
        bancada.publicar(bancada.remessa_a_mao(IDENTIFICADOR, NOVA, pacote));
        let erro = falha_ao_baixar(&bancada);
        assert!(
            matches!(erro, Erro::PacoteInvalido(_)),
            "caso {numero}: {erro:?}"
        );
        assert!(!bancada.caminho().join("fugiu").exists());
        assert!(!bancada.caminho().join("Aplicativos/fugiu").exists());
    }
}

#[test]
fn atalho_para_fora_do_app_e_recusado() {
    for alvo in [
        "/etc/hosts",
        "../../../../etc/hosts",
        "../../vizinho",
        "nao-existe",
    ] {
        let bancada = Bancada::nova();
        let pacote = zip_com(&[
            Entrada::Arquivo("Exemplo.app/Contents/Info.plist"),
            Entrada::Atalho("Exemplo.app/Contents/atalho", alvo),
        ]);
        bancada.publicar(bancada.remessa_a_mao(IDENTIFICADOR, NOVA, pacote));
        let erro = falha_ao_baixar(&bancada);
        assert!(matches!(erro, Erro::PacoteInvalido(_)), "{alvo}: {erro:?}");
    }
}

#[test]
fn pacote_que_cresce_demais_ao_abrir_e_recusado() {
    const TAMANHO: u32 = 123_456;
    const QUASE_4_GB: u32 = u32::MAX - 1;
    let bancada = Bancada::nova();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for nome in ["Exemplo.app/um", "Exemplo.app/dois"] {
        zip.start_file(nome, SimpleFileOptions::default()).unwrap();
        zip.write_all(&vec![0; TAMANHO as usize]).unwrap();
    }
    let mut pacote = zip.finish().unwrap().into_inner();
    let mut trocados = 0;
    for posicao in 0..pacote.len() - 4 {
        if pacote[posicao..posicao + 4] == TAMANHO.to_le_bytes() {
            pacote[posicao..posicao + 4].copy_from_slice(&QUASE_4_GB.to_le_bytes());
            trocados += 1;
        }
    }
    assert_eq!(trocados, 4);
    bancada.publicar(bancada.remessa_a_mao(IDENTIFICADOR, NOVA, pacote));
    let erro = falha_ao_baixar(&bancada);
    assert!(matches!(erro, Erro::PacoteInvalido(_)), "{erro:?}");
}

#[test]
fn pacote_que_diz_uma_versao_e_traz_outra_e_recusado() {
    let bancada = Bancada::nova();
    let pacote = bancada.remessa(&bancada.fabricar("0.9.0"), "0.9.0").pacote;
    bancada.publicar(bancada.remessa_a_mao(IDENTIFICADOR, NOVA, pacote));
    let erro = falha_ao_baixar(&bancada);
    assert!(matches!(erro, Erro::VersaoDiferente { .. }));
}

#[test]
fn pacote_que_diz_um_app_e_traz_outro_e_recusado() {
    let bancada = Bancada::nova();
    let outro = bancada.caminho().join("outro/Exemplo.app");
    montar_app(&outro, "com.exemplo.outro", NOVA);
    let pacote = bancada.remessa(&outro, NOVA).pacote;
    bancada.publicar(bancada.remessa_a_mao(IDENTIFICADOR, NOVA, pacote));
    let erro = falha_ao_baixar(&bancada);
    assert!(matches!(erro, Erro::OutroApp { .. }));
}

#[test]
fn app_assinado_so_aceita_versao_com_o_selo_inteiro() {
    let bancada = Bancada::nova();
    assinar_no_mac(&bancada.app());
    let novo = bancada.fabricar(NOVA);
    assinar_no_mac(&novo);
    fs::write(novo.join("Contents/Resources/versao"), "mexido").unwrap();
    let pacote = bancada.caminho().join("Exemplo.zip");
    empacotar(&novo, &pacote).unwrap();
    let recusado = descrever(&pacote, "").unwrap_err();
    assert!(matches!(recusado, Erro::SeloQuebrado(_)));
    let pacote = fs::read(pacote).unwrap();
    bancada.publicar(bancada.remessa_a_mao(IDENTIFICADOR, NOVA, pacote));
    let erro = falha_ao_baixar(&bancada);
    assert!(matches!(erro, Erro::SeloQuebrado(_)), "{erro:?}");
}

#[test]
fn selo_do_app_sobrevive_ao_pacote() {
    let bancada = Bancada::nova();
    assinar_no_mac(&bancada.app());
    let novo = bancada.fabricar(NOVA);
    assinar_no_mac(&novo);
    bancada.publicar(bancada.remessa(&novo, NOVA));
    let atualizador = bancada.atualizador();
    let pronta = atualizador.baixar(&bancada.novidade(), seguir).unwrap();
    pronta.trocar().unwrap();
    let conferida = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(bancada.app())
        .status()
        .unwrap();
    assert!(conferida.success());
}

#[test]
fn duas_atualizacoes_ao_mesmo_tempo_nao_se_atropelam() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let atualizador = bancada.atualizador();
    let novidade = bancada.novidade();
    let pronta = atualizador.baixar(&novidade, seguir).unwrap();
    let segunda = atualizador.baixar(&novidade, seguir).unwrap_err();
    assert!(matches!(segunda, Erro::EmAndamento));
    atualizador.limpar_sobras().unwrap();
    pronta.trocar().unwrap();
    assert_eq!(
        retratar(&bancada.app()),
        retratar(&bancada.fabricar_de_novo(NOVA))
    );
}

#[test]
fn pasta_sem_permissao_diz_o_que_fazer() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let novidade = bancada.novidade();
    let app = bancada.app();
    let pasta = app.parent().unwrap();
    fs::set_permissions(pasta, fs::Permissions::from_mode(0o555)).unwrap();
    let erro = bancada.atualizador().baixar(&novidade, seguir).unwrap_err();
    fs::set_permissions(pasta, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        &erro,
        Erro::Arquivo { causa, .. } if causa.kind() == ErrorKind::PermissionDenied
    ));
    assert!(erro.o_que_fazer().starts_with("Mova o app"));
}

#[test]
fn app_movido_durante_o_download_nao_e_trocado() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let antes = retratar(&bancada.app());
    let atualizador = bancada.atualizador();
    let pronta = atualizador.baixar(&bancada.novidade(), seguir).unwrap();
    let mudado = bancada.caminho().join("Mudado.app");
    fs::rename(bancada.app(), &mudado).unwrap();
    let erro = pronta.trocar().unwrap_err();
    assert!(matches!(erro, Erro::AppMudouDeLugar));
    assert_eq!(antes, retratar(&mudado));
}

#[test]
fn app_aberto_em_pasta_provisoria_pede_para_ser_movido() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let provisorio = bancada.caminho().join("AppTranslocation/d/Exemplo.app");
    montar_app(&provisorio, IDENTIFICADOR, ATUAL);
    let erro = bancada
        .atualizador_de(&provisorio, ATUAL)
        .baixar(&bancada.novidade(), seguir)
        .unwrap_err();
    assert!(matches!(erro, Erro::PastaProvisoria));
}

#[test]
fn programa_fora_de_um_app_nao_tem_o_que_atualizar() {
    let bancada = Bancada::nova();
    let ajustes = Ajustes {
        endereco: &bancada.servidor.endereco(),
        versao: ATUAL,
        chave: &bancada.chave_publica(),
    };
    let erro = Atualizador::novo(&ajustes, bancada.estado()).unwrap_err();
    assert!(matches!(erro, Erro::ForaDeUmApp));
}

#[test]
fn pacote_com_versao_fora_do_formato_nao_e_descrito() {
    let bancada = Bancada::nova();
    let app = bancada.caminho().join("fabrica/Exemplo.app");
    montar_app(&app, IDENTIFICADOR, "1.2");
    let pacote = bancada.caminho().join("Exemplo.zip");
    empacotar(&app, &pacote).unwrap();
    let erro = descrever(&pacote, "").unwrap_err();
    assert!(matches!(erro, Erro::VersaoInvalida(versao) if versao == "1.2"));
}

#[test]
fn pasta_so_de_leitura_no_app_nao_impede_a_limpeza() {
    let bancada = Bancada::nova();
    let novo = bancada.fabricar(NOVA);
    let folhas = novo.join("Contents/Resources/folhas");
    fs::set_permissions(&folhas, fs::Permissions::from_mode(0o555)).unwrap();
    bancada.publicar(bancada.remessa(&novo, NOVA));
    fs::set_permissions(&folhas, fs::Permissions::from_mode(0o755)).unwrap();
    let atualizador = bancada.atualizador();
    drop(atualizador.baixar(&bancada.novidade(), seguir).unwrap());
    atualizador.limpar_sobras().unwrap();
    assert_eq!(nomes_ao_lado_do_app(&bancada), ["Exemplo.app"]);
}

#[test]
fn nome_que_o_github_mudaria_nao_e_descrito() {
    let bancada = Bancada::nova();
    let pacote = bancada.caminho().join("Meu Exemplo.zip");
    empacotar(&bancada.app(), &pacote).unwrap();
    let erro = descrever(&pacote, "").unwrap_err();
    assert!(matches!(erro, Erro::PacoteInvalido(_)));
}

#[test]
fn atualizador_pode_trabalhar_fora_da_linha_da_tela() {
    fn vai_para_outra_linha<T: Send + Sync + 'static>() {}
    vai_para_outra_linha::<Atualizador>();
    vai_para_outra_linha::<rookery_update::Pronta>();
    vai_para_outra_linha::<rookery_update::Trocada>();
}
