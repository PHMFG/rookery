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

use common::{CURRENT_VERSION, IDENTIFIER, NEW_VERSION, Workbench, create_app, snapshot};
use rookery_update::{Trigger, UpdateCheck, UpdateSettings, UpdateStage, Updater};

const CHILD_ROLE_FLAG: &str = "--filho";
const REOPEN_MESSAGE: &str = "pagina:42?busca=\"a b\"; $(echo x)";
const DELAY_BEFORE_SWAP: Duration = Duration::from_millis(2);
const CRASHES_DURING_SWAP: usize = 200;
const CRASHES_ALONG_WHOLE_UPDATE: usize = 100;

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if let Some(app) = app_of_this_program() {
        live_as_app(&app);
    } else if arguments
        .first()
        .is_some_and(|role| role == CHILD_ROLE_FLAG)
    {
        update_as_child(&arguments[1..]);
    } else {
        run_test("crash_at_each_stage", crash_at_each_stage);
        run_test("crash_during_the_swap", crash_during_the_swap);
        run_test("crash_at_any_moment", crash_at_any_moment);
        run_test(
            "app_reopens_on_the_new_version",
            app_reopens_on_the_new_version,
        );
    }
}

fn run_test(name: &str, test: fn()) {
    let start = Instant::now();
    test();
    println!("test {name} ... ok ({:.1?})", start.elapsed());
}

fn app_of_this_program() -> Option<PathBuf> {
    let program = env::current_exe().ok()?;
    let app = program.ancestors().nth(3)?;
    app.extension()
        .is_some_and(|extension| extension == "app")
        .then(|| app.to_owned())
}

fn release(updater: &Updater) -> Box<rookery_update::Release> {
    match updater.find(Trigger::OnLaunch, SystemTime::now()) {
        Ok(UpdateCheck::New(release)) => release,
        other => unreachable!("o teste publicou uma versão nova, mas veio {other:?}"),
    }
}

fn announce(stage: &str) {
    println!("{stage}");
    std::io::stdout().flush().expect("o teste lê esta saída");
}

fn sleep_forever() -> Infallible {
    loop {
        thread::sleep(Duration::from_secs(60));
    }
}

fn update_as_child(arguments: &[String]) {
    let [app, url, key, state, stop_at] = arguments else {
        unreachable!("o teste passa cinco argumentos")
    };
    let reach = |stage: &str| {
        if stage == stop_at || stage == "pronta" {
            announce(stage);
            spin_wait(DELAY_BEFORE_SWAP);
        }
        if stage == stop_at {
            match sleep_forever() {}
        }
    };
    let settings = UpdateSettings {
        url,
        version: CURRENT_VERSION,
        key,
    };
    let updater =
        Updater::for_app(Path::new(app), &settings, state).expect("os ajustes do teste servem");
    let release = release(&updater);
    let ready = updater
        .download(&release, |update_stage| {
            reach(match update_stage {
                UpdateStage::Downloading { received: 0, .. } => "comecando",
                UpdateStage::Downloading { .. } => "baixando",
                UpdateStage::Extracting => "extraindo",
                UpdateStage::Verifying => "conferindo",
                UpdateStage::Installing => "gravando",
            });
            ControlFlow::Continue(())
        })
        .expect("a versão nova é baixada");
    reach("pronta");
    let swapped = ready.swap().expect("a versão nova entra no lugar");
    reach("trocada");
    drop(swapped);
    updater.remove_leftovers().expect("a versão antiga sai");
    reach("limpa");
}

struct Victim {
    folder: PathBuf,
    app: PathBuf,
    state_dir: PathBuf,
}

impl Victim {
    fn new(workbench: &Workbench, name: &str) -> Self {
        let folder = workbench.path().join("vitimas").join(name);
        let app = folder.join("Exemplo.app");
        create_app(&app, IDENTIFIER, CURRENT_VERSION);
        let state = folder.join("estado");
        Self {
            folder,
            app,
            state_dir: state,
        }
    }

    fn update(&self, workbench: &Workbench, stop_at: &str) -> Child {
        Command::new(env::current_exe().expect("o teste sabe onde está"))
            .arg(CHILD_ROLE_FLAG)
            .arg(&self.app)
            .args([workbench.server.url(), workbench.public_key()])
            .arg(&self.state_dir)
            .arg(stop_at)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("o filho começa")
    }

