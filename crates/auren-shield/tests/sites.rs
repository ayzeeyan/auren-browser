//! The rules for single sites: that they stay within their site, and touch nothing a video needs.

use auren_shield::{Kind, ListState, Settings, Shield, check_rule};

const RULES: &str = include_str!("../src/sites.txt");
const WATCH: &str = "https://www.youtube.com/watch?v=abc";

/// What playing, choosing a quality, captions, seeking, playlists, Shorts, live chat and embedding ask for.
const NEEDED: [(&str, &str, Kind); 14] = [
    ("https://rr3---sn-4g5e6nsy.googlevideo.com/videoplayback?expire=1&itag=251&range=0-65535", WATCH, Kind::Fetch),
    ("https://rr3---sn-4g5e6nsy.googlevideo.com/videoplayback?id=o-1&itag=18", WATCH, Kind::Media),
    ("https://manifest.googlevideo.com/api/manifest/hls_playlist/id/a.1/playlist/index.m3u8", WATCH, Kind::Fetch),
    ("https://www.youtube.com/youtubei/v1/player?prettyPrint=false", WATCH, Kind::Fetch),
    ("https://www.youtube.com/youtubei/v1/next?prettyPrint=false", WATCH, Kind::Fetch),
    ("https://www.youtube.com/youtubei/v1/browse?prettyPrint=false", WATCH, Kind::Fetch),
    ("https://www.youtube.com/youtubei/v1/reel/reel_item_watch", "https://www.youtube.com/shorts/a", Kind::Fetch),
    ("https://www.youtube.com/youtubei/v1/live_chat/get_live_chat", WATCH, Kind::Fetch),
    ("https://www.youtube.com/api/timedtext?v=abc&lang=en", WATCH, Kind::Fetch),
    ("https://www.youtube.com/s/player/0a1b2c3d/player_ias.vflset/en_US/base.js", WATCH, Kind::Script),
    ("https://www.youtube.com/s/desktop/0a1b2c3d/jsbin/desktop_polymer.vflset/desktop_polymer.js", WATCH, Kind::Script),
    ("https://i.ytimg.com/vi/abc/hqdefault.jpg", WATCH, Kind::Image),
    ("https://www.youtube.com/embed/abc", "https://news.example/story", Kind::Frame),
    ("https://www.youtube-nocookie.com/embed/abc", "https://news.example/story", Kind::Frame),
];

fn needed_is_let_through(shield: &Shield) {
    for (url, page, kind) in NEEDED {
        assert_eq!(shield.filter().check(url, page, kind), None, "{url}");
    }
}

#[test]
fn each_rule_can_be_carried_out_and_stays_within_its_site() {
    let rules: Vec<_> = RULES.lines().filter(|line| !line.starts_with('!')).collect();
    assert!(rules.len() > 5);
    for rule in rules {
        assert_eq!(check_rule(rule), Ok(()), "{rule}");
        let host = rule.strip_prefix("||").map_or_else(
            || rule.split("##").next().unwrap(),
            |rest| {
                let (host, path) = rest.split_once('/').expect("a path, never a whole host");
                assert!(path.len() > 5, "{rule}");
                host
            },
        );
        assert!(["youtube.com", "m.youtube.com"].contains(&host), "{rule}");
    }
}

#[test]
fn advertisements_beside_a_video_go_and_the_video_stays() {
    let shield = Shield::in_memory(Settings::default());
    let filter = shield.filter();
    for url in ["https://www.youtube.com/pagead/adview?ai=1", "https://www.youtube.com/api/stats/ads?ver=2"] {
        assert!(filter.check(url, WATCH, Kind::Image).is_some(), "{url}");
    }
    needed_is_let_through(&shield);
    let sheet = filter.sheet(WATCH);
    assert!(sheet.contains("ytd-rich-item-renderer:has(ytd-ad-slot-renderer){"), "{sheet}");
    for never in ["#movie_player", ".ytp-", "ytd-player", "video{"] {
        assert!(!sheet.contains(never), "{never}");
    }
    assert!(filter.sheet("https://news.example/").is_empty(), "other sites have nothing to do with it");
}

/// The same with the real lists, from the folder `AUREN_LISTS` names. See `cost.rs`.
#[test]
#[ignore = "needs lists that are not in the repository"]
fn the_lists_leave_a_video_alone_too() {
    let from = std::path::PathBuf::from(std::env::var_os("AUREN_LISTS").expect("AUREN_LISTS names a folder"));
    let dir = std::env::temp_dir().join(format!("auren-shield-sites-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut settings = Settings::default();
    for id in ["easylist", "easyprivacy"] {
        std::fs::copy(from.join(format!("{id}.txt")), dir.join(format!("{id}.txt"))).unwrap();
        settings.lists.insert(id.to_owned(), ListState { enabled: true, ..ListState::default() });
    }
    std::fs::write(dir.join("shield.json"), serde_json::to_vec(&settings).unwrap()).unwrap();
    let shield = Shield::open(Some(dir.clone()), None);
    shield.settle(std::time::Duration::from_secs(20));
    needed_is_let_through(&shield);
    std::thread::sleep(std::time::Duration::from_millis(300));
    std::fs::remove_dir_all(dir).ok();
}
