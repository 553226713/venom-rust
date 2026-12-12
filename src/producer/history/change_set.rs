#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeSet {
    pub identity: bool,
    pub assets: bool,
    pub folders: bool,
    pub layers: bool,
    pub stage: bool,
    pub settings: bool,
}

impl ChangeSet {
    pub fn any(self) -> bool {
        self.identity || self.assets || self.folders || self.layers || self.stage || self.settings
    }

    pub fn affects_assets(self) -> bool {
        self.assets || self.folders
    }
}
