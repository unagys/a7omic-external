use p256::PublicKey;
use p256::ecdsa::Signature;
use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{NTE_BAD_KEYSET, NTE_NOT_FOUND, NTE_NOT_SUPPORTED};
use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDH_PUBLIC_P256_MAGIC, BCRYPT_ECDSA_PUBLIC_P256_MAGIC,
    BCRYPT_KDF_RAW_SECRET, CERT_KEY_SPEC, MS_PLATFORM_CRYPTO_PROVIDER, NCRYPT_ECDH_P256_ALGORITHM,
    NCRYPT_ECDSA_P256_ALGORITHM, NCRYPT_EXPORT_POLICY_PROPERTY, NCRYPT_FLAGS, NCRYPT_HANDLE,
    NCRYPT_IMPL_HARDWARE_FLAG, NCRYPT_IMPL_TYPE_PROPERTY, NCRYPT_KEY_HANDLE,
    NCRYPT_PCP_ECC_EKPUB_PROPERTY, NCRYPT_PCP_EKPUB_PROPERTY, NCRYPT_PERSIST_FLAG,
    NCRYPT_PKCS8_PRIVATE_KEY_BLOB, NCRYPT_PROV_HANDLE, NCRYPT_SECRET_HANDLE, NCRYPT_SILENT_FLAG,
    NCryptCreatePersistedKey, NCryptDeriveKey, NCryptExportKey, NCryptFinalizeKey,
    NCryptFreeObject, NCryptGetProperty, NCryptImportKey, NCryptOpenKey, NCryptOpenStorageProvider,
    NCryptSecretAgreement, NCryptSetProperty, NCryptSignHash,
};
use windows::core::{HSTRING, PCWSTR};
use zeroize::Zeroize;

const __sign_key_name: &str = "A7MC.Device.Sign.P256.v1";
const __wrap_key_name: &str = "A7MC.Device.Wrap.P256.v1";
const __hardware_id_domain: &[u8] = b"A7MC-TPM-EK-ID-V1\0";
const __ek_kind_rsa: u8 = 1;
const __ek_kind_ecc: u8 = 2;
const __max_ek_public_bytes: usize = 4_096;
const __p256_bytes: usize = 32;
const __ecc_blob_bytes: usize = 8 + (__p256_bytes * 2);
const __p256_spki_prefix: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

pub trait DeviceIdentity {
    fn sign_spki(&self) -> &[u8];
    fn wrap_spki(&self) -> &[u8];
    fn hardware_id(&self) -> &[u8; 32];
    fn sign_hash(&self, hash: &[u8; 32]) -> Result<[u8; 64], String>;
    fn derive_shared_x(&self, server_sec1: &[u8]) -> Result<[u8; 32], String>;
}

struct ProviderHandle(NCRYPT_PROV_HANDLE);

impl Drop for ProviderHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = NCryptFreeObject(self.0.into());
        }
    }
}

struct KeyHandle(NCRYPT_KEY_HANDLE);

impl Drop for KeyHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = NCryptFreeObject(self.0.into());
        }
    }
}

struct SecretHandle(NCRYPT_SECRET_HANDLE);

impl Drop for SecretHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = NCryptFreeObject(NCRYPT_HANDLE(self.0.0));
        }
    }
}

pub struct TpmDeviceIdentity {
    sign: KeyHandle,
    wrap: KeyHandle,
    sign_spki: Vec<u8>,
    wrap_spki: Vec<u8>,
    hardware_id: [u8; 32],
    provider: ProviderHandle,
}

impl TpmDeviceIdentity {
    pub fn load_or_create() -> Result<Self, String> {
        let provider = open_platform_provider()?;
        require_hardware_provider(provider.0)?;
        let hardware_id = load_hardware_id(provider.0)?;
        let sign = open_or_create_key(
            provider.0,
            __sign_key_name,
            NCRYPT_ECDSA_P256_ALGORITHM,
            BCRYPT_ECDSA_PUBLIC_P256_MAGIC,
        )?;
        let wrap = open_or_create_key(
            provider.0,
            __wrap_key_name,
            NCRYPT_ECDH_P256_ALGORITHM,
            BCRYPT_ECDH_PUBLIC_P256_MAGIC,
        )?;
        let sign_spki = export_spki(sign.0, BCRYPT_ECDSA_PUBLIC_P256_MAGIC)?;
        let wrap_spki = export_spki(wrap.0, BCRYPT_ECDH_PUBLIC_P256_MAGIC)?;
        Ok(Self {
            sign,
            wrap,
            sign_spki,
            wrap_spki,
            hardware_id,
            provider,
        })
    }
}

