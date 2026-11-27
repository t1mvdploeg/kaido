//! Encrypts the API key for settings.json. Windows: DPAPI (tied to this Windows user); elsewhere: see below.
#[cfg(not(target_os = "macos"))]
use base64::{engine::general_purpose::STANDARD, Engine};

/// Plain key -> base64 ciphertext.
#[cfg(not(target_os = "macos"))]
pub fn encrypt(plain: &str) -> Option<String> { imp::protect(plain.as_bytes()).map(|b| STANDARD.encode(b)) }

/// Base64 ciphertext -> plain key; None when it is garbage or from another user/machine.
#[cfg(not(target_os = "macos"))]
pub fn decrypt(enc: &str) -> Option<String> {
    let bytes = imp::unprotect(&STANDARD.decode(enc.trim()).ok()?)?;
    String::from_utf8(bytes).ok()
}

#[cfg(windows)]
mod imp {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB};

    fn run(data: &[u8], protect: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: input points at `data` for the call; the output buffer is copied and then freed with LocalFree.
        unsafe {
            if protect {
                CryptProtectData(&input, PCWSTR::null(), None, None, None, 0, &mut out).ok()?;
            } else {
                CryptUnprotectData(&input, None, None, None, None, 0, &mut out).ok()?;
            }
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            Some(v)
        }
    }
    pub fn protect(d: &[u8]) -> Option<Vec<u8>> { run(d, true) }
    pub fn unprotect(d: &[u8]) -> Option<Vec<u8>> { run(d, false) }
}

/// macOS: the key lives in the Keychain; settings.json only gets a fixed marker.
#[cfg(target_os = "macos")]
mod mac {
    use security_framework::passwords::{get_generic_password, set_generic_password};
    pub const SERVICE: &str = "com.timvdploeg.kaido";
    const MARKER: &str = "keychain:v1";

    pub fn store(account: &str, plain: &str) -> Option<String> {
        set_generic_password(SERVICE, account, plain.as_bytes()).ok()?;
        Some(MARKER.to_string())
    }
    pub fn load(account: &str, enc: &str) -> Option<String> {
        if enc.trim() != MARKER { return None; }
        String::from_utf8(get_generic_password(SERVICE, account).ok()?).ok()
    }
}

/// Removes the key from the Keychain (not in tests: they must never touch Tim's real key).
#[cfg(all(target_os = "macos", not(test)))]
pub fn forget() { let _ = security_framework::passwords::delete_generic_password(mac::SERVICE, "api_key"); }

#[cfg(target_os = "macos")]
pub fn encrypt(plain: &str) -> Option<String> { mac::store("api_key", plain) }

#[cfg(target_os = "macos")]
pub fn decrypt(enc: &str) -> Option<String> { mac::load("api_key", enc) }

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    // shortcut: plain text off Windows; use the macOS Keychain when the Mac version is built
    pub fn protect(d: &[u8]) -> Option<Vec<u8>> { Some(d.to_vec()) }
    pub fn unprotect(d: &[u8]) -> Option<Vec<u8>> { Some(d.to_vec()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn round_trip() {
        let enc = encrypt("sk-ant-secret").unwrap();
        #[cfg(windows)]
        assert!(!enc.contains("sk-ant"));
        assert_eq!(decrypt(&enc).as_deref(), Some("sk-ant-secret"));
    }

    #[cfg(windows)]
    #[test]
    fn garbage_gives_none() {
        assert_eq!(decrypt("!!not base64!!"), None);
        assert_eq!(decrypt(&STANDARD.encode(b"not a dpapi blob")), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_garbage_gives_none() {
        assert_eq!(decrypt("onzin"), None);
    }

    // Keychain may show a dialog for an unsigned binary; run by hand:
    // cargo test --manifest-path src-tauri/Cargo.toml secret -- --ignored
    // then: security delete-generic-password -s com.timvdploeg.kaido -a kaido_test
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn mac_round_trip() {
        let enc = mac::store("kaido_test", "sk-kaido-test-0000").unwrap();
        assert!(!enc.contains("sk-kaido"));
        assert_eq!(mac::load("kaido_test", &enc).as_deref(), Some("sk-kaido-test-0000"));
    }
}
