use serde::Deserialize;

use crate::ids::{MatadorId, ServerId};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct RegisteredCommand {
    pub id: MatadorId,
    #[serde(default)]
    pub server_id: Option<ServerId>,
}