impl DeviceIdentity for TpmDeviceIdentity {
    fn sign_spki(&self) -> &[u8] {
        &self.sign_spki
    }

    fn wrap_spki(&self) -> &[u8] {
        &self.wrap_spki
    }

    fn hardware_id(&self) -> &[u8; 32] {
        &self.hardware_id
    }

    fn sign_hash(&self, hash: &[u8; 32]) -> Result<[u8; 64], String> {
        let mut output = [0u8; 64];
        let mut written = 0u32;
        unsafe {
            NCryptSignHash(
                self.sign.0,
                None,
                hash,
                Some(&mut output),
                &mut written,
                NCRYPT_SILENT_FLAG,
            )
            .map_err(|error| format!("device signature failed: {error}"))?;
        }
        if written as usize != output.len() {
            output.zeroize();
            return Err("device signature length is invalid".to_string());
        }
        normalize_signature(output)
    }

    fn derive_shared_x(&self, server_sec1: &[u8]) -> Result<[u8; 32], String> {
        let public_blob = sec1_to_blob(server_sec1, BCRYPT_ECDH_PUBLIC_P256_MAGIC)?;
        let mut public = NCRYPT_KEY_HANDLE::default();
        unsafe {
            NCryptImportKey(
                self.provider.0,
                None,
                BCRYPT_ECCPUBLIC_BLOB,
                None,
                &mut public,
                &public_blob,
                NCRYPT_FLAGS(0),
            )
            .map_err(|error| format!("server wrap key import failed: {error}"))?;
        }
        let public = KeyHandle(public);
        let mut secret = NCRYPT_SECRET_HANDLE::default();
        unsafe {
            NCryptSecretAgreement(self.wrap.0, public.0, &mut secret, NCRYPT_SILENT_FLAG)
                .map_err(|error| format!("device key agreement failed: {error}"))?;
        }
        let secret = SecretHandle(secret);
        let mut raw_little_endian = [0u8; 32];
        let mut written = 0u32;
        unsafe {
            NCryptDeriveKey(
                secret.0,
                BCRYPT_KDF_RAW_SECRET,
                None,
                Some(&mut raw_little_endian),
                &mut written,
                0,
            )
            .map_err(|error| format!("device shared secret export failed: {error}"))?;
        }
        if written as usize != raw_little_endian.len() {
            raw_little_endian.zeroize();
            return Err("device shared secret length is invalid".to_string());
        }
        raw_little_endian.reverse();
        Ok(raw_little_endian)
    }
}

pub type DeviceKeys = TpmDeviceIdentity;

fn open_platform_provider() -> Result<ProviderHandle, String> {
    let mut provider = NCRYPT_PROV_HANDLE::default();
    unsafe {
        NCryptOpenStorageProvider(&mut provider, MS_PLATFORM_CRYPTO_PROVIDER, 0)
            .map_err(|error| format!("TPM provider is unavailable: {error}"))?;
    }
    Ok(ProviderHandle(provider))
}

fn require_hardware_provider(provider: NCRYPT_PROV_HANDLE) -> Result<(), String> {
    let flags = get_u32(provider.into(), NCRYPT_IMPL_TYPE_PROPERTY)?;
    if flags & NCRYPT_IMPL_HARDWARE_FLAG == 0 {
        return Err("TPM provider did not report hardware backing".to_string());
    }
    Ok(())
}

fn open_or_create_key(
    provider: NCRYPT_PROV_HANDLE,
    name: &str,
    algorithm: PCWSTR,
    expected_magic: u32,
) -> Result<KeyHandle, String> {
    let name = HSTRING::from(name);
    let mut key = NCRYPT_KEY_HANDLE::default();
    let opened = unsafe {
        NCryptOpenKey(
            provider,
            &mut key,
            &name,
            CERT_KEY_SPEC(0),
            NCRYPT_SILENT_FLAG,
        )
    };
    let created = match opened {
        Ok(()) => false,
        Err(error) if error.code() == NTE_BAD_KEYSET => unsafe {
            NCryptCreatePersistedKey(
                provider,
                &mut key,
                algorithm,
                &name,
                CERT_KEY_SPEC(0),
                NCRYPT_SILENT_FLAG,
            )
            .map_err(|error| format!("TPM key creation failed: {error}"))?;
            true
        },
        Err(error) => return Err(format!("TPM key open failed: {error}")),
    };
    let key = KeyHandle(key);
    if created {
        set_u32(
            key.0.into(),
            NCRYPT_EXPORT_POLICY_PROPERTY,
            0,
            "export policy",
        )?;
        unsafe {
            NCryptFinalizeKey(key.0, NCRYPT_SILENT_FLAG)
                .map_err(|error| format!("TPM key finalization failed: {error}"))?;
        }
    }
    if get_u32(key.0.into(), NCRYPT_EXPORT_POLICY_PROPERTY)? != 0 {
        return Err("TPM private key is exportable".to_string());
    }
    require_private_export_blocked(key.0)?;
    validate_blob(&export_public_blob(key.0)?, expected_magic)?;
    Ok(key)
}

