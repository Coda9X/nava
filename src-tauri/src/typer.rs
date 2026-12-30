#[cfg(not(target_os = "windows"))]
use enigo::{Enigo, Keyboard, Settings};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub enum CueKind {
    Start,
    Pause,
    Lock,
    Unlock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetLockInfo {
    pub locked: bool,
    pub hwnd: Option<isize>,
    pub title: String,
}

#[derive(Default)]
pub struct TyperState {
    locked_target: Option<(isize, String)>,
}

impl TyperState {
    pub fn info(&self) -> TargetLockInfo {
        match &self.locked_target {
            Some((hwnd, title)) => TargetLockInfo {
                locked: true,
                hwnd: Some(*hwnd),
                title: title.clone(),
            },
            None => TargetLockInfo {
                locked: false,
                hwnd: None,
                title: String::new(),
            },
        }
    }

    pub fn locked(&self) -> Option<(isize, String)> {
        self.locked_target.clone()
    }

    pub fn unlock(&mut self) -> TargetLockInfo {
        self.locked_target = None;
        self.info()
    }

    pub fn toggle_lock(&mut self) -> TargetLockInfo {
        if self.locked_target.is_some() {
            self.locked_target = None;
        } else if let Some((hwnd, title)) = foreground_window_info() {
            self.locked_target = Some((hwnd, title));
        }
        self.info()
    }
}

pub enum InsertOutcome {
    Inserted { target_title: String },
    LockedWindowClosed,
    NoTargetWindow,
}

#[cfg(target_os = "windows")]
pub fn foreground_window_info() -> Option<(isize, String)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() {
            return None;
        }
        let mut buffer = [0u16; 256];
        let len = GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
        let title = if len > 0 {
            String::from_utf16_lossy(&buffer[..len as usize])
        } else {
            "Active Window".to_string()
        };
        let trimmed = title.trim();
        if trimmed == "Nava" || trimmed == "Nava Bar" {
            return None;
        }
        Some((hwnd as isize, trimmed.to_string()))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn foreground_window_info() -> Option<(isize, String)> {
    None
}

#[cfg(target_os = "windows")]
fn is_window_valid(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;
    unsafe { IsWindow(hwnd as *mut core::ffi::c_void) != 0 }
}

#[cfg(not(target_os = "windows"))]
fn is_window_valid(_hwnd: isize) -> bool {
    false
}

#[cfg(target_os = "windows")]
fn focus_window(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    unsafe {
        SetForegroundWindow(hwnd as *mut core::ffi::c_void);
    }
}

#[cfg(not(target_os = "windows"))]
fn focus_window(_hwnd: isize) {}

/// Pure Win32 `SendInput` with `KEYEVENTF_UNICODE` — layout-independent Unicode
/// keystroke injection for Persian and English. NEVER touches the system clipboard.
#[cfg(target_os = "windows")]
fn send_unicode_win32(text: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        KEYEVENTF_UNICODE, VK_CONTROL, VK_MENU, VK_SHIFT,
    };

    let make_vk_up = |vk: u16| -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };

    let make_unicode_input = |unit: u16, keyup: bool| -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: if keyup {
                        KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                    } else {
                        KEYEVENTF_UNICODE
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };

    // Release any stuck modifier keys left over from global hotkeys (Ctrl/Alt/Shift).
    let mut releases = Vec::with_capacity(3);
    for vk in [VK_CONTROL, VK_MENU, VK_SHIFT] {
        let state = unsafe { GetAsyncKeyState(vk as i32) };
        if (state as u16 & 0x8000) != 0 {
            releases.push(make_vk_up(vk));
        }
    }
    if !releases.is_empty() {
        #[cfg(debug_assertions)]
        eprintln!("[nava-typer] releasing {} stuck modifier key(s)", releases.len());
        unsafe {
            SendInput(
                releases.len() as u32,
                releases.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }

    // Encode as UTF-16 so both BMP (Persian/English) and surrogate pairs are injected cleanly.
    let utf16_units: Vec<u16> = text.encode_utf16().collect();
    if utf16_units.is_empty() {
        return Ok(());
    }

    let mut inputs: Vec<INPUT> = Vec::with_capacity(utf16_units.len() * 2);
    for unit in utf16_units {
        inputs.push(make_unicode_input(unit, false));
        inputs.push(make_unicode_input(unit, true));
    }

    const CHUNK_SIZE: usize = 64;
    let input_size = std::mem::size_of::<INPUT>() as i32;
    let mut total_sent = 0usize;

    for chunk in inputs.chunks(CHUNK_SIZE) {
        let sent = unsafe { SendInput(chunk.len() as u32, chunk.as_ptr(), input_size) };
        total_sent += sent as usize;
        if sent != chunk.len() as u32 {
            let err = unsafe { GetLastError() };
            #[cfg(debug_assertions)]
            eprintln!(
                "[nava-typer] SendInput Unicode partial/failed: sent={sent}/{} total={total_sent}/{} err={err}",
                chunk.len(),
                inputs.len()
            );
            return Err(format!(
                "ارسال مستقیم متن با SendInput ناموفق بود (sent={total_sent}/{}, Win32 error={err}). ممکن است پنجره هدف با دسترسی Administrator اجرا شده باشد.",
                inputs.len()
            ));
        }
    }

    #[cfg(debug_assertions)]
    eprintln!(
        "[nava-typer] SendInput Unicode OK: sent={total_sent}/{}",
        inputs.len()
    );
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn send_unicode_win32(text: &str) -> Result<(), String> {
    let mut enigo = Enigo::new(&Settings::default()).map_err(|err| err.to_string())?;
    enigo.text(text).map_err(|err| err.to_string())
}

pub fn insert_unicode_text(
    text: &str,
    locked: Option<(isize, String)>,
) -> Result<InsertOutcome, String> {
    let clean = text.trim();
    if clean.is_empty() {
        return Ok(InsertOutcome::Inserted {
            target_title: String::new(),
        });
    }
    #[cfg(debug_assertions)]
    let started = std::time::Instant::now();

    let previous_fg = foreground_window_info();
    #[cfg(debug_assertions)]
    eprintln!(
        "[nava-typer] insert requested: chars={} fg={:?} locked={:?}",
        clean.chars().count(),
        previous_fg,
        locked
    );

    if locked.is_none() && previous_fg.is_none() {
        #[cfg(debug_assertions)]
        eprintln!("[nava-typer] skipped SendInput: fg=None and locked=None");
        return Ok(InsertOutcome::NoTargetWindow);
    }

    let mut target_title = previous_fg
        .as_ref()
        .map(|(_, title)| title.clone())
        .unwrap_or_else(|| "Active Window".to_string());
    let mut switched_focus = false;

    if let Some((locked_hwnd, locked_title)) = locked {
        if !is_window_valid(locked_hwnd) {
            return Ok(InsertOutcome::LockedWindowClosed);
        }
        target_title = locked_title;
        let same_window = previous_fg
            .as_ref()
            .map(|(hwnd, _)| *hwnd == locked_hwnd)
            .unwrap_or(false);
        if !same_window {
            focus_window(locked_hwnd);
            thread::sleep(Duration::from_millis(30));
            switched_focus = true;
        }
    }

    let result = send_unicode_win32(&format!("{clean} "));
    #[cfg(debug_assertions)]
    eprintln!(
        "[nava-perf] typer finished in {}ms (switched_focus={switched_focus})",
        started.elapsed().as_millis()
    );

    if switched_focus {
        if let Some((prev_hwnd, _)) = previous_fg {
            if is_window_valid(prev_hwnd) {
                thread::sleep(Duration::from_millis(20));
                focus_window(prev_hwnd);
            }
        }
    }

    result?;
    Ok(InsertOutcome::Inserted { target_title })
}

pub fn build_wav_cue(freq_start: f32, freq_end: f32, duration_ms: u32) -> Vec<u8> {
    let sample_rate = 22_050u32;
    let total_samples = (sample_rate * duration_ms / 1000) as usize;
    let data_len = (total_samples * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);

    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());

    let mut phase = 0.0f32;
    for i in 0..total_samples {
        let t = i as f32 / total_samples.max(1) as f32;
        let freq = freq_start + (freq_end - freq_start) * t;
        phase += 2.0 * PI * freq / sample_rate as f32;
        let envelope = (t * PI).sin();
        let sample = (phase.sin() * envelope * 0.22 * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&sample.to_le_bytes());
    }

    bytes
}

#[cfg(target_os = "windows")]
pub fn play_cue(kind: CueKind, enabled: bool) {
    if !enabled {
        return;
    }
    let wav = match kind {
        CueKind::Start => build_wav_cue(520.0, 740.0, 95),
        CueKind::Pause => build_wav_cue(680.0, 440.0, 95),
        CueKind::Lock => build_wav_cue(780.0, 920.0, 65),
        CueKind::Unlock => build_wav_cue(620.0, 480.0, 65),
    };
    thread::spawn(move || {
        use std::ffi::CString;
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
        type PlaySoundFn = unsafe extern "system" fn(*const u8, isize, u32) -> i32;
        const SND_ASYNC: u32 = 0x0001;
        const SND_MEMORY: u32 = 0x0004;
        const SND_NODEFAULT: u32 = 0x0002;
        unsafe {
            let dll = CString::new("winmm.dll").unwrap();
            let handle = LoadLibraryA(dll.as_ptr() as *const u8);
            if handle.is_null() {
                return;
            }
            let sym = CString::new("PlaySoundA").unwrap();
            if let Some(proc) = GetProcAddress(handle, sym.as_ptr() as *const u8) {
                let play: PlaySoundFn = std::mem::transmute(proc);
                play(wav.as_ptr(), 0, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
                thread::sleep(Duration::from_millis(180));
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn play_cue(_kind: CueKind, _enabled: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_wav_cue_header() {
        let wav = build_wav_cue(520.0, 740.0, 100);
        assert!(wav.len() > 44);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
    }
}