    fn intact_version(&self, versions: &Versions) -> &'static str {
        let current = snapshot(&self.app);
        if current == versions.old {
            CURRENT_VERSION
        } else {
            assert_eq!(current, versions.new, "o app não é nem a antiga nem a nova");
            NEW_VERSION
        }
    }

    fn reopen(&self, workbench: &Workbench, versions: &Versions) -> &'static str {
        let before = self.intact_version(versions);
        let settings = UpdateSettings {
            url: &workbench.server.url(),
            version: before,
            key: &workbench.public_key(),
        };
        Updater::for_app(&self.app, &settings, &self.state_dir)
            .and_then(|updater| updater.remove_leftovers())
            .expect("a abertura seguinte arruma a pasta");
        assert_eq!(self.intact_version(versions), before);
        let mut names: Vec<_> = fs::read_dir(&self.folder)
            .expect("a pasta pode ser lida")
            .map(|entry| entry.expect("a pasta pode ser lida").file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["Exemplo.app", "estado"], "sobrou algo da troca");
        before
    }
}

struct Versions {
    old: common::Snapshot,
    new: common::Snapshot,
}

impl Versions {
    fn of(workbench: &Workbench) -> Self {
        Self {
            old: snapshot(&workbench.app()),
            new: snapshot(&workbench.build_reference_app(NEW_VERSION)),
        }
    }
}

fn kill(mut child: Child) {
    child.kill().expect("o filho recebe o SIGKILL");
    child.wait().expect("o filho termina");
}

fn wait_for_stage(child: &mut Child, stage: &str) {
    let output = child.stdout.take().expect("a saída do filho é lida");
    let reached = BufReader::new(output)
        .lines()
        .map_while(Result::ok)
        .any(|line| line == stage);
    assert!(reached, "o filho terminou antes de {stage}");
}

fn crash_at_each_stage() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let versions = Versions::of(&workbench);
    for (stage, expected) in [
        ("comecando", CURRENT_VERSION),
        ("baixando", CURRENT_VERSION),
        ("extraindo", CURRENT_VERSION),
        ("conferindo", CURRENT_VERSION),
        ("gravando", CURRENT_VERSION),
        ("pronta", CURRENT_VERSION),
        ("trocada", NEW_VERSION),
        ("limpa", NEW_VERSION),
    ] {
        let victim = Victim::new(&workbench, stage);
        let mut child = victim.update(&workbench, stage);
        wait_for_stage(&mut child, stage);
        kill(child);
        assert_eq!(victim.reopen(&workbench, &versions), expected);
    }
}

#[derive(Default)]
struct Scoreboard {
    old_count: AtomicUsize,
    new_count: AtomicUsize,
}

impl Scoreboard {
    fn record(&self, version: &str) {
        let counter = if version == NEW_VERSION {
            &self.new_count
        } else {
            &self.old_count
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }

    fn tally(&self, total: usize) -> (usize, usize) {
        let old_count = self.old_count.load(Ordering::Relaxed);
        let new_count = self.new_count.load(Ordering::Relaxed);
        println!("{total} quedas: {old_count} ficaram na antiga, {new_count} na nova, 0 sem app");
        assert_eq!(old_count + new_count, total);
        (old_count, new_count)
    }
}

fn repeat_in_parallel(total: usize, task: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    let cores = thread::available_parallelism().map_or(2, usize::from);
    thread::scope(|scope| {
        for _ in 0..(cores / 2).clamp(1, 8) {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    if number >= total {
                        break;
                    }
                    task(number);
                }
            });
        }
    });
}

fn crash_during_the_swap() {
    const STEP: Duration = Duration::from_micros(20);
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let versions = Versions::of(&workbench);
    let scoreboard = Scoreboard::default();
    repeat_in_parallel(CRASHES_DURING_SWAP, |number| {
        let victim = Victim::new(&workbench, &format!("troca-{number}"));
        let mut child = victim.update(&workbench, "nenhuma");
        wait_for_stage(&mut child, "pronta");
        spin_wait(STEP * number as u32);
        kill(child);
        scoreboard.record(victim.reopen(&workbench, &versions));
    });
    let (old_count, new_count) = scoreboard.tally(CRASHES_DURING_SWAP);
    assert!(old_count > 0, "nenhuma queda aconteceu antes da troca");
    assert!(new_count > 0, "nenhuma queda aconteceu depois da troca");
}

