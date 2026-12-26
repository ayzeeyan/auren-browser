//! A scripted self-measurement, run instead of a normal session when `AUREN_BENCH` names an output
//! file. A normal session attaches none of these hooks and starts none of these threads.
//!
//! Script: launch, toggle the sidebar repeatedly, rest, write JSON, quit. With `AUREN_BENCH_TABS`
//! set to a count, a space and one or more addresses, it measures that many web tabs instead.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::sleep;
use std::time::{Duration, Instant};

use auren_core::{Location, Memory, TabId};
use auren_ui::{Command, Shell};
use rune::{App, AppHandle, FrameOutcome, Key, KeyEvent, Mods};

const WARM_UP: Duration = Duration::from_secs(3);
const TOGGLES: usize = 20;
const TOGGLE_GAP: Duration = Duration::from_millis(1000);
/// Rune releases spare memory after 10 s without a frame, so idle is sampled after that.
const REST: Duration = Duration::from_secs(15);
const IDLE: Duration = Duration::from_secs(30);

struct Frame {
    started: Instant,
    /// UI-thread time to update, lay out, paint and submit.
    cpu_ms: f64,
}

type Frames = Arc<Mutex<Vec<Frame>>>;

fn lock(frames: &Frames) -> MutexGuard<'_, Vec<Frame>> {
    frames.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn attach(app: App<Shell>, output: PathBuf, process_start: Instant) -> App<Shell> {
    let frames: Frames = Arc::default();
    let handle = app.handle();
    let recorded = frames.clone();
    app.on_frame_encoded(move |frame| {
        if frame.outcome() == FrameOutcome::Drawn {
            lock(&recorded).push(Frame {
                started: frame.started().unwrap_or(frame.at()),
                cpu_ms: frame.update_ms().unwrap_or(0.0) + frame.encode_ms().unwrap_or(0.0),
            });
        }
    })
    .on_ready(move |_| {
        let (handle, frames, output) = (handle.clone(), frames.clone(), output.clone());
        std::thread::spawn(move || {
            let report = match std::env::var("AUREN_BENCH_TABS") {
                Ok(plan) => measure_tabs(&handle, &plan),
                Err(_) => measure(&handle, &frames, process_start),
            };
            if let Err(error) = std::fs::write(&output, report) {
                eprintln!("auren: cannot write {}: {error}", output.display());
            }
            handle.quit();
        });
    })
}

fn measure(handle: &AppHandle<Shell>, frames: &Frames, process_start: Instant) -> String {
    sleep(WARM_UP);
    let launched = procwatch::usage();
    let launch_frames = lock(frames).len();

    let mut toggled = Vec::with_capacity(TOGGLES);
    for _ in 0..TOGGLES {
        toggled.push(Instant::now());
        handle.update(|_, tx| {
            // As a key press: a change made from outside the UI thread would land at once.
            let mods = Mods { cmd: true, ..Mods::default() };
            tx.send_key(KeyEvent { key: Key::Command('b'), mods });
        });
        sleep(TOGGLE_GAP);
    }
    let animated = procwatch::usage();

    sleep(REST);
    let frames_before = lock(frames).len();
    let before = procwatch::usage();
    let idle_from = Instant::now();
    sleep(IDLE);
    let idle = idle_from.elapsed();
    let after = procwatch::usage();
    let frames = lock(frames);

    let mut settle_ms = Vec::new();
    let mut gaps_ms = Vec::new();
    let mut cpu_ms = Vec::new();
    for &from in &toggled {
        let run: Vec<&Frame> = frames.iter().filter(|f| f.started >= from && f.started < from + TOGGLE_GAP).collect();
        gaps_ms.extend(run.windows(2).map(|w| ms(w[1].started - w[0].started)));
        cpu_ms.extend(run.iter().map(|f| f.cpu_ms));
        settle_ms.extend(run.last().map(|f| ms(f.started - from)));
    }
    let idle_cpu = match (before.cpu_time, after.cpu_time) {
        (Some(a), Some(b)) => Some((b - a).as_secs_f64() / idle.as_secs_f64() * 100.0),
        _ => None,
    };

    let mut out = String::from("{\n");
    let mut field = |name: &str, value: String| {
        let comma = if out.len() > 2 { ",\n" } else { "" };
        write!(out, "{comma}  \"{name}\": {value}").ok();
    };
    let profile = if cfg!(debug_assertions) { "debug" } else { "release" };
    field("profile", format!("\"{profile}\""));
    field(
        "gpu",
        handle
            .gpu_adapter_info()
            .map_or("null".into(), |gpu| format!("{:?}", format!("{} ({:?})", gpu.name, gpu.backend))),
    );
    let marks: Vec<String> = rune::marks::marks()
        .iter()
        .map(|(name, at)| format!("\"{name}\": {:.1}", ms(at.saturating_duration_since(process_start))))
        .collect();
    field("startup_ms_since_process_start", format!("{{{}}}", marks.join(", ")));
    for (name, usage) in [("after_launch", &launched), ("after_animation", &animated), ("idle", &after)] {
        field(
            &format!("memory_mb_{name}"),
            format!(
                "{{\"working_set\": {}, \"private_working_set\": {}, \"private_commit\": {}, \"peak_working_set\": {}}}",
                mb(usage.resident),
                mb(usage.anonymous_resident),
                mb(usage.private_commit),
                mb(usage.resident_peak),
            ),
        );
    }
    field("idle_seconds", format!("{:.1}", idle.as_secs_f64()));
    field("idle_cpu_percent_of_one_core", idle_cpu.map_or("null".into(), |v| format!("{v:.3}")));
    field("idle_frames_drawn", (frames.len() - frames_before).to_string());
    field("launch_frames_drawn", launch_frames.to_string());
    field("sidebar_toggles", TOGGLES.to_string());
    field("animation_frames", cpu_ms.len().to_string());
    field("animation_settle_ms", summary(&mut settle_ms));
    field("animation_frame_gap_ms", summary(&mut gaps_ms));
    field("animation_frame_cpu_ms", summary(&mut cpu_ms));
    out.push_str("\n}\n");
    out
}