fn require_private_export_blocked(key: NCRYPT_KEY_HANDLE) -> Result<(), String> {
    let mut size = 0u32;
    let result = unsafe {
        NCryptExportKey(
            key,
            None,
            NCRYPT_PKCS8_PRIVATE_KEY_BLOB,
            None,
            None,
            &mut size,
            NCRYPT_FLAGS(0),
        )
    };
    if result.is_ok() {
        return Err("TPM private key export unexpectedly succeeded".to_string());
    }
    Ok(())
}

fn load_hardware_id(provider: NCRYPT_PROV_HANDLE) -> Result<[u8; 32], String> {
    if let Some(public) = get_optional_bytes(provider.into(), NCRYPT_PCP_EKPUB_PROPERTY)? {
        return hash_ek_public(__ek_kind_rsa, public);
    }
    let public = get_optional_bytes(provider.into(), NCRYPT_PCP_ECC_EKPUB_PROPERTY)?
        .ok_or_else(|| "TPM endorsement key is unavailable".to_string())?;
    hash_ek_public(__ek_kind_ecc, public)
}

fn hash_ek_public(kind: u8, mut public: Vec<u8>) -> Result<[u8; 32], String> {
    let hardware_id = hardware_id_from_ek(kind, &public);
    public.zeroize();
    hardware_id
}

fn hardware_id_from_ek(kind: u8, public: &[u8]) -> Result<[u8; 32], String> {
    if !matches!(kind, __ek_kind_rsa | __ek_kind_ecc)
        || public.is_empty()
        || public.len() > __max_ek_public_bytes
    {
        return Err("TPM endorsement public key is invalid".to_string());
    }
    let mut digest = Sha256::new();
    digest.update(__hardware_id_domain);
    digest.update([kind]);
    digest.update((public.len() as u32).to_be_bytes());
    digest.update(public);
    Ok(digest.finalize().into())
}

fn get_optional_bytes(handle: NCRYPT_HANDLE, property: PCWSTR) -> Result<Option<Vec<u8>>, String> {
    let mut size = 0u32;
    let result =
        unsafe { NCryptGetProperty(handle, property, None, &mut size, Default::default()) };
    if let Err(error) = result {
        if error.code() == NTE_NOT_FOUND || error.code() == NTE_NOT_SUPPORTED {
            return Ok(None);
        }
        return Err(format!("TPM property size read failed: {error}"));
    }
    if size == 0 || size as usize > __max_ek_public_bytes {
        return Err("TPM property size is invalid".to_string());
    }
    let mut output = vec![0u8; size as usize];
    let mut written = 0u32;
    unsafe {
        NCryptGetProperty(
            handle,
            property,
            Some(&mut output),
            &mut written,
            Default::default(),
        )
        .map_err(|error| format!("TPM property read failed: {error}"))?;
    }
    if written != size {
        output.zeroize();
        return Err("TPM property read was truncated".to_string());
    }
    Ok(Some(output))
}

fn get_u32(handle: NCRYPT_HANDLE, property: PCWSTR) -> Result<u32, String> {
    let mut output = [0u8; 4];
    let mut written = 0u32;
    unsafe {
        NCryptGetProperty(
            handle,
            property,
            Some(&mut output),
            &mut written,
            Default::default(),
        )
        .map_err(|error| format!("TPM property read failed: {error}"))?;
    }
    if written != 4 {
        return Err("TPM property length is invalid".to_string());
    }
    Ok(u32::from_ne_bytes(output))
}

fn set_u32(handle: NCRYPT_HANDLE, property: PCWSTR, value: u32, field: &str) -> Result<(), String> {
    unsafe {
        NCryptSetProperty(handle, property, &value.to_ne_bytes(), NCRYPT_PERSIST_FLAG)
            .map_err(|error| format!("TPM {field} write failed: {error}"))?;
    }
    Ok(())
}

