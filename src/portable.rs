fn u16_at(b: &[u8], p: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        b.get(p..p + 2).ok_or("Truncated PE")?.try_into().unwrap(),
    ))
}

fn u32_at(b: &[u8], p: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        b.get(p..p + 4).ok_or("Truncated PE")?.try_into().unwrap(),
    ))
}

/// Reads normal and delay imports of an x64 executable without loading its code.
pub fn imports(b: &[u8]) -> Result<Vec<String>, String> {
    if b.get(..2) != Some(b"MZ") {
        return Err("Not a PE executable".into());
    }
    let pe = u32_at(b, 0x3c)? as usize;
    if b.get(pe..pe + 4) != Some(b"PE\0\0") || u16_at(b, pe + 4)? != 0x8664 {
        return Err("Expected x64 PE executable".into());
    }
    let count = u16_at(b, pe + 6)? as usize;
    let optional_size = u16_at(b, pe + 20)? as usize;
    let optional = pe + 24;
    if u16_at(b, optional)? != 0x20b || optional_size < 112 {
        return Err("Invalid PE32+ optional header".into());
    }
    let dirs = (u32_at(b, optional + 108)? as usize).min(16);
    if optional_size < 112 + dirs * 8 {
        return Err("Truncated directories".into());
    }
    let sections = optional + optional_size;
    b.get(sections..sections + count * 40)
        .ok_or("Truncated sections")?;
    let map = |rva: u32| -> Result<(usize, usize), String> {
        for i in 0..count {
            let s = sections + i * 40;
            let base = u32_at(b, s + 12)?;
            let size = u32_at(b, s + 16)?;
            if rva >= base && (rva - base) < size {
                let start = u32_at(b, s + 20)? as usize;
                let end = start.checked_add(size as usize).ok_or("Section overflow")?;
                if end > b.len() {
                    return Err("Truncated section data".into());
                }
                return Ok((start + (rva - base) as usize, end));
            }
        }
        Err("Unmapped import RVA".into())
    };
    let mut names = Vec::new();
    for (index, stride, name_offset) in [(1, 20, 12), (13, 32, 4)] {
        if dirs <= index {
            continue;
        }
        let d = optional + 112 + index * 8;
        let rva = u32_at(b, d)?;
        let size = u32_at(b, d + 4)? as usize;
        if rva == 0 && size == 0 {
            continue;
        }
        if rva == 0 || size < stride {
            return Err("Invalid import directory".into());
        }
        let (start, raw_end) = map(rva)?;
        let end = start
            .checked_add(size)
            .filter(|e| *e <= raw_end)
            .ok_or("Import directory outside section")?;
        let mut terminated = false;
        for d in (start..end).step_by(stride) {
            let descriptor = b
                .get(d..d + stride)
                .filter(|_| d + stride <= end)
                .ok_or("Partial import descriptor")?;
            if descriptor.iter().all(|x| *x == 0) {
                terminated = true;
                break;
            }
            if index == 13 && u32_at(b, d)? != 1 {
                return Err("Unsupported delay-import VA mode".into());
            }
            let (name, name_end) = map(u32_at(b, d + name_offset)?)?;
            let bytes = &b[name..name_end.min(name + 512)];
            let len = bytes
                .iter()
                .position(|x| *x == 0)
                .ok_or("Unterminated DLL name")?;
            let dll = std::str::from_utf8(&bytes[..len]).map_err(|_| "Invalid DLL name")?;
            if dll.is_empty() || !dll.is_ascii() || dll.contains(['/', '\\', ':']) {
                return Err("Unsafe DLL name".into());
            }
            names.push(dll.to_owned());
        }
        if !terminated {
            return Err("Unterminated import descriptors".into());
        }
    }
    names.sort_unstable_by_key(|s| s.to_ascii_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    Ok(names)
}

pub fn is_vc_runtime(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["vcruntime", "msvcp", "msvcr", "concrt", "api-ms-win-crt-"]
        .iter()
        .any(|p| n.starts_with(p))
        || n == "ucrtbased.dll"
}
