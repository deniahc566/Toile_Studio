use serde::{Deserialize, Serialize};

/// A request from the frontend to change the engine state.
///
/// Wire format (JSON or a JS object): `{ "type": "<camelCase variant>", ...fields }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Command {
    /// Close the open project, if there is one, and open an empty project.
    NewProject,
}
