//! Inspect the authenticated wrapper's scalar header before reading its body.
use crate::{
    Identifiable,
    error::{Error, Result},
    types,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub layer: i32,
    pub in_seq_no: i32,
    pub out_seq_no: i32,
    pub body_offset: usize,
}
pub fn inspect_header(bytes: &[u8]) -> Result<Header> {
    inspect_header_with_reason(bytes).map_err(|_| Error::WrapperRejected)
}

pub(crate) fn inspect_header_with_reason(
    bytes: &[u8],
) -> std::result::Result<Header, &'static str> {
    const INVALID: &str = "the message could not be parsed";
    if bytes.len() > crate::crypto::MAX_FRAME_LENGTH {
        return Err(INVALID);
    }
    let number = |offset: usize| -> std::result::Result<i32, &'static str> {
        Ok(i32::from_le_bytes(
            bytes
                .get(offset..offset.checked_add(4).ok_or(INVALID)?)
                .ok_or(INVALID)?
                .try_into()
                .map_err(|_| INVALID)?,
        ))
    };
    if number(0)? as u32 != types::DecryptedMessageLayer::CONSTRUCTOR_ID {
        return Err(INVALID);
    }
    let first = *bytes.get(4).ok_or(INVALID)?;
    let (length, prefix) = match first {
        255 => return Err(INVALID),
        254 => {
            let raw = bytes.get(5..8).ok_or(INVALID)?;
            let length =
                usize::from(raw[0]) | (usize::from(raw[1]) << 8) | (usize::from(raw[2]) << 16);
            if length < 254 {
                return Err(INVALID);
            }
            (length, 4usize)
        }
        length => (usize::from(length), 1usize),
    };
    let field = prefix.checked_add(length).ok_or(INVALID)?;
    let fields = 4usize
        .checked_add(field)
        .and_then(|value| value.checked_add((4 - field % 4) % 4))
        .ok_or(INVALID)?;
    let layer = number(fields)?;
    if layer < super::INITIAL_REMOTE_LAYER {
        return Err("the message announces a layer below the documented minimum");
    }
    let in_seq_no = number(fields.checked_add(4).ok_or(INVALID)?)?;
    let out_seq_no = number(fields.checked_add(8).ok_or(INVALID)?)?;
    if length < 15 {
        return Err("the wrapper contains fewer than 15 random bytes");
    }
    Ok(Header {
        layer,
        in_seq_no,
        out_seq_no,
        body_offset: fields.checked_add(12).ok_or(INVALID)?,
    })
}
