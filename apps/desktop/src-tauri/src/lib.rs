// Phones only have a part of the commands, see `docs/mobile-plan.md`.
#![cfg_attr(mobile, allow(dead_code))]

mod commands;
mod error;
#[cfg(desktop)]
mod hub;
#[cfg(desktop)]
mod lang;
#[cfg(desktop)]
mod pages;
#[cfg(desktop)]
mod plugins;
mod state;

/// For tests of the whole app.
#[cfg(desktop)]
#[doc(hidden)]
pub use hub::viewer as hub_viewer;

use state::AppState;

/// State and commands of the companion on phones.
#[cfg(mobile)]
fn companion(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::campaign::open_campaign,
            commands::campaign::take_in_campaign,
            commands::character::list_characters,
            commands::character::get_character,
            commands::paths::get_recent_campaigns,
        ])
}

/// State and commands, for the app and for the end-to-end test's mock runtime.
#[cfg(desktop)]
pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::campaign::create_campaign,
            commands::campaign::open_campaign,
            commands::campaign::take_in_campaign,
            commands::character::list_characters,
            commands::character::get_starting_balance,
            commands::character::get_character,
            commands::ledger::apply_event,
            commands::ledger::apply_events,
            commands::ledger::record_condition,
            commands::magic::new_spell,
            commands::magic::list_spells_allowed,
            commands::magic::art_lessons,
            commands::magic::new_power,
            commands::magic::list_mentor_choices,
            commands::magic::new_complex_form,
            commands::magic::list_form_options,
            commands::ledger::get_ledger,
            commands::house_rules::list_rule_sets,
            commands::house_rules::save_rule_set,
            commands::house_rules::delete_rule_set,
            commands::custom_data::list_books,
            commands::custom_data::list_custom_data,
            commands::custom_data::add_custom_data,
            commands::custom_data::remove_custom_data,
            commands::custom_data::custom_data_notes,
            commands::editor::search_catalogue,
            commands::editor::explain_entry,
            commands::own_data::list_own_folders,
            commands::own_data::save_own_folder,
            commands::own_data::delete_own_folder,
            commands::own_data::list_own_entries,
            commands::own_data::copy_custom_data,
            commands::own_data::export_own_folder,
            commands::own_data::import_custom_data,
            commands::try_out::who_can_try,
            commands::try_out::try_entry,
            commands::entries::entry_form,
            commands::entries::entry_names,
            commands::entries::start_entry,
            commands::entries::open_own_entry,
            commands::entries::explain_data,
            commands::entries::check_entry,
            commands::entries::save_entry,
            commands::entries::delete_own_entry,
            commands::kits::list_kits,
            commands::kits::offer_kit,
            commands::kits::save_kit,
            commands::kits::delete_kit,
            commands::house_rules::list_rules,
            commands::house_rules::campaign_rules,
            commands::house_rules::set_campaign_rules,
            commands::house_rules::use_house_rules,
            commands::ledger::get_accounts,
            commands::people::suggest_contacts,
            commands::people::list_bands,
            commands::people::value_item,
            commands::people::plan_home,
            commands::people::open_home,
            commands::people::list_rents,
            commands::life_modules::list_life_modules,
            commands::life_modules::offer_life_module,
            commands::life_modules::set_life_modules,
            commands::metatypes::list_metatypes,
            commands::character::review_draft,
            commands::metatypes::list_build_presets,
            commands::shop::list_items,
            commands::shop::offer_item,
            commands::shop::list_parts,
            commands::shop::alter_item,
            commands::shop::drug_lab,
            commands::shop::list_critter_powers,
            commands::shop::list_spirit_powers,
            commands::shop::price_ally,
            commands::shop::list_ai_programs,
            commands::critters::list_critters,
            commands::critters::build_critter,
            commands::critters::make_cyberzombie,
            commands::critters::possess,
            commands::shop::mount_options,
            commands::shop::describe_trait,
            commands::shop::list_martial_arts,
            commands::sr6::list_sr6_qualities,
            commands::sr6::list_sr6_path_steps,
            commands::sr6::list_sr6_resonance,
            commands::sr6::list_sr6_life_modules,
            commands::sr6::list_sr6_edge,
            commands::sr6::sr6_focus_formula,
            commands::sr6::list_sr6_objects,
            commands::character::save_new_character,
            commands::fight::get_fight,
            commands::fight::save_fight,
            commands::fight::list_ic,
            commands::fight::list_maneuvers,
            commands::fight::list_opponents,
            commands::surroundings::get_surroundings,
            commands::surroundings::save_surroundings,
            commands::fight::save_opponent,
            commands::fight::delete_opponent,
            commands::book_texts::describe_entry,
            commands::game_data::load_game_data,
            commands::game_data::get_skills,
            commands::game_data::get_qualities,
            commands::game_data::check_entries,
            commands::game_data::list_names,
            commands::game_data::get_spells,
            commands::game_data::get_adept_powers,
            commands::game_data::get_complex_forms,
            commands::character::update_notes,
            commands::character::update_tradition_name,
            commands::paths::debug_check_file,
            commands::paths::get_campaigns_dir,
            commands::paths::get_recent_campaigns,
            commands::details::get_details,
            commands::details::save_details,
            commands::details::get_thing_notes,
            commands::details::save_thing_note,
            commands::details::add_portrait,
            commands::details::remove_portrait,
            commands::details::make_main_portrait,
            commands::sheets::preview_sheet,
            commands::sheets::save_sheet,
            commands::sheets::print_sheet,
            commands::sheets::list_own_sheets,
            commands::sheets::write_example_sheet,
            commands::plugins::list_plugins,
            commands::plugins::look_at_plugin,
            commands::plugins::install_plugin,
            commands::plugins::remove_plugin,
            commands::plugins::switch_plugin,
            commands::plugins::list_plugin_sheets,
            commands::plugins::show_plugins,
            commands::plugins::press_plugin,
            commands::plugins::show_draft_plugins,
            commands::plugins::press_draft_plugin,
            commands::plugins::accept_plugin_changes,
            commands::plugins::list_plugin_data,
            commands::plugins::delete_plugin_data,
            commands::import_export::export_character_json,
            commands::import_export::import_character_json,
            commands::chummer_settings::chummer_settings,
            commands::chummer_settings::import_chummer_character,
            commands::import_export::export_chummer_character,
            commands::tabletop::export_tabletop,
            hub::commands::hub_list,
            hub::commands::hub_join,
            hub::commands::hub_replace,
            hub::commands::hub_rename,
            hub::commands::hub_leave,
            hub::commands::hub_forget,
            hub::commands::hub_members,
            hub::commands::hub_remove_member,
            hub::commands::hub_revoke_key,
            hub::commands::hub_invite,
            hub::commands::hub_invitations,
            hub::commands::hub_take_back_invitation,
            hub::commands::hub_copies,
            hub::commands::hub_adopt,
            hub::commands::hub_look,
            hub::commands::hub_upload,
            hub::commands::hub_share,
            hub::commands::hub_characters,
            hub::commands::hub_open,
            hub::commands::hub_close,
            hub::commands::delete_character,
            hub::commands::hub_to_go,
            hub::commands::hub_delete,
            hub::commands::hub_pending,
            hub::commands::hub_retry,
            hub::commands::hub_give_up,
        ])
}

#[cfg(mobile)]
#[tauri::mobile_entry_point]
pub fn run() {
    companion(tauri::Builder::default())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            use tauri::Manager;
            commands::paths::keep_files_in(app.path().app_data_dir()?);
            // The usual folder for temporary files isn't the app's to write to.
            let passing = app.path().app_cache_dir()?;
            std::fs::create_dir_all(&passing)?;
            let _ = tempfile::env::override_temp_dir(&passing);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(desktop)]
pub fn run() {
    // Before there is any window.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == hub::viewer::ARGUMENT)
    {
        std::process::exit(i32::from(!hub::viewer::is_done()));
    }
    // Another running app may hold it up for a moment.
    std::thread::spawn(hub::start);
    configure(tauri::Builder::default())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
