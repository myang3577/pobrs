//! Failures of a download from a build site or an upload to it.

/// The reason a download or an upload of a build failed.
#[derive(Debug, thiserror::Error)]
pub enum TransferError {
    /// The site could not be reached.
    #[error(transparent)]
    Request(#[from] ureq::Error),
    /// The Windows HTTP transport failed.
    #[cfg(windows)]
    #[error("the request failed: {0}")]
    SystemRequest(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The response could not be read.
    #[error("couldn't read the site's response: {0}")]
    Read(#[source] std::io::Error),
    /// The response exceeded the build code size limit.
    #[error("response is too large to be a build")]
    TooLarge,
    /// The response had no body.
    #[error("the site returned an empty response")]
    Empty,
    /// The response was not UTF-8 text.
    #[error("response isn't valid UTF-8 text")]
    Encoding,
    /// A redirect points outside the supported build sites.
    #[error("redirected to an unsupported site")]
    RedirectSite,
    /// The transfer exceeded its time limit.
    #[error("request timed out")]
    Timeout,
    /// The redirect destination could not be parsed.
    #[error("site returned an invalid redirect")]
    InvalidRedirect,
    /// The build is no longer available at the site.
    #[error("build not found on this site")]
    BuildMissing,
    /// The site returned an unexpected HTTP status.
    #[error("site returned HTTP {0}")]
    Status(u16),
    /// The download exceeded its redirect limit.
    #[error("too many redirects")]
    RedirectLimit,
    /// The answer of the site's API is not JSON.
    #[error("couldn't read the site's answer: {0}")]
    InvalidAnswer(#[source] serde_json::Error),
    /// The site's API reported an error.
    #[error("the site reported an error: {0}")]
    Site(String),
    /// The build page has nothing to import.
    #[error("this page has no build code and no build planner files")]
    NoBuildData,
    /// The site did not make the build planner file of a variant.
    #[error("the site couldn't export variant {0} of this build")]
    Variant(usize),
    /// The answer to an upload is not the ID of a build.
    #[error("site didn't return a build link")]
    InvalidBuildId,
}
