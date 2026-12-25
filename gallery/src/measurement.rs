use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AsyncWindowContext, Context, Entity, WeakEntity, Window};
use rookery_tokens::ColorMode;
use rookery_ui::{Mosaic, Motion, ThemeExt, set_color_mode, set_motion};

use crate::window::Gallery;

const MEGA: f64 = 1024.0 * 1024.0;
const SMALLEST_PART: f64 = 2.0;
const REST: Duration = Duration::from_secs(3);
const WAIT_STEP: Duration = Duration::from_millis(2);
const WAIT_LIMIT: Duration = Duration::from_secs(10);

struct ScrollRun {
    name: &'static str,
    points_per_second: f64,
    duration: Duration,
}

const SCROLL_RUNS: [ScrollRun; 3] = [
    ScrollRun {
        name: "devagar",
        points_per_second: 1_500.0,
        duration: Duration::from_secs(4),
    },
    ScrollRun {
        name: "rápido",
        points_per_second: 12_000.0,
        duration: Duration::from_secs(4),
    },
    ScrollRun {
        name: "arrastando a barra",
        points_per_second: 400_000.0,
        duration: Duration::from_secs(4),
    },
];

struct Rehearsal {
    name: &'static str,
    times: usize,
    each: Duration,
    act: fn(&mut Gallery, &mut Window, &mut Context<Gallery>),
}

const REHEARSALS: [Rehearsal; 3] = [
    Rehearsal {
        name: "movimento: anoitecer na janela inteira",
        times: 4,
        each: Duration::from_millis(1_300),
        act: |_, _, cx| {
            let other = match cx.theme().mode {
                ColorMode::Light => ColorMode::Dark,
                ColorMode::Dark => ColorMode::Light,
            };
            set_color_mode(cx, other);
        },
    },
    Rehearsal {
        name: "movimento: chegada das fotos",
        times: 3,
        each: Duration::from_millis(1_800),
        act: Gallery::search,
    },
    Rehearsal {
        name: "movimento: formação, do mosaico para a lista e de volta",
        times: 4,
        each: Duration::from_millis(1_000),
        act: Gallery::toggle_view,
    },
];

#[derive(Default)]
struct Frames {
    last: Option<Instant>,
    intervals: Vec<f64>,
    visible: usize,
    ready: usize,
    unfocused: usize,
}

struct Memory {
    now: f64,
    peak: f64,
    parts: Vec<(String, f64)>,
}

pub(crate) fn init(
    mosaic: Entity<Mosaic>,
    opened_at: Instant,
    window: &mut Window,
    cx: &mut Context<Gallery>,
) {
    let first = Rc::new(RefCell::new(None));
    let record = Rc::clone(&first);
    window.on_next_frame(move |_, _| *record.borrow_mut() = Some(opened_at.elapsed()));
    cx.spawn_in(window, async move |gallery, cx| {
        measure(&mosaic, opened_at, &first, cx).await;
        for rehearsal in &REHEARSALS {
            rehearse(rehearsal, &gallery, &mosaic, cx).await;
        }
        report_memory("depois dos movimentos", &mosaic, cx).await;
        let _app_closed = cx.update(|_, cx| cx.quit());
    })
    .detach();
}

async fn measure(
    mosaic: &Entity<Mosaic>,
    opened_at: Instant,
    first: &RefCell<Option<Duration>>,
    cx: &mut AsyncWindowContext,
) {
    wait_for_images(mosaic, cx).await;
    let complete = opened_at.elapsed();
    if let Some(first) = *first.borrow() {
        println!("janela na tela        {:>7.0} ms", milliseconds(first));
    }
    println!("miniaturas na tela    {:>7.0} ms", milliseconds(complete));
    cx.background_executor().timer(REST).await;
    report_memory("parado", mosaic, cx).await;
    for scroll_run in &SCROLL_RUNS {
        scroll(scroll_run, mosaic, cx).await;
        report_memory(scroll_run.name, mosaic, cx).await;
    }
    let _window_closed = cx.update(|_, cx| {
        mosaic.update(cx, |mosaic, cx| mosaic.scroll_to(0.0, cx));
    });
    wait_for_images(mosaic, cx).await;
    cx.background_executor().timer(REST).await;
    report_memory("de volta ao começo", mosaic, cx).await;
}

async fn wait_for_images(mosaic: &Entity<Mosaic>, cx: &mut AsyncWindowContext) {
    let start = Instant::now();
    while start.elapsed() < WAIT_LIMIT {
        let count = cx.update(|_, cx| mosaic.read(cx).count());
        if count.is_ok_and(|c| c.visible > 0 && c.visible == c.visible_ready) {
            return;
        }
        cx.background_executor().timer(WAIT_STEP).await;
    }
    println!("as miniaturas não chegaram em {WAIT_LIMIT:?}");
}

async fn scroll(scroll_run: &ScrollRun, mosaic: &Entity<Mosaic>, cx: &mut AsyncWindowContext) {
    let frames = Rc::new(RefCell::new(Frames::default()));
    let _window_closed = cx.update(|window, _| {
        advance(
            mosaic.clone(),
            Rc::clone(&frames),
            scroll_run.points_per_second,
            Instant::now() + scroll_run.duration,
            window,
        );
    });
    cx.background_executor().timer(scroll_run.duration).await;
    report(scroll_run.name, &mut frames.borrow_mut());
}

