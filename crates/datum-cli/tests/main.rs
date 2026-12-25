//! datum-cli's integration tests, linked as ONE binary (da-ztzfi).
//!
//! Every `tests/*.rs` is its own crate to cargo, and each one statically
//! linked the whole dependency tree: 85 of them were 5.7 GB of
//! `target/debug/deps`. `autotests = false` in Cargo.toml turns that off, so
//! the files stay where they are and are declared here instead.
//!
//! A file that writes the process env is NOT declared here: it is its own
//! `[[test]]` in Cargo.toml, as before, because under a threaded `cargo test`
//! its writes would reach the in-process tests here that never take
//! `env_lock`. `every_test_file_is_declared` holds both halves: every file is
//! declared one way or the other, and none declared here — nor the shared
//! `common/` it compiles — writes the env.

mod allday_kind;
mod at_column;
mod at_surface;
mod common;

mod add_cmd;
mod alias_cmd;
mod alias_entries;
mod alias_entry_template;
mod alias_install;
mod alias_list_json;
mod alias_plain_name;
mod alias_show_json;
mod alias_time_compose;
mod ambiguous_time;
mod backup_daemon;
mod backup_history;
mod backup_killed;
mod bare_clock_guard;
mod batch_undo;
mod batch_update_cmd;
mod check_db;
mod check_examined;
mod check_fix_shared_slug;
mod check_flag_field;
mod check_summary;
mod cli_harness;
mod client_templates;
mod closed_pipe_last;
mod color_flag;
mod colour_spelling;
mod comma_slugs;
mod comment_appends;
mod completion;
mod concurrent_states_cmd;
mod concurrent_writers;
mod conflicts_cmd;
mod count_cmd;
mod d2_parser;
mod d3_verb_alias;
mod data_args_coercion;
mod data_refs;
mod date_vocabulary;
mod dayview_cmd;
mod dayview_integrity;
mod db_cmd;
mod db_flag_last_wins;
mod db_import;
mod db_import_regression;
mod debug_cmd;
mod definition_entries;
mod delete_cmd;
mod docs_links;
mod dot_glyphs;
mod dot_icons;
mod dot_skip_positional;
mod dry_run_cmd;
mod dur_flag_removed;
mod e2e_subprocess;
mod edit_cmd;
mod ensure_last_state;
mod env_table_coverage;
mod exact_times;
mod field_arrays;
mod field_conflict;
mod field_key_slot;
mod field_lists;
mod field_name_commas;
mod field_name_controls;
mod field_prefix;
mod fields_cmd;
mod finish_cmd;
mod first_log_spec;
mod first_word_hid;
mod first_word_levels;
mod flag_cluster_value;
mod float_roundtrip;
mod format_string_columns;
mod future_echo;
mod get_cmd;
mod get_projection;
mod grep_show_all;
mod help_commands_dispatch;
mod help_defined_names;
mod help_fits_columns;
mod history_cmd;
mod id_lists;
mod ids_cmd;
mod if_changed;
mod import_jsonl;
mod import_progress;
mod info_setup_cmd;
mod inline_alias;
mod install_cmd;
mod integrity_cmd;
mod kept_release;
mod key_operators;
mod kit_command_args;
mod kit_command_watch;
mod kit_index_refuses_no_write;
mod kit_install;
mod kit_layouts;
mod kit_ls;
mod kit_name_clash;
mod kit_reinstall;
mod kit_script;
mod last_state_and_moment;
mod mark_titles;
mod migrate_cmd;
mod multi_alias_e2e;
mod neighbour_zone;
mod no_atomic;
mod no_timestamp;
mod note_comment_remainder;
mod now_cmd;
mod nowview_cmd;
mod null_token;
mod occur_cmd;
mod ops_io;
mod output_parity;
mod parity;
mod parity_repro;
mod png_output;
mod premade;
mod range_shorthand_cmd;
mod read_only_open;
mod readline;
mod readme_anti_drift;
mod readme_snippets;
mod record_refs;
mod redo_cmd;
mod ref_column;
mod rename_merge;
mod rename_state;
mod render_state_group;
mod reparse_cmd;
mod repeat_marker;
mod repl_lines;
mod restore_hard;
mod restore_merge_collision;
mod retime_cmd;
mod revert_cmd;
mod row_width;
mod script_cmd;
mod setup_echo_json;
mod setup_page_flags;
mod show_env;
mod show_flag_family;
mod show_json;
mod sidecar_links;
mod spec_cmd;
mod spec_doc_keys;
mod spec_entries;
mod spec_grammar;
mod spec_json_order;
mod spec_keys;
mod spec_list_ops;
mod spec_lists;
mod spool;
mod sql_cmd;
mod stale_last_gate_removed;
mod start_cmd;
mod state_edit;
mod state_id_normalize;
mod state_keys;
mod state_oracle;
mod state_refs;
mod state_scoped_ref;
mod stateless_same_instant;
mod stats_cache;
mod stop_cmd;
mod stored_spec_compat;
mod subcommand_flag_as_name;
mod switch_cmd;
mod sync_chain;
mod sync_daemon;
mod sync_grant;
mod sync_net;
mod sync_ops;
mod sync_vault;
mod tail_cmd;
mod tail_key_lists;
mod tail_now_line;
mod tail_state_flag;
mod template_spec;
mod temporal_keys;
mod timeless_id_redesign;
mod timeless_state_note;
mod timezone_field;
mod track_cmd;
mod track_declaration;
mod track_echo;
mod trailing_commands;
mod trailing_entry_command;
mod trailing_verbs;
mod typed_keys;
mod tz_env;
mod undo_shared_slug;
mod undo_stack;
mod unit_removed;
mod unknown_word;
mod untimed_field_is_tracked;
mod update_cmd;
mod update_refield_cmd;
mod version;
mod view_cmd;
mod visible_controls;
mod vocabulary;
mod web_command_names;

