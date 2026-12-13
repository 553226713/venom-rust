pub enum MediaAction {
    Import,
    CancelImport,
    Append(String),
    Relink(String),
    Replace(String),
    Copy(String),
    Paste,
    Rename {
        id: String,
        name: String,
    },
    Remove {
        ids: Vec<String>,
    },
    Move {
        ids: Vec<String>,
        folder: Option<String>,
    },
    SetTags {
        id: String,
        tags: Vec<String>,
    },
    CreateFolder(String),
    RenameFolder {
        id: String,
        name: String,
    },
    DeleteFolder(String),
    Verify,
    RelinkFolder,
    Collect,
    Clean,
    Publish,
}
