//! Native host boundary. Player fields cannot replace checked pack resources.
use super::{
    host::{Detail, PathHost},
    input::PreparationTarget,
    loader::{DeploymentAuthority, ModuleAssets, TrustedPathPack},
};
use cogore_content::{
    PackAsset, PathModuleAssets,
    path::{PathError, PathId, PhysicsHash},
};
use std::sync::Arc;

/// Immutable records from the configured deployment or a checked local build.
/// This type has no wire decoder. Never construct it from a player request.
pub struct PathDeployment {
    authority: DeploymentAuthority,
}

impl PathDeployment {
    pub fn from_build(
        manifest_sha256: PhysicsHash,
        modules: PathModuleAssets,
    ) -> Result<Self, PathError> {
        let PathModuleAssets {
            core_js,
            core_wasm,
            labs_js,
            labs_wasm,
            grade,
        } = modules;
        Ok(Self {
            authority: DeploymentAuthority::new(
                manifest_sha256,
                ModuleAssets {
                    core_js,
                    core_wasm,
                    labs_js,
                    labs_wasm,
                    grade,
                },
            )?,
        })
    }

    /// Verify the raw manifest and complete asset closure before a session exists.
    /// The asset reader must obey the supplied byte bound before allocation.
    pub fn load(
        &self,
        manifest: &[u8],
        fetch: impl FnMut(&PackAsset, usize) -> Result<Vec<u8>, PathError>,
    ) -> Result<CheckedPathPack, PathError> {
        TrustedPathPack::load(&self.authority, manifest, fetch).map(|pack| CheckedPathPack {
            pack: Arc::new(pack),
        })
    }
}

/// Original core bytes and all checked Path resources remain private and immutable.
pub struct CheckedPathPack {
    pack: Arc<TrustedPathPack>,
}

impl CheckedPathPack {
    /// Check original player number tokens before a cached result can be returned.
    pub fn check_player_board_tokens(&self, raw: &[u8]) -> Result<(), PathError> {
        self.pack.player_board(raw).map(|_| ())
    }

    /// Build-only bridge for the checked split WASM loader. This constructor
    /// must never receive a player-supplied execution function or result.
    pub fn grader_from_build(
        &self,
        level_id: &str,
        generation: u32,
        execute: impl Fn(&str) -> Result<String, PathError> + 'static,
    ) -> Result<CheckedPathGradeHost, PathError> {
        if generation == 0
            || !self.pack.contains_level(level_id)
            || self.pack.module_assets().grade.is_none()
        {
            return Err(PathError::at(
                "pathGrade",
                "The grade level, generation or module authority is invalid.",
            ));
        }
        Ok(CheckedPathGradeHost {
            pack: Arc::clone(&self.pack),
            level_id: level_id.to_owned(),
            generation,
            execute: Box::new(execute),
        })
    }

    /// The native host assigns the generation. Player messages cannot change it.
    pub fn session(
        &self,
        level_id: &str,
        generation: u32,
    ) -> Result<CheckedPathSession, PathError> {
        if generation == 0 || !self.pack.contains_level(level_id) {
            return Err(PathError::at(
                "pathSession",
                "The level or host generation is invalid.",
            ));
        }
        Ok(CheckedPathSession {
            pack: Arc::clone(&self.pack),
            level_id: level_id.to_owned(),
            host: PathHost::new(u64::from(generation)),
        })
    }

    pub fn retained_core_bytes(&self) -> usize {
        self.pack.retained_core_bytes()
    }

    pub fn module_assets(&self) -> PathModuleAssets {
        let modules = self.pack.module_assets();
        PathModuleAssets {
            core_js: modules.core_js.clone(),
            core_wasm: modules.core_wasm.clone(),
            labs_js: modules.labs_js.clone(),
            labs_wasm: modules.labs_wasm.clone(),
            grade: modules.grade.clone(),
        }
    }
}

/// Result projection only. This enum does not select resources or an engine.
#[derive(Clone, Copy)]
pub enum PathRunDetail {
    Full,
    Summary,
}

/// Commands are bound to one checked level for the lifetime of this host.
/// No constructor or state-restore method accepts player-supplied authority.
pub struct CheckedPathSession {
    pack: Arc<TrustedPathPack>,
    level_id: String,
    host: PathHost,
}

