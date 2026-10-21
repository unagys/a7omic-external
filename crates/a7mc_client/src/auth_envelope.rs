use crate::wire_crypto;
use crate::protocol::{Frame, ServerPins, verify_response};

pub struct SealedRequest {
    pub frame: Frame,
    pub wire: Vec<u8>,
}

pub fn seal_request(frame: Frame, outer_key: &str, hmac_ikm: &[u8]) -> Result<SealedRequest, String> {

    frame.verify_mac(hmac_ikm)?;

    let plaintext = frame.serialize()?;
    let wire = wire_crypto::encrypt(&plaintext, outer_key)?;
    Ok(SealedRequest { frame, wire })

}

pub fn open_response(
    wire: &[u8],
    outer_key: &str,
    hmac_ikm: &[u8],
    request: &Frame,
    pins: &ServerPins,
) -> Result<Frame, String> {

    let plaintext = wire_crypto::decrypt(wire, outer_key)?;
    let response = Frame::parse(&plaintext)?;

    verify_response(&response, request, hmac_ikm, pins)?;
    Ok(response)

}