fn export_public_blob(key: NCRYPT_KEY_HANDLE) -> Result<Vec<u8>, String> {
    let mut size = 0u32;
    unsafe {
        NCryptExportKey(
            key,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            None,
            None,
            &mut size,
            NCRYPT_FLAGS(0),
        )
        .map_err(|error| format!("TPM public key size failed: {error}"))?;
    }
    if size as usize != __ecc_blob_bytes {
        return Err("TPM public key size is invalid".to_string());
    }
    let mut output = vec![0u8; size as usize];
    let mut written = 0u32;
    unsafe {
        NCryptExportKey(
            key,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            None,
            Some(&mut output),
            &mut written,
            NCRYPT_FLAGS(0),
        )
        .map_err(|error| format!("TPM public key export failed: {error}"))?;
    }
    if written != size {
        return Err("TPM public key export was truncated".to_string());
    }
    Ok(output)
}

fn export_spki(key: NCRYPT_KEY_HANDLE, expected_magic: u32) -> Result<Vec<u8>, String> {
    blob_to_spki(&export_public_blob(key)?, expected_magic)
}

fn validate_blob(blob: &[u8], expected_magic: u32) -> Result<(), String> {
    if blob.len() != __ecc_blob_bytes {
        return Err("P-256 public blob length is invalid".to_string());
    }
    let magic = u32::from_le_bytes(blob[0..4].try_into().unwrap());
    let width = u32::from_le_bytes(blob[4..8].try_into().unwrap());
    if magic != expected_magic || width != __p256_bytes as u32 {
        return Err("P-256 public blob header is invalid".to_string());
    }
    let mut sec1 = [0u8; 65];
    sec1[0] = 4;
    sec1[1..].copy_from_slice(&blob[8..]);
    PublicKey::from_sec1_bytes(&sec1).map_err(|_| "P-256 public point is invalid".to_string())?;
    Ok(())
}

fn blob_to_spki(blob: &[u8], expected_magic: u32) -> Result<Vec<u8>, String> {
    validate_blob(blob, expected_magic)?;
    let mut output = Vec::with_capacity(__p256_spki_prefix.len() + 65);
    output.extend_from_slice(&__p256_spki_prefix);
    output.push(4);
    output.extend_from_slice(&blob[8..]);
    Ok(output)
}

fn sec1_to_blob(sec1: &[u8], magic: u32) -> Result<Vec<u8>, String> {
    if sec1.len() != 65 || sec1[0] != 4 {
        return Err("server P-256 key must be uncompressed SEC1".to_string());
    }
    PublicKey::from_sec1_bytes(sec1)
        .map_err(|_| "server P-256 public point is invalid".to_string())?;
    let mut output = Vec::with_capacity(__ecc_blob_bytes);
    output.extend_from_slice(&magic.to_le_bytes());
    output.extend_from_slice(&(__p256_bytes as u32).to_le_bytes());
    output.extend_from_slice(&sec1[1..]);
    Ok(output)
}

