//! Silence helpers used around TinyASR's built-in Silero VAD.

/// Computes root-mean-square energy of a mono PCM buffer (used only as a silence guard).
pub fn rms_energy(pcm: &[f32]) -> f32 {
    if pcm.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = pcm.iter().map(|s| s * s).sum();
    (sum_sq / pcm.len() as f32).sqrt()
}

/// Splits 16 kHz mono audio into speech chunks at pauses of at least ~360 ms.
///
/// Used for offline code-switching: each chunk can be language-detected and
/// transcribed on its own. Returns sample ranges in order.
pub fn split_speech_segments(pcm: &[f32]) -> Vec<(usize, usize)> {
    const FRAME: usize = 320; // 20 ms at 16 kHz
    const THRESHOLD: f32 = 0.0035;
    const MIN_SILENCE_FRAMES: usize = 18; // ~360 ms
    const MIN_SPEECH_FRAMES: usize = 12; // ~240 ms
    const MARGIN: usize = 1600; // 100 ms
    if pcm.len() < FRAME * 2 {
        return Vec::new();
    }
    let frames = pcm.len() / FRAME;
    let mut speech = vec![false; frames];
    for (i, flag) in speech.iter_mut().enumerate() {
        let frame = &pcm[i * FRAME..(i + 1) * FRAME];
        *flag = rms_energy(frame) >= THRESHOLD;
    }
    let mut raw: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    let mut quiet = 0usize;
    for (i, &flag) in speech.iter().enumerate() {
        if flag {
            if start.is_none() {
                start = Some(i);
            }
            quiet = 0;
        } else if let Some(s) = start {
            quiet += 1;
            if quiet >= MIN_SILENCE_FRAMES {
                let end = i + 1 - quiet;
                if end > s && end - s >= MIN_SPEECH_FRAMES {
                    raw.push((s * FRAME, end * FRAME));
                }
                start = None;
                quiet = 0;
            }
        }
    }
    if let Some(s) = start {
        let end = frames.saturating_sub(quiet);
        if end > s && end - s >= MIN_SPEECH_FRAMES {
            raw.push((s * FRAME, end * FRAME));
        }
    }
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (mut s, mut e) in raw {
        s = s.saturating_sub(MARGIN);
        e = (e + MARGIN).min(pcm.len());
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }
    merged
}

/// Trims leading and trailing near-silence below `threshold` while preserving a short margin.
pub fn trim_silence(pcm: &[f32], threshold: f32, margin_samples: usize) -> &[f32] {
    let first = pcm.iter().position(|s| s.abs() > threshold);
    let last = pcm.iter().rposition(|s| s.abs() > threshold);
    match (first, last) {
        (Some(start), Some(end)) if start <= end => {
            let s = start.saturating_sub(margin_samples);
            let e = (end + 1 + margin_samples).min(pcm.len());
            &pcm[s..e]
        }
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_on_long_pause_only() {
        let sr = 16_000usize;
        let mut pcm = vec![0.0f32; sr * 3];
        for s in &mut pcm[1000..1000 + sr / 2] {
            *s = 0.2;
        }
        for s in &mut pcm[1000 + sr + 3000..1000 + sr + 3000 + sr / 2] {
            *s = 0.2;
        }
        let segs = split_speech_segments(&pcm);
        assert_eq!(segs.len(), 2);
        assert!(segs[0].0 < segs[0].1 && segs[0].1 < segs[1].0);
    }
}
