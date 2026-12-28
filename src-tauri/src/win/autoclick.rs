//! Synthesises mouse clicks on Windows through `SendInput`, tagged so Akmē's own
//! low-level mouse hook ignores them.

use crate::settings::{ClickAction, ClickButton};
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, MOUSE_EVENT_FLAGS,
};
use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

/// Tag placed in `dwExtraInfo` on every click Akmē injects.
pub const AKME_INJECTED_TAG: usize = 0x414B_4D45;

fn flags(button: ClickButton) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS) {
    match button {
        ClickButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        ClickButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        ClickButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    }
}

fn send_flag(flag: MOUSE_EVENT_FLAGS) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flag, dwExtraInfo: AKME_INJECTED_TAG, ..Default::default() } },
    };
    unsafe {
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

fn press_once(down: MOUSE_EVENT_FLAGS, up: MOUSE_EVENT_FLAGS, hold: Duration) {
    send_flag(down);
    if !hold.is_zero() {
        std::thread::sleep(hold);
    }
    send_flag(up);
}

/// Delivers one single or double mouse click, optionally moving the pointer first.
pub fn click(button: ClickButton, action: ClickAction, hold: Duration, target: Option<(i32, i32)>) {
    if let Some((x, y)) = target {
        unsafe {
            let _ = SetCursorPos(x, y);
        }
    }
    let (down, up) = flags(button);
    press_once(down, up, hold);
    if action == ClickAction::Double {
        std::thread::sleep(Duration::from_millis(18).min(hold));
        press_once(down, up, hold);
    }
}