/// The private memory of every process of Auren's, and the processor time they have used.
struct Sample {
    /// Private bytes by what the processes are for.
    roles: BTreeMap<&'static str, u64>,
    processes: usize,
    memory: u64,
    cpu: f64,
}

fn sample(handle: &AppHandle<Shell>) -> Sample {
    let (send, receive) = mpsc::channel();
    handle.update(move |shell, _| drop(send.send(shell.processes())));
    let processes = receive.recv_timeout(Duration::from_secs(20)).unwrap_or_default();
    let mut roles = BTreeMap::new();
    for process in &processes {
        *roles.entry(process.role).or_insert(0) += process.memory;
    }
    Sample {
        roles,
        processes: processes.len(),
        memory: processes.iter().map(|p| p.memory).sum(),
        cpu: processes.iter().map(|p| p.cpu).sum(),
    }
}

fn run(handle: &AppHandle<Shell>, command: impl FnOnce(&Shell) -> Option<Command> + Send + 'static) {
    handle.update(move |shell, tx| {
        if let Some(command) = command(shell) {
            shell.run(command, tx);
        }
    });
}

/// Opens web tabs, showing each so that it loads, then lets them run, pause and unload in turn.
fn measure_tabs(handle: &AppHandle<Shell>, plan: &str) -> String {
    let mut words = plan.split_whitespace();
    let count: usize = words.next().and_then(|n| n.parse().ok()).unwrap_or(1);
    let pages: Vec<Location> = words.filter_map(Location::from_url).collect();
    sleep(WARM_UP);
    let empty = sample(handle);
    run(handle, |_| Some(Command::SetMemory(Memory::Performance)));
    for page in pages.iter().cycle().take(count) {
        let page = page.clone();
        run(handle, move |_| Some(Command::OpenInNewTab(page)));
        run(handle, |_| Some(Command::SelectLast));
        sleep(Duration::from_millis(700));
    }
    let settle = |seconds| {
        sleep(Duration::from_secs(seconds));
        let before = sample(handle);
        let from = Instant::now();
        sleep(Duration::from_secs(10));
        let after = sample(handle);
        let cpu = (after.cpu - before.cpu) / from.elapsed().as_secs_f64() * 100.0;
        (after, cpu)
    };
    let loaded = settle(15);
    run(handle, |_| Some(Command::SetMemory(Memory::Saver)));
    let paused = settle(50);
    let unload_all = || {
        for _ in 0..count {
            run(handle, |shell| {
                let active = shell.browser().active();
                let idle = |id: &TabId| *id != active && shell.has_page(*id);
                shell.browser().all_tabs().map(|tab| tab.id()).find(idle).map(Command::Unload)
            });
        }
    };
    unload_all();
    let unloaded = settle(10);
    // Around once more: what grows again is lost, what does not is kept for reuse.
    run(handle, |_| Some(Command::SetMemory(Memory::Performance)));
    for _ in 0..count {
        run(handle, |_| Some(Command::SelectRelative(1)));
        sleep(Duration::from_millis(700));
    }
    unload_all();
    let again = settle(10);
    let line = |name: &str, (sample, cpu): &(Sample, f64)| {
        let roles: Vec<String> =
            sample.roles.iter().map(|(role, bytes)| format!("\"{role}\": {}", mb(Some(*bytes)))).collect();
        format!(
            "  \"{name}\": {{\"processes\": {}, \"private_mb\": {}, \"cpu_percent_of_one_core\": {cpu:.2}, \"by_role_mb\": {{{}}}}}",
            sample.processes,
            mb(Some(sample.memory)),
            roles.join(", "),
        )
    };
    let parts = [
        format!("  \"tabs\": {count}"),
        line("empty", &(empty, 0.0)),
        line("loaded", &loaded),
        line("paused", &paused),
        line("unloaded_but_one", &unloaded),
        line("reloaded_and_unloaded_again", &again),
    ];
    format!("{{\n{}\n}}\n", parts.join(",\n"))
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn mb(bytes: Option<u64>) -> String {
    bytes.map_or("null".into(), |b| format!("{:.1}", b as f64 / (1024.0 * 1024.0)))
}

fn summary(values: &mut [f64]) -> String {
    values.sort_by(f64::total_cmp);
    let Some(last) = values.len().checked_sub(1) else {
        return "null".into();
    };
    let at = |q: f64| values[(last as f64 * q).round() as usize];
    format!(
        "{{\"p50\": {:.2}, \"p95\": {:.2}, \"p99\": {:.2}, \"max\": {:.2}}}",
        at(0.5),
        at(0.95),
        at(0.99),
        values[last]
    )
}
