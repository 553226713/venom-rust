use std::{
    fs, io,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

use venom::{
    director::{LocalDirector, prepare_local_show},
    model::ShowSection,
    producer::Document,
};

use crate::output_routing::LOCAL_RUNNER_ID;

pub struct LocalShow {
    pub director: LocalDirector,
    pub sections: Vec<ShowSection>,
    runner: Child,
    cache: PathBuf,
    log: PathBuf,
}

impl LocalShow {
    pub fn start(document: Document, audio: bool) -> io::Result<Self> {
        let cache = std::env::temp_dir().join(format!("venom-live-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&cache)?;
        let result = Self::start_in(document, &cache, audio);
        if result.is_err() {
            let _ = fs::remove_dir_all(cache);
        }
        result
    }

    fn start_in(document: Document, cache: &std::path::Path, audio: bool) -> io::Result<Self> {
        let mut executable = std::env::current_exe()?;
        executable.set_file_name(format!("venom-runner{}", std::env::consts::EXE_SUFFIX));
        if !executable.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                venom::localization::message(
                    "Runner is missing at {path}",
                    &[("path", &executable.display())],
                ),
            ));
        }
        let show = prepare_local_show(document.project().clone(), document.path(), cache)?;
        let sections = document
            .project()
            .timeline_settings
            .sections
            .iter()
            .take_while(|section| section.start_frame <= show.timeline.last_frame())
            .cloned()
            .collect();
        let director = LocalDirector::start(show, LOCAL_RUNNER_ID)?;
        let log = cache.join("runner.log");
        let mut command = Command::new(executable);
        command
            .arg(LOCAL_RUNNER_ID)
            .arg(director.address().to_string())
            .arg(cache)
            .arg("--open-saved-outputs")
            .arg("--hide-dashboard")
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log)?);
        if audio {
            command.arg("--audio");
        }
        let runner = command.spawn()?;
        Ok(Self {
            director,
            sections,
            runner,
            cache: cache.to_owned(),
            log,
        })
    }

    pub fn runner_error(&mut self) -> io::Result<()> {
        if let Some(exit) = self.runner.try_wait()? {
            let details = fs::read_to_string(&self.log).unwrap_or_default();
            let reason = details
                .lines()
                .rfind(|line| !line.trim().is_empty())
                .unwrap_or_default();
            if reason.is_empty() {
                return Err(io::Error::other(venom::localization::message(
                    "Runner closed ({exit})",
                    &[("exit", &exit)],
                )));
            }
            return Err(io::Error::other(format!(
                "Runner closed ({exit}) · {reason}"
            )));
        }
        Ok(())
    }
}

impl Drop for LocalShow {
    fn drop(&mut self) {
        let _ = self.runner.kill();
        let _ = self.runner.wait();
        let _ = fs::remove_dir_all(&self.cache);
    }
}
