// Phase 14 — Pipeline.
//
// `dag`     — node/edge model, topological sort, cycle detection.
// `executor`— async runner that drives one pipeline over a list of inputs.
// `nodes`   — placeholder for future per-node helper splits.
// `stamp_step` — the options and the pictures of the Stamp step.
// `run_file`, `output_name`, `run_outputs` — the names of the results.
pub mod dag;
pub mod executor;
pub mod nodes;
pub(crate) mod output_name;
pub mod preservation;
pub(crate) mod run_file;
pub(crate) mod run_outputs;
pub(crate) mod stamp_step;
