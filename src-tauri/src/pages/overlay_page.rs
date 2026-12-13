use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum OverlayPage {
    Settings,
    Launchpad,
    AddPlatform,
}

impl OverlayPage {
    pub const ALL: [Self; 3] = [Self::Settings, Self::Launchpad, Self::AddPlatform];

    pub fn id(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Launchpad => "launchpad",
            Self::AddPlatform => "add-platform",
        }
    }

    pub fn named(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.id() == id)
    }
}
