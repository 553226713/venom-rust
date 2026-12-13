use super::{
    frame_texture::FrameTexture, scene_blend::SceneBlend, shape_mask::OutputMask,
    test_pattern::TestPatternTexture,
};

#[derive(Default)]
pub(super) struct OutputTextures {
    pub blend: SceneBlend,
    pub textures: Vec<FrameTexture>,
    pub content_pattern: TestPatternTexture,
    pub calibration_pattern: TestPatternTexture,
    pub masks: OutputMask,
}
