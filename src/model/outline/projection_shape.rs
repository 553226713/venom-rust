use super::Outline;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectionShape {
    pub id: String,
    pub name: String,
    pub outline: Outline,
    #[serde(default)]
    pub feather: u16,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub keep_inside: bool,
    #[serde(default = "crate::model::default_true")]
    pub visible: bool,
}

impl ProjectionShape {
    pub const STAGE_UNITS_PER_PIXEL: f64 = 16.0;
    pub const OUTPUT_UNITS: f64 = 10_000.0;
    pub const MAX_FEATHER: u16 = 128;

    pub fn validate(&self) -> std::io::Result<()> {
        if self.id.is_empty()
            || self.name.trim().is_empty()
            || self.feather > Self::MAX_FEATHER
            || !self.outline.validate()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Enter a name and draw a valid closed outline",
            ));
        }
        Ok(())
    }
}
