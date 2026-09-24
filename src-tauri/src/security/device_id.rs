use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{NTE_NOT_FOUND, NTE_NOT_SUPPORTED};
use windows::Win32::Security::Cryptography::{
    NCRYPT_HANDLE, NCRYPT_PCP_ECC_EKPUB_PROPERTY, NCRYPT_PCP_EKPUB_PROPERTY, NCRYPT_PROV_HANDLE,
    NCryptGetProperty,
};
use windows::core::PCWSTR;
use zeroize::Zeroize;

const __HARDWARE_ID_DOMAIN: &[u8] = b"A7MC-TPM-EK-ID-V1\0";
pub(super) const __EK_KIND_RSA: u8 = 1;
pub(super) const __EK_KIND_ECC: u8 = 2;
const __MAX_EK_PUBLIC_BYTES: usize = 4_096;

pub(super) fn load_hardware_id(provider: NCRYPT_PROV_HANDLE) -> Result<[u8; 32], String> {
    if let Some(public) = get_optional_bytes(provider.into(), NCRYPT_PCP_EKPUB_PROPERTY)? {
        return hash_ek_public(__EK_KIND_RSA, public);
    }
    let public = get_optional_bytes(provider.into(), NCRYPT_PCP_ECC_EKPUB_PROPERTY)?
        .ok_or_else(|| "TPM endorsement key is unavailable".to_string())?;
    hash_ek_public(__EK_KIND_ECC, public)
}

fn hash_ek_public(kind: u8, mut public: Vec<u8>) -> Result<[u8; 32], String> {
    let hardware_id = hardware_id_from_ek(kind, &public);
    public.zeroize();
    hardware_id
}

pub(super) fn hardware_id_from_ek(kind: u8, public: &[u8]) -> Result<[u8; 32], String> {
    if !matches!(kind, __EK_KIND_RSA | __EK_KIND_ECC)
        || public.is_empty()
        || public.len() > __MAX_EK_PUBLIC_BYTES
    {
        return Err("TPM endorsement public key is invalid".to_string());
    }
    let mut digest = Sha256::new();
    digest.update(__HARDWARE_ID_DOMAIN);
    digest.update([kind]);
    digest.update((public.len() as u32).to_be_bytes());
    digest.update(public);
    Ok(digest.finalize().into())
}

fn get_optional_bytes(handle: NCRYPT_HANDLE, property: PCWSTR) -> Result<Option<Vec<u8>>, String> {
    let mut size = 0u32;
    let size_result =
        unsafe { NCryptGetProperty(handle, property, None, &mut size, Default::default()) };
    if let Err(error) = size_result {
        if error.code() == NTE_NOT_FOUND || error.code() == NTE_NOT_SUPPORTED {
            return Ok(None);
        }
        return Err(format!("TPM property size read failed: {error}"));
    }
    if size == 0 || size as usize > __MAX_EK_PUBLIC_BYTES {
        return Err("TPM property size is invalid".to_string());
    }
    let mut output = vec![0u8; size as usize];
    let mut written = 0u32;
    let read_result = unsafe {
        NCryptGetProperty(
            handle,
            property,
            Some(&mut output),
            &mut written,
            Default::default(),
        )
    };
    if let Err(error) = read_result {
        output.zeroize();
        return Err(format!("TPM property read failed: {error}"));
    }
    if written != size {
        output.zeroize();
        return Err("TPM property read was truncated".to_string());
    }
    Ok(Some(output))
}
