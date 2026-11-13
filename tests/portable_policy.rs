use puwdesk::portable::{imports, is_vc_runtime};

#[test]
fn binary_links_static_crt() {
    const {
        assert!(
            cfg!(target_feature = "crt-static"),
            "release policy requires static CRT"
        );
    }
}

#[test]
fn rejects_truncated_or_non_pe_input() {
    for bytes in [&b""[..], &b"MZ"[..], &vec![0; 256][..]] {
        assert!(imports(bytes).is_err());
    }
}

#[test]
fn detects_release_debug_and_api_set_crt_names() {
    for name in [
        "VCRUNTIME140.dll",
        "vcruntime140_1.dll",
        "MSVCP140_ATOMIC_WAIT.dll",
        "CONCRT140.dll",
        "ucrtbased.dll",
        "api-ms-win-crt-runtime-l1-1-0.dll",
        "MSVCR120.dll",
    ] {
        assert!(is_vc_runtime(name), "must reject {name}");
    }
    for name in [
        "KERNEL32.dll",
        "USER32.dll",
        "d3d12.dll",
        "dxgi.dll",
        "d3dcompiler_47.dll",
    ] {
        assert!(!is_vc_runtime(name), "system graphics DLL allowed: {name}");
    }
}

fn pe_with_import(delay: bool, name: &str) -> Vec<u8> {
    let mut b = vec![0u8; 1536];
    b[0..2].copy_from_slice(b"MZ");
    b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    b[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
    b[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    b[0x94..0x96].copy_from_slice(&240u16.to_le_bytes());
    b[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    b[0x104..0x108].copy_from_slice(&16u32.to_le_bytes());
    let dir = 0x108 + if delay { 13 * 8 } else { 8 };
    b[dir..dir + 4].copy_from_slice(&0x1000u32.to_le_bytes());
    b[dir + 4..dir + 8].copy_from_slice(&(if delay { 64u32 } else { 40u32 }).to_le_bytes());
    // One section: RVA 0x1000 maps to file offset 0x200.
    b[0x190..0x194].copy_from_slice(&1024u32.to_le_bytes());
    b[0x194..0x198].copy_from_slice(&0x1000u32.to_le_bytes());
    b[0x198..0x19c].copy_from_slice(&1024u32.to_le_bytes());
    b[0x19c..0x1a0].copy_from_slice(&0x200u32.to_le_bytes());
    if delay {
        b[0x200..0x204].copy_from_slice(&1u32.to_le_bytes());
        b[0x204..0x208].copy_from_slice(&0x1100u32.to_le_bytes());
    } else {
        b[0x20c..0x210].copy_from_slice(&0x1100u32.to_le_bytes());
    }
    b[0x300..0x300 + name.len()].copy_from_slice(name.as_bytes());
    b
}

#[test]
fn reads_normal_and_delayed_dll_imports() {
    assert_eq!(
        imports(&pe_with_import(false, "KERNEL32.dll")).unwrap(),
        ["KERNEL32.dll"]
    );
    assert_eq!(
        imports(&pe_with_import(true, "VCRUNTIME140.dll")).unwrap(),
        ["VCRUNTIME140.dll"]
    );
}

#[test]
fn rejects_unmapped_dll_name_and_unterminated_descriptors() {
    let mut bad = pe_with_import(false, "KERNEL32.dll");
    bad[0x20c..0x210].copy_from_slice(&0x9000u32.to_le_bytes());
    assert!(imports(&bad).is_err());
    let mut bad = pe_with_import(false, "KERNEL32.dll");
    bad[0x114..0x118].copy_from_slice(&20u32.to_le_bytes());
    assert!(imports(&bad).is_err());
}
