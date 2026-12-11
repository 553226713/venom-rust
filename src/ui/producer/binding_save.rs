use std::{io, path::PathBuf};

use venom::localization::message;

use crate::output_routing::{Bindings, layout};

#[derive(Clone)]
pub struct BindingSave {
    pub path: PathBuf,
    pub bindings: Bindings,
}

impl BindingSave {
    pub fn persist(&self) -> io::Result<()> {
        layout::save(&self.path, &self.bindings).map_err(|error| {
            io::Error::new(
                error.kind(),
                message(
                    "Could not save display bindings: {error}",
                    &[("error", &error)],
                ),
            )
        })
    }
}