impl CheckedPathSession {
    /// Build-only physical design comparison. This is not a runtime identity,
    /// restore record, player authority input or WASM export.
    pub fn design_key(&self, player_request: &[u8]) -> Result<Vec<u8>, PathError> {
        // Same request reading as a grade: a missing selection comes from the
        // board mirrors, so an author request needs no explicit selection.
        let run = self.pack.prepare_grade(&self.level_id, player_request)?;
        Self::prepared_design_key(&run)
    }
    /// Local author designs remain fixed to checked reference board records.
    pub fn author_design_key(&self, request: &[u8], reference: &str) -> Result<Vec<u8>, PathError> {
        let run = self
            .pack
            .prepare_estimate_author(&self.level_id, request, reference)?;
        Self::prepared_design_key(&run)
    }
    fn prepared_design_key(run: &super::input::PreparedPathRun) -> Result<Vec<u8>, PathError> {
        let design = run.design();
        let mut board = design
            .board()
            .ok_or_else(|| PathError::at("design", "A checked physical board is required."))?
            .clone();
        for part in &mut board.parts {
            part.x = 0.0;
            part.y = 0.0;
            part.locked = false;
        }
        for zone in &mut board.zones {
            zone.x = 0.0;
            zone.y = 0.0;
            zone.w = 1.0;
            zone.h = 1.0;
            zone.locked = false;
        }
        board.parts.sort_by(|a, b| a.id.cmp(&b.id));
        board.connections.sort_by(|a, b| a.id.cmp(&b.id));
        board.zones.sort_by(|a, b| a.id.cmp(&b.id));
        super::identity::canonical_bytes(
            &(board, design.resolved()),
            super::identity::MAX_OUTPUT_BYTES,
        )
    }

    /// Build-only summary execution for the fixed grade module callback.
    /// It accepts no source, map, policy, level header or result authority.
    pub fn run_for_grade(&self, raw: &[u8]) -> Result<Vec<u8>, PathError> {
        let input = self.prepare_for_grade(raw)?;
        self.host.run_reusing(&input, Detail::Summary)
    }

    /// Write the same checked grade execution without a retained Rust reply.
    pub fn write_run_for_grade(
        &self,
        raw: &[u8],
        output: &mut dyn std::io::Write,
    ) -> Result<(), PathError> {
        let input = self.prepare_for_grade(raw)?;
        self.host.write_run(&input, Detail::Summary, output)
    }

    fn prepare_for_grade(&self, raw: &[u8]) -> Result<super::input::PreparedPathRun, PathError> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request<'a> {
            #[serde(borrow)]
            request: &'a serde_json::value::RawValue,
            #[serde(deserialize_with = "choice")]
            choice: Option<String>,
            /// Round C1 scenario run. Absent in every older request.
            #[serde(default)]
            variant: Option<super::scenario::RunVariant>,
        }
        fn choice<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
            <Option<String> as serde::Deserialize>::deserialize(d)
        }
        if raw.len() > 2 * cogore_content::path::MAX_PATH_INPUT_BYTES + 64 {
            return Err(PathError::at(
                "pathGrade",
                "The execution request exceeds its byte limit.",
            ));
        }
        let request: Request<'_> =
            serde_json::from_slice(raw).map_err(|e| PathError::at("pathGrade", e.to_string()))?;
        let raw = request.request.get().as_bytes();
        let input = match (request.choice.as_deref(), &request.variant) {
            (Some(option), Some(variant)) => {
                self.pack
                    .prepare_choose_variant(&self.level_id, option, raw, variant, false)?
            }
            (Some(option), None) => {
                self.pack
                    .prepare_choose_execution(&self.level_id, option, raw)?
            }
            (None, Some(variant)) => self.pack.prepare_variant(&self.level_id, raw, variant)?,
            (None, None) => self
                .pack
                .prepare(&self.level_id, raw, PreparationTarget::FullRun)?,
        };
        Ok(input)
    }

    /// Open one authored choice without accepting its source or policy from the caller.
    pub fn open_for_choice(&mut self, raw: &[u8], path_set: &str) -> Result<Vec<u8>, PathError> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request<'a> {
            #[serde(borrow)]
            request: &'a serde_json::value::RawValue,
            choice: String,
        }
        if raw.len() > 2 * cogore_content::path::MAX_PATH_INPUT_BYTES + 64 {
            return Err(PathError::at(
                "pathChoice",
                "The execution request exceeds its byte limit.",
            ));
        }
        let request: Request<'_> =
            serde_json::from_slice(raw).map_err(|e| PathError::at("pathChoice", e.to_string()))?;
        let set = PathId::new(path_set).map_err(|e| PathError::at("pathSet", e))?;
        let run = self.pack.prepare_choose_open(
            &self.level_id,
            &request.choice,
            request.request.get().as_bytes(),
            &set,
        )?;
        self.host.open(run)
    }

    pub fn open(&mut self, player_request: &[u8], path_set: &str) -> Result<Vec<u8>, PathError> {
        let set = PathId::new(path_set).map_err(|e| PathError::at("pathSet", e))?;
        let run = self.pack.prepare(
            &self.level_id,
            player_request,
            PreparationTarget::OpenSet(&set),
        )?;
        self.host.open(run)
    }

    pub fn run(&self, player_request: &[u8], detail: PathRunDetail) -> Result<Vec<u8>, PathError> {
        let run = self
            .pack
            .prepare(&self.level_id, player_request, PreparationTarget::FullRun)?;
        self.host.run_reusing(
            &run,
            match detail {
                PathRunDetail::Full => Detail::Full,
                PathRunDetail::Summary => Detail::Summary,
            },
        )
    }

    /// Write an exact checked reply to private caller storage. Discard all
    /// written bytes on error. The accepted session is never changed by a run.
    pub fn write_run(
        &self,
        player_request: &[u8],
        detail: PathRunDetail,
        output: &mut dyn std::io::Write,
    ) -> Result<(), PathError> {
        let run = self
            .pack
            .prepare(&self.level_id, player_request, PreparationTarget::FullRun)?;
        self.host.write_run(
            &run,
            match detail {
                PathRunDetail::Full => Detail::Full,
                PathRunDetail::Summary => Detail::Summary,
            },
            output,
        )
    }

    /// Grade only the level and resources fixed when this session was made.
    pub fn grade(
        &self,
        player_request: &[u8],
        answer: Option<&cogore_content::PlayerAnswer>,
    ) -> Result<super::PathGrade, PathError> {
        super::grade::run(
            &self.pack,
            &self.level_id,
            &self.host,
            player_request,
            answer,
            true,
        )
    }
    /// Trusted local author builds measure the reference before sealing par.
    pub fn measure_for_author(
        &self,
        player_request: &[u8],
        answer: Option<&cogore_content::PlayerAnswer>,
    ) -> Result<super::PathGrade, PathError> {
        super::grade::run(
            &self.pack,
            &self.level_id,
            &self.host,
            player_request,
            answer,
            false,
        )
    }

    /// Build-only Estimate proof. This entry is not a WASM export.
    pub fn grade_author_board(
        &self,
        request: &[u8],
        answer: Option<&cogore_content::PlayerAnswer>,
        board_reference: &str,
        use_par: bool,
    ) -> Result<super::PathGrade, PathError> {
        super::grade::run_author_board(
            &self.pack,
            &self.level_id,
            &self.host,
            request,
            answer,
            use_par,
            board_reference,
        )
    }

    pub fn command(&mut self, raw: &[u8]) -> Result<Vec<u8>, PathError> {
        self.host.command(raw)
    }

    /// Write a checked read-only scrub without a complete output byte buffer.
    /// Other valid commands return false and keep the accepted state unchanged.
    pub fn try_write_scrub(
        &self,
        raw: &[u8],
        output: &mut dyn std::io::Write,
    ) -> Result<bool, PathError> {
        self.host.try_write_scrub(raw, output)
    }
}

