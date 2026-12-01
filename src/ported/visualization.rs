//! Convert the caller's visualization bytes into the official-client pixel order.

use serde_json::{Value, json};

pub fn key_visualization(data: Vec<u8>) -> Result<Value, String> {
    let picture = crate::visualization::key_visualization(&data)
        .map_err(|_| "ValueError: a key visualization value is exactly 36 bytes")?;
    Ok(json!({"rows": picture.rows, "hex": picture.hex}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_pair_order_and_row_boundaries() {
        let result = key_visualization(vec![228; 36]);
        assert_eq!(
            result.as_ref().map(|v| &v["rows"][0]),
            Ok(&json!([0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3]))
        );
        assert!(key_visualization(vec![0; 35]).is_err());
    }
}
