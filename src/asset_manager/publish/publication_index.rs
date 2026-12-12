use super::Publication;

/// The mutable state of one project's publication queue: every retained
/// publication plus the revision that is currently broadcast.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicationIndex {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<u64>,
    #[serde(default)]
    pub publications: Vec<Publication>,
}

impl PublicationIndex {
    /// Newest first.
    pub fn newest_first(&self) -> impl Iterator<Item = &Publication> {
        self.publications.iter().rev()
    }

    pub fn get(&self, revision: u64) -> Option<&Publication> {
        self.publications
            .iter()
            .find(|publication| publication.revision == revision)
    }

    pub fn latest(&self) -> Option<&Publication> {
        self.publications.last()
    }

    pub fn insert(&mut self, publication: Publication) {
        self.publications
            .retain(|existing| existing.revision != publication.revision);
        self.publications.push(publication);
        self.publications
            .sort_by_key(|publication| publication.revision);
    }

    pub fn remove(&mut self, revision: u64) -> Option<Publication> {
        let position = self
            .publications
            .iter()
            .position(|publication| publication.revision == revision)?;
        Some(self.publications.remove(position))
    }

    pub fn normalize(&mut self) {
        self.publications
            .sort_by_key(|publication| publication.revision);
        self.publications
            .dedup_by_key(|publication| publication.revision);
    }
}
