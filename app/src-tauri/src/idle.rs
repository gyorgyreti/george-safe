//! A rendszer tétlenségi ideje és a képernyőzár észlelése.

/// Mióta nem nyúltak a billentyűzethez/egérhez (másodperc), ha a rendszer megmondja.
pub fn system_idle_secs() -> Option<u64> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::SystemInformation::GetTickCount;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut info) != 0 {
            let now = GetTickCount();
            return Some((now.wrapping_sub(info.dwTime) / 1000) as u64);
        }
        None
    }
    #[cfg(target_os = "macos")]
    unsafe {
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
        }
        // kCGEventSourceStateCombinedSessionState = 0, kCGAnyInputEventType = ~0
        let s = CGEventSourceSecondsSinceLastEventType(0, u32::MAX);
        if s.is_finite() && s >= 0.0 {
            Some(s as u64)
        } else {
            None
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

/// Zárolva van-e a képernyő (Windowson: nem nyitható meg a bemeneti asztal).
pub fn screen_locked() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_SWITCHDESKTOP};
        let h = OpenInputDesktop(0, 0, DESKTOP_SWITCHDESKTOP);
        if h.is_null() {
            return true;
        }
        CloseDesktop(h);
        false
    }
    #[cfg(target_os = "macos")]
    unsafe {
        use core_foundation::base::{CFType, TCFType};
        use core_foundation::boolean::CFBoolean;
        use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
        use core_foundation::string::CFString;
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
        }
        let raw = CGSessionCopyCurrentDictionary();
        if raw.is_null() {
            return false;
        }
        let dict: CFDictionary<CFString, CFType> = CFDictionary::wrap_under_create_rule(raw);
        dict.find(CFString::from_static_string("CGSSessionScreenIsLocked"))
            .and_then(|v| v.downcast::<CFBoolean>())
            .map(bool::from)
            .unwrap_or(false)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        false
    }
}

/// Le van-e nyomva a bal egérgomb (ha a rendszer megmondja).
pub fn mouse_left_down() -> Option<bool> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        // VK_LBUTTON = 0x01; a legfelső bit jelzi, hogy most is le van-e nyomva.
        Some((GetAsyncKeyState(0x01) as u16 & 0x8000) != 0)
    }
    #[cfg(target_os = "macos")]
    unsafe {
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
        }
        // kCGEventSourceStateHIDSystemState = 1, kCGMouseButtonLeft = 0
        Some(CGEventSourceButtonState(1, 0))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}
