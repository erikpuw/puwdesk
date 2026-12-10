use puwdesk::theme_pack::{Format, MAGIC, Pack, Shader, Texture, VERSION};

fn sample() -> Pack {
    Pack {
        theme: "test".into(),
        textures: vec![
            Texture {
                name: "plain".into(),
                format: Format::Rgba8Srgb,
                width: 3,
                height: 2,
                mips: vec![vec![7; 3 * 2 * 4], vec![9; 4]],
            },
            Texture {
                name: "packed".into(),
                format: Format::Bc7Srgb,
                width: 8,
                height: 4,
                mips: vec![vec![1; 2 * 16], vec![2; 16], vec![3; 16], vec![4; 16]],
            },
        ],
        shaders: vec![Shader {
            name: "fs_main".into(),
            bytecode: vec![0xde, 0xad],
        }],
    }
}

#[test]
fn round_trips_textures_and_shaders() {
    let pack = sample();
    let decoded = Pack::decode(&pack.encode().unwrap()).unwrap();
    assert_eq!(decoded, pack);
    assert_eq!(decoded.texture("packed").unwrap().mips.len(), 4);
    assert_eq!(decoded.shader("fs_main"), Some(&[0xde, 0xad][..]));
    assert!(decoded.shader("missing").is_none());
}

#[test]
fn rejects_foreign_old_truncated_and_damaged_files() {
    let bytes = sample().encode().unwrap();
    assert!(Pack::decode(b"").is_err());
    assert!(Pack::decode(b"MZ\0\0\0\0\0\0\0\0\0\0").is_err());
    let mut newer = bytes.clone();
    newer[8..12].copy_from_slice(&(VERSION + 1).to_le_bytes());
    assert!(Pack::decode(&newer).unwrap_err().contains("version"));
    assert!(Pack::decode(&bytes[..bytes.len() - 9]).is_err());
    let mut damaged = bytes.clone();
    let middle = 12 + (bytes.len() - 12) / 2;
    damaged[middle] ^= 0x55;
    assert!(Pack::decode(&damaged).is_err());
    assert_eq!(&bytes[..8], MAGIC);
}

#[test]
fn refuses_to_write_mip_levels_of_the_wrong_size_or_unaligned_bc7() {
    let mut pack = sample();
    pack.textures[0].mips[1].pop();
    assert!(pack.encode().is_err());
    let mut pack = sample();
    pack.textures[1].width = 6;
    assert!(pack.encode().is_err());
}
