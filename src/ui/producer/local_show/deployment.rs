use super::*;
use crate::output_routing::{LOCAL_RUNNER_ID, layout};
use venom::{
    asset_manager::AssetPublisher,
    director::prepare_revision,
    model::{Project, Show},
};

#[derive(Serialize, Deserialize)]
pub(super) enum Deployment {
    Draft {
        revision: Option<u64>,
        project: Box<Project>,
        path: PathBuf,
        audio: bool,
    },
    Saved {
        source: String,
    },
}
impl Deployment {
    pub fn from_document(doc: Document, audio: bool, revision: Option<u64>) -> Self {
        Self::Draft {
            revision,
            project: Box::new(doc.project().clone()),
            path: doc.path().to_owned(),
            audio,
        }
    }
    pub fn saved(source: String) -> io::Result<Self> {
        valid_id(&source)?;
        Ok(Self::Saved { source })
    }
    pub fn prepare(self, id: &str) -> io::Result<(String, Show, bool, String)> {
        let (name, show, audio, source) = match self {
            Self::Draft {
                revision,
                project,
                path,
                audio,
            } => {
                let name = project.name.clone();
                let revision = match revision {
                    Some(r) => r,
                    None => {
                        AssetPublisher::new(&path)?
                            .publish_project(&project)?
                            .revision
                    }
                };
                let show = prepare_revision(&project, &path, &root()?.join("cache"), revision)?;
                write(&format!("{id}/show.json"), &(&name, &show, audio))?;
                (name, show, audio, id.to_owned())
            }
            Self::Saved { source } => {
                valid_id(&source)?;
                let (name, show, audio): (String, Show, bool) =
                    read(&format!("{source}/show.json"))?
                        .ok_or_else(|| io::Error::other(tr("No deployed show")))?;
                (name, show, audio, source)
            }
        };
        let program = show
            .timeline
            .program
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("No deployed show")))?;
        let bindings = layout::read(&layout::config_path(&program.project_id, LOCAL_RUNNER_ID)?)?;
        if !program
            .stage
            .outputs
            .iter()
            .any(|output| bindings.contains_key(&output.id))
            && !Devices::load()?
                .runners()
                .iter()
                .any(|(_, required)| *required)
        {
            return Err(io::Error::other(tr(
                "Assign a physical or virtual screen in Stage and save before going live.",
            )));
        }
        Ok((name, show, audio, source))
    }
}