#[test]
fn every_test_file_is_declared() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let main = std::fs::read_to_string(root.join("tests/main.rs")).unwrap();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let env_writes = [
        "set_var",
        "remove_var",
        "ScopedEnv",
        "env_lock",
        "color_scope",
        "with_color",
        "with_no_color",
    ];
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(root.join("tests")).unwrap() {
        let path = entry.unwrap().path();
        let Some(m) = path
            .file_stem()
            .filter(|_| path.extension() == Some("rs".as_ref()))
        else {
            continue;
        };
        let m = m.to_string_lossy();
        let here = main.contains(&format!("\nmod {m};\n"));
        let own = manifest.contains(&format!("path = \"tests/{m}.rs\""));
        let src = std::fs::read_to_string(&path).unwrap();
        let writes = env_writes.iter().find(|w| src.contains(*w));
        if here == own {
            wrong.push(format!(
                "{m}: declare it once, `mod {m};` here or a [[test]] of its own"
            ));
        } else if let (true, Some(w)) = (here, writes) {
            wrong.push(format!(
                "{m}: writes the env (`{w}`), so it needs a [[test]] of its own"
            ));
        }
    }
    for m in main
        .lines()
        .filter_map(|l| l.strip_prefix("mod ")?.strip_suffix(';'))
    {
        let Ok(src) = std::fs::read_to_string(root.join(format!("tests/{m}/mod.rs"))) else {
            continue;
        };
        if let Some(w) = env_writes.iter().find(|w| src.contains(*w)) {
            wrong.push(format!(
                "{m}/mod.rs: shared module writes the env (`{w}`), which reaches every test in main"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Every spawn of the binary goes through `common::datum()`, which points
/// HOME and the rest at a scratch dir: a bare spawn reaches the runner's own
/// home, and one migrated real databases (da_3gbkx9tn). A tripwire for the
/// usual spelling only: binding the path first (`let bin = env!(...)`) slips by.
#[test]
fn every_spawn_has_a_scratch_home() {
    fn walk(dir: &std::path::Path, bare: &str, wrong: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, bare, wrong);
            } else if path.extension() == Some("rs".as_ref())
                && !path.ends_with("common/mod.rs")
                && std::fs::read_to_string(&path).unwrap().contains(bare)
            {
                wrong.push(format!("{}: spawn through common::datum()", path.display()));
            }
        }
    }
    let bare = concat!("Command::new(env!(\"CARGO_BIN_EXE_", "datum\")");
    let mut wrong = Vec::new();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"),
        bare,
        &mut wrong,
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}
