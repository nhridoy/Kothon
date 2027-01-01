//! In-memory microphone capture using `cpal`, resampled to 16 kHz mono `f32`.
//!
//! Runs the `cpal::Stream` on a dedicated capture thread so `Recorder` is `Send + Sync`.
//! Privacy invariant: audio samples live strictly in memory inside a `Zeroizing<Vec<f32>>`
//! buffer and are never written to disk, logs, telemetry, or crash reports.

use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use zeroize::Zeroizing;

/// Target sample rate required by TinyASR and Silero VAD.
pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// Maximum buffered recording length (10 minutes at 16 kHz mono ~ 38.4 MiB).
const MAX_SAMPLES: usize = (TARGET_SAMPLE_RATE as usize) * 60 * 10;

struct SharedCapture {
    samples: Zeroizing<Vec<f32>>,
    sample_rate: u32,
    channels: usize,
    error: Option<String>,
}

impl SharedCapture {
    fn new(sample_rate: u32, channels: usize) -> Self {
        Self {
            samples: Zeroizing::new(Vec::with_capacity(TARGET_SAMPLE_RATE as usize * 10)),
            sample_rate: sample_rate.max(1),
            channels: channels.max(1),
            error: None,
        }
    }

    fn push_interleaved(&mut self, data: &[f32]) {
        if self.samples.len() >= MAX_SAMPLES {
            return;
        }
        let ch = self.channels;
        for frame in data.chunks_exact(ch) {
            let sum: f32 = frame.iter().copied().sum();
            let mono = (sum / ch as f32).clamp(-1.0, 1.0);
            self.samples.push(mono);
            if self.samples.len() >= MAX_SAMPLES {
                break;
            }
        }
    }
}

enum Control {
    Stop,
}

/// Active microphone recording session holding a `Send`-safe handle to the capture thread.
pub struct Recorder {
    control_tx: mpsc::Sender<Control>,
    worker: Option<JoinHandle<()>>,
    buffer: Arc<Mutex<SharedCapture>>,
    started_at: std::time::Instant,
}

impl Recorder {
    /// Opens the default input device on a dedicated thread and begins streaming mono samples into memory.
    #[allow(dead_code)]
    pub fn start() -> Result<Self, String> {
        Self::start_with_device(None)
    }

    /// Opens a named input device (falling back to the default) on a dedicated thread.
    pub fn start_with_device(device_name: Option<&str>) -> Result<Self, String> {
        let wanted = device_name.map(str::to_string);
        let (ready_tx, ready_rx) = mpsc::channel::<Result<Arc<Mutex<SharedCapture>>, String>>();
        let (control_tx, control_rx) = mpsc::channel::<Control>();

        let worker = std::thread::Builder::new()
            .name("kothon-audio-capture".to_string())
            .spawn(move || {
                let host = cpal::default_host();
                let selected = wanted.as_deref().and_then(|name| {
                    host.input_devices().ok().and_then(|mut devices| {
                        devices.find(|device| {
                            device.name().map(|n| n == name).unwrap_or(false)
                        })
                    })
                });
                let Some(device) = selected.or_else(|| host.default_input_device()) else {
                    let _ = ready_tx.send(Err("No microphone input device found".to_string()));
                    return;
                };
                let supported = match device.default_input_config() {
                    Ok(cfg) => cfg,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("Failed to query microphone config: {e}")));
                        return;
                    }
                };

                let sample_format = supported.sample_format();
                let config: StreamConfig = supported.into();
                let buffer = Arc::new(Mutex::new(SharedCapture::new(
                    config.sample_rate.0,
                    config.channels as usize,
                )));

                let err_buf = Arc::clone(&buffer);
                let err_fn = move |err: cpal::StreamError| {
                    if let Ok(mut guard) = err_buf.lock() {
                        guard.error = Some(err.to_string());
                    }
                };

                let data_buf = Arc::clone(&buffer);
                let stream_res = match sample_format {
                    SampleFormat::F32 => device.build_input_stream(
                        &config,
                        move |data: &[f32], _| {
                            if let Ok(mut guard) = data_buf.lock() {
                                guard.push_interleaved(data);
                            }
                        },
                        err_fn,
                        None,
                    ),
                    SampleFormat::I16 => device.build_input_stream(
                        &config,
                        move |data: &[i16], _| {
                            let converted: Zeroizing<Vec<f32>> = Zeroizing::new(
                                data.iter().map(|&s| s as f32 / i16::MAX as f32).collect(),
                            );
                            if let Ok(mut guard) = data_buf.lock() {
                                guard.push_interleaved(&converted);
                            }
                        },
                        err_fn,
                        None,
                    ),
                    SampleFormat::U16 => device.build_input_stream(
                        &config,
                        move |data: &[u16], _| {
                            let converted: Zeroizing<Vec<f32>> = Zeroizing::new(
                                data.iter()
                                    .map(|&s| (s as f32 - 32768.0) / 32768.0)
                                    .collect(),
                            );
                            if let Ok(mut guard) = data_buf.lock() {
                                guard.push_interleaved(&converted);
                            }
                        },
                        err_fn,
                        None,
                    ),
                    other => {
                        let _ = ready_tx.send(Err(format!(
                            "Unsupported microphone sample format: {other:?}"
                        )));
                        return;
                    }
                };

