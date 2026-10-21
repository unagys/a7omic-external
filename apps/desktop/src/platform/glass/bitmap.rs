use base64::Engine as _;

// bounds capture memory while still allowing an 8k bgra desktop image.
pub(super) fn pixel_len(width: u32, height: u32) -> Result<usize, String> {

    if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 {
        return Err("invalid backdrop dimensions".to_string());
    }

    let max_pixel_bytes = 256 * 1024 * 1024;
    let bytes = (width as usize).checked_mul(height as usize).and_then(|size| size.checked_mul(4));

    bytes
        .filter(|bytes| *bytes <= max_pixel_bytes)
        .ok_or_else(|| "backdrop exceeds the capture size limit".to_string())

}

pub(super) fn encode(width: u32, height: u32, pixels: &[u8]) -> Result<String, String> {

    let pixel_len = pixel_len(width, height)?;
    if pixels.len() != pixel_len {
        return Err("backdrop pixels do not match the dimensions".to_string());
    }

    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(54 + pixel_len)
        .map_err(|error| format!("could not allocate the backdrop image: {error}"))?;

    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&((54 + pixels.len()) as u32).to_le_bytes());
    bytes.extend_from_slice(&[0_u8; 4]);

    bytes.extend_from_slice(&54_u32.to_le_bytes());
    bytes.extend_from_slice(&40_u32.to_le_bytes());
    bytes.extend_from_slice(&(width as i32).to_le_bytes());
    bytes.extend_from_slice(&(-(height as i32)).to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&32_u16.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&(pixel_len as u32).to_le_bytes());
    bytes.extend_from_slice(&[0_u8; 16]);

    bytes.extend_from_slice(pixels);

    Ok(format!("data:image/bmp;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))

}

#[cfg(test)]
#[path = "../../../tests/unit/platform/glass/bitmap.rs"]
mod tests;