fn advance(
    mosaic: Entity<Mosaic>,
    frames: Rc<RefCell<Frames>>,
    speed: f64,
    end: Instant,
    window: &mut Window,
) {
    window.on_next_frame(move |window, cx| {
        let now = Instant::now();
        let previous = frames.borrow_mut().last.replace(now);
        if let Some(previous) = previous {
            let elapsed = now - previous;
            frames.borrow_mut().intervals.push(milliseconds(elapsed));
            if !window.is_window_active() {
                frames.borrow_mut().unfocused += 1;
            }
            mosaic.update(cx, |mosaic, cx| {
                let count = mosaic.count();
                frames.borrow_mut().visible += count.visible;
                frames.borrow_mut().ready += count.visible_ready;
                let position = mosaic.scroll_offset() + speed * elapsed.as_secs_f64();
                let wrapped = if position >= mosaic.max_scroll() {
                    0.0
                } else {
                    position
                };
                mosaic.scroll_to(wrapped, cx);
            });
        }
        if now < end {
            advance(mosaic, frames, speed, end, window);
        }
    });
}

async fn rehearse(
    rehearsal: &Rehearsal,
    gallery: &WeakEntity<Gallery>,
    mosaic: &Entity<Mosaic>,
    cx: &mut AsyncWindowContext,
) {
    let frames = Rc::new(RefCell::new(Frames::default()));
    let duration = rehearsal.each * rehearsal.times as u32;
    let _window_closed = cx.update(|window, cx| {
        set_motion(cx, Motion::Full);
        watch(
            mosaic.clone(),
            Rc::clone(&frames),
            Instant::now() + duration,
            window,
        );
    });
    for _ in 0..rehearsal.times {
        let _window_closed = gallery.update_in(cx, rehearsal.act);
        cx.background_executor().timer(rehearsal.each).await;
    }
    report(rehearsal.name, &mut frames.borrow_mut());
}

fn watch(mosaic: Entity<Mosaic>, frames: Rc<RefCell<Frames>>, end: Instant, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        let now = Instant::now();
        let count = mosaic.read(cx).count();
        let previous = frames.borrow_mut().last.replace(now);
        if let Some(previous) = previous {
            let mut frames = frames.borrow_mut();
            frames.intervals.push(milliseconds(now - previous));
            frames.visible += count.visible;
            frames.ready += count.visible_ready;
            frames.unfocused += usize::from(!window.is_window_active());
        }
        if now < end {
            watch(mosaic, frames, end, window);
        }
    });
}

fn report(name: &str, frames: &mut Frames) {
    let intervals = &mut frames.intervals;
    intervals.sort_by(f64::total_cmp);
    let Some(largest) = intervals.last() else {
        return println!("{name}: nenhum quadro foi desenhado");
    };
    let percentile = |part: f64| intervals[(intervals.len() as f64 * part) as usize];
    println!(
        "{name}: {} quadros, meio {:.1} ms, 95% até {:.1} ms, 99% até {:.1} ms, pior {largest:.1} ms",
        intervals.len(),
        percentile(0.5),
        percentile(0.95),
        percentile(0.99),
    );
    println!(
        "{name}: {:.1}% das imagens já estavam prontas ao aparecer",
        100.0 * frames.ready as f64 / frames.visible.max(1) as f64
    );
    if frames.unfocused > 0 {
        println!(
            "{name}: {} quadros com a janela fora de foco, onde o limite é 30 por segundo",
            frames.unfocused
        );
    }
}

async fn report_memory(name: &str, mosaic: &Entity<Mosaic>, cx: &mut AsyncWindowContext) {
    let memory = cx.background_executor().spawn(async { memory() }).await;
    let images = cx
        .update(|_, cx| mosaic.read(cx).count().in_memory)
        .unwrap_or_default();
    let Some(memory) = memory else {
        return println!("{name}: o comando footprint não respondeu");
    };
    println!(
        "{name}: {:.1} MB, pico {:.1} MB, {images} miniaturas abertas",
        memory.now, memory.peak
    );
    for (part, size) in memory.parts {
        println!("    {size:>5.1} MB  {part}");
    }
}

fn memory() -> Option<Memory> {
    let output = Command::new("/usr/bin/footprint")
        .args(["--format", "bytes", &std::process::id().to_string()])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    Some(Memory {
        now: field(&text, "phys_footprint:")?,
        peak: field(&text, "phys_footprint_peak:")?,
        parts: text.lines().filter_map(part).collect(),
    })
}

fn field(text: &str, name: &str) -> Option<f64> {
    let (_, rest) = text.split_once(name)?;
    let bytes: f64 = rest.split_whitespace().next()?.parse().ok()?;
    Some(bytes / MEGA)
}

fn part(line: &str) -> Option<(String, f64)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [dirty, "B", _, "B", _, "B", _, name @ ..] = words.as_slice() else {
        return None;
    };
    let size = dirty.parse::<f64>().ok()? / MEGA;
    (size >= SMALLEST_PART).then(|| (name.join(" "), size))
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_category_stays_out_of_the_report() {
        let large = "33554432 B  0 B  0 B  21  IOSurface";
        assert_eq!(part(large), Some(("IOSurface".to_owned(), 32.0)));
        assert_eq!(part("4096 B  0 B  0 B  1  Foundation"), None);
        assert_eq!(part("Dirty Clean Reclaimable Regions Category"), None);
    }
}
