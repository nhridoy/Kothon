//! macOS native permission checks and text injection via CoreGraphics / ApplicationServices.
//!
//! - Uses `AXIsProcessTrusted` / `AXIsProcessTrustedWithOptions` for Accessibility.
//! - Uses `AVCaptureDevice authorizationStatusForMediaType:` / `requestAccessForMediaType:` for Mic.
//! - Types text via `CGEventKeyboardSetUnicodeString` in UTF-16 chunks, or falls back to
//!   clipboard save -> set -> Cmd+V -> delayed restore when requested or unavailable.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{CStr, c_char, c_void};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use arboard::Clipboard;

    type CFTypeRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type CFBooleanRef = *const c_void;
    type CGEventRef = *mut c_void;
    type CGEventSourceRef = *mut c_void;
    type CGEventTapLocation = u32;
    type CGKeyCode = u16;
    type CGEventFlags = u64;
    type UniChar = u16;
    type Id = *mut c_void;
    type Sel = *mut c_void;
    type Class = *mut c_void;

    const K_CG_SESSION_EVENT_TAP: CGEventTapLocation = 1;
    const K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION: i32 = 0;
    const K_CG_EVENT_FLAG_MASK_COMMAND: CGEventFlags = 0x0010_0000;
    const KEY_V: CGKeyCode = 9;
    const AV_MEDIA_TYPE_AUDIO: &[u8] = b"soun\0";
    const AX_ERROR_SUCCESS: i32 = 0;
    const AX_ERROR_NO_VALUE: i32 = -25212;
    const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> bool;
        fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
        fn AXUIElementCreateSystemWide() -> CFTypeRef;
        fn AXUIElementCopyAttributeValue(
            element: CFTypeRef,
            attribute: CFTypeRef,
            value: *mut CFTypeRef,
        ) -> i32;
        static kAXTrustedCheckOptionPrompt: CFTypeRef;
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> u8;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDictionaryCreate(
            allocator: CFTypeRef,
            keys: *const CFTypeRef,
            values: *const CFTypeRef,
            num_values: isize,
            key_callbacks: CFTypeRef,
            value_callbacks: CFTypeRef,
        ) -> CFDictionaryRef;
        fn CFRelease(cf: CFTypeRef);
        fn CFStringCreateWithCString(
            allocator: CFTypeRef,
            c_str: *const c_char,
            encoding: u32,
        ) -> CFTypeRef;
        static kCFBooleanTrue: CFBooleanRef;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceCreate(state_id: i32) -> CGEventSourceRef;
        fn CGEventCreateKeyboardEvent(
            source: CGEventSourceRef,
            virtual_key: CGKeyCode,
            key_down: bool,
        ) -> CGEventRef;
        fn CGEventKeyboardSetUnicodeString(
            event: CGEventRef,
            string_length: usize,
            unicode_string: *const UniChar,
        );
        fn CGEventSetFlags(event: CGEventRef, flags: CGEventFlags);
        fn CGEventPost(tap: CGEventTapLocation, event: CGEventRef);
    }

    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {}

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Class;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
    }

    #[repr(C)]
    struct BlockDescriptor {
        reserved: u64,
        size: u64,
    }

    #[repr(C)]
    struct Block {
        isa: *const c_void,
        flags: i32,
        reserved: i32,
        invoke: extern "C" fn(*const Block, bool),
        descriptor: *const BlockDescriptor,
    }

    #[link(name = "System")]
    unsafe extern "C" {
        static _NSConcreteStackBlock: c_void;
    }

    static MIC_PROMPT_DONE: AtomicBool = AtomicBool::new(false);

    extern "C" fn mic_prompt_completion(_block: *const Block, _granted: bool) {
        MIC_PROMPT_DONE.store(true, Ordering::SeqCst);
    }

    static MIC_DESCRIPTOR: BlockDescriptor = BlockDescriptor {
        reserved: 0,
        size: std::mem::size_of::<Block>() as u64,
    };

    fn mic_completion_block() -> &'static Block {
        use std::sync::atomic::{AtomicPtr, Ordering};
        static BLOCK: AtomicPtr<Block> = AtomicPtr::new(std::ptr::null_mut());
        let mut ptr = BLOCK.load(Ordering::Acquire);
        if ptr.is_null() {
            let leaked = Box::leak(Box::new(Block {
                isa: &raw const _NSConcreteStackBlock as *const c_void,
                flags: 0,
                reserved: 0,
                invoke: mic_prompt_completion,
                descriptor: &raw const MIC_DESCRIPTOR,
            }));
            match BLOCK.compare_exchange(
                std::ptr::null_mut(),
                leaked,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => ptr = leaked,
                Err(existing) => {
                    // Another thread created it; drop our leak by forgetting it.
                    ptr = existing;
                }
            }
        }
        unsafe { &*ptr }
    }

    fn ns_string(text: &[u8]) -> Id {
        unsafe {
            let cls = objc_getClass(c"NSString".as_ptr());
            let sel = sel_registerName(c"stringWithUTF8String:".as_ptr());
            let func: unsafe extern "C" fn(Class, Sel, *const c_char) -> Id =
                std::mem::transmute(objc_msgSend as *const ());
            let cstr = CStr::from_bytes_with_nul_unchecked(text);
            func(cls, sel, cstr.as_ptr())
        }
    }

    /// Queries macOS microphone authorization status (AVAuthorizationStatusAuthorized == 3).
    pub fn microphone_authorized() -> bool {
        unsafe {
            let cls = objc_getClass(c"AVCaptureDevice".as_ptr());
            if cls.is_null() {
                return false;
            }
            let sel = sel_registerName(c"authorizationStatusForMediaType:".as_ptr());
            let func: unsafe extern "C" fn(Class, Sel, Id) -> isize =
                std::mem::transmute(objc_msgSend as *const ());
            let status = func(cls, sel, ns_string(AV_MEDIA_TYPE_AUDIO));
            status == 3
        }
    }

    /// Requests macOS microphone permission if currently undetermined (status == 0).
    pub fn request_microphone_permission() -> bool {
        unsafe {
            let cls = objc_getClass(c"AVCaptureDevice".as_ptr());
            if cls.is_null() {
                return false;
            }
            let status_sel = sel_registerName(c"authorizationStatusForMediaType:".as_ptr());
            let status_fn: unsafe extern "C" fn(Class, Sel, Id) -> isize =
                std::mem::transmute(objc_msgSend as *const ());
            let status = status_fn(cls, status_sel, ns_string(AV_MEDIA_TYPE_AUDIO));
            if status == 3 {
                return true;
            }
            if status != 0 {
                return false;
            }

            // AVFoundation invokes the completion block on an internal queue after the user answers.
            let request_sel = sel_registerName(c"requestAccessForMediaType:completionHandler:".as_ptr());
            let request_fn: unsafe extern "C" fn(Class, Sel, Id, *const Block) =
                std::mem::transmute(objc_msgSend as *const ());
            MIC_PROMPT_DONE.store(false, Ordering::SeqCst);
            // Ask macOS for access without blocking the app's main thread.
            // The system shows its own prompt; the app refreshes permission state later.
            // Use a static block so its memory stays valid after this function returns.
            let block = mic_completion_block();
            request_fn(cls, request_sel, ns_string(AV_MEDIA_TYPE_AUDIO), block);
            false
        }
    }

    /// Whether a password field has the keyboard (macOS Secure Event Input is on).
    pub fn secure_input_enabled() -> bool {
        unsafe { IsSecureEventInputEnabled() != 0 }
    }

    /// Queries macOS Accessibility permission via `AXIsProcessTrusted`, falling
    /// back to an AX API probe for ad-hoc signed builds where the check can
    /// report false even after the user grants access.
    pub fn accessibility_authorized() -> bool {
        unsafe {
            if AXIsProcessTrusted() {
                return true;
            }
            let element = AXUIElementCreateSystemWide();
            let attr = CFStringCreateWithCString(
                std::ptr::null(),
                c"AXFocusedApplication".as_ptr(),
                CF_STRING_ENCODING_UTF8,
            );
            if element.is_null() || attr.is_null() {
                if !element.is_null() {
                    CFRelease(element);
                }
                if !attr.is_null() {
                    CFRelease(attr);
                }
                return false;
            }
            let mut value: CFTypeRef = std::ptr::null();
            let err = AXUIElementCopyAttributeValue(element, attr, &mut value);
            if !value.is_null() {
                CFRelease(value);
            }
            CFRelease(attr);
            CFRelease(element);
            err == AX_ERROR_SUCCESS || err == AX_ERROR_NO_VALUE
        }
    }

    /// Prompts the user for macOS Accessibility permission via system dialog.
    pub fn request_accessibility_permission() -> bool {
        unsafe {
            let keys = [kAXTrustedCheckOptionPrompt];
            let values = [kCFBooleanTrue];
            let dict = CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &raw const kCFTypeDictionaryKeyCallBacks as CFTypeRef,
                &raw const kCFTypeDictionaryValueCallBacks as CFTypeRef,
            );
            let trusted = AXIsProcessTrustedWithOptions(dict);
            if !dict.is_null() {
                CFRelease(dict);
            }
            trusted
        }
    }

    /// Injects text into the focused app. Clipboard paste is the primary path
    /// when allowed (more reliable in browsers/Electron apps); direct Unicode
    /// keystrokes are used when clipboard paste is disabled or unavailable.
    pub fn inject_text(text: &str, allow_clipboard_fallback: bool) -> Result<&'static str, String> {
        if text.is_empty() {
            return Ok("unicode");
        }
        if !accessibility_authorized() {
            if allow_clipboard_fallback {
                if let Ok(mut cb) = Clipboard::new() {
                    let _ = cb.set_text(text.to_string());
                }
                return Err(
                    "Accessibility permission is required to type into other apps. Text was copied to the clipboard."
                        .to_string(),
                );
            }
            return Err("Accessibility permission is required to type text".to_string());
        }
        if allow_clipboard_fallback {
            if let Ok(method) = inject_via_clipboard(text) {
                return Ok(method);
            }
        }
        inject_unicode(text)
    }

    fn inject_unicode(text: &str) -> Result<&'static str, String> {
        // Send in <=20-unit chunks without splitting UTF-16 surrogate pairs.
        const MAX_UNITS: usize = 20;
        let mut chunk: Vec<UniChar> = Vec::with_capacity(MAX_UNITS);
        for ch in text.chars() {
            let mut units = [0u16; 2];
            let encoded = ch.encode_utf16(&mut units);
            if chunk.len() + encoded.len() > MAX_UNITS && !chunk.is_empty() {
                send_unicode_chunk(&chunk)?;
                chunk.clear();
            }
            chunk.extend_from_slice(encoded);
        }
        if !chunk.is_empty() {
            send_unicode_chunk(&chunk)?;
        }
        Ok("unicode")
    }

    fn send_unicode_chunk(chunk: &[UniChar]) -> Result<(), String> {
        unsafe {
            let source = CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION);
            let down = CGEventCreateKeyboardEvent(source, 0, true);
            let up = CGEventCreateKeyboardEvent(source, 0, false);
            if down.is_null() || up.is_null() {
                if !down.is_null() {
                    CFRelease(down as CFTypeRef);
                }
                if !up.is_null() {
                    CFRelease(up as CFTypeRef);
                }
                if !source.is_null() {
                    CFRelease(source as CFTypeRef);
                }
                return Err("Failed to create CGEvent for text injection".to_string());
            }
            CGEventKeyboardSetUnicodeString(down, chunk.len(), chunk.as_ptr());
            CGEventKeyboardSetUnicodeString(up, chunk.len(), chunk.as_ptr());
            // Do not inherit modifiers held at post time (for example the
            // hold-to-talk hotkey), which would turn text into shortcuts.
            CGEventSetFlags(down, 0);
            CGEventSetFlags(up, 0);
            CGEventPost(K_CG_SESSION_EVENT_TAP, down);
            CGEventPost(K_CG_SESSION_EVENT_TAP, up);
            CFRelease(down as CFTypeRef);
            CFRelease(up as CFTypeRef);
            if !source.is_null() {
                CFRelease(source as CFTypeRef);
            }
        }
        std::thread::sleep(Duration::from_millis(3));
        Ok(())
    }

    fn inject_via_clipboard(text: &str) -> Result<&'static str, String> {
        if !accessibility_authorized() {
            return Err("Accessibility permission is required to paste text".to_string());
        }
        let mut cb = Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
        let previous = cb.get_text().ok();
        cb.set_text(text.to_string())
            .map_err(|e| format!("Failed to write clipboard: {e}"))?;

        let mut posted = false;
        unsafe {
            let source = CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION);
            let down = CGEventCreateKeyboardEvent(source, KEY_V, true);
            let up = CGEventCreateKeyboardEvent(source, KEY_V, false);
            if !down.is_null() && !up.is_null() {
                CGEventSetFlags(down, K_CG_EVENT_FLAG_MASK_COMMAND);
                CGEventSetFlags(up, K_CG_EVENT_FLAG_MASK_COMMAND);
                CGEventPost(K_CG_SESSION_EVENT_TAP, down);
                CGEventPost(K_CG_SESSION_EVENT_TAP, up);
                posted = true;
            }
            if !down.is_null() {
                CFRelease(down as CFTypeRef);
            }
            if !up.is_null() {
                CFRelease(up as CFTypeRef);
            }
            if !source.is_null() {
                CFRelease(source as CFTypeRef);
            }
        }

        if posted {
            if let Some(prev) = previous {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(700));
                    if let Ok(mut cb) = Clipboard::new() {
                        let _ = cb.set_text(prev);
                    }
                });
            }
            Ok("clipboard")
        } else {
            if let Some(prev) = previous {
                let _ = cb.set_text(prev);
            }
            Err("Failed to send paste keystroke".to_string())
        }
    }
}

#[cfg(target_os = "macos")]
pub use imp::{
    accessibility_authorized, inject_text, microphone_authorized, request_accessibility_permission,
    request_microphone_permission, secure_input_enabled,
};
