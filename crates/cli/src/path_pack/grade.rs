//! Build-only grades from an actual checked Path run. No result-import API.
use super::DraftPathPack;
use crate::Result;
use cogore_content::{
    BuiltLevel, CorePack, LabSpec, PartCatalog, PathPackResources, validate_level,
};
pub use cogore_sim::labs::path::PathGrade;

/// All level and price choices come from one immutable native-checked draft.
pub struct PathGrader<'a> {
    draft: &'a DraftPathPack,
    core: CorePack,
    catalog: PartCatalog,
}
impl<'a> PathGrader<'a> {
    pub(super) fn draft(&self) -> &DraftPathPack {
        self.draft
    }
    pub fn new(draft: &'a DraftPathPack) -> Result<Self> {
        let core: CorePack = serde_json::from_slice(&draft.files[&draft.manifest.core.path])?;
        let path_asset = draft
            .manifest
            .path
            .as_ref()
            .ok_or("The draft has no Path assets.")?;
        let resources: PathPackResources = serde_json::from_slice(&draft.files[&path_asset.path])?;
        let extension: PartCatalog =
            serde_json::from_slice(&draft.files[&resources.parts_extension.path])?;
        let mut catalog = core.catalog.clone();
        for (id, part) in extension.parts {
            if catalog.parts.insert(id, part).is_some() {
                return Err("A Path extension replaces a base part.".into());
            }
        }
        catalog.version = resources.catalog_version.as_str().into();
        Ok(Self {
            draft,
            core,
            catalog,
        })
    }

    pub(super) fn level(&self, id: &str) -> Result<&BuiltLevel> {
        let built = self
            .core
            .levels
            .values()
            .chain(self.core.daily_reserve.values())
            .chain(
                self.core
                    .challenges
                    .values()
                    .flat_map(|challenge| challenge.stages.values()),
            )
            .find(|built| built.spec.id == id)
            .ok_or("The grade level is not in the checked draft.")?;
        if !matches!(built.spec.lab, Some(LabSpec::Path { .. })) {
            return Err("The grade level must use the checked Path engine.".into());
        }
        validate_level(&built.spec, &self.catalog)?;
        Ok(built)
    }

    /// The initial author run measures par without trusting its provisional value.
    pub fn measure(&self, level_id: &str, request: &[u8]) -> Result<PathGrade> {
        self.run(level_id, request, None, false)
    }

    /// Grade against the par already bound into this exact immutable draft.
    /// Only a later sealed author gate may claim that this par was measured.
    pub fn grade(&self, level_id: &str, request: &[u8]) -> Result<PathGrade> {
        self.run(level_id, request, None, true)
    }

    pub fn grade_answer(
        &self,
        level_id: &str,
        request: &[u8],
        answer: Option<&cogore_content::PlayerAnswer>,
    ) -> Result<PathGrade> {
        self.run(level_id, request, answer, true)
    }
    pub fn measure_answer(
        &self,
        level_id: &str,
        request: &[u8],
        answer: Option<&cogore_content::PlayerAnswer>,
    ) -> Result<PathGrade> {
        self.run(level_id, request, answer, false)
    }
    pub(super) fn author_board(
        &self,
        level_id: &str,
        request: &[u8],
        answer: Option<&cogore_content::PlayerAnswer>,
        reference: &str,
        use_par: bool,
    ) -> Result<PathGrade> {
        let built = self.level(level_id)?;
        if built.spec.level_type == cogore_content::LevelType::Estimate {
            Ok(self
                .draft
                .native
                .session(level_id, 1)?
                .grade_author_board(request, answer, reference, use_par)?)
        } else {
            self.run(level_id, request, answer, use_par)
        }
    }
    fn run(
        &self,
        level_id: &str,
        request: &[u8],
        answer: Option<&cogore_content::PlayerAnswer>,
        use_par: bool,
    ) -> Result<PathGrade> {
        self.level(level_id)?;
        let session = self.draft.native.session(level_id, 1)?;
        Ok(if use_par {
            session.grade(request, answer)?
        } else {
            session.measure_for_author(request, answer)?
        })
    }
}
