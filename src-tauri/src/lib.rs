pub mod ai;
pub mod ai_memory;
pub mod config;
pub mod convert;
pub mod csv;
pub mod csv_excel;
pub mod excel_merge;
pub mod pipeline;
pub mod plugin_catalog;
pub mod plugin_install;
pub mod plugins;
pub mod samples;
pub mod session;
pub mod storage;
pub mod logs;
pub mod tabular;
pub mod update;
pub mod xan;

pub fn invoke_handler() -> Box<dyn Fn(tauri::ipc::Invoke) -> bool + Send + Sync> {
  Box::new(tauri::generate_handler![
    ai::call_ai,
    ai_memory::save_conversation,
    ai_memory::load_conversation_history,
    ai_memory::list_ai_sessions,
    ai_memory::load_ai_session,
    ai_memory::save_ai_session,
    ai_memory::rename_ai_session,
    ai_memory::delete_ai_session,
    ai_memory::save_feedback,
    ai_memory::load_feedback_rules,
    ai_memory::save_correction,
    ai_memory::clear_conversations,
    ai_memory::clear_feedback,
    ai_memory::clear_corrections,
    config::get_default_delimiter,
    config::set_default_delimiter,
    config::get_no_headers,
    config::set_no_headers,
    config::get_auto_detect_delimiter,
    config::set_auto_detect_delimiter,
    config::get_system_notification,
    config::set_system_notification,
    config::get_minimize_to_tray,
    config::set_minimize_to_tray,
    config::get_double_click_fit_view,
    config::set_double_click_fit_view,
    config::get_auto_check_update,
    config::set_auto_check_update,
    config::get_update_source,
    config::set_update_source,
    config::get_max_concurrent_runs,
    config::set_max_concurrent_runs,
    config::get_plugin_download_prefix,
    config::set_plugin_download_prefix,
    config::get_ai_config,
    config::set_ai_config,
    config::save_api_key,
    config::load_api_key,
    config::delete_api_key,
    config::has_api_key,
    csv::read_csv_file,
    csv::profile_csv,
    csv::diff_csv_files,
    csv::convert_csv_encoding,
    csv::separate_csv,
    csv::split_lines,
    csv::clean_special_chars,
    csv::enumerate_by_group,
    csv_excel::csv_to_xlsx,
    csv::probe_csv_file,
    csv::parse_csv_text,
    excel_merge::merge_excel_sources,
    excel_merge::scan_excel_sources,
    convert::scan_convert_sources,
    convert::convert_files,
    convert::cancel_convert,
    tabular::list_duckdb_tables,
    tabular::read_tabular_file,
    pipeline::execute_xan_pipeline,
    pipeline::cancel_pipeline,
    plugins::list_plugins,
    plugins::check_plugins,
    plugin_catalog::get_plugin_catalog,
    plugin_install::install_plugin,
    plugin_install::uninstall_plugin,
    plugin_install::cancel_plugin_install,
    xan::check_xan_installed,
    session::save_session,
    session::load_session,
    storage::save_recent_files,
    storage::load_recent_files,
    storage::load_profile_cache,
    storage::save_profile_cache,
    storage::toggle_devtools,
    storage::get_app_info,
    storage::file_exists,
    storage::reveal_paths,
    storage::save_pipeline_versions,
    storage::load_pipeline_versions,
    storage::save_pipeline_template,
    storage::load_pipeline_templates,
    storage::delete_pipeline_template,
    storage::save_lineage_data,
    storage::load_lineage_data,
    storage::save_execution_history,
    samples::ensure_sample_data,
    storage::load_execution_history,
    storage::clear_execution_history,
    logs::append_log,
    logs::read_recent_logs,
    logs::prune_log_files,
    logs::reveal_logs_dir,
    config::get_log_retention_days,
    config::set_log_retention_days,
    config::get_auto_show_log_panel,
    config::set_auto_show_log_panel,
    config::get_shortcuts,
    config::set_shortcuts,
    update::get_install_form,
    update::check_gitee_update,
    update::install_gitee_update
  ])
}
