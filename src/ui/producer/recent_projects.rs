use std::{fs, io, path::Path};

use venom::{local_settings, producer::Document};

use super::recent_project::RecentProject;

const HISTORY_FILE: &str = "recent-projects.json";

#[derive(Default)]
pub struct RecentProjects {
    entries: Vec<RecentProject>,
}

impl RecentProjects {
    pub fn load() -> io::Result<Self> {
        let entries =
            local_settings::read(&local_settings::file(HISTORY_FILE)?)?.unwrap_or_default();
        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[RecentProject] {
        &self.entries
    }

    pub fn remember(&mut self, document: &Document) -> io::Result<()> {
        let path =
            fs::canonicalize(document.path()).unwrap_or_else(|_| document.path().to_path_buf());
        let entry = RecentProject {
            path,
            name: document.project().name.clone(),
        };
        if self.entries.first() == Some(&entry) {
            return Ok(());
        }
        let mut updated = self.entries.clone();
        updated.retain(|recent| recent.path != entry.path);
        updated.insert(0, entry);
        self.replace(updated)
    }

    pub fn remove(&mut self, path: &Path) -> io::Result<()> {
        let mut updated = self.entries.clone();
        updated.retain(|entry| entry.path != path);
        self.replace(updated)
    }

    fn replace(&mut self, entries: Vec<RecentProject>) -> io::Result<()> {
        local_settings::write(&local_settings::file(HISTORY_FILE)?, &entries)?;
        self.entries = entries;
        Ok(())
    }
}
