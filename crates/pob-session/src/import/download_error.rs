//! Failures when downloading a shared build.

/// The reason a build download failed.
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    /// The site could not be reached.
    #[error(transparent)]
    Request(#[from] ureq::Error),
    /// The operating system’s HTTP transport failed.
    #[cfg(any(target_os = "macos", windows))]
    #[error("the download failed: {0}")]
    SystemRequest(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The response could not be read.
    #[error("the download failed: {0}")]
    Read(#[source] std::io::Error),
    /// The response exceeded the build code size limit.
    #[error("the download is too large for a build")]
    TooLarge,
    /// The response had no body.
    #[error("the site sent no data")]
    Empty,
    /// The response was not UTF-8 text.
    #[error("the download is not text")]
    Encoding,
    /// A redirect points outside the supported build sites.
    #[error("the site sent the app to an address that is not a build site")]
    RedirectSite,
    /// The download exceeded its time limit.
    #[error("the site took too long")]
    Timeout,
    /// The redirect destination could not be parsed.
    #[error("the site sent a bad redirect")]
    InvalidRedirect,
    /// The build is no longer available at the site.
    #[error("the site does not have this build")]
    BuildMissing,
    /// The site returned an unexpected HTTP status.
    #[error("the site answered with status {0}")]
    Status(u16),
    /// The download exceeded its redirect limit.
    #[error("the site sent too many redirects")]
    RedirectLimit,
}
