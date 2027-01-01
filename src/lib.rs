//! Watch your GitHub pull requests on a terminal kanban board.
//!
//! Dependencies point one way. `classify` (pure rules) feeds `digest` and
//! `store`, which feed `engine` (fetching), which feeds `runner` (one fetcher
//! per machine). `ui` and `status` only read what the runner leaves behind.

pub mod classify;
pub mod cli;
pub mod client;
pub mod config;
pub mod conflict_report;
pub mod conflicts;
pub mod demo;
pub mod digest;
pub mod doctor;
pub mod engine;
pub mod files;
pub mod followups;
pub mod later;
pub mod model;
pub mod pace;
pub mod promise;
pub mod query;
pub mod runner;
pub mod status;
pub mod store;
pub mod talk;
pub mod text;
pub mod tongues;
pub mod ui;
pub mod ui_labels;
pub mod view;
