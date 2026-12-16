//! Sprites : la logique est dans services/sprite_rules.rs, réexportée ici.
pub use crate::services::sprite_rules::*;
pub use crate::services::sprite_animation as animation;
#[cfg(test)]
mod tests;
