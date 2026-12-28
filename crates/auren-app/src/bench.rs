//! A scripted self-measurement, run instead of a normal session when `AUREN_BENCH` names an output
//! file. A normal session attaches none of these hooks and starts none of these threads.
//!
//! Script: launch, switch tabs and workspaces, open the address card, toggle the sidebar, rest, write
//! JSON, quit. With `AUREN_BENCH_SOLID` the window opens without glass. With `AUREN_BENCH_TABS`
//! set to a count, a space and one or more addresses, it measures that many web tabs instead, and with
//! `AUREN_BENCH_SLEEK` set to an address, Sleek mode over two tabs of that page.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use auren_core::{Location, Memory, SidebarMode, TabId};
use auren_ui::{Command, Shell};
use rune::{App, AppHandle, FrameOutcome, Key, KeyEvent, Mods};

const WARM_UP: Duration = Duration::from_secs(3);
const TOGGLES: usize = 20;
const RESPONSES: usize = 30;
const TOGGLE_GAP: Duration = Duration::from_millis(1000);
/// A frame so long after the last is no part of the movement. The new tab page's clock draws one each minute.
const APART: f64 = 100.0;
/// Rune releases spare memory after 10 s without a frame, so idle is sampled after that.
const REST: Duration = Duration::from_secs(15);
const IDLE: Duration = Duration::from_secs(30);

