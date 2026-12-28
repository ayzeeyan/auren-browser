//! What starting and changing rules costs, with real lists. They are not in the repository: put `easylist.txt` and
//! `easyprivacy.txt` in a folder and name it in `AUREN_LISTS`.
//!
//!     cargo test --release -p auren-shield --test cost -- --ignored --nocapture

use std::path::PathBuf;
use std::time::{Duration, Instant};

use auren_shield::{Kind, ListState, Settings, Shield};

#[test]
#[ignore = "a measurement"]
fn what_a_start_costs() {
    let from = PathBuf::from(std::env::var_os("AUREN_LISTS").expect("AUREN_LISTS names a folder"));
    let dir = std::env::temp_dir().join(format!("auren-shield-cost-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut settings = Settings::default();
    for id in ["easylist", "easyprivacy"] {
        std::fs::copy(from.join(format!("{id}.txt")), dir.join(format!("{id}.txt"))).unwrap();
        settings.lists.insert(id.to_owned(), ListState { enabled: true, ..ListState::default() });
    }
    std::fs::write(dir.join("shield.json"), serde_json::to_vec(&settings).unwrap()).unwrap();
    let start = || {
        let began = Instant::now();
        let shield = Shield::open(Some(dir.clone()), None);
        while !shield.look().ready {
            std::thread::sleep(Duration::from_micros(100));
        }
        let took = began.elapsed();
        let ad = "https://securepubads.g.doubleclick.net/tag/js/gpt.js";
        assert!(shield.filter().check(ad, "https://news.example/", Kind::Script).is_some());
        (shield, took)
    };
    let middle = |mut times: Vec<Duration>| {
        times.sort();
        (times[times.len() / 2], times[times.len() - 1])
    };
    let kept = ["ads.compiled", "trackers.compiled"].map(|name| dir.join(name));
    let cold = (0..15).map(|_| {
        kept.iter().for_each(|path| drop(std::fs::remove_file(path)));
        let (_shield, took) = start();
        while !kept.iter().all(|path| path.exists()) {
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(20));
        took
    });
    println!("start, compiling (median, worst): {:?}", middle(cold.collect()));
    println!("start, with what was kept: {:?}", middle((0..15).map(|_| start().1).collect()));
    println!("kept: {:?} bytes", kept.each_ref().map(|path| path.metadata().unwrap().len()));
    let shield = start().0;
    let swap = (0..200).map(|i| {
        let began = Instant::now();
        shield.pause("news.example", i % 2 == 0);
        began.elapsed()
    });
    println!("a changed setting in place: {:?}", middle(swap.collect()));
    let rules = (0..50).map(|i| {
        let began = Instant::now();
        shield.add_rule(&format!("||own{i}.test^")).unwrap();
        began.elapsed()
    });
    println!("an own rule in place: {:?}", middle(rules.collect()));
    std::thread::sleep(Duration::from_millis(300));
    std::fs::remove_dir_all(dir).ok();
}
