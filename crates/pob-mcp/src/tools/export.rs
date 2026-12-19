//! The export of a build as a share code and XML.

use schemars::JsonSchema;
use serde::Serialize;

use super::{SessionRead, ToolResult, Tools};

/// A build in the formats of Path of Building.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct ExportedBuild {
    /// Share code, which Path of Building and pobrs import.
    pub(crate) share_code: String,
    /// Build XML.
    pub(crate) xml: String,
}

impl Tools {
    /// The share code and the XML of the build of the session `id`.
    pub(crate) fn export_build(&self, id: &str) -> ToolResult<SessionRead<ExportedBuild>> {
        self.read(id, |session| {
            let exported = session.export_build()?;
            Ok(ExportedBuild {
                share_code: exported.share_code,
                xml: exported.xml,
            })
        })
    }
}
