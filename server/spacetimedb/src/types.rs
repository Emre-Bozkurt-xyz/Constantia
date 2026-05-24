use spacetimedb::SpacetimeType;

#[derive(SpacetimeType, Clone, Debug)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3 {
    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }
}

#[derive(SpacetimeType, Clone, Debug, PartialEq)]
pub enum SpaceKind {
    App,
    SocialHub,
    Dungeon,
    DungeonFloor,
    Minigame,
}

#[derive(SpacetimeType, Clone, Debug, PartialEq)]
pub enum InstanceLifecycle {
    Active,
    Closing,
    Closed,
}

#[derive(SpacetimeType, Clone, Debug, PartialEq)]
pub enum AdminRole {
    Owner,
    Developer,
    Moderator,
}

#[derive(SpacetimeType, Clone, Debug)]
pub enum Frequency {
    Once,
    Daily,
    Weekly,
    Monthly,
}
