//! Failures of a request to the trade site.

/// The reason a trade site request failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TradeError {
    /// The site could not be reached.
    #[error("the trade site could not be reached: {0}")]
    Request(String),
    /// The site answered with an HTTP status that is not a success.
    #[error("the trade site answered with status {0}")]
    Status(u16),
    /// The answer is not the JSON that the request expects.
    #[error("the answer of the trade site could not be read")]
    BadAnswer,
    /// The site reported an error.
    #[error("the trade site reported an error: [ {code}: {message} ]")]
    Api {
        /// Code of the error.
        code: i64,
        /// Message of the error.
        message: String,
    },
    /// The site allows this search only to a player who is logged in.
    #[error("the trade site allows this search only when you log in")]
    LoginRequired,
    /// The search found no items.
    #[error("the search found no items")]
    NoResults,
    /// The address is not a search of the trade site.
    #[error("the address is not a search of the trade site")]
    InvalidUrl,
    /// The search in the address cannot be read.
    #[error("the search in the address cannot be read")]
    MalformedUrl,
    /// The user stopped the request.
    #[error("the search was canceled")]
    Canceled,
}
