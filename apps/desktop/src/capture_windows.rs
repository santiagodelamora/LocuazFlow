//! Reads the keyboard straight from Windows while a new shortcut is recorded.
//!
//! The Windows shell acts on many combinations (Win+F, Win+Alt+R, Win+Space…)
//! before they reach any window, so the window alone often sees only the
//! modifiers and the recording never finishes. A low-level keyboard hook
//! (`WH_KEYBOARD_LL`) sees every key first. While recording, it hands the keys
//! to the app and keeps them from Windows, so the combination does not also
//! open something. It only does so while one of our windows is in the
//! foreground, and it is removed as soon as the recording ends and the keys
//! it held back are released.

// The Win32 hook API needs `unsafe`; each call says why it is sound.
#![allow(unsafe_code)]

use std::cell::RefCell;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetWindowThreadProcessId, HHOOK, KBDLLHOOKSTRUCT,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

/// Receives `(virtual-key code, pressed)` for each new press and release.
type Sink = Box<dyn Fn(u32, bool)>;

struct State {
    hook: HHOOK,
    recording: bool,
    /// Keys whose press was kept from Windows; their release is kept too.
    held: Vec<u32>,
    sink: Option<Sink>,
}

thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            hook: std::ptr::null_mut(),
            recording: false,
            held: Vec::new(),
            sink: None,
        })
    };
}

/// Starts handing keys to `sink`. Must run on the UI thread, whose message
/// loop runs the hook. Returns `false` if the hook could not be installed;
/// the window's own key events are the fallback then.
pub fn start(sink: impl Fn(u32, bool) + 'static) -> bool {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.hook.is_null() {
            // SAFETY: `hook_proc` has the HOOKPROC signature and lives for the
            // whole program; the module handle is this executable's, and
            // thread id 0 is required for a low-level hook.
            let hook = unsafe {
                SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(hook_proc),
                    GetModuleHandleW(std::ptr::null()),
                    0,
                )
            };
            if hook.is_null() {
                return false;
            }
            state.hook = hook;
        }
        state.recording = true;
        state.sink = Some(Box::new(sink));
        true
    })
}

/// Stops recording. Keys still held stay hidden from Windows until they are
/// released, so a lone Win release does not open the Start menu.
pub fn stop() {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        state.recording = false;
        state.sink = None;
        remove_if_idle(&mut state);
    });
}

fn remove_if_idle(state: &mut State) {
    if !state.recording && state.held.is_empty() && !state.hook.is_null() {
        // SAFETY: `state.hook` came from SetWindowsHookExW and is removed once.
        unsafe { UnhookWindowsHookEx(state.hook) };
        state.hook = std::ptr::null_mut();
    }
}

/// Whether the foreground window belongs to this process.
fn we_are_foreground() -> bool {
    let mut pid = 0u32;
    // SAFETY: plain queries; for a null window the process id stays 0.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        pid == GetCurrentProcessId()
    }
}

/// Decides what happens to one key event. `true` keeps it from Windows.
fn handle(vk: u32, down: bool, up: bool) -> bool {
    STATE.with(|cell| {
        // A re-entrant call (should not happen) lets the key through.
        let Ok(mut state) = cell.try_borrow_mut() else {
            return false;
        };
        if down && (state.held.contains(&vk) || (state.recording && we_are_foreground())) {
            let repeat = state.held.contains(&vk);
            if !repeat {
                state.held.push(vk);
                if let Some(sink) = &state.sink {
                    sink(vk, true);
                }
            }
            return true;
        }
        if up && let Some(i) = state.held.iter().position(|&k| k == vk) {
            state.held.swap_remove(i);
            if let Some(sink) = &state.sink {
                sink(vk, false);
            }
            if !state.recording && state.held.is_empty() {
                // Removing the hook from inside its own callback is avoided:
                // do it once this event is handled.
                let _ = slint::invoke_from_event_loop(|| {
                    STATE.with(|cell| remove_if_idle(&mut cell.borrow_mut()));
                });
            }
            return true;
        }
        false
    })
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: for WH_KEYBOARD_LL with code >= 0, `lparam` points to a
        // KBDLLHOOKSTRUCT that is valid for the duration of this call.
        let vk = unsafe { (*(lparam as *const KBDLLHOOKSTRUCT)).vkCode };
        let message = wparam as u32;
        let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        let up = message == WM_KEYUP || message == WM_SYSKEYUP;
        if handle(vk, down, up) {
            return 1;
        }
    }
    // SAFETY: passes the event on unchanged, as the hook contract requires.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}
