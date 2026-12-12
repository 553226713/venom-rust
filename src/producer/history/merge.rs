#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MergeKey(String);

impl MergeKey {
    pub fn new(scope: impl Into<String>, field: &str) -> Self {
        Self(format!("{}\u{0}{field}", scope.into()))
    }
}
