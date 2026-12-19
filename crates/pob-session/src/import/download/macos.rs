//! Use `URLSession` to apply macOS proxy settings, including automatic proxy configuration.

use std::io::Cursor;
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use foundation::network::{
    DelegateQueue, ErrorCategory, Event, NetworkError, Request, Response, Session, SessionConfig,
};

use super::{Answer, DownloadError, MAX_BYTES, USER_AGENT, system_error};

pub(super) fn https_get(url: &str, deadline: Instant) -> Result<Answer, DownloadError> {
    let time_left = || deadline.saturating_duration_since(Instant::now());
    let time_limit = time_left();
    let queue = DelegateQueue::new("pobrs.build-download").map_err(system_error)?;
    let session = Session::new(
        &queue,
        &SessionConfig {
            idle_timeout: time_limit,
            resource_timeout: time_limit,
            ..SessionConfig::default()
        },
    )
    .map_err(system_error)?;
    let mut request = Request::new(url);
    request
        .headers
        .push(("User-Agent".to_owned(), USER_AGENT.to_owned()));
    let (sender, events) = sync_channel(1);
    let task = session
        .data_task(&request, move |event| {
            let _ = sender.send(event);
        })
        .map_err(system_error)?;
    task.resume();
    let answer = read_events(&events, time_left);
    drop(events);
    session.invalidate_and_cancel();
    answer
}

fn read_events(
    events: &Receiver<Event>,
    time_left: impl Fn() -> Duration,
) -> Result<Answer, DownloadError> {
    let mut response = None;
    let mut bytes = Vec::new();
    loop {
        let remaining = time_left();
        if remaining.is_zero() {
            return Err(DownloadError::Timeout);
        }
        match events.recv_timeout(remaining) {
            Ok(Event::Redirect {
                response, decision, ..
            }) => {
                decision.refuse();
                return Ok(answer(response, bytes));
            }
            Ok(Event::Response(response)) if response.status != 200 => {
                return Ok(answer(response, bytes));
            }
            Ok(Event::Response(head)) => response = Some(head),
            Ok(Event::Data(data)) => {
                if bytes.len().saturating_add(data.len()) > MAX_BYTES {
                    return Err(DownloadError::TooLarge);
                }
                bytes.extend(data);
            }
            Ok(Event::Complete(result)) => {
                result.map_err(network_error)?;
                return response
                    .map(|head| answer(head, bytes))
                    .ok_or(DownloadError::Empty);
            }
            Ok(_) => (),
            Err(RecvTimeoutError::Timeout) => return Err(DownloadError::Timeout),
            Err(error) => return Err(system_error(error)),
        }
    }
}

fn network_error(error: NetworkError) -> DownloadError {
    if error.category() == ErrorCategory::Timeout {
        DownloadError::Timeout
    } else {
        system_error(error)
    }
}

fn answer(response: Response, bytes: Vec<u8>) -> Answer {
    let location = response
        .headers
        .into_iter()
        .find_map(|(name, value)| name.eq_ignore_ascii_case("location").then_some(value));
    Answer {
        status: response.status,
        location,
        body: Box::new(Cursor::new(bytes)),
    }
}

#[cfg(test)]
mod tests;
