//! Minimal ZIP writer/reader for backup files (`56-YYYYMMDD-HHMM.zip`).
//! Writer emits deflate entries; reader accepts stored + deflate so zips
//! produced by other tools can also be imported. No zip crate dependency.

use std::io::{Read, Write};

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    let _ = enc.write_all(data);
    enc.finish().unwrap_or_else(|_| data.to_vec())
}

fn inflate(data: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut dec = flate2::read::DeflateDecoder::new(data);
    let mut out = Vec::with_capacity(expected);
    dec.read_to_end(&mut out)
        .map_err(|e| format!("备份 zip 解压失败：{e}"))?;
    Ok(out)
}

/// Build a zip archive from (name, content) entries.
pub fn zip_create(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, content) in entries {
        let compressed = deflate(content);
        let use_deflate = compressed.len() < content.len();
        let (method, payload): (u16, &[u8]) = if use_deflate {
            (8, &compressed)
        } else {
            (0, content)
        };
        let crc = crc32(content);
        let offset = out.len() as u32;
        let name_b = name.as_bytes();
        // local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0x21u16.to_le_bytes()); // mod date 1980-01-01
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(content.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_b);
        out.extend_from_slice(payload);
        // central directory entry
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        central.extend_from_slice(&(content.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    out
}

fn u16le(b: &[u8], off: usize) -> usize {
    u16::from_le_bytes([b[off], b[off + 1]]) as usize
}
fn u32le(b: &[u8], off: usize) -> usize {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]]) as usize
}

/// Read all entries from a zip archive (stored + deflate).
pub fn zip_read(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if data.len() < 22 || &data[0..2] != b"PK" {
        return Err("不是有效的 zip 备份文件".to_string());
    }
    // find End Of Central Directory
    let mut eocd = None;
    let start = data.len().saturating_sub(22 + 65536);
    for i in (start..=data.len() - 22).rev() {
        if data[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
            eocd = Some(i);
            break;
        }
    }
    let eocd = eocd.ok_or("备份 zip 损坏：找不到目录")?;
    let count = u16le(data, eocd + 10);
    let mut pos = u32le(data, eocd + 16);
    let mut out = Vec::new();
    for _ in 0..count {
        if pos + 46 > data.len() || data[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02] {
            return Err("备份 zip 损坏：目录项异常".to_string());
        }
        let method = u16le(data, pos + 10);
        let comp_size = u32le(data, pos + 20);
        let raw_size = u32le(data, pos + 24);
        let name_len = u16le(data, pos + 28);
        let extra_len = u16le(data, pos + 30);
        let comment_len = u16le(data, pos + 32);
        let local_off = u32le(data, pos + 42);
        let name = String::from_utf8_lossy(&data[pos + 46..pos + 46 + name_len]).to_string();
        // local header
        if local_off + 30 > data.len() || data[local_off..local_off + 4] != [0x50, 0x4b, 0x03, 0x04] {
            return Err("备份 zip 损坏：文件头异常".to_string());
        }
        let lname = u16le(data, local_off + 26);
        let lextra = u16le(data, local_off + 28);
        let data_start = local_off + 30 + lname + lextra;
        let payload = data
            .get(data_start..data_start + comp_size)
            .ok_or("备份 zip 损坏：数据不完整")?;
        let content = match method {
            0 => payload.to_vec(),
            8 => inflate(payload, raw_size)?,
            _ => return Err(format!("备份 zip 使用了不支持的压缩方式（{method}）")),
        };
        if !name.ends_with('/') {
            out.push((name, content));
        }
        pos += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_roundtrip() {
        let big = "账本数据".repeat(2000);
        let entries = vec![
            ("backup.json".to_string(), big.as_bytes().to_vec()),
            ("说明.txt".to_string(), "hi".as_bytes().to_vec()),
        ];
        let zip = zip_create(&entries);
        assert!(zip.len() < big.len(), "deflate should compress");
        let back = zip_read(&zip).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].0, "backup.json");
        assert_eq!(back[0].1, big.as_bytes());
        assert_eq!(back[1].1, b"hi");
        assert!(zip_read(b"not a zip").is_err());
    }
}