fn normalize_signature(raw: [u8; 64]) -> Result<[u8; 64], String> {
    let signature = Signature::from_slice(&raw)
        .map_err(|_| "device signature scalar is invalid".to_string())?;
    let normalized = signature.normalize_s().unwrap_or(signature);
    Ok(normalized.to_bytes().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::SecretKey;
    use p256::elliptic_curve::sec1::ToEncodedPoint;

    fn test_sec1() -> Vec<u8> {
        SecretKey::from_slice(&[1u8; 32])
            .unwrap()
            .public_key()
            .to_encoded_point(false)
            .as_bytes()
            .to_vec()
    }

    #[test]
    fn converts_a_cng_blob_to_fixed_p256_spki() {
        let sec1 = test_sec1();
        let blob = sec1_to_blob(&sec1, BCRYPT_ECDSA_PUBLIC_P256_MAGIC).unwrap();
        let spki = blob_to_spki(&blob, BCRYPT_ECDSA_PUBLIC_P256_MAGIC).unwrap();

        assert_eq!(&spki[..__p256_spki_prefix.len()], &__p256_spki_prefix);
        assert_eq!(&spki[__p256_spki_prefix.len()..], sec1);
    }

    #[test]
    fn rejects_wrong_blob_role_and_bad_points() {
        let sec1 = test_sec1();
        let blob = sec1_to_blob(&sec1, BCRYPT_ECDH_PUBLIC_P256_MAGIC).unwrap();

        assert!(blob_to_spki(&blob, BCRYPT_ECDSA_PUBLIC_P256_MAGIC).is_err());
        assert!(sec1_to_blob(&[4u8; 65], BCRYPT_ECDH_PUBLIC_P256_MAGIC).is_err());
        assert!(sec1_to_blob(&sec1[..64], BCRYPT_ECDH_PUBLIC_P256_MAGIC).is_err());
    }

    #[test]
    fn normalizes_high_s_p1363_signatures() {
        let high_s = [
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 1, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca,
            0xc2, 0xfc, 0x63, 0x25, 0x50,
        ];

        let normalized = normalize_signature(high_s).unwrap();
        assert_ne!(normalized, high_s);
        assert!(
            Signature::from_slice(&normalized)
                .unwrap()
                .normalize_s()
                .is_none()
        );
    }

    #[test]
    fn rejects_zero_signature_scalars() {
        assert!(normalize_signature([0u8; 64]).is_err());
    }

    #[test]
    fn hardware_id_keeps_the_existing_domain_contract() {
        let public = b"fixture-tpm-endorsement-public-key";
        assert_eq!(
            hardware_id_from_ek(__ek_kind_rsa, public).unwrap(),
            [
                0x76, 0x31, 0xe6, 0x3e, 0x7b, 0xbc, 0x96, 0xf3, 0x1d, 0x8c, 0x15, 0xd3, 0x0d, 0x28,
                0x0a, 0x86, 0x93, 0xe4, 0x1f, 0x88, 0xac, 0x60, 0xa1, 0x49, 0x4e, 0xec, 0x3e, 0x77,
                0xf1, 0xa0, 0x3e, 0xaa,
            ]
        );
    }

    #[test]
    fn hardware_id_is_bound_to_ek_kind_and_public_key() {
        let public = b"fixture-tpm-endorsement-public-key";
        let first = hardware_id_from_ek(__ek_kind_rsa, public).unwrap();

        assert_eq!(first, hardware_id_from_ek(__ek_kind_rsa, public).unwrap());
        assert_ne!(first, hardware_id_from_ek(__ek_kind_ecc, public).unwrap());
        assert_ne!(
            first,
            hardware_id_from_ek(__ek_kind_rsa, b"another-ek").unwrap()
        );
        assert!(hardware_id_from_ek(__ek_kind_rsa, &[]).is_err());
    }

    #[test]
    #[ignore = "requires a Windows TPM provider"]
    fn platform_provider_reports_hardware() {
        let first_provider = open_platform_provider().unwrap();
        require_hardware_provider(first_provider.0).unwrap();
        let first = load_hardware_id(first_provider.0).unwrap();
        drop(first_provider);

        let second_provider = open_platform_provider().unwrap();
        require_hardware_provider(second_provider.0).unwrap();
        assert_eq!(first, load_hardware_id(second_provider.0).unwrap());
        assert_ne!(first, [0; 32]);
    }

    #[test]
    #[ignore = "creates the persisted A7MC TPM device keys"]
    fn persisted_device_keys_sign_and_derive() {
        use p256::ecdsa::signature::hazmat::PrehashVerifier;

        let keys = TpmDeviceIdentity::load_or_create().unwrap();
        let first_sign = keys.sign_spki().to_vec();
        let first_wrap = keys.wrap_spki().to_vec();
        let first_hardware = *keys.hardware_id();
        drop(keys);
        let keys = TpmDeviceIdentity::load_or_create().unwrap();
        assert_eq!(keys.sign_spki(), first_sign);
        assert_eq!(keys.wrap_spki(), first_wrap);
        assert_eq!(keys.hardware_id(), &first_hardware);
        require_private_export_blocked(keys.sign.0).unwrap();
        require_private_export_blocked(keys.wrap.0).unwrap();

        let hash = [0x5a; 32];
        let signature = Signature::from_slice(&keys.sign_hash(&hash).unwrap()).unwrap();
        let verify_key =
            p256::ecdsa::VerifyingKey::from_sec1_bytes(&keys.sign_spki()[26..]).unwrap();
        verify_key.verify_prehash(&hash, &signature).unwrap();
        let server_secret = SecretKey::from_slice(&[1; 32]).unwrap();
        let server = server_secret.public_key().to_encoded_point(false);
        let first = keys.derive_shared_x(server.as_bytes()).unwrap();
        let second = keys.derive_shared_x(server.as_bytes()).unwrap();
        let device_public = PublicKey::from_sec1_bytes(&keys.wrap_spki()[26..]).unwrap();
        let expected = p256::ecdh::diffie_hellman(
            server_secret.to_nonzero_scalar(),
            device_public.as_affine(),
        );

        assert_ne!(first, [0; 32]);
        assert_eq!(first, second);
        assert_eq!(&first[..], &expected.raw_secret_bytes()[..]);
        assert_eq!(keys.sign_spki().len(), 91);
        assert_eq!(keys.wrap_spki().len(), 91);
    }
}
