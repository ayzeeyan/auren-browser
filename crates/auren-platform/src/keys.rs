//! Which Auren command a key means while a page has the keyboard.

use auren_ui::Command;
use rune::{Key, KeyEvent, Mods};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_F5, VK_F6, VK_F11, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT,
    VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PLUS, VK_PRIOR, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_TAB, VK_UP,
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
    Command::from_key(&KeyEvent { key: key(virtual_key, mods)?, mods })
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
        VK_F5 => Key::Function(5),
        VK_F6 => Key::Function(6),
        VK_F11 => Key::Function(11),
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
