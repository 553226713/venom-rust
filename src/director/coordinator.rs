use std::{collections::BTreeMap, time::Duration};

use crate::{
    model::Show,
    playback::PlaybackCommand,
    protocol::{
        ClusterSnapshot, CommandRequest, NodeAssetState, NodeReport, NodeStatus, Request, Response,
        ScheduledTransport,
    },
};

const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(1);
const COMMAND_LEAD: Duration = Duration::from_millis(300);

pub(super) struct Director {
    session: u64,
    show: Show,
    current: ScheduledTransport,
    pending: Option<ScheduledTransport>,
    pub(super) optional: std::collections::BTreeSet<String>,
    nodes: BTreeMap<String, Option<(Duration, NodeReport)>>,
}

impl Director {
    pub(super) fn new(session: u64, show: Show, expected_nodes: Vec<String>) -> Self {
        Self {
            session,
            show,
            current: ScheduledTransport::default(),
            pending: None,
            optional: Default::default(),
            nodes: expected_nodes
                .into_iter()
                .map(|node| (node, None))
                .collect(),
        }
    }

    pub(super) fn handle(&mut self, request: Request, now: Duration) -> Response {
        if let Some(pending) = self.pending.filter(|pending| pending.effective_at <= now) {
            self.current = pending;
            self.pending = None;
        }

        match request {
            Request::Poll(mut report) => {
                let Some(node) = self.nodes.get_mut(&report.id) else {
                    return Response::Rejected(format!("Unknown Runner: {}", report.id));
                };
                if self.show.timeline.program.is_some() && !report.supports_program {
                    let message = "This programme requires an updated Runner".to_owned();
                    report.session = Some(self.session);
                    report.prepared_revision = None;
                    report.asset_error = Some(message.clone());
                    *node = Some((now, report));
                    return Response::Rejected(message);
                }
                let mut show = self.show.clone();
                if report.session == Some(self.session)
                    && report.program_revision == Some(show.revision)
                {
                    show.timeline.program = None;
                }
                if report.session == Some(self.session)
                    && report.manifest_digest.as_deref()
                        == show
                            .asset_manifest
                            .as_ref()
                            .map(|manifest| manifest.digest.as_str())
                {
                    show.asset_manifest = None;
                }
                *node = Some((now, report));
                Response::Snapshot(Box::new(ClusterSnapshot {
                    session: self.session,
                    show,
                    server_time: now,
                    current: self.current,
                    pending: self.pending,
                }))
            }
            Request::Status => Response::Status {
                session: self.session,
                revision: self.show.revision,
                accepted_sequence: self.pending.unwrap_or(self.current).sequence,
                pending_at: self.pending.map(|pending| pending.effective_at),
                playback: self
                    .current
                    .transport
                    .snapshot_at((&self.show.timeline).into(), now),
                nodes: self
                    .nodes
                    .keys()
                    .map(|id| self.node_status(id, now))
                    .collect(),
            },
            Request::Command(command) => self.schedule(command, now),
        }
    }

    fn node_status(&self, id: &str, now: Duration) -> NodeStatus {
        let entry = self.nodes.get(id).and_then(Option::as_ref);
        let online = entry.is_some_and(|(seen, _)| now.saturating_sub(*seen) < HEARTBEAT_TIMEOUT);
        let report = entry.map(|(_, report)| report);
        let current = report.filter(|report| online && report.session == Some(self.session));
        let ready = current.is_some_and(|report| {
            report.output_error.is_none()
                && report.asset_error.is_none()
                && report.prepared_revision == Some(self.show.revision)
                && (self.show.timeline.program.is_none()
                    || (report.supports_program
                        && report.program_revision == Some(self.show.revision)))
                && self.manifest_ready(report)
        });
        NodeStatus {
            optional: self.optional.contains(id),
            id: id.into(),
            online,
            ready,
            applied_sequence: current.and_then(|report| report.applied_sequence),
            sampled_at: current.and_then(|report| report.sampled_at),
            playback: current.and_then(|report| report.playback),
            asset_error: current.and_then(|report| report.asset_error.clone()),
            manifest_digest: current.and_then(|report| report.manifest_digest.clone()),
            assets: current
                .map(|report| report.assets.clone())
                .unwrap_or_default(),
            outputs: current.map(|r| r.outputs.clone()).unwrap_or_default(),
            peaks: current.and_then(|r| r.peaks),
            output_error: current.and_then(|report| report.output_error.clone()),
        }
    }

    fn manifest_ready(&self, report: &NodeReport) -> bool {
        let Some(manifest) = &self.show.asset_manifest else {
            return true;
        };
        if report.manifest_digest.as_deref() != Some(manifest.digest.as_str()) {
            return false;
        }
        manifest.assets.iter().all(|asset| {
            asset.content.content_id().is_some_and(|content_id| {
                report.assets.iter().any(|status| {
                    status.content_id == content_id && status.state == NodeAssetState::Ready
                })
            })
        })
    }

    fn schedule(&mut self, request: CommandRequest, now: Duration) -> Response {
        if request.session != self.session || request.revision != self.show.revision {
            return Response::Rejected(
                "Command belongs to another session or show revision".into(),
            );
        }
        if self.pending.is_some() {
            return Response::Rejected(
                "A command is already scheduled; retry after it takes effect".into(),
            );
        }
        let Some(sequence) = self.current.sequence.checked_add(1) else {
            return Response::Rejected("Command sequence exhausted".into());
        };
        if request.sequence != sequence {
            return Response::Rejected("Stale or out-of-order command sequence".into());
        }
        if matches!(request.command, PlaybackCommand::Play | PlaybackCommand::Go)
            && self
                .nodes
                .keys()
                .any(|id| !self.optional.contains(id) && !self.node_status(id, now).ready)
        {
            return Response::Rejected(
                "All expected Runners must be ready before Play or GO".into(),
            );
        }

        let timing: crate::playback::Timing<'_> = (&self.show.timeline).into();
        if let PlaybackCommand::JumpSection(frame) = request.command
            && !timing.has_section(frame)
        {
            return Response::Rejected("Section is outside the published programme".into());
        }

        let effective_at = now + COMMAND_LEAD;
        let mut transport = self.current.transport;
        transport.apply_at(timing, request.command, effective_at);
        self.pending = Some(ScheduledTransport {
            sequence,
            effective_at,
            transport,
        });
        Response::Scheduled {
            sequence,
            effective_at,
        }
    }
}
