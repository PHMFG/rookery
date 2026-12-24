#[allow(dead_code, unused_imports, reason = "cada programa usa uma parte")]
mod common;

use std::convert::Infallible;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use common::{ATUAL, Bancada, IDENTIFICADOR, NOVA, montar_app, retratar};
use rookery_update::{Ajustes, Andamento, Atualizador, Ocasiao, Procura};

const PAPEL_DE_FILHO: &str = "--filho";
const TEXTO_ABERTO: &str = "pagina:42?busca=\"a b\"; $(echo x)";
const FOLGA_ANTES_DA_TROCA: Duration = Duration::from_millis(2);
const QUEDAS_NA_TROCA: usize = 200;
const QUEDAS_NO_CAMINHO_TODO: usize = 100;

fn main() {
    let argumentos: Vec<String> = env::args().skip(1).collect();
    if let Some(app) = app_deste_programa() {
        viver_como_app(&app);
    } else if argumentos
        .first()
        .is_some_and(|papel| papel == PAPEL_DE_FILHO)
    {
        atualizar_como_filho(&argumentos[1..]);
    } else {
        testar("queda_em_cada_etapa", queda_em_cada_etapa);
        testar("queda_durante_a_troca", queda_durante_a_troca);
        testar("queda_em_qualquer_momento", queda_em_qualquer_momento);
        testar("app_reabre_na_versao_nova", app_reabre_na_versao_nova);
    }
}

fn testar(nome: &str, teste: fn()) {
    let inicio = Instant::now();
    teste();
    println!("test {nome} ... ok ({:.1?})", inicio.elapsed());
}

fn app_deste_programa() -> Option<PathBuf> {
    let programa = env::current_exe().ok()?;
    let app = programa.ancestors().nth(3)?;
    app.extension()
        .is_some_and(|extensao| extensao == "app")
        .then(|| app.to_owned())
}

fn novidade(atualizador: &Atualizador) -> Box<rookery_update::Novidade> {
    match atualizador.procurar(Ocasiao::AoAbrir, SystemTime::now()) {
        Ok(Procura::Nova(novidade)) => novidade,
        outra => unreachable!("o teste publicou uma versão nova, mas veio {outra:?}"),
    }
}

fn dizer(etapa: &str) {
    println!("{etapa}");
    std::io::stdout().flush().expect("o teste lê esta saída");
}

fn dormir_para_sempre() -> Infallible {
    loop {
        thread::sleep(Duration::from_secs(60));
    }
}

fn atualizar_como_filho(argumentos: &[String]) {
    let [app, endereco, chave, estado, parada] = argumentos else {
        unreachable!("o teste passa cinco argumentos")
    };
    let chegar = |etapa: &str| {
        if etapa == parada || etapa == "pronta" {
            dizer(etapa);
            esperar_com_precisao(FOLGA_ANTES_DA_TROCA);
        }
        if etapa == parada {
            match dormir_para_sempre() {}
        }
    };
    let ajustes = Ajustes {
        endereco,
        versao: ATUAL,
        chave,
    };
    let atualizador =
        Atualizador::do_app(Path::new(app), &ajustes, estado).expect("os ajustes do teste servem");
    let novidade = novidade(&atualizador);
    let pronta = atualizador
        .baixar(&novidade, |andamento| {
            chegar(match andamento {
                Andamento::Baixando { recebidos: 0, .. } => "comecando",
                Andamento::Baixando { .. } => "baixando",
                Andamento::Extraindo => "extraindo",
                Andamento::Conferindo => "conferindo",
                Andamento::Gravando => "gravando",
            });
            ControlFlow::Continue(())
        })
        .expect("a versão nova é baixada");
    chegar("pronta");
    let trocada = pronta.trocar().expect("a versão nova entra no lugar");
    chegar("trocada");
    drop(trocada);
    atualizador.limpar_sobras().expect("a versão antiga sai");
    chegar("limpa");
}

struct Vitima {
    pasta: PathBuf,
    app: PathBuf,
    estado: PathBuf,
}

impl Vitima {
    fn nova(bancada: &Bancada, nome: &str) -> Self {
        let pasta = bancada.caminho().join("vitimas").join(nome);
        let app = pasta.join("Exemplo.app");
        montar_app(&app, IDENTIFICADOR, ATUAL);
        let estado = pasta.join("estado");
        Self { pasta, app, estado }
    }

    fn atualizar(&self, bancada: &Bancada, parada: &str) -> Child {
        Command::new(env::current_exe().expect("o teste sabe onde está"))
            .arg(PAPEL_DE_FILHO)
            .arg(&self.app)
            .args([bancada.servidor.endereco(), bancada.chave_publica()])
            .arg(&self.estado)
            .arg(parada)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("o filho começa")
    }

