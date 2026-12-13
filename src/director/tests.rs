use std::time::Duration;

use crate::{
    model::Show,
    playback::{PlaybackCommand, PlaybackSnapshot, PlaybackState},
    protocol::{CommandRequest, NodeReport, Request, Response},
};

use super::coordinator::Director;

fn setup() -> Director {
    Director::new(7, Show::test_pattern(), vec!["a".into(), "b".into()])
}

fn report(node: &str, session: u64, revision: u64) -> Request {
    Request::Poll(NodeReport {
        supports_program: true,
        program_revision: None,
        id: node.into(),
        session: Some(session),
        prepared_revision: Some(revision),
        applied_sequence: None,
        sampled_at: None,
        playback: None,
        asset_error: None,
        manifest_digest: None,
        assets: Vec::new(),
        outputs: Default::default(),
        peaks: None,
        output_error: None,
    })
}

fn command(sequence: u64, command: PlaybackCommand) -> Request {
    Request::Command(CommandRequest {
        session: 7,
        revision: 1,
        sequence,
        command,
    })
}

#[test]
fn play_requires_every_manifest_asset_to_be_ready() {
    use crate::{
        model::{AssetManifest, AssetRef, ImageFormat, ManifestAsset},
        protocol::{NodeAssetState, NodeAssetStatus},
    };

    let content_id = "a".repeat(64);
    let manifest = AssetManifest::new(
        "show".into(),
        1,
        vec![ManifestAsset {
            asset_id: "image".into(),
            name: "Image".into(),
            content: AssetRef::Image {
                id: content_id.clone(),
                format: ImageFormat::Png,
            },
            size_bytes: Some(1),
            metadata: Default::default(),
        }],
    );
    let mut show = Show::test_pattern();
    show.asset_manifest = Some(manifest.clone());
    let mut director = Director::new(7, show, vec!["a".into()]);

    director.handle(report("a", 7, 1), Duration::ZERO);
    let Request::Poll(mut node) = report("a", 7, 1) else {
        unreachable!()
    };
    node.manifest_digest = Some(manifest.digest.clone());
    node.assets = vec![NodeAssetStatus {
        transfer: None,
        content_id: content_id.clone(),
        state: NodeAssetState::Waiting,
        error: None,
    }];
    let Response::Snapshot(snapshot) = director.handle(Request::Poll(node), Duration::ZERO) else {
        panic!("expected manifest acknowledgement snapshot");
    };
    assert!(snapshot.show.asset_manifest.is_none());
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), Duration::ZERO),
        Response::Rejected(_)
    ));

    let Request::Poll(mut node) = report("a", 7, 1) else {
        unreachable!()
    };
    node.manifest_digest = Some(manifest.digest.clone());
    node.assets = vec![NodeAssetStatus {
        transfer: None,
        content_id,
        state: NodeAssetState::Ready,
        error: None,
    }];
    director.handle(Request::Poll(node), Duration::ZERO);
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), Duration::ZERO),
        Response::Scheduled { .. }
    ));
}

#[test]
fn play_requires_all_nodes_online_and_ready_in_current_session_and_revision() {
    let mut director = setup();
    let now = Duration::ZERO;
    assert!(matches!(
        director.handle(report("other", 7, 1), now),
        Response::Rejected(_)
    ));
    director.handle(report("a", 7, 1), now);
    director.handle(report("b", 6, 1), now);
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), now),
        Response::Rejected(_)
    ));
    director.handle(report("b", 7, 2), now);
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), now),
        Response::Rejected(_)
    ));
    director.handle(report("b", 7, 1), now);
    let expired = Duration::from_secs(1);
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), expired),
        Response::Rejected(_)
    ));
}

#[test]
fn scheduled_start_is_in_future_and_stale_commands_cannot_rewind() {
    let mut director = setup();
    let now = Duration::ZERO;
    director.handle(report("a", 7, 1), now);
    director.handle(report("b", 7, 1), now);
    let Response::Scheduled {
        sequence: 1,
        effective_at,
    } = director.handle(command(1, PlaybackCommand::Play), now)
    else {
        panic!("expected scheduled play");
    };
    assert!(effective_at > now);
    let Response::Snapshot(snapshot) = director.handle(report("a", 7, 1), now) else {
        panic!("expected snapshot");
    };
    assert_eq!(
        snapshot
            .playback_at(effective_at - Duration::from_nanos(1))
            .1
            .state,
        PlaybackState::Stopped
    );
    assert_eq!(
        snapshot.playback_at(effective_at).1.state,
        PlaybackState::Playing
    );
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Stop), effective_at),
        Response::Rejected(_)
    ));
    assert!(matches!(
        director.handle(command(4, PlaybackCommand::Stop), effective_at),
        Response::Rejected(_)
    ));
    assert!(matches!(
        director.handle(
            Request::Command(CommandRequest {
                session: 6,
                revision: 1,
                sequence: 2,
                command: PlaybackCommand::Stop
            }),
            effective_at
        ),
        Response::Rejected(_)
    ));
    let Response::Snapshot(reconnected) =
        director.handle(report("b", 7, 1), effective_at + Duration::from_secs(2))
    else {
        panic!("expected reconnect snapshot");
    };
    assert_eq!(
        reconnected.playback_at(reconnected.server_time),
        (
            1,
            PlaybackSnapshot {
                frame: 60,
                go_armed: false,
                state: PlaybackState::Playing
            }
        )
    );
}

