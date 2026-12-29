use super::ReplayState;
use crate::replay_fields::state_fields;

state_fields!(ReplayState {
    state: [
        snapshot_received,
        initial_applied,
        live_entries,
        live_applied,
        goal_live_entries,
        started_at,
        complete_at,
        peak_replay_s,
        last_time
    ],
    fixed: [initial_entries, snapshot_prefix, snapshot_bytes],
});
