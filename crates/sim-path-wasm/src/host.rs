//! Lazy Path module. The build supplies pack authority before player commands.
use crate::bootstrap::checked_pack;
use cogore_content::path::PathError;
use cogore_sim::labs::path::{CheckedPathPack, CheckedPathSession, PathRunDetail};
fn error(message: impl std::fmt::Display) -> PathError {
    PathError::at("pathBrowser", message.to_string())
}
fn text(bytes: Vec<u8>) -> Result<String, PathError> {
    String::from_utf8(bytes).map_err(error)
}
/// Constructed only by the worker's immutable build registry.
pub(super) struct PathHost {
    pack: CheckedPathPack,
    generation: u32,
    selected: Option<(String, CheckedPathSession)>,
}
impl PathHost {
    pub fn new(
        authority: &str,
        manifest: &[u8],
        index: &str,
        payload: &[u8],
        generation: u32,
    ) -> Result<Self, PathError> {
        let pack = checked_pack(
            authority.as_bytes(),
            manifest,
            index.as_bytes(),
            payload,
            generation,
        )?;
        Ok(Self {
            pack,
            generation,
            selected: None,
        })
    }
    pub fn select_level(&mut self, level: &str) -> Result<(), PathError> {
        if self.selected.is_some() {
            return Err(error("The Path level is already fixed for this host."));
        }
        let session = self.pack.session(level, self.generation)?;
        self.selected = Some((level.to_owned(), session));
        Ok(())
    }
    pub fn open(
        &mut self,
        level: &str,
        request: &str,
        path_set: &str,
    ) -> Result<String, PathError> {
        let (selected, session) = self
            .selected
            .as_mut()
            .ok_or_else(|| error("Select a checked Path level first."))?;
        if selected.as_str() != level {
            return Err(error("The Path level differs from this host."));
        }
        text(session.open(request.as_bytes(), path_set)?)
    }
    pub fn open_for_choice(
        &mut self,
        level: &str,
        request: &str,
        path_set: &str,
    ) -> Result<String, PathError> {
        let (selected, session) = self
            .selected
            .as_mut()
            .ok_or_else(|| error("Select a checked Path level first."))?;
        if selected.as_str() != level {
            return Err(error("The Path level differs from this host."));
        }
        text(session.open_for_choice(request.as_bytes(), path_set)?)
    }
    pub fn write_run_for_grade(
        &self,
        level: &str,
        request: &str,
        output: &mut dyn std::io::Write,
    ) -> Result<(), PathError> {
        let (selected, session) = self
            .selected
            .as_ref()
            .ok_or_else(|| error("Select a checked Path level first."))?;
        if selected != level {
            return Err(error("The Path level differs from this host."));
        }
        session.write_run_for_grade(request.as_bytes(), output)
    }
    #[cfg(test)]
    pub fn grade(&self, level: &str, request: &str, answer: &str) -> Result<String, PathError> {
        if answer.len() > cogore_content::path::MAX_PATH_INPUT_BYTES {
            return Err(error("The answer exceeds its byte limit."));
        }
        let (selected, session) = self
            .selected
            .as_ref()
            .ok_or_else(|| error("Select a checked Path level first."))?;
        if selected != level {
            return Err(error("The Path level differs from this host."));
        }
        let answer: Option<cogore_content::PlayerAnswer> =
            serde_json::from_str(answer).map_err(error)?;
        text(
            session
                .grade(request.as_bytes(), answer.as_ref())?
                .to_json()?,
        )
    }
    #[cfg(test)]
    pub fn run(&self, level: &str, request: &str, detail: &str) -> Result<String, PathError> {
        let (selected, session) = self
            .selected
            .as_ref()
            .ok_or_else(|| error("Select a checked Path level first."))?;
        if selected.as_str() != level {
            return Err(error("The Path level differs from this host."));
        }
        let detail = match detail {
            "full" => PathRunDetail::Full,
            "summary" => PathRunDetail::Summary,
            _ => return Err(error("The Path detail is invalid.")),
        };
        text(session.run(request.as_bytes(), detail)?)
    }
    pub fn write_run(
        &self,
        level: &str,
        request: &str,
        detail: &str,
        output: &mut dyn std::io::Write,
    ) -> Result<(), PathError> {
        let (selected, session) = self
            .selected
            .as_ref()
            .ok_or_else(|| error("Select a checked Path level first."))?;
        if selected.as_str() != level {
            return Err(error("The Path level differs from this host."));
        }
        let detail = match detail {
            "full" => PathRunDetail::Full,
            "summary" => PathRunDetail::Summary,
            _ => return Err(error("The Path detail is invalid.")),
        };
        session.write_run(request.as_bytes(), detail, output)
    }
    pub fn command(&mut self, raw: &str) -> Result<String, PathError> {
        let (_, session) = self
            .selected
            .as_mut()
            .ok_or_else(|| error("Select a checked Path level first."))?;
        text(session.command(raw.as_bytes())?)
    }
    pub fn try_write_scrub(
        &self,
        raw: &str,
        output: &mut dyn std::io::Write,
    ) -> Result<bool, PathError> {
        let (_, session) = self
            .selected
            .as_ref()
            .ok_or_else(|| error("Select a checked Path level first."))?;
        session.try_write_scrub(raw.as_bytes(), output)
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