    fn versao_inteira(&self, versoes: &Versoes) -> &'static str {
        let retrato = retratar(&self.app);
        if retrato == versoes.antiga {
            ATUAL
        } else {
            assert_eq!(retrato, versoes.nova, "o app não é nem a antiga nem a nova");
            NOVA
        }
    }

    fn abrir_de_novo(&self, bancada: &Bancada, versoes: &Versoes) -> &'static str {
        let antes = self.versao_inteira(versoes);
        let ajustes = Ajustes {
            endereco: &bancada.servidor.endereco(),
            versao: antes,
            chave: &bancada.chave_publica(),
        };
        Atualizador::do_app(&self.app, &ajustes, &self.estado)
            .and_then(|atualizador| atualizador.limpar_sobras())
            .expect("a abertura seguinte arruma a pasta");
        assert_eq!(self.versao_inteira(versoes), antes);
        let mut nomes: Vec<_> = fs::read_dir(&self.pasta)
            .expect("a pasta pode ser lida")
            .map(|entrada| entrada.expect("a pasta pode ser lida").file_name())
            .collect();
        nomes.sort();
        assert_eq!(nomes, ["Exemplo.app", "estado"], "sobrou algo da troca");
        antes
    }
}

struct Versoes {
    antiga: common::Retrato,
    nova: common::Retrato,
}

impl Versoes {
    fn da(bancada: &Bancada) -> Self {
        Self {
            antiga: retratar(&bancada.app()),
            nova: retratar(&bancada.fabricar_de_novo(NOVA)),
        }
    }
}

fn matar(mut filho: Child) {
    filho.kill().expect("o filho recebe o SIGKILL");
    filho.wait().expect("o filho termina");
}

fn esperar_etapa(filho: &mut Child, etapa: &str) {
    let saida = filho.stdout.take().expect("a saída do filho é lida");
    let chegou = BufReader::new(saida)
        .lines()
        .map_while(Result::ok)
        .any(|linha| linha == etapa);
    assert!(chegou, "o filho terminou antes de {etapa}");
}

fn queda_em_cada_etapa() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let versoes = Versoes::da(&bancada);
    for (etapa, esperada) in [
        ("comecando", ATUAL),
        ("baixando", ATUAL),
        ("extraindo", ATUAL),
        ("conferindo", ATUAL),
        ("gravando", ATUAL),
        ("pronta", ATUAL),
        ("trocada", NOVA),
        ("limpa", NOVA),
    ] {
        let vitima = Vitima::nova(&bancada, etapa);
        let mut filho = vitima.atualizar(&bancada, etapa);
        esperar_etapa(&mut filho, etapa);
        matar(filho);
        assert_eq!(vitima.abrir_de_novo(&bancada, &versoes), esperada);
    }
}

#[derive(Default)]
struct Placar {
    antigas: AtomicUsize,
    novas: AtomicUsize,
}

impl Placar {
    fn anotar(&self, versao: &str) {
        let contador = if versao == NOVA {
            &self.novas
        } else {
            &self.antigas
        };
        contador.fetch_add(1, Ordering::Relaxed);
    }

    fn contar(&self, total: usize) -> (usize, usize) {
        let antigas = self.antigas.load(Ordering::Relaxed);
        let novas = self.novas.load(Ordering::Relaxed);
        println!("{total} quedas: {antigas} ficaram na antiga, {novas} na nova, 0 sem app");
        assert_eq!(antigas + novas, total);
        (antigas, novas)
    }
}

fn repetir_em_paralelo(total: usize, tarefa: impl Fn(usize) + Sync) {
    let proxima = AtomicUsize::new(0);
    let nucleos = thread::available_parallelism().map_or(2, usize::from);
    thread::scope(|linhas| {
        for _ in 0..(nucleos / 2).clamp(1, 8) {
            linhas.spawn(|| {
                loop {
                    let numero = proxima.fetch_add(1, Ordering::Relaxed);
                    if numero >= total {
                        break;
                    }
                    tarefa(numero);
                }
            });
        }
    });
}

fn queda_durante_a_troca() {
    const PASSO: Duration = Duration::from_micros(20);
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let versoes = Versoes::da(&bancada);
    let placar = Placar::default();
    repetir_em_paralelo(QUEDAS_NA_TROCA, |numero| {
        let vitima = Vitima::nova(&bancada, &format!("troca-{numero}"));
        let mut filho = vitima.atualizar(&bancada, "nenhuma");
        esperar_etapa(&mut filho, "pronta");
        esperar_com_precisao(PASSO * numero as u32);
        matar(filho);
        placar.anotar(vitima.abrir_de_novo(&bancada, &versoes));
    });
    let (antigas, novas) = placar.contar(QUEDAS_NA_TROCA);
    assert!(antigas > 0, "nenhuma queda aconteceu antes da troca");
    assert!(novas > 0, "nenhuma queda aconteceu depois da troca");
}

