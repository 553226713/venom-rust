use crate::model::{StageOutput, VisualPlacement};

use super::PreviewContent;

pub struct PreviewFrame<'a> {
    pub cue_id: &'a str,
    pub surface: Option<&'a crate::model::ProjectionShape>,
    pub placement: Option<VisualPlacement>,
    pub name: &'a str,
    pub output: Option<&'a StageOutput>,
    pub gain: f32,
    pub blend_outgoing: bool,
    pub content: PreviewContent,
}
