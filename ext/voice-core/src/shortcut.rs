//! Native global shortcut key-down/key-up detection for hold-to-talk.
//!
//! `nsh/desktop`'s `GlobalShortcut` only reports presses. This module registers
//! the dictation shortcut natively and records both press and release events.
//! The UI polls [`take_events`] while hold-to-talk is on.
//!
//! - macOS: Carbon hot keys (`RegisterEventHotKey`) deliver pressed and released events.
//! - Windows: a background thread polls `GetAsyncKeyState` for the key and modifiers.
//! - Other platforms: unsupported (`start` returns `false`).

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use nsh_core::prelude::*;
use nsh_core::desktop::Shortcut;
use serde::Serialize;

use crate::CoreError;

/// One press or release of the global dictation shortcut.
#[derive(Debug, Clone, PartialEq, Serialize, JsObject)]
pub struct ShortcutEvent {
    /// True on key-down, false on key-up.
    pub pressed: bool,
}

/// Pending events, oldest first.
fn events() -> &'static Mutex<VecDeque<ShortcutEvent>> {
    static EVENTS: OnceLock<Mutex<VecDeque<ShortcutEvent>>> = OnceLock::new();
    EVENTS.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// Adds one event for the UI to poll.
fn push(pressed: bool) {
    if let Ok(mut queue) = events().lock() {
        if queue.len() >= 64 {
            queue.pop_front();
        }
        queue.push_back(ShortcutEvent { pressed });
    }
}

fn clear_events() {
    if let Ok(mut queue) = events().lock() {
        queue.clear();
    }
}

/// Drains the press/release events since the last call, in order.
pub fn take_events() -> Vec<ShortcutEvent> {
    events()
        .lock()
        .map(|mut queue| queue.drain(..).collect())
        .unwrap_or_default()
}

/// Registers native key-down/key-up detection for `shortcut`.
///
/// Returns `false` when the system refused the shortcut or the platform is unsupported.
pub fn start(shortcut: &str) -> Result<bool, CoreError> {
    let trimmed = shortcut.trim();
    if is_modifier_only(trimmed) {
        imp::stop();
        clear_events();
        return Ok(imp::start_modifier(trimmed));
    }
    let parsed = Shortcut::parse(trimmed, cfg!(target_os = "macos"))
        .map_err(|e| CoreError::new("INVALID_SHORTCUT", e.to_string()))?;
    imp::stop();
    clear_events();
    Ok(imp::start(parsed))
}

fn is_modifier_only(shortcut: &str) -> bool {
    matches!(
        shortcut.to_ascii_lowercase().as_str(),
        "ctrl" | "control" | "alt" | "option" | "opt" | "shift" | "meta" | "cmd" | "command" | "super" | "win"
    )
}

