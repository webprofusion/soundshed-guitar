use super::*;

pub(super) fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;

    for &b in data {
        crc ^= b as u32;

        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }

    !crc
}

/// Reads a `.namz` ZIP archive (`blend.json` + `resources/<fileName>`) supporting Stored (0) and Deflate (8).
pub fn read_namz_archive(bytes: &[u8]) -> Option<(Value, std::collections::HashMap<String, Vec<u8>>)> {
    use std::io::Read;

    if bytes.len() < 22 {
        return None;
    }

    // Find End of Central Directory record (PK\x05\x06) scanning backwards from the end.
    let min_eocd = bytes.len().saturating_sub(65_557);
    let mut eocd_pos = None;
    let mut i = bytes.len() - 22;

    loop {
        if &bytes[i..i + 4] == b"PK\x05\x06" {
            eocd_pos = Some(i);
            break;
        }

        if i == min_eocd {
            break;
        }

        i -= 1;
    }

    let eocd = eocd_pos?;
    let cd_entries = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_offset =
        u32::from_le_bytes([bytes[eocd + 16], bytes[eocd + 17], bytes[eocd + 18], bytes[eocd + 19]]) as usize;

    let mut blend_json: Option<Value> = None;
    let mut resources: std::collections::HashMap<String, Vec<u8>> = std::collections::HashMap::new();
    let mut pos = cd_offset;

    for _ in 0..cd_entries {
        if pos + 46 > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
            break;
        }

        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        let comp_size =
            u32::from_le_bytes([bytes[pos + 20], bytes[pos + 21], bytes[pos + 22], bytes[pos + 23]]) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let lfh_offset =
            u32::from_le_bytes([bytes[pos + 42], bytes[pos + 43], bytes[pos + 44], bytes[pos + 45]]) as usize;

        if pos
            .checked_add(46)
            .and_then(|v| v.checked_add(name_len))
            .is_none_or(|end| end > bytes.len())
        {
            break;
        }

        let name = String::from_utf8_lossy(&bytes[pos + 46..pos + 46 + name_len]).into_owned();
        let Some(next_pos) = pos
            .checked_add(46)
            .and_then(|v| v.checked_add(name_len))
            .and_then(|v| v.checked_add(extra_len))
            .and_then(|v| v.checked_add(comment_len))
        else {
            break;
        };
        pos = next_pos;

        let Some(lfh_hdr_end) = lfh_offset.checked_add(30) else {
            continue;
        };

        if name.ends_with('/') || lfh_hdr_end > bytes.len() || &bytes[lfh_offset..lfh_offset + 4] != b"PK\x03\x04" {
            continue;
        }

        let lfh_name_len = u16::from_le_bytes([bytes[lfh_offset + 26], bytes[lfh_offset + 27]]) as usize;
        let lfh_extra_len = u16::from_le_bytes([bytes[lfh_offset + 28], bytes[lfh_offset + 29]]) as usize;
        let Some(data_start) = lfh_hdr_end
            .checked_add(lfh_name_len)
            .and_then(|v| v.checked_add(lfh_extra_len))
        else {
            continue;
        };
        let Some(data_end) = data_start.checked_add(comp_size) else {
            continue;
        };

        if data_end > bytes.len() {
            continue;
        }

        const MAX_NAMZ_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
        let raw = &bytes[data_start..data_end];

        let decoded = match method {
            0 => {
                if raw.len() as u64 > MAX_NAMZ_ENTRY_BYTES {
                    continue;
                }

                raw.to_vec()
            }
            8 => {
                let dec = flate2::read::DeflateDecoder::new(raw);
                let mut limited = dec.take(MAX_NAMZ_ENTRY_BYTES + 1);
                let mut out = Vec::new();

                if limited.read_to_end(&mut out).is_err() || (out.len() as u64) > MAX_NAMZ_ENTRY_BYTES {
                    continue;
                }

                out
            }
            _ => continue,
        };

        if name == "blend.json" {
            if let Ok(v) = serde_json::from_slice::<Value>(&decoded) {
                blend_json = Some(v);
            }
        } else {
            let key = name.strip_prefix("resources/").unwrap_or(&name).to_string();
            resources.insert(key, decoded);
        }
    }

    Some((blend_json?, resources))
}