struct Frame {
    seq: u64,
    started: Instant,
    /// When the display showed it, as DXGI reports.
    shown: Option<Instant>,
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
    let presented = frames.clone();
    app.on_frame_encoded(move |frame| {
        if frame.outcome() == FrameOutcome::Drawn {
            lock(&recorded).push(Frame {
                seq: frame.seq(),
                shown: None,
                started: frame.started().unwrap_or(frame.at()),
                cpu_ms: frame.update_ms().unwrap_or(0.0) + frame.encode_ms().unwrap_or(0.0),
            });
        }
    })
    .on_frame_presented(move |frame| {
        if let Some(drawn) = lock(&presented).iter_mut().rev().find(|f| f.seq == frame.seq()) {
            drawn.shown = frame.presented_at();
        }
    })
    .on_ready(move |_| {
        let (handle, frames, output) = (handle.clone(), frames.clone(), output.clone());
        std::thread::spawn(move || {
            let report = if let Ok(plan) = std::env::var("AUREN_BENCH_TABS") {
                measure_tabs(&handle, &plan)
            } else if let Ok(page) = std::env::var("AUREN_BENCH_SLEEK") {
                measure_sleek(&handle, &frames, &page)
            } else {
                measure(&handle, &frames, process_start)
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

    // Three workspaces of eight tabs.
    for workspace in 0..3 {
        if workspace > 0 {
            run(handle, |_| Some(Command::NewWorkspace));
        }
        for _ in 0..7 {
            run(handle, |_| Some(Command::NewTab));
        }
    }
    sleep(Duration::from_secs(2));
    let ctrl = |key| KeyEvent { key, mods: Mods { cmd: true, ..Mods::default() } };
    let escape = KeyEvent { key: Key::Escape, mods: Mods::default() };
    let tab_switch = respond(handle, frames, 1, |_| ctrl(Key::Tab));
    let workspace_switch = respond(handle, frames, 1, |i| KeyEvent {
        key: Key::Text(format!("{}", i % 3 + 1)),
        mods: Mods { alt: true, ..Mods::default() },
    });
    // Every other press closes it, and is not counted.
    let address = respond(handle, frames, 2, |i| if i % 2 == 0 { ctrl(Key::Command('l')) } else { escape.clone() });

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
    let mut shown_ms = Vec::new();
    let mut cpu_ms = Vec::new();
    let mut apart = 0;
    for &from in &toggled {
        let mut run: Vec<&Frame> =
            frames.iter().filter(|f| f.started >= from && f.started < from + TOGGLE_GAP).collect();
        let moved = 1 + run.windows(2).take_while(|w| ms(w[1].started - w[0].started) < APART).count();
        apart += run.len().saturating_sub(moved);
        run.truncate(moved);
        gaps_ms.extend(run.windows(2).map(|w| ms(w[1].started - w[0].started)));
        let shown: Vec<Instant> = run.iter().filter_map(|f| f.shown).collect();
        shown_ms.extend(shown.windows(2).map(|w| ms(w[1].saturating_duration_since(w[0]))));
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
    field("frames_apart_from_movements", apart.to_string());
    field("animation_settle_ms", summary(&mut settle_ms));
    field("animation_frame_gap_ms", summary(&mut gaps_ms));
    field("animation_frame_cpu_ms", summary(&mut cpu_ms));
    // Between frames as the display showed them, and from a key press to the first frame shown after it.
    field("animation_shown_gap_ms", summary(&mut shown_ms));
    for (name, mut values) in
        [("tab_switch", tab_switch), ("workspace_switch", workspace_switch), ("address_open", address)]
    {
        let [submitted, shown] = &mut values;
        field(
            &format!("{name}_ms"),
            format!("{{\"submitted\": {}, \"shown\": {}}}", summary(submitted), summary(shown)),
        );
    }
    out.push_str("\n}\n");
    out
}

/// Frames drawn and processor time used while nothing happens, over [`IDLE`]; the engine's processes apart.
fn rest(handle: &AppHandle<Shell>, frames: &Frames) -> String {
    sleep(REST);
    let all = sample(handle);
    // Asking draws a frame by itself, which is none of those to count.
    sleep(Duration::from_millis(500));
    let (drawn, own) = (lock(frames).len(), procwatch::usage().cpu_time);
    let from = Instant::now();
    sleep(IDLE);
    let seconds = from.elapsed().as_secs_f64();
    let own = match (own, procwatch::usage().cpu_time) {
        (Some(a), Some(b)) => (b - a).as_secs_f64(),
        _ => 0.0,
    };
    let drawn = lock(frames).len() - drawn;
    let total = sample(handle).cpu - all.cpu;
    let percent = |spent: f64| spent / seconds * 100.0;
    format!(
        "{{\"seconds\": {seconds:.1}, \"frames_drawn\": {drawn}, \"auren_cpu_percent_of_one_core\": {:.3}, \"all_cpu_percent_of_one_core\": {:.3}}}",
        percent(own),
        percent(total),
    )
}

/// Brings the sidebar out and sends it back with the keyboard, and looks at every frame of it.
fn reveal(handle: &AppHandle<Shell>, frames: &Frames) -> String {
    let press = || KeyEvent { key: Key::Command('b'), mods: Mods { cmd: true, ..Mods::default() } };
    let (mut first, mut gaps, mut cpu, mut settle) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..TOGGLES * 2 {
        let from = Instant::now();
        handle.update(move |_, tx| tx.send_key(press()));
        sleep(TOGGLE_GAP);
        let frames = lock(frames);
        let run: Vec<&Frame> = frames.iter().filter(|f| f.started >= from).collect();
        let shown: Vec<Instant> = run.iter().filter_map(|f| f.shown).collect();
        first.extend(shown.first().map(|at| ms(at.saturating_duration_since(from))));
        settle.extend(shown.last().map(|at| ms(at.saturating_duration_since(from))));
        gaps.extend(shown.windows(2).map(|w| ms(w[1].saturating_duration_since(w[0]))));
        cpu.extend(run.iter().map(|f| f.cpu_ms));
    }
    format!(
        "{{\"moves\": {}, \"frames\": {}, \"first_shown_ms\": {}, \"last_shown_ms\": {}, \"shown_gap_ms\": {}, \"frame_cpu_ms\": {}}}",
        TOGGLES * 2,
        cpu.len(),
        summary(&mut first),
        summary(&mut settle),
        summary(&mut gaps),
        summary(&mut cpu),
    )
}

fn measure_sleek(handle: &AppHandle<Shell>, frames: &Frames, page: &str) -> String {
    sleep(WARM_UP);
    let Some(page) = Location::from_url(page) else { return "null".into() };
    for _ in 0..2 {
        let page = page.clone();
        run(handle, move |_| Some(Command::OpenInNewTab(page)));
        run(handle, |_| Some(Command::SelectLast));
        sleep(Duration::from_secs(3));
    }
    run(handle, |_| Some(Command::SetSidebar(SidebarMode::Sleek)));
    let hidden = rest(handle, frames);
    let reveals = reveal(handle, frames);
    let ctrl = |key| KeyEvent { key, mods: Mods { cmd: true, ..Mods::default() } };
    let escape = KeyEvent { key: Key::Escape, mods: Mods::default() };
    let palette = respond(handle, frames, 2, |i| if i % 2 == 0 { ctrl(Key::Command('k')) } else { escape.clone() });
    let tabs = respond(handle, frames, 1, |i| ctrl(Key::Command(if i % 2 == 0 { '2' } else { '3' })));
    let mut drawn = page_drawn(handle);
    run(handle, |shell| {
        let b = shell.browser();
        b.workspace().tabs().iter().rev().map(|tab| tab.id()).find(|id| *id != b.active()).map(Command::SplitWith)
    });
    sleep(Duration::from_secs(2));
    let split = reveal(handle, frames);
    let after = rest(handle, frames);
    let answer = |[submitted, shown]: &mut [Vec<f64>; 2]| {
        format!(
            "{{\"samples\": {}, \"submitted\": {}, \"shown\": {}}}",
            submitted.len(),
            summary(submitted),
            summary(shown)
        )
    };
    let (mut palette, mut tabs) = (palette, tabs);
    format!(
        "{{\n  \"hidden_idle\": {hidden},\n  \"reveal\": {reveals},\n  \"palette_open_ms\": {},\n  \"tab_switch_ms\": {},\n  \"page_drawn_ms\": {},\n  \"reveal_in_split\": {split},\n  \"hidden_idle_after\": {after}\n}}\n",
        answer(&mut palette),
        answer(&mut tabs),
        format_args!("{{\"samples\": {}, \"drawn\": {}}}", drawn.len(), summary(&mut drawn)),
    )
}

/// Presses keys and times each `every`th to the first frame the display showed after it.
fn respond(handle: &AppHandle<Shell>, frames: &Frames, every: usize, key: impl Fn(usize) -> KeyEvent) -> [Vec<f64>; 2] {
    let mut times = [Vec::new(), Vec::new()];
    for i in 0..RESPONSES * every {
        let (from, key) = (Instant::now(), key(i));
        handle.update(move |_, tx| tx.send_key(key));
        sleep(Duration::from_millis(450));
        if i % every == 0 {
            let frames = lock(frames);
            if let Some(first) = frames.iter().find(|f| f.started >= from) {
                times[0].push(ms(first.started - from) + first.cpu_ms);
                times[1].extend(first.shown.map(|at| ms(at.saturating_duration_since(from))));
            }
        }
    }
    times
}

/// Goes between the second and the third tab, and reads from the title of `fixtures/shown.html` when the page itself
/// was drawn. Auren's own frame, which marks the tab as chosen, does not wait for that.
fn page_drawn(handle: &AppHandle<Shell>) -> Vec<f64> {
    let clock = || SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, ms);
    let mut times = Vec::new();
    for i in 0..RESPONSES {
        let (from, key) = (clock(), if i % 2 == 0 { "2" } else { "3" });
        let mods = Mods { cmd: true, ..Mods::default() };
        handle.update(move |_, tx| tx.send_key(KeyEvent { key: Key::Text(key.to_owned()), mods }));
        sleep(Duration::from_millis(450));
        let (send, receive) = mpsc::channel();
        handle.update(move |shell, _| drop(send.send(shell.browser().active_tab().title().to_owned())));
        let title = receive.recv_timeout(Duration::from_secs(5)).unwrap_or_default();
        let drawn = title.strip_prefix("drawn ").and_then(|at| at.parse::<f64>().ok());
        times.extend(drawn.filter(|at| *at >= from - 1.0).map(|at| at - from));
    }
    times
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
    // Each is named once: unloading asks the page first, so one asked already still has its page.
    let unload_all = || {
        handle.update(|shell, tx| {
            let active = shell.browser().active();
            let ids: Vec<TabId> = shell.browser().all_tabs().map(|tab| tab.id()).filter(|id| *id != active).collect();
            for id in ids.into_iter().filter(|id| shell.has_page(*id)).collect::<Vec<_>>() {
                shell.run(Command::Unload(id), tx);
            }
        });
    };
    unload_all();
    let unloaded = settle(10);
    let later = settle(40);
    // Around once more: what grows again is lost, what does not is kept for reuse.
    run(handle, |_| Some(Command::SetMemory(Memory::Performance)));
    for _ in 0..count {
        run(handle, |_| Some(Command::SelectRelative(1)));
        sleep(Duration::from_millis(700));
    }
    unload_all();
    let again = settle(10);
    // Tabs that come and go: what stays behind.
    for _ in 0..count {
        run(handle, |shell| {
            let blank = shell.browser().workspace().tabs()[0].id();
            shell.browser().all_tabs().map(|tab| tab.id()).find(|id| *id != blank).map(Command::CloseTab)
        });
    }
    let closed = settle(10);
    for page in pages.iter().cycle().take(30) {
        let page = page.clone();
        run(handle, move |_| Some(Command::OpenInNewTab(page)));
        run(handle, |_| Some(Command::SelectLast));
        sleep(Duration::from_millis(900));
        run(handle, |_| Some(Command::CloseActiveTab));
        sleep(Duration::from_millis(100));
    }
    let churned = settle(10);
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
        line("a_minute_later", &later),
        line("reloaded_and_unloaded_again", &again),
        line("all_closed", &closed),
        line("after_30_more_opened_and_closed", &churned),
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
