use std::io;

use crate::model::{SectionEnd, ShowSection};

use super::{EditCommand, EditContext, EditLabel};

pub enum SectionEdit {
    Add(u64),
    Update(ShowSection),
    Delete(String),
}

impl SectionEdit {
    pub(super) fn apply_to(self, sections: &mut Vec<ShowSection>, duration: u64) -> io::Result<()> {
        let index = |id: &str| {
            sections
                .iter()
                .position(|section| section.id == id)
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Section no longer exists"))
        };
        let section = match self {
            Self::Add(start_frame) => ShowSection {
                id: uuid::Uuid::new_v4().to_string(),
                name: format!("Section at {start_frame}"),
                start_frame,
                end: SectionEnd::Continue,
            },
            Self::Update(mut section) => {
                index(&section.id)?;
                section.name = section.name.trim().to_owned();
                section
            }
            Self::Delete(id) => {
                sections.remove(index(&id)?);
                return Ok(());
            }
        };
        if section.name.is_empty() || section.name.chars().any(char::is_control) {
            return Err(invalid("Enter a section name"));
        }
        if section.start_frame >= duration {
            return Err(invalid("Place the section start within the programme"));
        }
        if sections
            .iter()
            .any(|other| other.id != section.id && other.start_frame == section.start_frame)
        {
            return Err(invalid("A section already starts at this frame"));
        }
        if let Ok(existing) = index(&section.id) {
            sections[existing] = section;
        } else {
            sections.push(section);
        }
        sections.sort_by_key(|section| section.start_frame);
        Ok(())
    }
}

impl EditCommand for SectionEdit {
    type Output = ();

    fn label(&self) -> EditLabel {
        EditLabel::new(match self {
            Self::Add(_) => "Add section",
            Self::Update(_) => "Update section",
            Self::Delete(_) => "Delete section",
        })
    }

    fn apply(
        self,
        project: &mut crate::model::Project,
        _context: &EditContext<'_>,
    ) -> io::Result<()> {
        let duration = project.duration_frames();
        self.apply_to(&mut project.timeline_settings.sections, duration)
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
