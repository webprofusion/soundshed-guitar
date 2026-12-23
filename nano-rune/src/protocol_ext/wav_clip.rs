//! The part of a WAV file a TONE3000 search by audio sends, and the picture it is picked on.

use crate::i18n::{tr, tr_args};

/// The shortest and longest clip TONE3000 matches, in seconds.
pub(crate) const MIN_SECS: f64 = 2.0;
pub(crate) const MAX_SECS: f64 = 60.0;

/// The samples of a RIFF/WAVE file: PCM of 8, 16, 24 or 32 bits, or 32-bit float.
struct Wav<'a> {
    format: u16,
    bits: u16,
    channels: usize,
    rate: u32,
    data: &'a [u8],
}

impl<'a> Wav<'a> {
    fn parse(raw: &'a [u8]) -> Result<Self, String> {
        if raw.len() < 44 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
            return Err(tr("tone3000.audioClipOnlyWav").to_string());
        }

        let u16_at = |at: usize| u16::from_le_bytes([raw[at], raw[at + 1]]);
        let u32_at = |at: usize| u32::from_le_bytes([raw[at], raw[at + 1], raw[at + 2], raw[at + 3]]);
        let mut wav = Wav {
            format: 0,
            bits: 0,
            channels: 0,
            rate: 0,
            data: &[],
        };
        let mut found = false;
        let mut pos = 12usize;

        while pos + 8 <= raw.len() {
            let id = &raw[pos..pos + 4];
            let size = u32_at(pos + 4) as usize;
            pos += 8;
            let end = pos.saturating_add(size).min(raw.len());

            if id == b"fmt " && end >= pos + 16 {
                wav.format = u16_at(pos);
                wav.channels = u16_at(pos + 2) as usize;
                wav.rate = u32_at(pos + 4);
                wav.bits = u16_at(pos + 14);

                // An extensible header names the real format further on.
                if wav.format == 0xFFFE && end >= pos + 26 {
                    wav.format = u16_at(pos + 24);
                }
            } else if id == b"data" {
                wav.data = &raw[pos..end];
                found = true;
            }

            pos = end + (size & 1);
        }

        if !found {
            return Err(tr("tone3000.audioClipWavNoData").to_string());
        }

        if wav.channels == 0 || wav.rate == 0 {
            return Err(tr("tone3000.audioClipWavInvalidHeader").to_string());
        }

        if !matches!((wav.format, wav.bits), (1, 8 | 16 | 24 | 32) | (3, 32)) {
            return Err(tr_args(
                "tone3000.audioClipWavUnsupported",
                &[("format", &wav.format), ("bits", &wav.bits)],
            ));
        }

        if wav.frames() == 0 {
            return Err(tr("tone3000.audioClipWavNoFrames").to_string());
        }

        Ok(wav)
    }

    fn frames(&self) -> usize {
        self.data.len() / (self.bits as usize / 8 * self.channels)
    }

    fn seconds(&self) -> f64 {
        self.frames() as f64 / f64::from(self.rate)
    }

    /// One frame, its channels mixed to one.
    fn mono(&self, frame: usize) -> f32 {
        let bytes = self.bits as usize / 8;
        let sum: f32 = (0..self.channels)
            .map(|c| {
                let at = (frame * self.channels + c) * bytes;
                let b = &self.data[at..at + bytes];

                let sample = match (self.format, self.bits) {
                    (1, 8) => (b[0] as f32 - 128.0) / 128.0,
                    (1, 16) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
                    (1, 24) => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
                    (1, 32) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
                    _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                };

                if sample.is_finite() { sample } else { 0.0 }
            })
            .sum();
        (sum / self.channels as f32).clamp(-1.0, 1.0)
    }
}

/// How long a WAV file is and its loudest sample in each of `count` equal parts.
pub(crate) fn read_peaks(raw: &[u8], count: usize) -> Result<(f64, Vec<f32>), String> {
    let wav = Wav::parse(raw)?;
    let frames = wav.frames();
    let peaks = (0..count)
        .map(|i| {
            let (from, to) = (i * frames / count, ((i + 1) * frames / count).min(frames));
            // A long part is looked at in steps: enough for a picture of it.
            let step = ((to - from) / 256).max(1);
            (from..to).step_by(step).map(|f| wav.mono(f).abs()).fold(0.0, f32::max)
        })
        .collect();
    Ok((wav.seconds(), peaks))
}

/// A part of a WAV file, 2 to 60 seconds long, as a mono 16-bit WAV to upload.
pub(super) fn trim_wav_snippet(raw: &[u8], start_sec: f64, end_sec: f64) -> Result<Vec<u8>, String> {
    let wav = Wav::parse(raw)?;
    let rate = f64::from(wav.rate);
    let start = if start_sec.is_finite() { start_sec.max(0.0) } else { 0.0 };
    let longest = start + MAX_SECS;
    let end = if end_sec.is_finite() && end_sec > start {
        end_sec.min(longest)
    } else {
        longest
    };
    let frame_at = |secs: f64| ((secs * rate).round() as usize).min(wav.frames());
    let (first, last) = (frame_at(start), frame_at(end));

    // A hundredth less than the shortest is a rounded-off handle, not a short clip.
    if ((last - first) as f64) < rate * (MIN_SECS - 0.01) {
        return Err(tr("tone3000.audioClipMinDuration").to_string());
    }

    let data_len = ((last - first) * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&36u32.saturating_add(data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&wav.rate.to_le_bytes());
    out.extend_from_slice(&wav.rate.saturating_mul(2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());

    for frame in first..last {
        let sample = (wav.mono(frame) * 32767.0).round() as i16;
        out.extend_from_slice(&sample.to_le_bytes());
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two seconds of silence, then two of a square wave at half level, in 24 bits.
    fn file() -> Vec<u8> {
        let rate = 1000u32;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&0u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&rate.to_le_bytes());
        wav.extend_from_slice(&(rate * 3).to_le_bytes());
        wav.extend_from_slice(&3u16.to_le_bytes());
        wav.extend_from_slice(&24u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(4 * rate * 3).to_le_bytes());

        for i in 0..4 * rate as i32 {
            let v: i32 = match (i < 2000, i % 2 == 0) {
                (true, _) => 0,
                (_, true) => 4_194_304,
                _ => -4_194_304,
            };

            wav.extend_from_slice(&v.to_le_bytes()[..3]);
        }

        wav
    }

    #[test]
    fn the_peaks_show_where_the_sound_is() {
        let (secs, peaks) = read_peaks(&file(), 4).unwrap();
        assert_eq!(secs, 4.0);
        assert_eq!(peaks, [0.0, 0.0, 0.5, 0.5]);
        assert!(read_peaks(b"ID3 an mp3", 4).is_err());
    }

    #[test]
    fn a_clip_keeps_its_length() {
        let clip = trim_wav_snippet(&file(), 1.0, 3.5).unwrap();
        assert_eq!(clip.len(), 44 + 2500 * 2);
        assert!(trim_wav_snippet(&file(), 3.0, 4.0).is_err());
    }
}
