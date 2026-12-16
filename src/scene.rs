//! Scènes : la logique est dans services/scene_rules.rs, réexportée ici.
pub use crate::services::scene_rules::*;
pub use crate::services::gameplay;
pub use crate::services::classes;
pub use crate::services::groups;
pub use crate::services::hierarchy;
#[cfg(test)]
mod tests;
