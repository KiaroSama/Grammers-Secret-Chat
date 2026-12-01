//! Compatibility signatures for Telegram Desktop link validation (GPL-3.0).

use crate::export::html_safe as desktop;

pub fn utf8_size(value: String) -> Result<i64, String> {
    Ok(desktop::utf8_size(&value) as i64)
}

pub fn is_global_link(link: String) -> Result<bool, String> {
    Ok(desktop::is_global_link(&link))
}

pub fn qt_is_space(ch: String) -> Result<bool, String> {
    let length = ch.chars().count();
    if length != 1 {
        return Err(format!(
            "TypeError: ord() expected a character, but string of length {length} found"
        ));
    }
    Ok(ch.chars().next().is_some_and(desktop::qt_is_space))
}

pub fn qt_trimmed(value: String) -> Result<String, String> {
    Ok(desktop::qt_trimmed(&value).into())
}

pub fn has_encoded_control(value: String) -> Result<bool, String> {
    Ok(desktop::has_encoded_control(&value))
}

pub fn is_strict_target(value: String) -> Result<bool, String> {
    Ok(desktop::is_strict_target(&value))
}

pub fn safe_message_href(value: String) -> Result<Option<String>, String> {
    Ok(desktop::legacy_safe_href(&value, true))
}

pub fn safe_http_href(value: String) -> Result<Option<String>, String> {
    Ok(desktop::legacy_safe_href(&value, false))
}

pub fn safe_email_href(address: String) -> Result<Option<String>, String> {
    Ok(desktop::safe_email_href(&address))
}

pub fn safe_phone_href(phone: String) -> Result<Option<String>, String> {
    Ok(desktop::safe_phone_href(&phone))
}

pub fn safe_mention_href(
    mention: String,
    internal_links_domain: String,
) -> Result<Option<String>, String> {
    Ok(desktop::legacy_safe_mention_href(
        &mention,
        &internal_links_domain,
    ))
}

pub fn is_ascii_word(
    value: String,
    minimum_length: i64,
    maximum_length: i64,
) -> Result<bool, String> {
    let length = value.len() as i64;
    Ok((minimum_length..=maximum_length).contains(&length)
        && desktop::is_ascii_word(&value, 0, usize::MAX))
}

pub fn is_unicode_hashtag_word(value: String) -> Result<bool, String> {
    Ok(desktop::is_unicode_hashtag_word(&value))
}

pub fn is_hashtag_action(value: String) -> Result<bool, String> {
    Ok(desktop::is_hashtag_action(&value))
}

pub fn is_bot_command_action(value: String) -> Result<bool, String> {
    Ok(desktop::is_bot_command_action(&value))
}

pub fn is_cashtag_action(value: String) -> Result<bool, String> {
    Ok(desktop::is_cashtag_action(&value))
}

pub fn is_valid_action_value(value: String, prefix: String) -> Result<bool, String> {
    Ok(desktop::is_valid_action_value(&value, &prefix))
}

pub fn safe_action_data(target: String, prefix: String) -> Result<Option<String>, String> {
    Ok(desktop::safe_action_data(&target, &prefix))
}

pub fn is_ascii_decimal(value: String) -> Result<bool, String> {
    Ok(desktop::is_ascii_decimal(&value))
}

pub fn safe_relative_emoji_href(
    path: String,
    relative_base: String,
) -> Result<Option<String>, String> {
    Ok(desktop::safe_relative_emoji_href(&path, &relative_base))
}

pub fn anchor_token(name: String) -> Result<String, String> {
    Ok(desktop::anchor_token(&name))
}

#[test]
fn link_validation_preserves_qurl_normalization_and_refuses_encoded_controls() {
    assert_eq!(
        safe_message_href("HTTPS://Example.TEST/%7e".into()),
        Ok(Some("https://example.test/~".into()))
    );
    assert_eq!(
        safe_message_href("https://example.test/%0a".into()),
        Ok(None)
    );
    assert_eq!(
        safe_message_href("mailto:a@example.test".into()),
        Ok(Some("mailto:a@example.test".into()))
    );
    assert_eq!(safe_http_href("mailto:a@example.test".into()), Ok(None));
    assert_eq!(
        desktop::safe_message_href("mailto:a@example.test"),
        Some("mailto:a@example.test".into())
    );
    assert_eq!(desktop::safe_http_href("mailto:a@example.test"), None);
}
