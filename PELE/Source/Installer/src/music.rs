//! Background music: the original theme (assets/pele_tema.mid) played in a loop by the
//! Windows MIDI synthesizer through MCI (winmm.dll, from System32). One thread owns every
//! MCI call; the window only flips the "muted" flag.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
#[cfg(windows)]
use std::sync::atomic::Ordering;

#[cfg(windows)]
const THEME: &[u8] = include_bytes!("../assets/pele_tema.mid");

#[cfg(windows)]
#[link(name = "winmm")]
unsafe extern "system" {
    fn mciSendStringW(command: *const u16, ret: *mut u16, ret_len: u32, callback: isize) -> u32;
}

#[cfg(windows)]
fn mci(cmd: &str) -> (u32, String) {
    let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buf = [0u16; 128];
    let r = unsafe { mciSendStringW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, 0) };
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    (r, String::from_utf16_lossy(&buf[..end]))
}

/// Starts the music thread. `muted` can be changed at any time; the thread pauses and
/// resumes. Errors (no MIDI device, no file) just leave the installer silent.
pub fn start(muted: Arc<AtomicBool>) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        let Some(dir) = std::env::var_os("LOCALAPPDATA")
            .map(|d| std::path::PathBuf::from(d).join("PELE-Installer"))
        else {
            return;
        };
        // Muted: nothing is written or opened until the music is turned on.
        while muted.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("pele_tema.mid");
        if std::fs::read(&file).ok().as_deref() != Some(THEME)
            && std::fs::write(&file, THEME).is_err()
        {
            return;
        }
        if mci(&format!(
            "open \"{}\" type sequencer alias pele_theme",
            file.display()
        ))
        .0 != 0
        {
            return;
        }
        let mut playing = false;
        loop {
            let want = !muted.load(Ordering::Relaxed);
            if want && !playing {
                mci("play pele_theme");
                playing = true;
            } else if !want && playing {
                mci("pause pele_theme");
                playing = false;
            } else if playing {
                // End of the song: back to the start, so it plays in a loop.
                let (r, mode) = mci("status pele_theme mode");
                if r == 0 && mode == "stopped" {
                    mci("seek pele_theme to start");
                    mci("play pele_theme");
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
    });
    #[cfg(not(windows))]
    let _ = muted;
}
