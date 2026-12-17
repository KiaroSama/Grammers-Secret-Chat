//! Offline release-boundary tests for initial state bootstrap and channel TooLong fallback.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use super::*;
use crate::custody::IngressLimits;
use grammers_mtsender::DurableIngressHook;
use grammers_session::updates::MessageBoxes;
use grammers_tl_types::{self as tl, Serializable};

#[tokio::test]
async fn pristine_empty_checkpoint_allows_initial_get_state_and_refuses_second_get_state() {
    let base = std::env::temp_dir().canonicalize().unwrap();
    let dir = tempfile::Builder::new().tempdir_in(base).unwrap();
    let pool = super::test_fixture::pool();
    let client = grammers_client::Client::new(pool.handle.clone());
    let (dc_id, tag) = client.authorization_key_tag().unwrap().unwrap();
    let binding =
        crate::binding::AuthorizationBinding::v2(123, dc_id, tag, "burned-fixture").unwrap();
    let store = EncryptedIngressStorage::open(
        dir.path().join("state/custody.bin"),
        [9; 32],
        binding,
        1024 * 1024,
    )
    .unwrap();
    let ingress =
        DurableIngress::new(store, IngressLimits::new(32, 1024 * 1024, 3600.0).unwrap()).unwrap();
    let empty_zero = MessageBoxes::load(grammers_session::types::UpdatesState::default())
        .durable_checkpoint()
        .unwrap();
    ingress
        .prepare(&pool.handle, Some(empty_zero))
        .await
        .unwrap();
    ingress.core.lock().unwrap().verified = true;

    let get_state = tl::functions::updates::GetState {}.to_bytes();
    let permit = ingress.guard_request(dc_id, &get_state).unwrap();
    let state_response = tl::enums::updates::State::State(tl::types::updates::State {
        pts: 15,
        qts: 42,
        date: 1700000000,
        seq: 3,
        unread_count: 0,
    })
    .to_bytes();
    ingress
        .guard_result(permit, dc_id, &get_state, &state_response)
        .unwrap();

    let committed = MessageBoxes::from_durable_checkpoint(&ingress.checkpoint().unwrap())
        .unwrap()
        .session_state();
    assert_eq!(committed.pts, 15);
    assert_eq!(committed.qts, 42);
    assert_eq!(committed.date, 1700000000);
    assert_eq!(committed.seq, 3);
    assert!(
        ingress.guard_request(dc_id, &get_state).is_err(),
        "updates.getState must be refused once the durable checkpoint is initialized"
    );
}

#[test]
fn begin_durable_difference_handles_pristine_zero_state_and_channel_too_long_without_pts() {
    let mut pristine = MessageBoxes::load(grammers_session::types::UpdatesState::default());
    assert!(pristine.is_empty());
    assert_eq!(pristine.session_state().date, 0);
    pristine.begin_durable_difference(None).unwrap();
    assert!(pristine.get_difference().is_some());

    let mut non_zero = MessageBoxes::load(grammers_session::types::UpdatesState {
        pts: 0,
        qts: 0,
        date: 123,
        seq: 0,
        channels: vec![],
    });
    assert!(non_zero.begin_durable_difference(None).is_err());

    let mut channel_box = MessageBoxes::load(grammers_session::types::UpdatesState {
        pts: 10,
        qts: 40,
        date: 123,
        seq: 1,
        channels: vec![grammers_session::types::ChannelState { id: 77, pts: 55 }],
    });
    channel_box
        .begin_durable_difference(Some((77, 55)))
        .unwrap();
    let too_long = tl::enums::updates::ChannelDifference::TooLong(
        tl::types::updates::ChannelDifferenceTooLong {
            r#final: true,
            timeout: None,
            topics: None,
            dialog: tl::enums::Dialog::Dialog(tl::types::Dialog {
                pinned: false,
                unread_mark: false,
                view_forum_as_messages: false,
                spam: false,
                peer: tl::types::PeerChannel { channel_id: 77 }.into(),
                top_message: 1,
                read_inbox_max_id: 0,
                read_outbox_max_id: 0,
                unread_count: 0,
                unread_mentions_count: 0,
                unread_reactions_count: 0,
                unread_poll_votes_count: 0,
                notify_settings: tl::types::PeerNotifySettings {
                    show_previews: None,
                    silent: None,
                    mute_until: None,
                    ios_sound: None,
                    android_sound: None,
                    other_sound: None,
                    stories_muted: None,
                    stories_hide_sender: None,
                    stories_ios_sound: None,
                    stories_android_sound: None,
                    stories_other_sound: None,
                }
                .into(),
                pts: None,
                draft: None,
                folder_id: None,
                ttl_period: None,
            }),
            messages: vec![],
            chats: vec![],
            users: vec![],
        },
    );
    let _ = channel_box.apply_channel_difference(too_long);
    assert_eq!(channel_box.session_state().channels[0].pts, 55);
}
