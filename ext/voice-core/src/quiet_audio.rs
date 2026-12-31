//! Quiet Audio: lowers other output briefly while dictating, then restores it.
//!
//! macOS uses the CoreAudio HAL duck call. Other platforms are a no-op.

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);
static DUCKED: AtomicBool = AtomicBool::new(false);

/// Turns Quiet Audio on or off for future recordings. Turning it off while
/// ducked restores the output immediately.
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
    if !enabled {
        restore();
    }
}

/// Lowers the default output while a recording runs (only when enabled).
pub fn duck() {
    if !ENABLED.load(Ordering::SeqCst) || DUCKED.load(Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "macos")]
    if imp::duck() {
        DUCKED.store(true, Ordering::SeqCst);
    }
}

/// Restores the default output if Quiet Audio was active.
pub fn restore() {
    if !DUCKED.swap(false, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "macos")]
    imp::restore();
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;

    #[repr(C)]
    struct AudioObjectPropertyAddress {
        selector: u32,
        scope: u32,
        element: u32,
    }

    #[link(name = "CoreAudio", kind = "framework")]
    unsafe extern "C" {
        fn AudioObjectGetPropertyData(
            object_id: u32,
            address: *const AudioObjectPropertyAddress,
            qualifier_data_size: u32,
            qualifier_data: *const c_void,
            data_size: *mut u32,
            out_data: *mut c_void,
        ) -> i32;
        fn AudioDeviceDuck(
            device: u32,
            duck_level: f32,
            start_time: *const c_void,
            fade_time_s: f32,
        ) -> i32;
    }

    // Four-character codes: 'dOut' (default output device) and 'glob'.
    const K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE: u32 = 0x644F_7574;
    const K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL: u32 = 0x676C_6F62;
    const K_AUDIO_OBJECT_SYSTEM_OBJECT: u32 = 1;

    fn default_output_device() -> Option<u32> {
        let address = AudioObjectPropertyAddress {
            selector: K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
            scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            element: 0,
        };
        let mut device: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            AudioObjectGetPropertyData(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &address,
                0,
                std::ptr::null(),
                &mut size,
                &mut device as *mut u32 as *mut c_void,
            )
        };
        (status == 0 && device != 0).then_some(device)
    }

    pub fn duck() -> bool {
        let Some(device) = default_output_device() else {
            return false;
        };
        let status = unsafe { AudioDeviceDuck(device, 0.02, std::ptr::null(), 0.25) };
        status == 0
    }

    pub fn restore() {
        if let Some(device) = default_output_device() {
            unsafe {
                AudioDeviceDuck(device, 1.0, std::ptr::null(), 0.25);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_duck_is_noop() {
        set_enabled(false);
        duck();
        assert!(!DUCKED.load(Ordering::SeqCst));
    }
}
