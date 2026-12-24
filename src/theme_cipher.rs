//! Keeps the art in theme packs from being read by anyone who opens the file: AES-256-GCM from
//! Windows itself, with the key that `build.rs` takes from `private/theme.key`.
//!
//! The key travels inside the app, so this stops copying, not somebody who takes the app apart.

use std::ptr::null_mut;
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_AES_GCM_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO,
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION, BCRYPT_KEY_HANDLE,
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDecrypt, BCryptDestroyKey, BCryptEncrypt,
    BCryptGenRandom, BCryptGenerateSymmetricKey,
};

pub const NONCE: usize = 12;
pub const TAG: usize = 16;

const KEY: &[u8; 32] = include_bytes!(concat!(env!("OUT_DIR"), "/theme.key"));
/// False in builds from the public source, which have no key of their own.
pub fn has_private_key() -> bool {
    *KEY != [0; 32]
}

struct Key(BCRYPT_KEY_HANDLE);
impl Key {
    fn new() -> Result<Self, String> {
        let mut handle = null_mut();
        // SAFETY: the pointers are valid for the call and KEY is 32 bytes long.
        check(unsafe {
            BCryptGenerateSymmetricKey(
                BCRYPT_AES_GCM_ALG_HANDLE,
                &mut handle,
                null_mut(),
                0,
                KEY.as_ptr(),
                KEY.len() as u32,
                0,
            )
        })?;
        Ok(Self(handle))
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the handle came from BCryptGenerateSymmetricKey and is destroyed once.
        unsafe { BCryptDestroyKey(self.0) };
    }
}

pub fn nonce() -> Result<[u8; NONCE], String> {
    let mut nonce = [0; NONCE];
    // SAFETY: the buffer is valid for NONCE bytes.
    check(unsafe {
        BCryptGenRandom(
            null_mut(),
            nonce.as_mut_ptr(),
            NONCE as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    })?;
    Ok(nonce)
}
/// Encrypts `data` in place. `header` stays readable but cannot be changed unnoticed.
pub fn seal(data: &mut [u8], nonce: &[u8; NONCE], header: &[u8]) -> Result<[u8; TAG], String> {
    let mut tag = [0; TAG];
    run(data, nonce, header, &mut tag, true)?;
    Ok(tag)
}
/// Decrypts `data` in place; fails when anything about it was changed.
pub fn open(
    data: &mut [u8],
    nonce: &[u8; NONCE],
    header: &[u8],
    tag: &[u8; TAG],
) -> Result<(), String> {
    run(data, nonce, header, &mut { *tag }, false)
}

fn run(
    data: &mut [u8],
    nonce: &[u8; NONCE],
    header: &[u8],
    tag: &mut [u8; TAG],
    sealing: bool,
) -> Result<(), String> {
    let size = u32::try_from(data.len()).map_err(|_| "Theme file is too large")?;
    let key = Key::new()?;
    // SAFETY: an all-zero value is valid for this plain structure.
    let mut info: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO = unsafe { std::mem::zeroed() };
    info.cbSize = size_of_val(&info) as u32;
    info.dwInfoVersion = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION;
    info.pbNonce = nonce.as_ptr().cast_mut();
    info.cbNonce = NONCE as u32;
    info.pbAuthData = header.as_ptr().cast_mut();
    info.cbAuthData = header.len() as u32;
    info.pbTag = tag.as_mut_ptr();
    info.cbTag = TAG as u32;
    let step = if sealing {
        BCryptEncrypt
    } else {
        BCryptDecrypt
    };
    let mut written = 0;
    // SAFETY: every pointer in `info` outlives the call, which only reads nonce and header; input
    // and output may be the same buffer, and it is `size` bytes long.
    check(unsafe {
        step(
            key.0,
            data.as_ptr(),
            size,
            (&raw const info).cast(),
            null_mut(),
            0,
            data.as_mut_ptr(),
            size,
            &mut written,
            0,
        )
    })
}
fn check(status: i32) -> Result<(), String> {
    if status >= 0 {
        Ok(())
    } else {
        Err(format!("0x{status:08X}"))
    }
}