                let stream = match stream_res {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("Failed to open microphone stream: {e}")));
                        return;
                    }
                };
                if let Err(e) = stream.play() {
                    let _ = ready_tx.send(Err(format!("Failed to start microphone stream: {e}")));
                    return;
                }

                let _ = ready_tx.send(Ok(Arc::clone(&buffer)));
                let _ = control_rx.recv();
                drop(stream);
            })
            .map_err(|e| format!("Failed to spawn audio thread: {e}"))?;

        let buffer = match ready_rx.recv() {
            Ok(Ok(buf)) => buf,
            Ok(Err(e)) => {
                let _ = worker.join();
                return Err(e);
            }
            Err(_) => {
                let _ = worker.join();
                return Err("Audio capture thread exited unexpectedly".to_string());
            }
        };

        Ok(Self {
            control_tx,
            worker: Some(worker),
            buffer,
            started_at: std::time::Instant::now(),
        })
    }

    /// Stops recording, returns `(resampled_16khz_mono_zeroizing, duration_ms)`,
    /// and zeroes the internal capture buffer.
    pub fn stop(mut self) -> Result<(Zeroizing<Vec<f32>>, u64), String> {
        let duration_ms = self.started_at.elapsed().as_millis() as u64;
        let _ = self.control_tx.send(Control::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }

        let mut guard = self
            .buffer
            .lock()
            .map_err(|_| "Audio buffer lock poisoned".to_string())?;
        if let Some(err) = guard.error.take() {
            return Err(format!("Microphone stream error: {err}"));
        }

        let src_rate = guard.sample_rate;
        let raw = std::mem::take(&mut guard.samples);
        let resampled = resample_linear(&raw, src_rate, TARGET_SAMPLE_RATE);
        drop(raw);
        Ok((resampled, duration_ms))
    }

    /// Copies and resamples the entire in-memory recording (at 16 kHz) while
    /// holding the capture lock just long enough to copy the buffer. Used for
    /// streaming text injection while dictating.
    pub fn full_snapshot(&self) -> Result<Zeroizing<Vec<f32>>, String> {
        let (raw, sample_rate) = {
            let guard = self
                .buffer
                .lock()
                .map_err(|_| "Audio buffer lock poisoned".to_string())?;
            (
                Zeroizing::new(guard.samples.clone()),
                guard.sample_rate,
            )
        };
        Ok(resample_linear(&raw, sample_rate, TARGET_SAMPLE_RATE))
    }

    /// Copies and resamples the audio recorded since `already_src` source samples,
    /// for incremental streaming injection. Returns the PCM at 16 kHz plus the
    /// new total source sample count.
    pub fn streaming_snapshot(&self, already_src: usize) -> Result<(Zeroizing<Vec<f32>>, usize), String> {
        let (raw, sample_rate, total) = {
            let guard = self
                .buffer
                .lock()
                .map_err(|_| "Audio buffer lock poisoned".to_string())?;
            let start = already_src.min(guard.samples.len());
            (
                Zeroizing::new(guard.samples[start..].to_vec()),
                guard.sample_rate,
                guard.samples.len(),
            )
        };
        let pcm = resample_linear(&raw, sample_rate, TARGET_SAMPLE_RATE);
        Ok((pcm, total))
    }

    /// Copies and resamples only the most recent `max_samples` (at 16 kHz) while
    /// holding the capture lock just long enough to copy that tail. Used for the
    /// live preview so long recordings never block capture or the level meter.
    pub fn recent_snapshot(&self, max_samples: usize) -> Result<Zeroizing<Vec<f32>>, String> {
        if max_samples == 0 {
            return Ok(Zeroizing::new(Vec::new()));
        }
        let (raw, sample_rate) = {
            let guard = self
                .buffer
                .lock()
                .map_err(|_| "Audio buffer lock poisoned".to_string())?;
            let src_len = ((max_samples as u64 * guard.sample_rate as u64)
                / TARGET_SAMPLE_RATE as u64
                + 16) as usize;
            let start = guard.samples.len().saturating_sub(src_len.max(1));
            (
                Zeroizing::new(guard.samples[start..].to_vec()),
                guard.sample_rate,
            )
        };
        let resampled = resample_linear(&raw, sample_rate, TARGET_SAMPLE_RATE);
        if resampled.len() <= max_samples {
            return Ok(resampled);
        }
        let start = resampled.len() - max_samples;
        Ok(Zeroizing::new(resampled[start..].to_vec()))
    }

    /// Current microphone input level in `0..=1` from the last ~30 ms of capture.
    /// Uses a decibel mapping so normal speech fills the indicator clearly.
    /// Used only to draw the voice input indicator; nothing is saved or logged.
    pub fn level(&self) -> Result<f32, String> {
        let recent = {
            let guard = self
                .buffer
                .lock()
                .map_err(|_| "Audio buffer lock poisoned".to_string())?;
            let window = (guard.sample_rate as usize * 30 / 1000).max(1);
            let start = guard.samples.len().saturating_sub(window);
            Zeroizing::new(guard.samples[start..].to_vec())
        };
        if recent.is_empty() {
            return Ok(0.0);
        }
        let sum_sq: f32 = recent.iter().map(|&s| s * s).sum();
        let rms = (sum_sq / recent.len() as f32).sqrt();
        // Map quiet room noise (~0.002 RMS, about -54 dBFS) near 0 and normal
        // speech (~0.01-0.2 RMS) across the rest of the 0..=1 range.
        let db = 20.0 * rms.max(1e-6).log10();
        let normalized = ((db + 56.0) / 46.0).clamp(0.0, 1.0);
        Ok(normalized.powf(0.65))
    }

    /// Cancels recording and immediately zeroes the in-memory audio buffer.
    pub fn cancel(mut self) {
        let _ = self.control_tx.send(Control::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        if let Ok(mut guard) = self.buffer.lock() {
            guard.samples.clear();
        }
    }
}