fn spin_wait(wait: Duration) {
    let start = Instant::now();
    while start.elapsed() < wait {
        std::hint::spin_loop();
    }
}

fn crash_at_any_moment() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let versions = Versions::of(&workbench);
    let full_run = Victim::new(&workbench, "inteira");
    let start = Instant::now();
    let mut child = full_run.update(&workbench, "nenhuma");
    assert!(child.wait().expect("o filho termina").success());
    let duration = start.elapsed();
    let scoreboard = Scoreboard::default();
    repeat_in_parallel(CRASHES_ALONG_WHOLE_UPDATE, |number| {
        let victim = Victim::new(&workbench, &format!("caminho-{number}"));
        let child = victim.update(&workbench, "nenhuma");
        thread::sleep(duration * 3 * number as u32 / CRASHES_ALONG_WHOLE_UPDATE as u32);
        kill(child);
        scoreboard.record(victim.reopen(&workbench, &versions));
    });
    scoreboard.tally(CRASHES_ALONG_WHOLE_UPDATE);
}

fn put_this_program_in_app(app: &Path) {
    let program = env::current_exe().expect("o teste sabe onde está");
    fs::copy(program, app.join("Contents/MacOS/exemplo")).expect("o programa entra no app");
}

fn app_reopens_on_the_new_version() {
    let workbench = Workbench::new();
    put_this_program_in_app(&workbench.app());
    let new_app = workbench.build_app(NEW_VERSION);
    put_this_program_in_app(&new_app);
    workbench.publish(workbench.upload(&new_app, NEW_VERSION));
    let folder = workbench.app().with_file_name("");
    let settings = [
        workbench.server.url(),
        workbench.public_key(),
        workbench.state_dir().display().to_string(),
    ];
    fs::write(folder.join("ajustes"), settings.join("\n")).expect("os ajustes são gravados");
    let old_run = Command::new(workbench.app().join("Contents/MacOS/exemplo"))
        .status()
        .expect("o app antigo abre");
    assert!(old_run.success());
    let log = folder.join("diario");
    let limit = Instant::now() + Duration::from_secs(60);
    let log_text = loop {
        let text = fs::read_to_string(&log).unwrap_or_default();
        if text.lines().count() >= 2 {
            break text;
        }
        assert!(Instant::now() < limit, "o app novo não abriu: {text}");
        thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(
        log_text,
        format!("{CURRENT_VERSION} fechou\n{NEW_VERSION} abriu com {REOPEN_MESSAGE}\n")
    );
    let leftover_count = fs::read_dir(&folder).map_or(0, Iterator::count);
    assert_eq!(leftover_count, 3, "só ficam o app, os ajustes e o diário");
}

fn live_as_app(app: &Path) {
    let folder = app.with_file_name("");
    let settings = fs::read_to_string(folder.join("ajustes")).expect("o teste deixou os ajustes");
    let version = fs::read_to_string(app.join("Contents/Resources/versao"))
        .expect("o app sabe a própria versão");
    let mut lines = settings.lines();
    let mut next_line = || lines.next().expect("o teste escreveu três linhas");
    let (url, key, state) = (next_line(), next_line(), next_line());
    let settings = UpdateSettings {
        url,
        version: &version,
        key,
    };
    let updater = Updater::new(&settings, state).expect("o programa está em um .app");
    let event = if version == CURRENT_VERSION {
        updater
            .download(&release(&updater), |_| ControlFlow::Continue(()))
            .and_then(rookery_update::Ready::swap)
            .and_then(|swapped| swapped.reopen(REOPEN_MESSAGE))
            .expect("o app se atualiza");
        thread::sleep(Duration::from_millis(500));
        "fechou".to_owned()
    } else {
        let text = updater
            .take_message()
            .expect("o texto pode ser lido")
            .unwrap_or_default();
        updater
            .remove_leftovers()
            .expect("a versão antiga pode ser apagada");
        format!("abriu com {text}")
    };
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("diario"))
        .and_then(|mut log| writeln!(log, "{version} {event}"))
        .expect("o diário é gravado");
}
