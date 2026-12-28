//! Easy CSV business core.
//!
//! Extracted from `src-tauri/src`: no Tauri, no CPUI, no windowing. Both the legacy
//! Tauri shell and the native CPUI shell call these modules directly.

pub mod ai;
pub mod ai_memory;
pub mod commands;
pub mod config;
pub mod convert;
pub mod csv;
pub mod csv_excel;
pub mod events;
pub mod excel_merge;
pub mod logs;
pub mod pipeline;
pub mod plugin_catalog;
pub mod plugin_install;
pub mod plugins;
pub mod samples;
pub mod session;
pub mod storage;
pub mod tabular;
pub mod update;
pub mod xan;
