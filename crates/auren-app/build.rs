//! Gives auren.exe its icon and its version details, and debug builds a larger stack.

use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icon/auren.ico");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    // Unoptimised builds need more than the default 1 MB to open a transparent window.
    println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    let resources = Path::new(&env::var("OUT_DIR").unwrap()).join("auren.res");
    fs::write(&resources, compile(&fs::read("icon/auren.ico").unwrap())).unwrap();
    println!("cargo:rustc-link-arg-bins={}", resources.display());
}

const ICON: u16 = 3;
const GROUP_ICON: u16 = 14;
const VERSION: u16 = 16;

/// A compiled resource file, as rc.exe would write it. The linker takes it as it is.
fn compile(ico: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    resource(&mut out, 0, 0, 0, &[]);
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut group = ico[..6].to_vec();
    for id in 1..=count {
        let entry = &ico[6 + 16 * (usize::from(id) - 1)..][..16];
        let word = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap()) as usize;
        resource(&mut out, ICON, id, 0x409, &ico[word(12)..][..word(8)]);
        // As in the file, but naming the picture by number instead of place.
        group.extend_from_slice(&entry[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    resource(&mut out, GROUP_ICON, 1, 0x409, &group);
    resource(&mut out, VERSION, 1, 0x409, &version());
    out
}

fn resource(out: &mut Vec<u8>, kind: u16, name: u16, language: u16, data: &[u8]) {
    let named = |id: u16| [0xFF, 0xFF, id as u8, (id >> 8) as u8];
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    out.extend(named(kind));
    out.extend(named(name));
    out.extend([0; 4]);
    out.extend(if kind == 0 { 0u16 } else { 0x1030 }.to_le_bytes());
    out.extend(language.to_le_bytes());
    out.extend([0; 8]);
    out.extend(data);
    pad(out);
}

fn version() -> Vec<u8> {
    let number = |part: &str| env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap().parse::<u32>().unwrap();
    let high = number("MAJOR") << 16 | number("MINOR");
    let low = number("PATCH") << 16;
    let words = [0xFEEF_04BD, 0x1_0000, high, low, high, low, 0x3F, 0, 0x4_0004, 1, 0, 0, 0];
    let fixed: Vec<u8> = words.iter().flat_map(|word: &u32| word.to_le_bytes()).collect();
    let text = env::var("CARGO_PKG_VERSION").unwrap();
    let strings: Vec<Vec<u8>> = [
        ("FileDescription", "Auren"),
        ("ProductName", "Auren"),
        ("InternalName", "auren"),
        ("OriginalFilename", "auren.exe"),
        ("FileVersion", &text),
        ("ProductVersion", &text),
        ("Comments", "A browser in development. Not signed."),
    ]
    .iter()
    .map(|(key, value)| {
        let value = wide(value);
        block(key, 1, (value.len() / 2) as u16, &value, &[])
    })
    .collect();
    let table = block("040904b0", 1, 0, &[], &strings);
    let translation = block("Translation", 0, 4, &0x04B0_0409u32.to_le_bytes(), &[]);
    let children = [block("StringFileInfo", 1, 0, &[], &[table]), block("VarFileInfo", 1, 0, &[], &[translation])];
    block("VS_VERSION_INFO", 0, fixed.len() as u16, &fixed, &children)
}

/// One node of a version resource: its length comes first and covers everything in it.
fn block(key: &str, text: u16, value_len: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend(value_len.to_le_bytes());
    out.extend(text.to_le_bytes());
    out.extend(wide(key));
    pad(&mut out);
    out.extend(value);
    for child in children {
        pad(&mut out);
        out.extend(child);
    }
    let len = out.len() as u16;
    out[..2].copy_from_slice(&len.to_le_bytes());
    out
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn pad(out: &mut Vec<u8>) {
    out.resize(out.len().next_multiple_of(4), 0);
}
