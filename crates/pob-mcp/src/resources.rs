//! The build XML of each open session as an MCP resource: `pobrs://session/<id>/build.xml`.

use pob_session::{SessionId, Sessions};
use rmcp::ErrorData as McpError;
use rmcp::model::{ListResourcesResult, ReadResourceResult, Resource, ResourceContents};

const URI_PREFIX: &str = "pobrs://session/";
const URI_SUFFIX: &str = "/build.xml";
const MIME_TYPE: &str = "application/xml";

/// The URI of the build XML of the session `id`.
pub(crate) fn build_uri(id: SessionId) -> String {
    format!("{URI_PREFIX}{id}{URI_SUFFIX}")
}

/// The session of the build URI `uri`. `None` when `uri` is not a build URI.
pub(crate) fn session_of(uri: &str) -> Option<SessionId> {
    uri.strip_prefix(URI_PREFIX)?
        .strip_suffix(URI_SUFFIX)?
        .parse()
        .ok()
}

/// The build resource of each open session.
pub(crate) fn list(sessions: &Sessions) -> ListResourcesResult {
    ListResourcesResult::with_all_items(
        sessions
            .list()
            .into_iter()
            .map(|entry| {
                Resource::new(build_uri(entry.id), format!("{}{URI_SUFFIX}", entry.id))
                    .with_description(format!(
                        "Build XML for session `{}` in Path of Building format; updates whenever \
                         the build changes.",
                        entry.id
                    ))
                    .with_mime_type(MIME_TYPE)
            })
            .collect(),
    )
}

/// Reads the build XML of the resource `uri`.
///
/// # Errors
///
/// Returns an error if no open session has the resource, or the build cannot be exported.
pub(crate) fn read(sessions: &Sessions, uri: &str) -> Result<ReadResourceResult, McpError> {
    let session = session_of(uri)
        .and_then(|id| sessions.get(&id))
        .ok_or_else(|| {
            McpError::resource_not_found(
                format!(
                    "no open session matches resource `{uri}`; call `resources/list` to see \
                     available resources"
                ),
                None,
            )
        })?;
    let xml = session
        .export_build()
        .map_err(|error| McpError::internal_error(error.to_string(), None))?
        .xml;
    Ok(ReadResourceResult::new(vec![
        ResourceContents::text(xml, uri).with_mime_type(MIME_TYPE),
    ]))
}

/// Fails when `uri` is not a build URI, so that a client does not wait for updates that never
/// come.
///
/// # Errors
///
/// Returns an invalid-params error that names the URI form.
pub(crate) fn require_build_uri(uri: &str) -> Result<(), McpError> {
    session_of(uri).map(|_| ()).ok_or_else(|| {
        McpError::invalid_params(
            format!(
                "`{uri}` is not a valid pobrs resource URI (expected format: \
                 `{URI_PREFIX}w1{URI_SUFFIX}`)"
            ),
            None,
        )
    })
}
