use std::path::Path;

pub struct EditContext<'a> {
    pub project_path: &'a Path,
}

impl EditContext<'_> {
    pub fn path(&self) -> &Path {
        self.project_path
    }
}
