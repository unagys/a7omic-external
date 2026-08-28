use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use zeroize::{Zeroize, Zeroizing};

const __MAGIC: [u8; 2] = [0xae, 0x61];
const __VERSION: u8 = 1;
const __SBOX_SEED: [u8; 13] = [
    0x4c, 0x55, 0x41, 0x2d, 0x41, 0x45, 0x47, 0x31, 0x3a, 0x53, 0x42, 0x58, 0x2a,
];
const __ALPHA: &[u8; 16] = b"01379EGIJOQTabkl";
const __HEADER_BYTES: usize = 15;
const __OVERHEAD_BYTES: usize = 17;
const __MAX_PLAINTEXT: usize = 16 * 1024;
const __MAX_WIRE: usize = 48 * 1024;

pub fn encrypt(plaintext: &[u8], key: &str) -> Result<Vec<u8>, String> {
    let mut salt = [0u8; 8];
    let status = unsafe { BCryptGenRandom(None, &mut salt, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.0 < 0 {
        return Err(format!(
            "AK1 salt generation failed: 0x{:08x}",
            status.0 as u32
        ));
    }
    encrypt_with_salt(plaintext, key.as_bytes(), salt)
}

pub fn decrypt(wire: &[u8], key: &str) -> Result<Zeroizing<Vec<u8>>, String> {
    validate_key(key.as_bytes())?;
    if wire.len() > __MAX_WIRE || !wire.len().is_multiple_of(2) {
        return Err("AK1 wire length is invalid".to_string());
    }
    let frame = wire_decode(wire)?;
    if frame.len() < __OVERHEAD_BYTES || frame[..2] != __MAGIC || frame[2] != __VERSION {
        return Err("AK1 frame header is invalid".to_string());
    }
    let length = u32::from_be_bytes(
        frame[11..15]
            .try_into()
            .map_err(|_| "AK1 frame length is invalid".to_string())?,
    ) as usize;
    if length > __MAX_PLAINTEXT || frame.len() != length + __OVERHEAD_BYTES {
        return Err("AK1 plaintext length is invalid".to_string());
    }
    let expected_checksum = u16::from_be_bytes(
        frame[__HEADER_BYTES + length..]
            .try_into()
            .map_err(|_| "AK1 checksum length is invalid".to_string())?,
    );
    if checksum(&frame[..__HEADER_BYTES + length]) != expected_checksum {
        return Err("AK1 checksum verification failed".to_string());
    }
    let salt: [u8; 8] = frame[3..11]
        .try_into()
        .map_err(|_| "AK1 salt length is invalid".to_string())?;
    let composite = composite_key(key.as_bytes(), salt)?;
    let mut state = key_schedule(&composite);
    let mut plaintext = Zeroizing::new(frame[__HEADER_BYTES..__HEADER_BYTES + length].to_vec());
    xor_stream(&mut state, &mut plaintext);
    state.zeroize();
    Ok(plaintext)
}

fn encrypt_with_salt(plaintext: &[u8], key: &[u8], salt: [u8; 8]) -> Result<Vec<u8>, String> {
    validate_key(key)?;
    if plaintext.len() > __MAX_PLAINTEXT {
        return Err("AK1 plaintext is too large".to_string());
    }
    let length = u32::try_from(plaintext.len())
        .map_err(|_| "AK1 plaintext length is invalid".to_string())?;
    let composite = composite_key(key, salt)?;
    let mut state = key_schedule(&composite);
    let mut frame = Vec::with_capacity(plaintext.len() + __OVERHEAD_BYTES);
    frame.extend_from_slice(&__MAGIC);
    frame.push(__VERSION);
    frame.extend_from_slice(&salt);
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(plaintext);
    xor_stream(&mut state, &mut frame[__HEADER_BYTES..]);
    state.zeroize();
    frame.extend_from_slice(&checksum(&frame).to_be_bytes());
    wire_encode(&frame)
}

fn validate_key(key: &[u8]) -> Result<(), String> {
    if key.is_empty() || key.len() > 128 || !key.is_ascii() {
        return Err("AK1 key is invalid".to_string());
    }
    Ok(())
}

fn derive_sbox() -> [u8; 256] {
    let mut sbox = [0u8; 256];
    for (index, byte) in sbox.iter_mut().enumerate() {
        *byte = index as u8;
    }
    let mut swap_index = 0u8;
    for index in 0..256 {
        swap_index = swap_index
            .wrapping_add(sbox[index])
            .wrapping_add(__SBOX_SEED[index % __SBOX_SEED.len()])
            .wrapping_add((index as u8).wrapping_mul(7));
        sbox.swap(index, swap_index as usize);
    }
    sbox
}

fn composite_key(key: &[u8], salt: [u8; 8]) -> Result<Zeroizing<Vec<u8>>, String> {
    validate_key(key)?;
    let mut composite = Zeroizing::new(Vec::with_capacity(key.len() + salt.len()));
    composite.extend_from_slice(key);
    for (index, byte) in salt.iter().enumerate() {
        composite.push(*byte ^ key[index % key.len()]);
    }
    Ok(composite)
}

fn key_schedule(key: &[u8]) -> [u8; 256] {
    let sbox = derive_sbox();
    let mut state = [0u8; 256];
    for (index, byte) in state.iter_mut().enumerate() {
        *byte = index as u8;
    }
    let mut swap_index = 0u8;
    for index in 0..256 {
        let key_byte = key[index % key.len()];
        let sbox_value = sbox[(key_byte ^ (index as u8).wrapping_mul(7)) as usize];
        swap_index = swap_index
            .wrapping_add(state[index])
            .wrapping_add(sbox_value);
        state.swap(index, swap_index as usize);
    }
    for round in 0u8..4 {
        for index in 0..256 {
            let sbox_value = sbox[state[index].wrapping_add(round.wrapping_mul(67)) as usize];
            swap_index = swap_index
                .wrapping_add(state[index])
                .wrapping_add(sbox_value);
            state.swap(index, swap_index as usize);
        }
    }
    state
}

fn xor_stream(state: &mut [u8; 256], data: &mut [u8]) {
    let sbox = derive_sbox();
    let mut index_i = 0u8;
    let mut index_j = 0u8;
    for byte in data {
        index_i = index_i.wrapping_add(1);
        index_j = index_j
            .wrapping_add(state[index_i as usize])
            .wrapping_add(sbox[index_i as usize]);
        state.swap(index_i as usize, index_j as usize);
        let output_index = state[index_i as usize].wrapping_add(state[index_j as usize]);
        *byte ^= state[output_index as usize] ^ sbox[index_i.wrapping_add(index_j) as usize];
    }
}

fn checksum(bytes: &[u8]) -> u16 {
    let sbox = derive_sbox();
    let mut accumulator = 0x61aeu16;
    for (index, byte) in bytes.iter().enumerate() {
        accumulator = accumulator.rotate_left(1) ^ u16::from(*byte) ^ u16::from(sbox[index & 0xff]);
    }
    accumulator
}

fn wire_encode(frame: &[u8]) -> Result<Vec<u8>, String> {
    let wire_length = frame
        .len()
        .checked_mul(2)
        .ok_or_else(|| "AK1 wire length overflowed".to_string())?;
    if wire_length > __MAX_WIRE {
        return Err("AK1 wire is too large".to_string());
    }
    let mut output = Vec::with_capacity(wire_length);
    for byte in frame {
        output.push(__ALPHA[(byte >> 4) as usize]);
        output.push(__ALPHA[(byte & 0x0f) as usize]);
    }
    Ok(output)
}

fn wire_decode(wire: &[u8]) -> Result<Vec<u8>, String> {
    let mut reverse = [u8::MAX; 256];
    for (index, byte) in __ALPHA.iter().enumerate() {
        reverse[*byte as usize] = index as u8;
    }
    let mut output = Vec::with_capacity(wire.len() / 2);
    for pair in wire.chunks_exact(2) {
        let high = reverse[pair[0] as usize];
        let low = reverse[pair[1] as usize];
        if high == u8::MAX || low == u8::MAX {
            return Err("AK1 wire alphabet is invalid".to_string());
        }
        output.push((high << 4) | low);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    const __KEY: &str = "0123456789ABCDEF0123456789ABCDEF";
    const __FIXTURE: &[u8] = b"QkG101Q0Q1Q3Q7Q9QEQGQI000000107JJa0OI7OOl3E7OQb1OkEkETQTaIa7EJT30E";

    #[test]
    fn matches_the_loader_fixed_salt_vector() {
        let wire = encrypt_with_salt(
            b"[1,\"init\",\"c2s\"]",
            __KEY.as_bytes(),
            [0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7],
        )
        .unwrap();

        assert_eq!(wire, __FIXTURE);
        assert_eq!(
            decrypt(&wire, __KEY).unwrap().as_slice(),
            b"[1,\"init\",\"c2s\"]"
        );
    }

    #[test]
    fn randomized_round_trip_preserves_exact_bytes() {
        let plaintext = [0, 1, 2, 0x7f, 0x80, 0xfe, 0xff];
        let wire = encrypt(&plaintext, __KEY).unwrap();

        assert_eq!(decrypt(&wire, __KEY).unwrap().as_slice(), plaintext);
    }

    #[test]
    fn rejects_tampering_noncanonical_frames_and_bad_keys() {
        let mut wire = __FIXTURE.to_vec();
        wire[30] = if wire[30] == b'0' { b'1' } else { b'0' };

        assert!(decrypt(&wire, __KEY).is_err());
        assert!(decrypt(&__FIXTURE[..__FIXTURE.len() - 1], __KEY).is_err());
        assert!(decrypt(&[__FIXTURE, b"00"].concat(), __KEY).is_err());
        assert!(decrypt(__FIXTURE, "").is_err());
        assert!(encrypt(&vec![0; __MAX_PLAINTEXT + 1], __KEY).is_err());
    }
}
