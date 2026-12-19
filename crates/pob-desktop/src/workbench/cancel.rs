//! Background calculations that stop when their owner drops them.

use gpui::Task;
use pob_build::CancelToken;

/// A task that cancels its calculation when dropped, for example when a newer request replaces
/// it or its dialog closes. Dropping a GPUI task only stops the delivery of the result.
pub(crate) struct CancelableTask {
    cancel: CancelToken,
    _task: Task<()>,
}

impl CancelableTask {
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

impl Drop for CancelableTask {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

#[cfg(test)]
mod tests {
    use gpui::Task;
    use pob_build::CancelToken;

    use super::CancelableTask;

    #[test]
    fn dropping_the_task_cancels_its_calculation() {
        let cancel = CancelToken::new();
        let task = CancelableTask::new(cancel.clone(), Task::ready(()));
        assert!(!task.cancel_token().is_canceled());
        drop(task);
        assert!(cancel.is_canceled());
    }
}
