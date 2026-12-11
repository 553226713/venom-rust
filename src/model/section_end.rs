#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionEnd {
    #[default]
    Continue,
    WaitForGo,
    LoopUntilGo,
}
