//! Per-project information stream: cached feed of PRs, CI, messages, and
//! custom status, fetched by pluggable providers.

pub mod age;
pub mod cache;
pub mod commands;
pub mod config;
pub mod deadline_store;
pub mod gate;
pub mod history;
pub mod model;
pub mod narrow;
pub mod provider;
pub mod providers;
pub mod reachability;
pub mod react;
pub mod refresh;
pub mod render;
pub mod reply;
pub mod settle;
pub mod task;
pub mod tui;
