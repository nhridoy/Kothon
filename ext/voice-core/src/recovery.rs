//! Failed-recording recovery storage.
//!
//! Audio is kept in zeroizing memory for the current app session. When the user
//! opts in to "Save Failed Recordings", the failed take is also written as a
//! local 16 kHz mono PCM WAV inside the app data directory so it survives a
//! restart. Nothing is uploaded or logged.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use crate::audio::TARGET_SAMPLE_RATE;

pub const RECOVERY_FILENAME: &str = "recovery.wav";

pub fn recovery_path(dir: &Path) -> PathBuf {
    dir.join(RECOVERY_FILENAME)
}

pub fn duration_ms(samples: usize) -> u64 {
    ((samples as u64) * 1000) / TARGET_SAMPLE_RATE as u64
}

/// Writes PCM samples as a 16-bit mono 16 kHz WAV, atomically via a temp file.
pub fn save_wav(path: &Path, pcm: &[f32]) -> Result<(), String> {
    if pcm.is_empty() {
        return Err("No audio to save".to_string());
    }
    let data_len = (pcm.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&TARGET_SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(TARGET_SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for &sample in pcm {
        let value = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    let tmp = path.with_extension("wav.tmp");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create recovery dir: {e}"))?;
    }
    let mut file = File::create(&tmp).map_err(|e| format!("Cannot create recovery file: {e}"))?;
    file.write_all(&bytes)
        .map_err(|e| format!("Cannot write recovery file: {e}"))?;
    file.sync_all()
        .map_err(|e| format!("Cannot sync recovery file: {e}"))?;
    drop(file);
    fs::rename(&tmp, path).map_err(|e| format!("Cannot install recovery file: {e}"))
}

/// Reads the 16-bit mono 16 kHz WAV written by [`save_wav`].
pub fn load_wav(path: &Path) -> Result<Zeroizing<Vec<f32>>, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|e| format!("Cannot open recovery file: {e}"))?
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Cannot read recovery file: {e}"))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid recovery WAV header".to_string());
    }
    let channels = u16::from_le_bytes([bytes[22], bytes[23]]);
    let rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let bits = u16::from_le_bytes([bytes[34], bytes[35]]);
    if channels != 1 || rate != TARGET_SAMPLE_RATE || bits != 16 {
        return Err("Unsupported recovery WAV format".to_string());
    }
    let data = &bytes[44..];
    let mut pcm = Zeroizing::new(Vec::with_capacity(data.len() / 2));
    for chunk in data.chunks_exact(2) {
        let value = i16::from_le_bytes([chunk[0], chunk[1]]);
        pcm.push(value as f32 / i16::MAX as f32);
    }
    Ok(pcm)
}

pub fn delete(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Cannot delete recovery file: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_roundtrip() {
        let dir = std::env::temp_dir().join(format!("kotovox-recovery-{}", std::process::id()));
        let path = recovery_path(&dir);
        let pcm = vec![0.0f32, 0.25, -0.5, 0.9];
        save_wav(&path, &pcm).unwrap();
        let loaded = load_wav(&path).unwrap();
        assert_eq!(loaded.len(), pcm.len());
        assert!((loaded[1] - 0.25).abs() < 0.001);
        assert!((loaded[2] + 0.5).abs() < 0.001);
        delete(&path).unwrap();
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