/// Writes a `.namz` ZIP archive from `(entry_name, uncompressed_bytes)` entries (Deflate method 8).
pub fn write_namz_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    let mut cd = Vec::new();

    for (name, data) in entries {
        let lfh_offset = out.len() as u32;
        let crc = crc32_ieee(data);
        let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        let comp = if enc.write_all(data).is_ok() {
            enc.finish().unwrap_or_else(|_| data.to_vec())
        } else {
            data.to_vec()
        };
        let (method, payload): (u16, &[u8]) = if comp.len() < data.len() { (8, &comp) } else { (0, data) };
        let name_b = name.as_bytes();
        // Local File Header
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_b);
        out.extend_from_slice(payload);

        // Central Directory Header
        cd.extend_from_slice(b"PK\x01\x02");
        cd.extend_from_slice(&20u16.to_le_bytes()); // version made by
        cd.extend_from_slice(&20u16.to_le_bytes()); // version needed
        cd.extend_from_slice(&0u16.to_le_bytes()); // flags
        cd.extend_from_slice(&method.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes()); // extra
        cd.extend_from_slice(&0u16.to_le_bytes()); // comment
        cd.extend_from_slice(&0u16.to_le_bytes()); // disk
        cd.extend_from_slice(&0u16.to_le_bytes()); // int attrs
        cd.extend_from_slice(&0u32.to_le_bytes()); // ext attrs
        cd.extend_from_slice(&lfh_offset.to_le_bytes());
        cd.extend_from_slice(name_b);
    }

    let cd_offset = out.len() as u32;
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);
    // End of Central Directory
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Parses a RIFF/WAVE file (PCM 8/16/24/32-bit or IEEE float 32-bit), mixes down to mono
/// 16-bit PCM, slices `[start_sec, end_sec]` capped at 15 s (minimum 2 s), and returns a
/// compact 44-byte-header WAV suitable for Tone2Vec audio similarity upload.
pub(super) fn trim_wav_snippet(raw: &[u8], start_sec: f64, end_sec: f64) -> Result<Vec<u8>, String> {
    if raw.len() < 44 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
        return Err(tr("tone3000.audioClipOnlyWav").to_string());
    }

    let mut pos = 12usize;
    let mut audio_fmt = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= raw.len() {
        let id = &raw[pos..pos + 4];
        let size = u32::from_le_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]]) as usize;
        pos += 8;
        let end = pos.saturating_add(size).min(raw.len());

        if id == b"fmt " && end >= pos + 16 {
            audio_fmt = u16::from_le_bytes([raw[pos], raw[pos + 1]]);
            channels = u16::from_le_bytes([raw[pos + 2], raw[pos + 3]]);
            sample_rate = u32::from_le_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]]);
            bits_per_sample = u16::from_le_bytes([raw[pos + 14], raw[pos + 15]]);

            if audio_fmt == 0xFFFE && end >= pos + 26 {
                audio_fmt = u16::from_le_bytes([raw[pos + 24], raw[pos + 25]]);
            }
        } else if id == b"data" {
            data_slice = Some(&raw[pos..end]);
        }

        pos = end + (size & 1);
    }

    let Some(data) = data_slice else {
        return Err(tr("tone3000.audioClipWavNoData").to_string());
    };

    if channels == 0 || sample_rate == 0 {
        return Err(tr("tone3000.audioClipWavInvalidHeader").to_string());
    }

    let bytes_per_sample = (bits_per_sample as usize) / 8;

    if bytes_per_sample == 0 || !matches!((audio_fmt, bits_per_sample), (1, 8 | 16 | 24 | 32) | (3, 32)) {
        return Err(tr_args(
            "tone3000.audioClipWavUnsupported",
            &[("format", &audio_fmt), ("bits", &bits_per_sample)],
        ));
    }

    let frame_bytes = bytes_per_sample * (channels as usize);
    let total_frames = data.len() / frame_bytes;

    if total_frames == 0 {
        return Err(tr("tone3000.audioClipWavNoFrames").to_string());
    }

    let start_clamped = if start_sec.is_finite() { start_sec.max(0.0) } else { 0.0 };
    let end_clamped = if end_sec.is_finite() && end_sec > start_clamped {
        end_sec.min(start_clamped + 15.0)
    } else {
        start_clamped + 15.0
    };
    let start_frame = ((start_clamped * sample_rate as f64).round() as usize).min(total_frames);
    let end_frame = ((end_clamped * sample_rate as f64).round() as usize).min(total_frames);
    let slice_frames = end_frame.saturating_sub(start_frame);

    if (slice_frames as f64) < (sample_rate as f64) * 2.0 {
        return Err(tr("tone3000.audioClipMinDuration").to_string());
    }

    let mut mono_pcm = Vec::with_capacity(slice_frames * 2);
    let inv_ch = 1.0f32 / (channels as f32);

    for f in start_frame..end_frame {
        let base = f * frame_bytes;
        let mut acc = 0.0f32;

        for c in 0..(channels as usize) {
            let off = base + c * bytes_per_sample;

            let s = match (audio_fmt, bits_per_sample) {
                (1, 8) => (data[off] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([data[off], data[off + 1]]) as f32 / 32768.0,
                (1, 24) => {
                    let sign = if data[off + 2] & 0x80 != 0 { 0xFF } else { 0x00 };
                    let v = i32::from_le_bytes([data[off], data[off + 1], data[off + 2], sign]);
                    v as f32 / 8_388_608.0
                }
                (1, 32) => {
                    i32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]) as f32
                        / 2_147_483_648.0
                }
                (3, 32) => f32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]),
                _ => 0.0,
            };

            acc += if s.is_finite() { s } else { 0.0 };
        }

        let sample = (acc * inv_ch).clamp(-1.0, 1.0);
        let q = (sample * 32767.0).round() as i16;
        mono_pcm.extend_from_slice(&q.to_le_bytes());
    }

    let data_len = mono_pcm.len() as u32;
    let riff_len = 36u32.saturating_add(data_len);
    let byte_rate = sample_rate.saturating_mul(2);
    let mut out = Vec::with_capacity(44 + mono_pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&mono_pcm);
    Ok(out)
}
