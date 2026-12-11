use std::io;

use crate::local_settings;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    En,
    ZhCn,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::ZhCn, Self::En];

    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::ZhCn => "简体中文",
        }
    }

    pub fn load() -> io::Result<Self> {
        Ok(
            local_settings::read(&local_settings::file("language.json")?)?
                .unwrap_or_else(Self::system_default),
        )
    }

    pub fn save(self) -> io::Result<()> {
        local_settings::write(&local_settings::file("language.json")?, &self)
    }

    pub fn system_default() -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()));
        if locale
            .as_deref()
            .is_some_and(|locale| locale.split(['-', '_', '.', '@']).next() == Some("zh"))
        {
            Self::ZhCn
        } else {
            Self::En
        }
    }
}
