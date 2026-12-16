//! Paquets de ressources : la logique est dans services/packages.rs.
use crate::*;
#[cfg(test)]
use serde_json::json;
use std::time::Duration;
pub(crate) use crate::services::packages::*;
mod dialog;
pub(crate) use self::dialog::choose;