/// A grade host is sealed to its build executor, checked level and generation.
/// Public worker requests cannot supply or replace any of these values.
type GradeExecutor = dyn Fn(&str) -> Result<String, PathError>;

pub struct CheckedPathGradeHost {
    pack: Arc<TrustedPathPack>,
    level_id: String,
    generation: u32,
    execute: Box<GradeExecutor>,
}
impl CheckedPathGradeHost {
    pub fn check_board(
        &self,
        level_id: &str,
        generation: u32,
        raw: &[u8],
    ) -> Result<crate::BoardCheck, PathError> {
        if level_id != self.level_id || generation != self.generation {
            return Err(PathError::at(
                "pathGrade",
                "The board level or generation differs from its host.",
            ));
        }
        super::grade::check_player_board(&self.pack, &self.level_id, raw)
            .map_err(|e| PathError::at("pathGrade", e.to_string()))
    }
    pub fn grade(
        &self,
        level_id: &str,
        generation: u32,
        player_request: &[u8],
        answer: Option<&cogore_content::PlayerAnswer>,
    ) -> Result<super::PathGrade, PathError> {
        if level_id != self.level_id || generation != self.generation {
            return Err(PathError::at(
                "pathGrade",
                "The grade level or generation differs from its host.",
            ));
        }
        super::grade::run_checked_executor(
            &self.pack,
            &self.level_id,
            player_request,
            answer,
            &|input, choice| {
                #[derive(serde::Serialize)]
                struct Request<'a> {
                    board: &'a cogore_content::BoardSnapshot,
                    seed: String,
                    options: &'a crate::SimOptions,
                    selection: &'a cogore_content::path::PathSelection,
                }
                let player = input.level_input()?;
                let request = Request {
                    board: &player.board,
                    seed: player.seed.to_string(),
                    options: &player.options,
                    selection: input.design().selection(),
                };
                // Keep the original per-request bound before adding sealed metadata.
                let _ = super::identity::canonical_bytes(
                    &request,
                    cogore_content::path::MAX_PATH_INPUT_BYTES,
                )?;
                #[derive(serde::Serialize)]
                struct Execution<'a> {
                    request: Request<'a>,
                    choice: Option<&'a str>,
                    #[serde(skip_serializing_if = "Option::is_none")]
                    variant: Option<&'a super::scenario::RunVariant>,
                }
                let variant = input.variant();
                let bytes = super::identity::canonical_bytes(
                    &Execution {
                        request,
                        choice,
                        variant,
                    },
                    2 * cogore_content::path::MAX_PATH_INPUT_BYTES + 64,
                )?;
                let request = std::str::from_utf8(&bytes)
                    .map_err(|e| PathError::at("pathGrade", e.to_string()))?;
                let reply = (self.execute)(request)?;
                if reply.len() > super::identity::MAX_OUTPUT_BYTES {
                    return Err(PathError::at(
                        "pathGrade",
                        "The execution result exceeds its byte limit.",
                    ));
                }
                Ok(reply.into_bytes())
            },
        )
    }
}