/// Lists the names of available microphone input devices.
pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names: Vec<String> = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for device in devices {
            if let Ok(name) = device.name() {
                let name = name.trim().to_string();
                if !name.is_empty() && !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    names
}

/// Applies light software input conditioning before transcription:
/// DC removal, a soft noise gate on very quiet frames, and automatic gain.
pub fn condition_pcm(pcm: &mut [f32]) {
    if pcm.len() < 320 {
        return;
    }
    // Remove DC offset.
    let mean = pcm.iter().sum::<f32>() / pcm.len() as f32;
    for sample in pcm.iter_mut() {
        *sample -= mean;
    }
    // Measure overall level.
    let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
    if !rms.is_finite() || rms < 1e-6 {
        return;
    }
    // Bring quiet speech up, but never boost hiss or clip loud speech.
    let gain = if rms < 0.08 {
        (0.08 / rms).clamp(1.0, 4.0)
    } else if rms > 0.35 {
        0.35 / rms
    } else {
        1.0
    };
    for sample in pcm.iter_mut() {
        *sample = (*sample * gain).clamp(-0.98, 0.98);
    }
    // Soft gate very quiet 20 ms frames so room noise does not read as speech.
    for frame in pcm.chunks_mut(320) {
        let frame_rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        if frame_rms < 0.0025 {
            for sample in frame.iter_mut() {
                *sample *= 0.15;
            }
        }
    }
}

/// Linearly resamples mono `f32` audio from `src_rate` to `dst_rate` into a zeroizing buffer.
pub fn resample_linear(input: &[f32], src_rate: u32, dst_rate: u32) -> Zeroizing<Vec<f32>> {
    if input.is_empty() || src_rate == 0 || dst_rate == 0 {
        return Zeroizing::new(Vec::new());
    }
    if src_rate == dst_rate {
        return Zeroizing::new(input.to_vec());
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let out_len = ((input.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Zeroizing::new(Vec::with_capacity(out_len));
    let max_idx = input.len() - 1;
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        if idx >= max_idx {
            out.push(input[max_idx]);
        } else {
            let a = input[idx];
            let b = input[idx + 1];
            out.push((a + (b - a) * frac).clamp(-1.0, 1.0));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_48k_to_16k() {
        let input: Vec<f32> = (0..4800).map(|i| (i as f32 / 100.0).sin()).collect();
        let out = resample_linear(&input, 48_000, TARGET_SAMPLE_RATE);
        assert_eq!(out.len(), 1600);
        assert!(out.iter().all(|s| (-1.0..=1.0).contains(s)));
    }

    #[test]
    fn conditioning_boosts_quiet_speech() {
        let mut quiet: Vec<f32> = (0..1600).map(|i| (i as f32 * 0.2).sin() * 0.02).collect();
        let before = rms(&quiet);
        condition_pcm(&mut quiet);
        let after = rms(&quiet);
        assert!(after > before * 1.5);
        assert!(quiet.iter().all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));
    }

    fn rms(pcm: &[f32]) -> f32 {
        (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt()
    }
}