#[test]
fn future_pause_and_seek_keep_the_previous_transport_until_effective() {
    let mut director = setup();
    director.handle(report("a", 7, 1), Duration::ZERO);
    director.handle(report("b", 7, 1), Duration::ZERO);
    director.handle(command(1, PlaybackCommand::Play), Duration::ZERO);
    let now = Duration::from_millis(400);
    director.handle(command(2, PlaybackCommand::Pause), now);
    let Response::Snapshot(snapshot) = director.handle(report("a", 7, 1), now) else {
        panic!("expected pause snapshot");
    };
    assert_eq!(snapshot.playback_at(now).1.state, PlaybackState::Playing);
    let paused_at = Duration::from_millis(800);
    assert_eq!(
        snapshot.playback_at(paused_at),
        (
            2,
            PlaybackSnapshot {
                frame: 12,
                go_armed: false,
                state: PlaybackState::Paused
            }
        )
    );
    director.handle(command(3, PlaybackCommand::Seek(200)), paused_at);
    let Response::Snapshot(snapshot) = director.handle(report("a", 7, 1), paused_at) else {
        panic!("expected seek snapshot");
    };
    assert_eq!(snapshot.playback_at(paused_at).1.frame, 12);
    assert_eq!(
        snapshot
            .playback_at(paused_at + Duration::from_secs(1))
            .1
            .frame,
        200
    );
}

#[test]
fn sends_programme_until_runner_acknowledges_the_revision() {
    use crate::model::{Program, Stage};
    use std::sync::Arc;

    let mut show = Show::test_pattern();
    show.timeline.program = Some(Arc::new(Program {
        scene_objects: vec![],
        project_id: String::new(),
        stage: Stage::default(),
        timeline_settings: Default::default(),
        video_durations: Default::default(),
        layers: vec![],
        assets: Default::default(),
    }));
    let mut director = Director::new(7, show, vec!["a".into()]);
    let now = Duration::ZERO;
    let Request::Poll(mut node) = report("a", 7, 1) else {
        unreachable!()
    };
    node.supports_program = false;
    assert!(matches!(
        director.handle(Request::Poll(node), now),
        Response::Rejected(_)
    ));

    let Response::Snapshot(first) = director.handle(report("a", 7, 1), now) else {
        panic!("expected programme snapshot")
    };
    assert!(first.show.timeline.program.is_some());
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), now),
        Response::Rejected(_)
    ));
    let Request::Poll(mut node) = report("a", 7, 1) else {
        unreachable!()
    };
    node.program_revision = Some(1);
    let Response::Snapshot(next) = director.handle(Request::Poll(node), now) else {
        panic!("expected timing snapshot")
    };
    assert!(next.show.timeline.program.is_none());
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), now),
        Response::Scheduled { .. }
    ));
}

#[test]
fn local_session_requires_the_session_key() {
    use crate::protocol::{exchange, exchange_with_key};
    let director =
        super::LocalDirector::start(Show::test_pattern(), "a", "session-key".into()).unwrap();
    let address = director.address();
    assert!(exchange(address, &Request::Status).is_err());
    assert!(matches!(
        exchange_with_key(address, &Request::Status, Some("old-key")),
        Ok(Response::Rejected(_))
    ));
    assert!(matches!(
        exchange_with_key(address, &Request::Status, Some("session-key")),
        Ok(Response::Status { .. })
    ));
}

#[test]
fn output_failure_on_second_node_blocks_play_but_allows_stop() {
    let mut director = setup();
    director.handle(report("a", 7, 1), Duration::ZERO);
    let Request::Poll(mut second) = report("b", 7, 1) else {
        unreachable!()
    };
    second.output_error = Some("device disconnected".into());
    director.handle(Request::Poll(second), Duration::ZERO);
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), Duration::ZERO),
        Response::Rejected(_)
    ));
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Stop), Duration::ZERO),
        Response::Scheduled { .. }
    ));
}

#[test]
fn optional_runner_can_join_after_play() {
    let mut director = setup();
    director.optional.insert("b".to_owned());
    director.handle(report("a", 7, 1), Duration::ZERO);
    assert!(matches!(
        director.handle(command(1, PlaybackCommand::Play), Duration::ZERO),
        Response::Scheduled { .. }
    ));
    let Response::Snapshot(snapshot) =
        director.handle(report("b", 7, 1), Duration::from_millis(800))
    else {
        panic!()
    };
    assert_eq!(snapshot.current.sequence, 1);
    assert_eq!(
        snapshot.playback_at(Duration::from_millis(800)).1.state,
        PlaybackState::Playing
    );
}
