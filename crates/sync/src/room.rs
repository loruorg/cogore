//! Server room controls are separate from CRDT document edits.
use crate::{Error, token::Claims};
use cogore_content::{BoardSnapshot, LabSpec, PlayerAnswer};
use cogore_sim::{SimInput, TestReport};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{future::Future, pin::Pin};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum RoomCommand {
    TakeControl,
    ReleaseControl,
    Start {
        level_ref: String,
        #[serde(default)]
        answer: Option<PlayerAnswer>,
        #[serde(default)]
        lab: Option<LabSpec>,
    },
    Pause,
    Step {
        ticks: u32,
    },
    Speed {
        multiplier: f64,
    },
    Scrub {
        tick: u32,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RoomState {
    pub room_id: String,
    pub driver_id: Option<String>,
    pub server_time: String,
    pub run: Option<RoomRunState>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RoomRunState {
    pub run_id: String,
    pub level_ref: String,
    pub board_hash: String,
    pub tick: u32,
    pub speed: f64,
    pub status: RoomRunStatus,
    pub started_at: String,
    pub updated_at: String,
    pub revision: u64,
    pub input: SimInput,
    pub report: Option<TestReport>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoomRunStatus {
    Running,
    Paused,
    Complete,
}

pub type RoomFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, Error>> + Send + 'a>>;
/// The API supplies level resolution and run controls. The sync actor orders calls.
pub trait RoomHandler: Send + Sync {
    /// Resolve internal message invalidations against current SQL data.
    fn notifications<'a>(
        &'a self,
        doc_id: &'a str,
        messages: Vec<Uuid>,
    ) -> RoomFuture<'a, Vec<Value>>;
    fn command<'a>(
        &'a self,
        claims: &'a Claims,
        command: RoomCommand,
        board: BoardSnapshot,
    ) -> RoomFuture<'a, Vec<Value>>;
    fn state<'a>(&'a self, doc_id: &'a str) -> RoomFuture<'a, Option<Value>>;
    fn tick<'a>(
        &'a self,
        doc_id: &'a str,
        connected: Vec<Uuid>,
        board: BoardSnapshot,
    ) -> RoomFuture<'a, Vec<Value>>;
}
