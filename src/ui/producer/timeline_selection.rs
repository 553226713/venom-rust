use venom::model::Project;

#[derive(Default)]
pub struct TimelineSelection {
    ids: Vec<String>,
    primary: Option<String>,
}

impl TimelineSelection {
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    pub fn primary(&self) -> Option<&str> {
        self.primary.as_deref()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.ids.iter().any(|selected| selected == id)
    }

    pub fn select_one(&mut self, id: Option<String>) {
        self.ids = id.iter().cloned().collect();
        self.primary = id;
    }

    pub fn reconcile(&mut self, project: &Project) {
        if !self.ids.is_empty() {
            self.ids = project.expand_cue_groups(self.ids.iter().map(String::as_str));
            if self.primary.as_deref().is_none_or(|id| !self.contains(id)) {
                self.primary = self.ids.first().cloned();
            }
        }
    }

    pub fn click(&mut self, project: &Project, id: &str, toggle: bool) {
        if !toggle {
            self.select_one(Some(id.into()));
            self.reconcile(project);
            return;
        }
        let group = project.expand_cue_groups([id]);
        if self.contains(id) {
            self.ids.retain(|cue| !group.contains(cue));
            if self.primary.as_ref().is_some_and(|cue| group.contains(cue)) {
                self.primary = self.ids.first().cloned();
            }
        } else {
            self.ids.extend(group);
            self.primary = Some(id.into());
        }
    }

    pub fn forward(&mut self, project: &Project, frame: u64, track: Option<&str>) {
        let hits = project
            .layers
            .iter()
            .filter(|layer| track.is_none_or(|id| layer.id == id))
            .flat_map(|layer| {
                let first = layer.cues.partition_point(|cue| cue.start_frame < frame);
                &layer.cues[first..]
            })
            .map(|cue| cue.id.clone())
            .collect();
        self.marquee(project, &[], hits);
    }

    pub fn marquee(&mut self, project: &Project, baseline: &[String], hits: Vec<String>) {
        self.ids = project.expand_cue_groups(baseline.iter().chain(&hits).map(String::as_str));
        self.primary = self.ids.first().cloned();
    }
}
