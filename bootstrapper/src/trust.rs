use std::mem::size_of;
use std::path::Path;

use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::{
    CERT_PUBLIC_KEY_INFO, CRYPT_ENCODE_OBJECT_FLAGS, CryptEncodeObjectEx, X509_ASN_ENCODING,
    X509_PUBLIC_KEY_INFO,
};
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
    WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT, WTD_REVOKE_WHOLECHAIN,
    WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain,
    WTHelperProvDataFromStateData, WinVerifyTrust,
};
use windows::core::PCWSTR;

use crate::install::{ExecutableVerifier, InstallError};

pub struct AuthenticodeVerifier;

impl ExecutableVerifier for AuthenticodeVerifier {
    fn verify(&self, path: &Path, signer_spki_sha256: &[u8; 32]) -> Result<(), InstallError> {
        verify(path, Some(signer_spki_sha256)).map_err(|_| InstallError::Signature)
    }
}

pub fn verify_trusted(path: &Path) -> Result<(), String> {
    verify(path, None)
}

fn verify(path: &Path, expected: Option<&[u8; 32]>) -> Result<(), String> {
    let path = wide(path.as_os_str().to_string_lossy().as_ref());
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        hFile: HANDLE::default(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe {
        WinVerifyTrust(
            HWND::default(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        )
    };
    if status != 0 {
        close(&mut action, &mut data);
        return Err("Authenticode chain validation failed".to_string());
    }
    let result = (|| {
        let provider = unsafe { WTHelperProvDataFromStateData(data.hWVTStateData) };
        if provider.is_null() {
            return Err("Authenticode provider state is missing".to_string());
        }
        let signer = unsafe { WTHelperGetProvSignerFromChain(provider, 0, false, 0) };
        if signer.is_null() || unsafe { (*signer).csCertChain } == 0 {
            return Err("Authenticode signer chain is missing".to_string());
        }
        let certificate = unsafe { (*(*signer).pasCertChain).pCert };
        if certificate.is_null() || unsafe { (*certificate).pCertInfo }.is_null() {
            return Err("Authenticode signer certificate is missing".to_string());
        }
        let public_key = unsafe { &(*(*certificate).pCertInfo).SubjectPublicKeyInfo };
        let mut encoded_size = 0u32;
        unsafe {
            CryptEncodeObjectEx(
                X509_ASN_ENCODING,
                X509_PUBLIC_KEY_INFO,
                (public_key as *const CERT_PUBLIC_KEY_INFO).cast(),
                CRYPT_ENCODE_OBJECT_FLAGS(0),
                None,
                None,
                &mut encoded_size,
            )
            .map_err(|error| format!("signer SPKI sizing failed: {error}"))?;
        }
        if encoded_size == 0 || encoded_size > 16 * 1024 {
            return Err("signer SPKI size is invalid".to_string());
        }
        let mut encoded = vec![0u8; encoded_size as usize];
        unsafe {
            CryptEncodeObjectEx(
                X509_ASN_ENCODING,
                X509_PUBLIC_KEY_INFO,
                (public_key as *const CERT_PUBLIC_KEY_INFO).cast(),
                CRYPT_ENCODE_OBJECT_FLAGS(0),
                None,
                Some(encoded.as_mut_ptr().cast()),
                &mut encoded_size,
            )
            .map_err(|error| format!("signer SPKI encoding failed: {error}"))?;
        }
        encoded.truncate(encoded_size as usize);
        let actual: [u8; 32] = Sha256::digest(&encoded).into();
        if expected.is_some_and(|expected| &actual != expected) {
            return Err("Authenticode signer SPKI does not match the manifest".to_string());
        }
        Ok(())
    })();
    close(&mut action, &mut data);
    result
}

fn close(action: &mut windows::core::GUID, data: &mut WINTRUST_DATA) {
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        let _ = WinVerifyTrust(HWND::default(), action, (data as *mut WINTRUST_DATA).cast());
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
