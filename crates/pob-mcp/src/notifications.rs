//! The notifications of the changes of the sessions for the agents that watch them: a change of
//! the build of a session updates its build resource, and a session that opens or closes changes
//! the resource list.
//!
//! A client of a protocol version before 2026-07-28 subscribes with `resources/subscribe` and
//! gets the notifications on the stream of its connection. A client of 2026-07-28 opens a
//! `subscriptions/listen` stream.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_channel::Receiver;
use pob_session::SessionChange;
use rmcp::ErrorData as McpError;
use rmcp::model::{ResourceUpdatedNotificationParam, SubscriptionFilter};
use rmcp::service::{Peer, RoleServer, SubscriptionContext, SubscriptionSendError};

use crate::resources::{build_uri, session_of};

/// What a change tells the agents.
enum Notice {
    /// The resource list changed.
    ListChanged,
    /// The resource with this URI changed.
    Updated(String),
}

impl From<&SessionChange> for Notice {
    fn from(change: &SessionChange) -> Self {
        match change {
            SessionChange::Opened(_) | SessionChange::Closed(_) => Self::ListChanged,
            SessionChange::Build { id, .. } => Self::Updated(build_uri(*id)),
        }
    }
}

/// The resource URIs that the client of a connection subscribed to with `resources/subscribe`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Subscribed(Arc<Mutex<BTreeSet<String>>>);

impl Subscribed {
    pub(crate) fn add(&self, uri: String) {
        self.uris().insert(uri);
    }

    pub(crate) fn remove(&self, uri: &str) {
        self.uris().remove(uri);
    }

    fn contains(&self, uri: &str) -> bool {
        self.uris().contains(uri)
    }

    fn uris(&self) -> MutexGuard<'_, BTreeSet<String>> {
        // An insert or a remove leaves a valid set, so a poisoned lock still holds one.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Sends each change of `changes` to the client of the connection `peer` until the connection
/// closes: a list change always, and a resource update when the client subscribed to it.
pub(crate) async fn notify_connection(
    changes: Receiver<SessionChange>,
    peer: Peer<RoleServer>,
    subscribed: Subscribed,
) {
    while let Ok(change) = changes.recv().await {
        if peer.is_transport_closed() {
            return;
        }
        // A send fails while the client has no open stream, and the client misses only that
        // notification, so a failed send does not end the loop.
        let _ = match Notice::from(&change) {
            Notice::ListChanged => peer.notify_resource_list_changed().await,
            Notice::Updated(uri) if subscribed.contains(&uri) => {
                peer.notify_resource_updated(ResourceUpdatedNotificationParam::new(uri))
                    .await
            }
            Notice::Updated(_) => Ok(()),
        };
    }
}

/// The part of the filter `requested` of a `subscriptions/listen` request that pobrs sends: the
/// resource list changes and the updates of build resources.
pub(crate) fn accepted_filter(requested: &SubscriptionFilter) -> SubscriptionFilter {
    let mut accepted = SubscriptionFilter::new();
    accepted.resources_list_changed = requested.resources_list_changed;
    accepted.resource_subscriptions = requested.resource_subscriptions.as_ref().map(|uris| {
        uris.iter()
            .filter(|uri| session_of(uri).is_some())
            .cloned()
            .collect()
    });
    accepted
}

/// Sends each change of `changes` on the `subscriptions/listen` stream of `context` until the
/// client cancels it or the stream closes.
///
/// # Errors
///
/// Never fails: the stream ends with its final result.
pub(crate) async fn listen(
    changes: Receiver<SessionChange>,
    context: SubscriptionContext,
) -> Result<(), McpError> {
    let sink = context.sink();
    loop {
        let change = tokio::select! {
            () = context.cancelled() => return Ok(()),
            change = changes.recv() => change,
        };
        let Ok(change) = change else {
            return Ok(());
        };
        // The sink refuses the notifications that the filter of the client leaves out.
        let sent = match Notice::from(&change) {
            Notice::ListChanged => sink.notify_resource_list_changed().await,
            Notice::Updated(uri) => sink.notify_resource_updated(uri).await,
        };
        if let Err(SubscriptionSendError::SubscriptionClosed | SubscriptionSendError::Service(_)) =
            sent
        {
            return Ok(());
        }
    }
}