/// Stops native shortcut detection and drops pending events.
pub fn stop() {
    imp::stop();
    clear_events();
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

    use nsh_core::desktop::{Key, Shortcut};

    type OsStatus = i32;
    type EventRef = *mut c_void;
    type EventTargetRef = *mut c_void;
    type EventHandlerRef = *mut c_void;
    type EventHandlerCallRef = *mut c_void;
    type EventHotKeyRef = *mut c_void;
    type EventHandler =
        unsafe extern "C" fn(EventHandlerCallRef, EventRef, *mut c_void) -> OsStatus;

    /// Four-character code, as Carbon's constants are.
    const fn code(name: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*name)
    }

    const EVENT_CLASS_KEYBOARD: u32 = code(b"keyb");
    const EVENT_HOT_KEY_PRESSED: u32 = 5;
    const EVENT_HOT_KEY_RELEASED: u32 = 6;
    const EVENT_PARAM_DIRECT_OBJECT: u32 = code(b"----");
    const TYPE_EVENT_HOT_KEY_ID: u32 = code(b"hkid");
    const EVENT_HOT_KEY_EXCLUSIVE: u32 = 1;
    const EVENT_NOT_HANDLED: OsStatus = -9874;
    /// Signature of this module's hot keys.
    const SIGNATURE: u32 = code(b"KTVx");
    const HOT_KEY_ID: u32 = 1;

    const CMD_KEY: u32 = 1 << 8;
    const SHIFT_KEY: u32 = 1 << 9;
    const OPTION_KEY: u32 = 1 << 11;
    const CONTROL_KEY: u32 = 1 << 12;

    const UC_KEY_ACTION_DISPLAY: u16 = 3;
    const UC_KEY_TRANSLATE_NO_DEAD_KEYS: u32 = 1;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EventTypeSpec {
        event_class: u32,
        event_kind: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventHotKeyId {
        signature: u32,
        id: u32,
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> EventTargetRef;
        fn InstallEventHandler(
            target: EventTargetRef,
            handler: EventHandler,
            count: usize,
            types: *const EventTypeSpec,
            user_data: *mut c_void,
            out: *mut EventHandlerRef,
        ) -> OsStatus;
        fn RegisterEventHotKey(
            key_code: u32,
            modifiers: u32,
            id: EventHotKeyId,
            target: EventTargetRef,
            options: u32,
            out: *mut EventHotKeyRef,
        ) -> OsStatus;
        fn UnregisterEventHotKey(hot_key: EventHotKeyRef) -> OsStatus;
        fn GetEventParameter(
            event: EventRef,
            name: u32,
            desired_type: u32,
            actual_type: *mut u32,
            size: usize,
            actual_size: *mut usize,
            data: *mut c_void,
        ) -> OsStatus;
        fn GetEventKind(event: EventRef) -> u32;
        fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> *const c_void;
        fn TISGetInputSourceProperty(
            source: *const c_void,
            key: *const c_void,
        ) -> *const c_void;
        fn LMGetKbdType() -> u8;
        fn UCKeyTranslate(
            layout: *const c_void,
            key_code: u16,
            action: u16,
            modifier_key_state: u32,
            keyboard_type: u32,
            key_translate_options: u32,
            dead_key_state: *mut u32,
            max_length: usize,
            actual_length: *mut usize,
            unicode_string: *mut u16,
        ) -> OsStatus;
        static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
        fn CFRelease(cf: *const c_void);
    }

    static HOT_KEY: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
    static HANDLER_INSTALLED: AtomicBool = AtomicBool::new(false);
    static MOD_RUNNING: AtomicBool = AtomicBool::new(false);
    static MOD_THREAD: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(None);

    /// A hot key was pressed or released, on the main thread.
    unsafe extern "C" fn on_hot_key(
        _call: EventHandlerCallRef,
        event: EventRef,
        _user_data: *mut c_void,
    ) -> OsStatus {
        let mut id = EventHotKeyId::default();
        // SAFETY: `id` is the event parameter's type and size.
        let status = unsafe {
            GetEventParameter(
                event,
                EVENT_PARAM_DIRECT_OBJECT,
                TYPE_EVENT_HOT_KEY_ID,
                ptr::null_mut(),
                size_of::<EventHotKeyId>(),
                ptr::null_mut(),
                (&raw mut id).cast(),
            )
        };
        if status != 0 {
            return status;
        }
        if id.signature != SIGNATURE || id.id != HOT_KEY_ID {
            return EVENT_NOT_HANDLED;
        }
        // SAFETY: `event` is the event Carbon passed to this handler.
        match unsafe { GetEventKind(event) } {
            EVENT_HOT_KEY_PRESSED => super::push(true),
            EVENT_HOT_KEY_RELEASED => super::push(false),
            _ => {}
        }
        0
    }

    fn install_handler() -> bool {
        if HANDLER_INSTALLED.load(Ordering::Acquire) {
            return true;
        }
        let types = [
            EventTypeSpec {
                event_class: EVENT_CLASS_KEYBOARD,
                event_kind: EVENT_HOT_KEY_PRESSED,
            },
            EventTypeSpec {
                event_class: EVENT_CLASS_KEYBOARD,
                event_kind: EVENT_HOT_KEY_RELEASED,
            },
        ];
        // SAFETY: a function for the process's life, two event types, no user data.
        let status = unsafe {
            InstallEventHandler(
                GetApplicationEventTarget(),
                on_hot_key,
                types.len(),
                types.as_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if status != 0 {
            log::warn!("InstallEventHandler for shortcut failed: {status}");
            return false;
        }
        HANDLER_INSTALLED.store(true, Ordering::Release);
        true
    }

    pub fn start(shortcut: Shortcut) -> bool {
        stop();
        let Some(key_code) = key_code(shortcut.key) else {
            return false;
        };
        if !install_handler() {
            return false;
        }
        let mut hot_key = ptr::null_mut();
        // SAFETY: the target is the application's; `hot_key` receives the ref.
        let status = unsafe {
            RegisterEventHotKey(
                u32::from(key_code),
                modifiers(&shortcut),
                EventHotKeyId {
                    signature: SIGNATURE,
                    id: HOT_KEY_ID,
                },
                GetApplicationEventTarget(),
                EVENT_HOT_KEY_EXCLUSIVE,
                &mut hot_key,
            )
        };
        if status != 0 || hot_key.is_null() {
            log::info!("RegisterEventHotKey failed: {status}");
            return false;
        }
        HOT_KEY.store(hot_key, Ordering::Release);
        true
    }

    pub fn start_modifier(name: &str) -> bool {
        stop();
        let vks = modifier_vks(name);
        if vks.is_empty() {
            return false;
        }
        MOD_RUNNING.store(true, Ordering::SeqCst);
        let vks = vks.to_vec();
        match std::thread::Builder::new()
            .name("kothon-modifier-shortcut".to_string())
            .spawn(move || {
                let mut was_down = false;
                while MOD_RUNNING.load(Ordering::SeqCst) {
                    let down = vks.iter().any(|&vk| modifier_key_down(vk));
                    if down && !was_down {
                        super::push(true);
                        was_down = true;
                    } else if !down && was_down {
                        super::push(false);
                        was_down = false;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            })
        {
            Ok(handle) => {
                if let Ok(mut guard) = MOD_THREAD.lock() {
                    *guard = Some(handle);
                }
                true
            }
            Err(_) => {
                MOD_RUNNING.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    fn modifier_vks(name: &str) -> &'static [u16] {
        match name.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => &[59, 62],
            "alt" | "option" | "opt" => &[58, 61],
            "shift" => &[56, 60],
            "meta" | "cmd" | "command" | "super" | "win" => &[55, 54],
            _ => &[],
        }
    }

    fn modifier_key_down(vk: u16) -> bool {
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGEventSourceKeyState(source: i32, key: u16) -> bool;
        }
        // kCGEventSourceStateHIDSystemState == 1
        unsafe { CGEventSourceKeyState(1, vk) }
    }

    pub fn stop() {
        MOD_RUNNING.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = MOD_THREAD.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
        let hot_key = HOT_KEY.swap(ptr::null_mut(), Ordering::AcqRel);
        if !hot_key.is_null() {
            // SAFETY: a hot key RegisterEventHotKey gave, unregistered once.
            let status = unsafe { UnregisterEventHotKey(hot_key) };
            if status != 0 {
                log::warn!("UnregisterEventHotKey failed: {status}");
            }
        }
    }

    /// Carbon's modifiers of `shortcut`.
    fn modifiers(shortcut: &Shortcut) -> u32 {
        [
            (shortcut.meta, CMD_KEY),
            (shortcut.shift, SHIFT_KEY),
            (shortcut.alt, OPTION_KEY),
            (shortcut.ctrl, CONTROL_KEY),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .fold(0, |all, (_, flag)| all | flag)
    }

    /// The virtual key code (`kVK_*`) of `key`.
    fn key_code(key: Key) -> Option<u16> {
        Some(match key {
            Key::Char(c) => return char_key_code(c),
            Key::Enter => 36,
            Key::Escape => 53,
            Key::Tab => 48,
            Key::Backspace => 51,
            Key::Delete => 117,
            Key::Insert => 114,
            Key::Space => 49,
            Key::Up => 126,
            Key::Down => 125,
            Key::Left => 123,
            Key::Right => 124,
            Key::Home => 115,
            Key::End => 119,
            Key::PageUp => 116,
            Key::PageDown => 121,
            Key::F(n) => FUNCTION_KEYS.get(usize::from(n).checked_sub(1)?).copied()?,
            Key::PrintScreen => 105,
        })
    }

    const FUNCTION_KEYS: [u16; 20] = [
        122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90,
    ];

    /// US layout characters by virtual key code (0 where no character types that key).
    const US_KEYS: &[u8; 51] = b"asdfhgzxcv\0bqweryt123465=97-80]ou[ip\0lj'k;\\,/nm.\0\0`";

    fn us_key_code(c: char) -> Option<u16> {
        let c = u8::try_from(c.to_ascii_lowercase())
            .ok()
            .filter(|&c| c != 0)?;
        US_KEYS.iter().position(|&k| k == c).map(|i| i as u16)
    }

    /// The key typing `c` on the current layout, else on the US one.
    fn char_key_code(c: char) -> Option<u16> {
        // SAFETY: a copy the rule's name says is ours, or null.
        let source = unsafe { TISCopyCurrentASCIICapableKeyboardLayoutInputSource() };
        let on_layout = if source.is_null() {
            None
        } else {
            let found = layout_key_code(source, c);
            // SAFETY: an owned input source.
            unsafe { CFRelease(source) };
            found
        };
        on_layout.or_else(|| us_key_code(c))
    }

    /// The key typing `c` (without modifiers) on `source`, an input source.
    fn layout_key_code(source: *const c_void, c: char) -> Option<u16> {
        let c = c.to_ascii_lowercase();
        // SAFETY: the key is the framework's constant; the data is the source's.
        let data = unsafe { TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) };
        if data.is_null() {
            return None;
        }
        // SAFETY: the Unicode key layout property is CFData.
        let bytes = unsafe { CFDataGetBytePtr(data) };
        if bytes.is_null() {
            return None;
        }
        let layout = bytes.cast::<c_void>();
        // SAFETY: no arguments.
        let keyboard = u32::from(unsafe { LMGetKbdType() });
        (0..128u16).find(|&code| {
            let mut dead = 0u32;
            let mut text = [0u16; 4];
            let mut length = 0usize;
            // SAFETY: `layout` is a UCKeyboardLayout; the output buffer's length is given.
            let status = unsafe {
                UCKeyTranslate(
                    layout,
                    code,
                    UC_KEY_ACTION_DISPLAY,
                    0,
                    keyboard,
                    UC_KEY_TRANSLATE_NO_DEAD_KEYS,
                    &mut dead,
                    text.len(),
                    &mut length,
                    text.as_mut_ptr(),
                )
            };
            status == 0
                && char::decode_utf16(text[..length.min(text.len())].iter().copied())
                    .next()
                    .and_then(Result::ok)
                    .is_some_and(|typed| typed.to_ascii_lowercase() == c)
        })
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    use nsh_core::desktop::{Key, Shortcut};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    const VK_SHIFT: i32 = 0x10;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: i32 = 0x12;
    const VK_LWIN: i32 = 0x5B;
    const VK_RWIN: i32 = 0x5C;

    static RUNNING: AtomicBool = AtomicBool::new(false);
    static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

    #[derive(Clone, Copy)]
    struct Mods {
        ctrl: bool,
        alt: bool,
        shift: bool,
        meta: bool,
    }

    impl Mods {
        fn matches(self) -> bool {
            is_down(VK_CONTROL) == self.ctrl
                && is_down(VK_MENU) == self.alt
                && is_down(VK_SHIFT) == self.shift
                && (is_down(VK_LWIN) || is_down(VK_RWIN)) == self.meta
        }
    }

    fn is_down(vk: i32) -> bool {
        // SAFETY: GetAsyncKeyState takes any virtual-key code.
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    }

    fn run(vk: i32, mods: Mods) {
        let mut was_down = false;
        while RUNNING.load(Ordering::SeqCst) {
            let main_down = is_down(vk);
            let held = main_down && mods.matches();
            if held && !was_down {
                super::push(true);
                was_down = true;
            } else if was_down && (!main_down || !mods.matches()) {
                super::push(false);
                was_down = false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn start(shortcut: Shortcut) -> bool {
        stop();
        let Some(vk) = key_code(shortcut.key) else {
            return false;
        };
        let mods = Mods {
            ctrl: shortcut.ctrl,
            alt: shortcut.alt,
            shift: shortcut.shift,
            meta: shortcut.meta,
        };
        RUNNING.store(true, Ordering::SeqCst);
        match thread::Builder::new()
            .name("kothon-shortcut".to_string())
            .spawn(move || run(vk, mods))
        {
            Ok(handle) => {
                if let Ok(mut guard) = THREAD.lock() {
                    *guard = Some(handle);
                }
                true
            }
            Err(_) => {
                RUNNING.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    pub fn start_modifier(name: &str) -> bool {
        stop();
        let Some(vk) = modifier_vk(name) else {
            return false;
        };
        RUNNING.store(true, Ordering::SeqCst);
        match thread::Builder::new()
            .name("kothon-modifier-shortcut".to_string())
            .spawn(move || {
                let mut was_down = false;
                while RUNNING.load(Ordering::SeqCst) {
                    let down = is_down(vk);
                    if down && !was_down {
                        super::push(true);
                        was_down = true;
                    } else if !down && was_down {
                        super::push(false);
                        was_down = false;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            })
        {
            Ok(handle) => {
                if let Ok(mut guard) = THREAD.lock() {
                    *guard = Some(handle);
                }
                true
            }
            Err(_) => {
                RUNNING.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    fn modifier_vk(name: &str) -> Option<i32> {
        match name.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Some(VK_CONTROL),
            "alt" | "option" | "opt" => Some(VK_MENU),
            "shift" => Some(VK_SHIFT),
            "meta" | "cmd" | "command" | "super" | "win" => Some(VK_LWIN),
            _ => None,
        }
    }

    pub fn stop() {
        RUNNING.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = THREAD.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
    }

    fn key_code(key: Key) -> Option<i32> {
        Some(match key {
            Key::Char(c) => return char_vk(c),
            Key::Enter => 0x0D,
            Key::Escape => 0x1B,
            Key::Tab => 0x09,
            Key::Backspace => 0x08,
            Key::Delete => 0x2E,
            Key::Insert => 0x2D,
            Key::Space => 0x20,
            Key::Up => 0x26,
            Key::Down => 0x28,
            Key::Left => 0x25,
            Key::Right => 0x27,
            Key::Home => 0x24,
            Key::End => 0x23,
            Key::PageUp => 0x21,
            Key::PageDown => 0x22,
            Key::F(n) if (1..=24).contains(&n) => 0x70 + i32::from(n) - 1,
            Key::F(_) => return None,
            Key::PrintScreen => 0x2C,
        })
    }

    fn char_vk(c: char) -> Option<i32> {
        let c = c.to_ascii_lowercase();
        Some(match c {
            'a'..='z' => c.to_ascii_uppercase() as i32,
            '0'..='9' => c as i32,
            ' ' => 0x20,
            ',' => 0xBC,
            '.' => 0xBE,
            '/' => 0xBF,
            ';' => 0xBA,
            '\'' => 0xDE,
            '[' => 0xDB,
            ']' => 0xDD,
            '\\' => 0xDC,
            '-' => 0xBD,
            '=' => 0xBB,
            '`' => 0xC0,
            _ => return None,
        })
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use nsh_core::desktop::Shortcut;

    pub fn start(_shortcut: Shortcut) -> bool {
        false
    }

    pub fn start_modifier(_name: &str) -> bool {
        false
    }

    pub fn stop() {}
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "macos")]
    #[test]
    fn modifier_shortcut_registers() {
        assert!(super::imp::start_modifier("Control"));
        super::imp::stop();
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn modifier_shortcut_registers() {
        assert!(super::imp::start_modifier("Control"));
        super::imp::stop();
    }
}
