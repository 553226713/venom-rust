use eframe::egui::{self, Color32, Pos2, Stroke, pos2, vec2};
use venom::localization::tr;

#[derive(Clone, Copy)]
pub enum RibbonCommand {
    Home,
    Settings,
    New,
    Open,
    Save,
    Publish,
    Validate,
    Import,
    First,
    Previous,
    Next,
    Last,
    Split,
    AddTrack,
    DeleteCue,
    Undo,
    Redo,
    History,
    Play,
    Go,
    LivePlayback,
    LiveResume,
    LivePause,
    LiveStop,
    LiveGo,
    LiveSettings,
    Pause,
    Stop,
    MediaPanel,
    InspectorPanel,
    TimelinePanel,
    ResetLayout,
    StageScene,
}

impl RibbonCommand {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Home => tr("Home"),
            Self::Settings => tr("Settings"),
            Self::New => tr("New"),
            Self::Open => tr("Open"),
            Self::Save => tr("Save"),
            Self::Publish => tr("Publish"),
            Self::Validate => tr("Validate"),
            Self::Import => tr("Import"),
            Self::First => tr("First"),
            Self::Previous => tr("Previous"),
            Self::Next => tr("Next"),
            Self::Last => tr("Last"),
            Self::Split => tr("Split"),
            Self::AddTrack => tr("Add track"),
            Self::DeleteCue => tr("Delete"),
            Self::Undo => tr("Undo"),
            Self::Redo => tr("Redo"),
            Self::History => tr("History"),
            Self::Play => tr("Play"),
            Self::Go => tr("GO"),
            Self::LivePlayback => tr("Start live"),
            Self::LiveResume => tr("Resume live"),
            Self::LivePause => tr("Pause live"),
            Self::LiveStop => tr("Stop live"),
            Self::LiveGo => tr("Live GO"),
            Self::LiveSettings => tr("Live settings"),
            Self::Pause => tr("Pause"),
            Self::Stop => tr("Stop"),
            Self::MediaPanel => tr("Media"),
            Self::InspectorPanel => tr("Inspector"),
            Self::TimelinePanel => tr("Timeline"),
            Self::ResetLayout => tr("Reset layout"),
            Self::StageScene => tr("Show stage"),
        }
    }

    pub(super) fn hint(self) -> &'static str {
        match self {
            Self::Home => tr("Return to the project home page"),
            Self::Settings => tr("Open application and stage settings"),
            Self::New => tr("Create a new project"),
            Self::Open => tr("Open an existing project"),
            Self::Save => tr("Save the current project"),
            Self::Publish => tr("Open the publication center"),
            Self::Validate => tr("Check the project and linked media"),
            Self::Import => tr("Import video or images into the media library"),
            Self::First => tr("Move the playhead to the first frame"),
            Self::Previous => tr("Move the playhead back one frame"),
            Self::Next => tr("Move the playhead forward one frame"),
            Self::Last => tr("Move the playhead to the last frame"),
            Self::Split => tr("Split the selected cue at the playhead"),
            Self::AddTrack => tr("Add a visual track"),
            Self::DeleteCue => tr("Delete the selected cue"),
            Self::Undo => tr("Undo the last edit"),
            Self::Redo => tr("Redo the last undone edit"),
            Self::History => tr("Show the edit history and jump to an earlier state"),
            Self::Play => tr("Play the stage preview from the playhead"),
            Self::Go => tr("Start preview or advance past a waiting or looping section"),
            Self::LivePlayback => tr("Publish and play on saved outputs"),
            Self::LiveResume => tr("Resume or replay the published show"),
            Self::LivePause => tr("Pause live playback"),
            Self::LiveStop => tr("Cancel startup or close the live outputs"),
            Self::LiveGo => tr("Advance the live section"),
            Self::LiveSettings => tr("Runner audio, sections and diagnostics"),
            Self::Pause => tr("Pause the stage preview"),
            Self::Stop => tr("Stop the stage preview and return to the first frame"),
            Self::MediaPanel => tr("Show or hide the media library Dock"),
            Self::InspectorPanel => tr("Show or hide the inspector Dock"),
            Self::TimelinePanel => tr("Show or hide the timeline Dock"),
            Self::StageScene => tr("Show stage"),
            Self::ResetLayout => tr("Show all Docks and restore their default sizes"),
        }
    }

    pub(super) fn icon(self, painter: &egui::Painter, center: Pos2, color: Color32) {
        let top_left = center - vec2(9.0, 9.0);
        let stroke = Stroke::new(1.45, color);
        let path = |points: &[(f32, f32)]| {
            painter.add(egui::Shape::line(
                points
                    .iter()
                    .map(|&(x, y)| pos2(top_left.x + x, top_left.y + y))
                    .collect(),
                stroke,
            ));
        };

        match self {
            Self::StageScene => {
                path(&[
                    (3., 16.),
                    (3., 9.),
                    (5., 5.),
                    (9., 2.),
                    (13., 5.),
                    (15., 9.),
                    (15., 16.),
                    (3., 16.),
                ]);
            }
            Self::Home => {
                path(&[(1.0, 9.0), (9.0, 2.0), (17.0, 9.0)]);
                path(&[(4.0, 8.0), (4.0, 16.0), (14.0, 16.0), (14.0, 8.0)]);
            }
            Self::Settings | Self::LiveSettings => {
                painter.circle_stroke(center, 5.7, stroke);
                painter.circle_stroke(center, 2.3, stroke);
                for index in 0..8 {
                    let angle = index as f32 * std::f32::consts::TAU / 8.0;
                    let direction = vec2(angle.cos(), angle.sin());
                    painter
                        .line_segment([center + direction * 5.7, center + direction * 8.0], stroke);
                }
            }

            Self::New => {
                path(&[
                    (13., 17.),
                    (3., 17.),
                    (3., 1.),
                    (10., 1.),
                    (15., 6.),
                    (15., 10.),
                ]);
                path(&[(10., 1.), (10., 6.), (15., 6.)]);
                path(&[(10., 14.), (18., 14.)]);
                path(&[(14., 10.), (14., 18.)]);
            }
            Self::Open => {
                path(&[(1., 15.), (1., 4.), (7., 4.), (9., 6.), (16., 6.)]);
                path(&[(1., 15.), (4., 8.), (18., 8.), (15., 15.), (1., 15.)]);
            }
            Self::Save => {
                path(&[
                    (2., 1.),
                    (13., 1.),
                    (17., 5.),
                    (17., 17.),
                    (2., 17.),
                    (2., 1.),
                ]);
                path(&[(5., 1.), (5., 6.), (12., 6.), (12., 1.)]);
                path(&[(6., 17.), (6., 11.), (13., 11.), (13., 17.)]);
            }
            Self::Publish => {
                path(&[(9., 16.), (9., 4.)]);
                path(&[(4., 9.), (9., 4.), (14., 9.)]);
                path(&[(3., 18.), (15., 18.)]);
            }
            Self::Validate => {
                path(&[
                    (9., 1.),
                    (16., 4.),
                    (16., 9.),
                    (13., 14.),
                    (9., 17.),
                    (5., 14.),
                    (2., 9.),
                    (2., 4.),
                    (9., 1.),
                ]);
                path(&[(5.5, 9.), (8., 11.5), (12.5, 7.)]);
            }
            Self::Import => {
                path(&[(2., 10.), (2., 16.), (16., 16.), (16., 10.)]);
                path(&[(9., 1.), (9., 12.)]);
                path(&[(5., 8.), (9., 12.), (13., 8.)]);
            }
            Self::Go | Self::LiveGo => {
                path(&[(2., 9.), (16., 9.)]);
                path(&[(10., 3.), (16., 9.), (10., 15.)]);
            }
            Self::LivePlayback | Self::LiveResume => {
                path(&[(1., 3.), (17., 3.), (17., 14.), (1., 14.), (1., 3.)]);
                path(&[(5., 17.), (13., 17.)]);
                path(&[(7., 6.), (12., 8.5), (7., 11.), (7., 6.)]);
            }
            Self::Play => {
                path(&[(5., 2.), (15., 9.), (5., 16.), (5., 2.)]);
            }
            Self::Pause | Self::LivePause => {
                path(&[(6., 3.), (6., 15.)]);
                path(&[(12., 3.), (12., 15.)]);
            }
            Self::Stop | Self::LiveStop => {
                path(&[(4., 4.), (14., 4.), (14., 14.), (4., 14.), (4., 4.)]);
            }
            Self::MediaPanel | Self::InspectorPanel | Self::TimelinePanel => {
                path(&[(1., 3.), (17., 3.), (17., 15.), (1., 15.), (1., 3.)]);
                match self {
                    Self::MediaPanel => path(&[(6., 3.), (6., 15.)]),
                    Self::InspectorPanel => path(&[(12., 3.), (12., 15.)]),
                    _ => path(&[(1., 10.), (17., 10.)]),
                };
            }
            Self::ResetLayout => {
                path(&[
                    (2., 8.),
                    (2., 13.),
                    (5., 16.),
                    (13., 16.),
                    (16., 13.),
                    (16., 6.),
                    (13., 3.),
                    (3., 3.),
                ]);
                path(&[(6., 0.), (3., 3.), (6., 6.)]);
            }
            Self::Split => {
                path(&[(8., 4.), (1., 4.), (1., 14.), (8., 14.)]);
                path(&[(10., 4.), (17., 4.), (17., 14.), (10., 14.)]);
                path(&[(9., 1.), (9., 17.)]);
            }
            Self::AddTrack => {
                path(&[(1., 5.), (11., 5.)]);
                path(&[(1., 10.), (11., 10.)]);
                path(&[(1., 15.), (11., 15.)]);
                path(&[(15., 6.), (15., 12.)]);
                path(&[(12., 9.), (18., 9.)]);
            }
            Self::DeleteCue => {
                path(&[(2., 5.), (16., 5.)]);
                path(&[(6., 3.), (6., 2.), (12., 2.), (12., 3.)]);
                path(&[(4., 5.), (5., 16.), (13., 16.), (14., 5.)]);
                path(&[(7., 8.), (8., 13.)]);
                path(&[(11., 8.), (10., 13.)]);
            }
            Self::Undo => {
                path(&[(7., 3.), (2., 8.), (7., 13.)]);
                path(&[(2., 8.), (14., 8.), (17., 11.), (17., 15.)]);
            }
            Self::Redo => {
                path(&[(11., 3.), (16., 8.), (11., 13.)]);
                path(&[(16., 8.), (4., 8.), (1., 11.), (1., 15.)]);
            }
            Self::History => {
                painter.circle_stroke(center, 7.0, stroke);
                path(&[(9., 4.), (9., 9.), (13., 11.)]);
            }
            Self::First | Self::Previous => {
                path(&[(12., 3.), (6., 9.), (12., 15.)]);
                if matches!(self, Self::First) {
                    path(&[(3., 3.), (3., 15.)]);
                }
            }
            Self::Next | Self::Last => {
                path(&[(6., 3.), (12., 9.), (6., 15.)]);
                if matches!(self, Self::Last) {
                    path(&[(15., 3.), (15., 15.)]);
                }
            }
        }
    }
}
