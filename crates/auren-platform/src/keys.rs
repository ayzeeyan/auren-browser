//! Which Auren command a key means while a page has the keyboard.

use auren_ui::{Command, key_command};
use rune::{Key, KeyEvent, Mods};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_BROWSER_BACK, VK_BROWSER_FORWARD, VK_CONTROL, VK_DOWN, VK_END, VK_F1, VK_F24, VK_HOME,
    VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS, VK_PRIOR, VK_RIGHT,
    VK_RWIN, VK_SHIFT, VK_TAB, VK_UP,
};

pub fn command(virtual_key: u32) -> Option<Command> {
    let down = |key: VIRTUAL_KEY| {
        // SAFETY: reads this thread's keyboard state; any virtual key is a valid argument.
        unsafe { GetKeyState(i32::from(key.0)) < 0 }
    };
    let mods = Mods {
        cmd: down(VK_CONTROL),
        shift: down(VK_SHIFT),
        alt: down(VK_MENU),
        logo: down(VK_LWIN) || down(VK_RWIN),
        ..Mods::default()
    };
    key_command(&KeyEvent { key: key(virtual_key, mods)?, mods })
}

fn key(virtual_key: u32, mods: Mods) -> Option<Key> {
    let code = VIRTUAL_KEY(u16::try_from(virtual_key).ok()?);
    Some(match code {
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_TAB => Key::Tab,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_BROWSER_BACK => Key::BrowserBack,
        VK_BROWSER_FORWARD => Key::BrowserForward,
        VIRTUAL_KEY(n) if (VK_F1.0..=VK_F24.0).contains(&n) => Key::Function((n - VK_F1.0 + 1) as u8),
        VK_OEM_PERIOD => Key::Command('.'),
        VK_OEM_PLUS => Key::Command('='),
        VK_OEM_MINUS => Key::Command('-'),
        VK_OEM_COMMA => Key::Command(','),
        // Letters and digits have their ASCII codes.
        VIRTUAL_KEY(c @ (0x30..=0x39 | 0x41..=0x5A)) => {
            let c = char::from(u8::try_from(c).ok()?).to_ascii_lowercase();
            if mods.cmd { Key::Command(c) } else { Key::Text(c.to_string()) }
        }
        _ => return None,
    })
}
