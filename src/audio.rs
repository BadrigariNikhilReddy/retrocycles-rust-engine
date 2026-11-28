//! WAV playback on Windows. The caller owns its clips and decides when to play.

use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU64, Ordering};

#[link(name = "winmm")]
unsafe extern "system" {
    fn mciSendStringW(
        command: *const u16,
        result: *mut u16,
        length: u32,
        callback: *mut c_void,
    ) -> u32;
    fn mciGetErrorStringW(code: u32, message: *mut u16, length: u32) -> i32;
}

static NEXT_CLIP: AtomicU64 = AtomicU64::new(0);

/// An independently controlled waveform device.
pub struct WaveClip {
    alias: String,
}

impl WaveClip {
    pub fn open(path: &Path) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        let alias = format!("arena_wave_{}", NEXT_CLIP.fetch_add(1, Ordering::Relaxed));
        let path_text = path.as_os_str().encode_wide().collect::<Vec<_>>();
        if path_text.iter().any(|ch| matches!(*ch, 0 | 34)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid WAV filename",
            ));
        }
        let suffix = format!("\" type waveaudio alias {alias}");
        let command = "open \""
            .encode_utf16()
            .chain(path_text)
            .chain(suffix.encode_utf16());
        send(command, &mut [])?;
        Ok(Self { alias })
    }

    pub fn play_from_start(&self) -> io::Result<()> {
        self.command(format!("seek {} to start", self.alias))?;
        self.command(format!("play {}", self.alias))
    }

    pub fn stop(&self) -> io::Result<()> {
        self.command(format!("stop {}", self.alias))
    }

    pub fn is_playing(&self) -> io::Result<bool> {
        let mut mode = [0u16; 32];
        send(
            format!("status {} mode", self.alias).encode_utf16(),
            &mut mode,
        )?;
        let end = mode.iter().position(|&ch| ch == 0).unwrap_or(mode.len());
        Ok(String::from_utf16_lossy(&mode[..end]).eq_ignore_ascii_case("playing"))
    }

    fn command(&self, command: String) -> io::Result<()> {
        send(command.encode_utf16(), &mut [])
    }
}

impl Drop for WaveClip {
    fn drop(&mut self) {
        let _ = self.command(format!("close {}", self.alias));
    }
}

fn send(command: impl Iterator<Item = u16>, response: &mut [u16]) -> io::Result<()> {
    let command: Vec<_> = command.chain([0]).collect();
    let output = if response.is_empty() {
        null_mut()
    } else {
        response.as_mut_ptr()
    };
    let result =
        unsafe { mciSendStringW(command.as_ptr(), output, response.len() as u32, null_mut()) };
    if result == 0 {
        return Ok(());
    }
    let mut message = [0u16; 256];
    if unsafe { mciGetErrorStringW(result, message.as_mut_ptr(), message.len() as u32) } == 0 {
        return Err(io::Error::other(format!("WAV playback error {result}")));
    }
    let end = message
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(message.len());
    Err(io::Error::other(String::from_utf16_lossy(&message[..end])))
}
