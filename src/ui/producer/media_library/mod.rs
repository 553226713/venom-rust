mod action;
mod asset_details;
mod chrome;
mod drag;
mod filter;
mod folder_editor;
pub(crate) mod format;
mod grid;
mod posters;
mod tile;

use std::collections::BTreeSet;

use eframe::egui;
use venom::{
    asset_manager::ProjectAssetStore, model::ProjectAsset, producer::Document, project_file,
};

use super::{media_import_progress::MediaImportProgress, theme};
pub use action::MediaAction;
pub use drag::MediaDrag;
use filter::{FolderFilter, MediaFilter, MediaSort, MediaStatusFilter};
use folder_editor::FolderEditor;
use posters::Posters;

#[derive(Default)]
pub struct MediaLibrary {
    selected: BTreeSet<String>,
    anchor: Option<String>,
    query: String,
    filter: MediaFilter,
    sort: MediaSort,
    folder: FolderFilter,
    folders: FolderEditor,
    posters: Posters,
    reveal: Option<String>,
    selection_event: Option<Vec<String>>,
}

impl MediaLibrary {
    pub fn reveal(&mut self, id: String) {
        self.selected.clear();
        self.selected.insert(id.clone());
        self.anchor = Some(id.clone());
        self.query.clear();
        self.filter.clear();
        self.folder = FolderFilter::All;
        self.reveal = Some(id);
        self.selection_event = Some(self.selected.iter().cloned().collect());
    }

    pub fn take_selection_event(&mut self) -> Option<Vec<String>> {
        self.selection_event.take()
    }

    pub fn poster(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        asset: &ProjectAsset,
    ) -> Option<egui::TextureHandle> {
        self.posters.collect(ctx);
        let store = ProjectAssetStore::new(document.path()).ok();
        let path = project_file::asset_path(document.path(), asset);
        let poster_path = store.as_ref().and_then(|store| {
            asset
                .content
                .content_id()
                .and_then(|id| store.poster_path(id).ok())
        });
        self.posters
            .texture(ctx, asset, &path, poster_path.as_deref())
            .cloned()
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        enabled: bool,
        importing: Option<&MediaImportProgress>,
    ) -> Vec<MediaAction> {
        let mut actions = Vec::new();
        self.prune_selection(document);
        self.prune_filter(document);
        self.chrome(ui, document, enabled, importing, &mut actions);

        let filtered = self.filtered(document);
        self.posters.collect(ui.ctx());

        self.draw_grid(ui, document, &filtered, enabled, &mut actions);
        actions
    }

    fn filtered<'a>(&self, document: &'a Document) -> Vec<&'a ProjectAsset> {
        let project = document.project();
        let mut assets: Vec<_> = project
            .assets
            .iter()
            .filter(|asset| match &self.folder {
                FolderFilter::All => true,
                FolderFilter::Uncategorized => asset.folder_id.is_none(),
                FolderFilter::Folder(id) => asset.folder_id.as_ref() == Some(id),
            })
            .filter(|asset| {
                self.filter.categories.is_empty()
                    || self.filter.categories.contains(&asset.category())
            })
            .filter(|asset| {
                self.filter.tags.is_empty()
                    || asset.tags.iter().any(|tag| self.filter.tags.contains(tag))
            })
            .filter(|asset| match self.filter.status {
                MediaStatusFilter::All => true,
                MediaStatusFilter::Issues => document
                    .asset_status(&asset.id)
                    .is_some_and(|status| status.health.has_issue()),
                MediaStatusFilter::Unused => document
                    .asset_status(&asset.id)
                    .is_none_or(|status| !status.is_used()),
            })
            .filter(|asset| {
                let folder = asset
                    .folder_id
                    .as_deref()
                    .and_then(|id| project.asset_folder(id))
                    .map(|folder| folder.name.as_str());
                asset.matches_query(&self.query, folder)
            })
            .collect();
        assets.sort_by(|left, right| match self.sort {
            MediaSort::Name => left
                .display_name()
                .to_lowercase()
                .cmp(&right.display_name().to_lowercase()),
            MediaSort::Size => right.size_bytes.cmp(&left.size_bytes),
            MediaSort::Duration => right.duration().cmp(&left.duration()),
        });
        assets
    }

    fn prune_selection(&mut self, document: &Document) {
        let project = document.project();
        self.selected
            .retain(|id| project.assets.iter().any(|asset| &asset.id == id));
        if self
            .anchor
            .as_ref()
            .is_some_and(|id| !project.assets.iter().any(|asset| &asset.id == id))
        {
            self.anchor = None;
        }
        if let FolderFilter::Folder(id) = &self.folder
            && project.asset_folder(id).is_none()
        {
            self.folder = FolderFilter::All;
        }
    }

    fn prune_filter(&mut self, document: &Document) {
        let project = document.project();
        let categories: BTreeSet<_> = project.assets.iter().map(ProjectAsset::category).collect();
        self.filter
            .categories
            .retain(|category| categories.contains(category));
        let tags: BTreeSet<_> = project
            .assets
            .iter()
            .flat_map(|asset| asset.tags.iter().cloned())
            .collect();
        self.filter.tags.retain(|tag| tags.contains(tag));
    }

    fn select(&mut self, ui: &egui::Ui, filtered: &[&ProjectAsset], id: &str) {
        let modifiers = ui.input(|input| input.modifiers);
        if modifiers.shift
            && let Some(anchor) = &self.anchor
            && let (Some(start), Some(end)) = (
                filtered.iter().position(|asset| &asset.id == anchor),
                filtered.iter().position(|asset| asset.id == id),
            )
        {
            let (start, end) = (start.min(end), start.max(end));
            if !modifiers.command {
                self.selected.clear();
            }
            self.selected
                .extend(filtered[start..=end].iter().map(|asset| asset.id.clone()));
            self.selection_event = Some(self.selected.iter().cloned().collect());
            return;
        }
        if modifiers.command {
            if !self.selected.remove(id) {
                self.selected.insert(id.to_owned());
            }
            self.anchor = Some(id.to_owned());
            self.selection_event = Some(self.selected.iter().cloned().collect());
            return;
        }
        self.selected.clear();
        self.selected.insert(id.to_owned());
        self.anchor = Some(id.to_owned());
        self.selection_event = Some(self.selected.iter().cloned().collect());
    }
}
