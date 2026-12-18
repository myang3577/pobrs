//! Background calculations that stop when their owner drops them.

use gpui::Task;
use pob_app::CancelToken;

/// A task that cancels its calculation when dropped, for example when a newer request replaces
/// it or its dialog closes. Dropping a GPUI task only stops the delivery of the result.
pub(crate) struct CancellableTask {
    cancel: CancelToken,
    _task: Task<()>,
}

impl CancellableTask {
    pub(crate) const fn new(cancel: CancelToken, task: Task<()>) -> Self {
        Self {
            cancel,
            _task: task,
        }
    }

    #[cfg(test)]
    pub(crate) const fn cancel_token(&self) -> &CancelToken {
        &self.cancel
    }
}

impl Drop for CancellableTask {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

#[cfg(test)]
mod tests {
    use gpui::Task;
    use pob_app::CancelToken;

    use super::CancellableTask;

    #[test]
    fn dropping_the_task_cancels_its_calculation() {
        let cancel = CancelToken::new();
        let task = CancellableTask::new(cancel.clone(), Task::ready(()));
        assert!(!task.cancel_token().is_cancelled());
        drop(task);
        assert!(cancel.is_cancelled());
    }
}
