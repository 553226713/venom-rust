use std::num::NonZeroU32;

use super::StageOutput;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub width: NonZeroU32,
    pub height: NonZeroU32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<crate::model::ProjectionShape>,
    /// Authoring cameras from an earlier build. Accepted when opening old
    /// projects, never written back.
    #[doc(hidden)]
    #[serde(rename = "cameras", default, skip_serializing)]
    pub legacy_cameras: Vec<serde_json::Value>,
    pub outputs: Vec<StageOutput>,
}

impl Stage {
    pub fn contains(&self, output: &StageOutput) -> bool {
        if output.projector.as_ref().is_some_and(|p| p.enabled) {
            return output.width.get() <= 16384
                && output.height.get() <= 16384
                && output.x.checked_add(output.width.get()).is_some()
                && output.y.checked_add(output.height.get()).is_some();
        }
        u64::from(output.x) + u64::from(output.width.get()) <= u64::from(self.width.get())
            && u64::from(output.y) + u64::from(output.height.get()) <= u64::from(self.height.get())
    }
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            width: NonZeroU32::new(1920).unwrap(),
            height: NonZeroU32::new(1080).unwrap(),
            surfaces: Vec::new(),
            legacy_cameras: Vec::new(),
            outputs: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::model::Project;

    #[test]
    fn legacy_cameras_are_ignored_and_not_saved() {
        let mut value: serde_json::Value =
            serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
        value["stage"]["cameras"] = serde_json::json!([{
            "id": "old-camera",
            "name": "Camera 1",
            "position": [0.0, 2.0, 8.0],
            "target": [0.0, 1.0, 0.0],
            "visible": true
        }]);
        let project: Project = serde_json::from_value(value).unwrap();
        assert_eq!(project.stage.legacy_cameras.len(), 1);
        assert!(!serde_json::to_string(&project).unwrap().contains("cameras"));
    }
}