fn esperar_com_precisao(espera: Duration) {
    let inicio = Instant::now();
    while inicio.elapsed() < espera {
        std::hint::spin_loop();
    }
}

fn queda_em_qualquer_momento() {
    let bancada = Bancada::nova();
    bancada.publicar_versao(NOVA);
    let versoes = Versoes::da(&bancada);
    let inteira = Vitima::nova(&bancada, "inteira");
    let inicio = Instant::now();
    let mut filho = inteira.atualizar(&bancada, "nenhuma");
    assert!(filho.wait().expect("o filho termina").success());
    let duracao = inicio.elapsed();
    let placar = Placar::default();
    repetir_em_paralelo(QUEDAS_NO_CAMINHO_TODO, |numero| {
        let vitima = Vitima::nova(&bancada, &format!("caminho-{numero}"));
        let filho = vitima.atualizar(&bancada, "nenhuma");
        thread::sleep(duracao * 3 * numero as u32 / QUEDAS_NO_CAMINHO_TODO as u32);
        matar(filho);
        placar.anotar(vitima.abrir_de_novo(&bancada, &versoes));
    });
    placar.contar(QUEDAS_NO_CAMINHO_TODO);
}

fn por_este_programa_no_app(app: &Path) {
    let programa = env::current_exe().expect("o teste sabe onde está");
    fs::copy(programa, app.join("Contents/MacOS/exemplo")).expect("o programa entra no app");
}

fn app_reabre_na_versao_nova() {
    let bancada = Bancada::nova();
    por_este_programa_no_app(&bancada.app());
    let novo = bancada.fabricar(NOVA);
    por_este_programa_no_app(&novo);
    bancada.publicar(bancada.remessa(&novo, NOVA));
    let pasta = bancada.app().with_file_name("");
    let ajustes = [
        bancada.servidor.endereco(),
        bancada.chave_publica(),
        bancada.estado().display().to_string(),
    ];
    fs::write(pasta.join("ajustes"), ajustes.join("\n")).expect("os ajustes são gravados");
    let antiga = Command::new(bancada.app().join("Contents/MacOS/exemplo"))
        .status()
        .expect("o app antigo abre");
    assert!(antiga.success());
    let diario = pasta.join("diario");
    let limite = Instant::now() + Duration::from_secs(60);
    let linhas = loop {
        let texto = fs::read_to_string(&diario).unwrap_or_default();
        if texto.lines().count() >= 2 {
            break texto;
        }
        assert!(Instant::now() < limite, "o app novo não abriu: {texto}");
        thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(
        linhas,
        format!("{ATUAL} fechou\n{NOVA} abriu com {TEXTO_ABERTO}\n")
    );
    let sobras = fs::read_dir(&pasta).map_or(0, Iterator::count);
    assert_eq!(sobras, 3, "só ficam o app, os ajustes e o diário");
}

fn viver_como_app(app: &Path) {
    let pasta = app.with_file_name("");
    let ajustes = fs::read_to_string(pasta.join("ajustes")).expect("o teste deixou os ajustes");
    let versao = fs::read_to_string(app.join("Contents/Resources/versao"))
        .expect("o app sabe a própria versão");
    let mut linhas = ajustes.lines();
    let mut proxima = || linhas.next().expect("o teste escreveu três linhas");
    let (endereco, chave, estado) = (proxima(), proxima(), proxima());
    let ajustes = Ajustes {
        endereco,
        versao: &versao,
        chave,
    };
    let atualizador = Atualizador::novo(&ajustes, estado).expect("o programa está em um .app");
    let frase = if versao == ATUAL {
        atualizador
            .baixar(&novidade(&atualizador), |_| ControlFlow::Continue(()))
            .and_then(rookery_update::Pronta::trocar)
            .and_then(|trocada| trocada.reabrir(TEXTO_ABERTO))
            .expect("o app se atualiza");
        thread::sleep(Duration::from_millis(500));
        "fechou".to_owned()
    } else {
        let texto = atualizador
            .receber_texto()
            .expect("o texto pode ser lido")
            .unwrap_or_default();
        atualizador
            .limpar_sobras()
            .expect("a versão antiga pode ser apagada");
        format!("abriu com {texto}")
    };
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(pasta.join("diario"))
        .and_then(|mut diario| writeln!(diario, "{versao} {frase}"))
        .expect("o diário é gravado");
}
