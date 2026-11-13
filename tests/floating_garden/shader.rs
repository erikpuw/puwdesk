use windows::{Win32::Graphics::Direct3D::Fxc::*, core::PCSTR};

#[test]
fn embedded_scene_and_particle_shaders_compile_with_system_fxc() {
    let source = puwdesk::themes::floating_garden::SHADER;
    for (entry, target) in [
        (b"vs_main\0".as_slice(), b"vs_5_0\0".as_slice()),
        (b"fs_main\0".as_slice(), b"ps_5_0\0".as_slice()),
        (b"vs_sprite\0".as_slice(), b"vs_5_0\0".as_slice()),
        (b"fs_sprite\0".as_slice(), b"ps_5_0\0".as_slice()),
        (b"vs_particle\0".as_slice(), b"vs_5_0\0".as_slice()),
        (b"fs_particle\0".as_slice(), b"ps_5_0\0".as_slice()),
    ] {
        let mut code = None;
        let mut errors = None;
        let result = unsafe {
            D3DCompile(
                source.as_ptr().cast(),
                source.len(),
                windows::core::s!("puwdesk"),
                None,
                None,
                PCSTR(entry.as_ptr()),
                PCSTR(target.as_ptr()),
                D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_OPTIMIZATION_LEVEL3,
                0,
                &mut code,
                Some(&mut errors),
            )
        };
        let detail = errors
            .map(|blob| unsafe {
                String::from_utf8_lossy(std::slice::from_raw_parts(
                    blob.GetBufferPointer().cast(),
                    blob.GetBufferSize(),
                ))
                .into_owned()
            })
            .unwrap_or_default();
        assert!(
            result.is_ok(),
            "{}: {detail}",
            String::from_utf8_lossy(entry)
        );
        assert!(code.is_some());
    }
}
