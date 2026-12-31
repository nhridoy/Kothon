//! Windows text injection via `SendInput` (`KEYEVENTF_UNICODE`) and clipboard Ctrl+V fallback.

#[cfg(target_os = "windows")]
mod imp {
    use std::time::Duration;

    use arboard::Clipboard;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, SendInput,
        VK_CONTROL, VK_V,
    };

    /// On Windows desktop apps, microphone access is handled by OS privacy settings and
    /// accessibility/UIPI does not require an explicit AX prompt for standard apps.
    pub fn microphone_authorized() -> bool {
        true
    }

    pub fn accessibility_authorized() -> bool {
        true
    }

    pub fn request_microphone_permission() -> bool {
        true
    }

    pub fn request_accessibility_permission() -> bool {
        true
    }

    /// Injects text using `SendInput` Unicode keystrokes, falling back to Ctrl+V with clipboard save/restore.
    pub fn inject_text(text: &str, allow_clipboard_fallback: bool) -> Result<&'static str, String> {
        if text.is_empty() {
            return Ok("unicode");
        }

        let utf16: Vec<u16> = text.encode_utf16().collect();
        let mut inputs = Vec::with_capacity(utf16.len() * 2);
        for code in utf16 {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: code,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: code,
                        dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }

        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent as usize == inputs.len() {
            return Ok("unicode");
        }

        if allow_clipboard_fallback {
            return inject_via_clipboard(text);
        }
        Err("Windows SendInput did not deliver all characters".to_string())
    }

    fn inject_via_clipboard(text: &str) -> Result<&'static str, String> {
        let mut cb = Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
        let previous = cb.get_text().ok();
        cb.set_text(text.to_string())
            .map_err(|e| format!("Failed to write clipboard: {e}"))?;

        let paste_inputs = [
            key_event(VK_CONTROL, 0),
            key_event(VK_V, 0),
            key_event(VK_V, KEYEVENTF_KEYUP),
            key_event(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        let sent = unsafe {
            SendInput(
                paste_inputs.len() as u32,
                paste_inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent as usize != paste_inputs.len() {
            // Leave the text on the clipboard so the user can paste it manually.
            return Err("Failed to paste or type text into the active app".to_string());
        }

        if let Some(prev) = previous {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(350));
                if let Ok(mut cb) = Clipboard::new() {
                    let _ = cb.set_text(prev);
                }
            });
        }
        Ok("clipboard")
    }

    fn key_event(vk: u16, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }
}

#[cfg(target_os = "windows")]
pub use imp::{
    accessibility_authorized, inject_text, microphone_authorized, request_accessibility_permission,
    request_microphone_permission,
};
