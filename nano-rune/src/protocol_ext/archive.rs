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
