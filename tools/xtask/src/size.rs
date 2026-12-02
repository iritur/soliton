// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Pure-Rust ELF64 footprint checker enforcing R-EFF-5 (`minimal` kernel ≤ 2 MiB).

use std::fs;
use std::path::Path;

const PT_LOAD: u32 = 1;

fn u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn u64_le(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElfFootprint {
    pub file_bytes: u64,
    pub mem_bytes: u64,
    pub load_segments: usize,
}

pub fn inspect_elf64(bytes: &[u8]) -> Result<ElfFootprint, String> {
    if bytes.len() < 64 || &bytes[0..4] != b"\x7fELF" {
        return Err("not an ELF binary".into());
    }
    if bytes[4] != 2 || bytes[5] != 1 {
        return Err("only 64-bit little-endian ELF is supported".into());
    }
    let e_phoff = u64_le(bytes, 32) as usize;
    let e_phentsize = u16_le(bytes, 54) as usize;
    let e_phnum = u16_le(bytes, 56) as usize;
    if e_phentsize < 56 {
        return Err(format!("invalid ELF64 program header size: {e_phentsize}"));
    }

    let mut file_bytes = 0u64;
    let mut mem_bytes = 0u64;
    let mut load_segments = 0usize;
    for idx in 0..e_phnum {
        let base = e_phoff
            .checked_add(idx * e_phentsize)
            .ok_or_else(|| "phdr offset overflow".to_string())?;
        let end = base
            .checked_add(56)
            .ok_or_else(|| "phdr end overflow".to_string())?;
        if end > bytes.len() {
            return Err("truncated ELF64 program header table".into());
        }
        let p_type = u32_le(bytes, base);
        if p_type == PT_LOAD {
            load_segments += 1;
            file_bytes = file_bytes.saturating_add(u64_le(bytes, base + 32));
            mem_bytes = mem_bytes.saturating_add(u64_le(bytes, base + 40));
        }
    }
    Ok(ElfFootprint {
        file_bytes,
        mem_bytes,
        load_segments,
    })
}

pub fn report_file(path: &Path, max_bytes: Option<u64>) -> Result<ElfFootprint, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let fp = inspect_elf64(&bytes)?;
    match max_bytes {
        Some(limit) => {
            let pct = (fp.mem_bytes as f64 / limit as f64) * 100.0;
            println!(
                "size {}: PT_LOAD={} file={} B mem={} B / {} B ({pct:.1}%)",
                path.display(),
                fp.load_segments,
                fp.file_bytes,
                fp.mem_bytes,
                limit
            );
            if fp.mem_bytes > limit {
                return Err(format!(
                    "footprint budget exceeded: {} B > {} B (R-EFF-5)",
                    fp.mem_bytes, limit
                ));
            }
        }
        None => println!(
            "size {}: PT_LOAD={} file={} B mem={} B",
            path.display(),
            fp.load_segments,
            fp.file_bytes,
            fp.mem_bytes
        ),
    }
    Ok(fp)
}

pub fn check_file(path: &Path, max_bytes: u64) -> Result<(), String> {
    report_file(path, Some(max_bytes)).map(|_| ())
}

pub fn run_selftest() -> Result<(), String> {
    let mut buf = vec![0u8; 64 + 56];
    buf[0..4].copy_from_slice(b"\x7fELF");
    buf[4] = 2;
    buf[5] = 1;
    buf[32..40].copy_from_slice(&64u64.to_le_bytes());
    buf[54..56].copy_from_slice(&56u16.to_le_bytes());
    buf[56..58].copy_from_slice(&1u16.to_le_bytes());
    buf[64..68].copy_from_slice(&PT_LOAD.to_le_bytes());
    buf[64 + 32..64 + 40].copy_from_slice(&4096u64.to_le_bytes());
    buf[64 + 40..64 + 48].copy_from_slice(&8192u64.to_le_bytes());
    let fp = inspect_elf64(&buf)?;
    if fp.load_segments != 1 || fp.file_bytes != 4096 || fp.mem_bytes != 8192 {
        return Err(format!("unexpected synthetic ELF64 footprint: {fp:?}"));
    }
    if inspect_elf64(b"not an elf").is_ok() {
        return Err("invalid ELF fixture unexpectedly succeeded".into());
    }
    println!("size: synthetic ELF64 + invalid-header fixture OK");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_elf64_load_segment() {
        let mut buf = vec![0u8; 64 + 56];
        buf[0..4].copy_from_slice(b"\x7fELF");
        buf[4] = 2; // 64-bit
        buf[5] = 1; // little-endian
        buf[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
        buf[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
        buf[56..58].copy_from_slice(&1u16.to_le_bytes()); // e_phnum
        // PT_LOAD phdr at offset 64
        buf[64..68].copy_from_slice(&PT_LOAD.to_le_bytes());
        buf[64 + 32..64 + 40].copy_from_slice(&4096u64.to_le_bytes()); // p_filesz
        buf[64 + 40..64 + 48].copy_from_slice(&8192u64.to_le_bytes()); // p_memsz

        let fp = inspect_elf64(&buf).unwrap();
        assert_eq!(fp.load_segments, 1);
        assert_eq!(fp.file_bytes, 4096);
        assert_eq!(fp.mem_bytes, 8192);
    }
}
