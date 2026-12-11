pub enum MediaAction {
    Import,
    Append(String),
    Relink(String),
    Copy(String),
    Paste,
    Rename { id: String, name: String },
}
