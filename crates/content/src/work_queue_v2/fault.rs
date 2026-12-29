//! Exact worker fault conversion for both authoring and checked execution.
use super::{WorkQueueError, WorkQueueId, WorkQueueSpecV2};
use crate::Event;

fn invalid(path: &str, message: &str) -> WorkQueueError {
    WorkQueueError {
        path: path.into(),
        message: message.into(),
    }
}
fn millis(seconds: f64, min: u64, max: u64, path: &str) -> Result<u64, WorkQueueError> {
    let candidate = (seconds * 1000.0).round();
    if !seconds.is_finite()
        || seconds.is_sign_negative()
        || !candidate.is_finite()
        || candidate < min as f64
        || candidate > max as f64
        || seconds != candidate / 1000.0
    {
        return Err(invalid(
            path,
            "Use exact unsigned integer milliseconds within the bounds.",
        ));
    }
    Ok(candidate as u64)
}
impl WorkQueueSpecV2 {
    pub fn fault(&self, event: &Event) -> Result<(&WorkQueueId, u64, u64), WorkQueueError> {
        let Event::Fail {
            at,
            part: Some(worker),
            zone: None,
            duration: Some(duration),
        } = event
        else {
            return Err(invalid(
                "event",
                "Use a worker failure with an explicit duration and no zone.",
            ));
        };
        let worker = self
            .bindings
            .worker_ids
            .iter()
            .find(|id| id.as_str() == worker)
            .ok_or_else(|| invalid("event.part", "Use an exact bound worker ID."))?;
        Ok((
            worker,
            millis(*at, 0, self.horizon_ms, "event.at")?,
            millis(*duration, 1, 60_000, "event.duration")?,
        ))
    }
}
