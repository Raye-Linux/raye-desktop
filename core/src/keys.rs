//! The keys that paste what was picked in Win+V or Win+.: pressed on a
//! keyboard of our own, whose V is a V whatever layout the user has.

use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::io::Write;
use wayland_client::protocol::{wl_keyboard::{KeyState, KeymapFormat}, wl_seat::WlSeat};
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as Manager, zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as Keyboard,
};

/// The keys are where a US keyboard has them, for apps that go by the place.
const KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes "raye" { minimum = 8; maximum = 255; <LCTL> = 37; <LFSH> = 50; <AB04> = 55; };
xkb_types "raye" { include "complete" };
xkb_compatibility "raye" { include "complete" };
xkb_symbols "raye" {
key <LCTL> { [ Control_L ] };
key <LFSH> { [ Shift_L ] };
key <AB04> { [ v, V ] };
modifier_map Control { <LCTL> };
modifier_map Shift { <LFSH> };
};
};
"#;
const LEFT_CTRL: u32 = 29;
const LEFT_SHIFT: u32 = 42;
const V: u32 = 47;
/// Shift and Control are the first and the third of every keymap.
const SHIFT: u32 = 1;
const CONTROL: u32 = 4;

/// Those that paste with Ctrl+Shift+V, as raye-inputpanel has them.
const TERMINALS: [&str; 26] = [
    "konsole", "org.kde.konsole", "org.raye.terminal", "yakuake", "org.kde.yakuake", "kitty", "alacritty", "foot",
    "footclient", "wezterm", "org.wezfurlong.wezterm", "ghostty", "com.mitchellh.ghostty", "gnome-terminal-server",
    "org.gnome.terminal", "org.gnome.console", "kgx", "xterm", "uxterm", "urxvt", "terminator", "tilix",
    "com.gexperts.tilix", "xfce4-terminal", "qterminal", "lxterminal",
];

pub fn is_terminal(app_id: &str) -> bool {
    let name = app_id.trim().to_lowercase();
    name == "st" || TERMINALS.contains(&name.as_str())
}

/// A key goes down or up, then what is held is said.
type Step = (u32, bool, u32);

fn steps(terminal: bool) -> Vec<Step> {
    let held: &[(u32, u32)] = if terminal { &[(LEFT_CTRL, CONTROL), (LEFT_SHIFT, SHIFT)] } else { &[(LEFT_CTRL, CONTROL)] };
    let mut mask = 0;
    let mut out = Vec::new();
    for (key, modifier) in held {
        mask |= modifier;
        out.push((*key, true, mask));
    }
    out.extend([(V, true, mask), (V, false, mask)]);
    for (key, modifier) in held.iter().rev() {
        mask &= !modifier;
        out.push((*key, false, mask));
    }
    out
}

fn keymap() -> std::io::Result<OwnedFd> {
    // SAFETY: a new file of our own, or -1
    let fd = unsafe { libc::memfd_create(c"raye-keymap".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: just made, nobody else has it
    let mut file = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    file.write_all(KEYMAP.as_bytes())?;
    file.write_all(&[0])?;
    Ok(file.into())
}

/// Pastes into the window that has the keys. The caller flushes.
pub fn paste<S>(manager: &Manager, seat: &WlSeat, handle: &QueueHandle<S>, terminal: bool) -> std::io::Result<()>
where
    S: Dispatch<Keyboard, ()> + 'static,
{
    let map = keymap()?;
    let keyboard = manager.create_virtual_keyboard(seat, handle, ());
    keyboard.keymap(KeymapFormat::XkbV1.into(), map.as_fd(), KEYMAP.len() as u32 + 1);
    for (time, (key, down, mask)) in (1..).zip(steps(terminal)) {
        let state = if down { KeyState::Pressed } else { KeyState::Released };
        keyboard.key(time, key, state.into());
        keyboard.modifiers(mask, 0, 0, 0);
    }
    keyboard.destroy();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_that_goes_down_comes_up_again() {
        for (terminal, held) in [(false, CONTROL), (true, CONTROL | SHIFT)] {
            let steps = steps(terminal);
            let mut down = Vec::new();
            for (key, pressed, _) in &steps {
                if *pressed {
                    down.push(*key);
                } else {
                    assert_eq!(down.pop(), Some(*key));
                }
            }
            assert!(down.is_empty());
            assert_eq!(steps.last().unwrap().2, 0);
            assert!(steps.contains(&(V, true, held)));
        }
    }

    #[test]
    fn terminals_are_known_by_any_spelling() {
        assert!(is_terminal("org.kde.konsole") && is_terminal("XTerm") && is_terminal("st"));
        assert!(!is_terminal("org.kde.kate") && !is_terminal(""));
    }
}
