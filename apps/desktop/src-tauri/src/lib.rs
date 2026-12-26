mod commands;
mod error;
mod pages;
mod state;

use state::AppState;

/// State and commands, for the app and for the end-to-end test's mock runtime.
pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::campaign::create_campaign,
            commands::campaign::open_campaign,
            commands::character::list_characters,
            commands::character::get_starting_balance,
            commands::character::get_character,
            commands::ledger::apply_event,
            commands::ledger::apply_events,
            commands::ledger::record_condition,
            commands::magic::new_spell,
            commands::magic::list_spells_allowed,
            commands::magic::new_power,
            commands::magic::list_mentor_choices,
            commands::magic::new_complex_form,
            commands::ledger::get_ledger,
            commands::house_rules::list_rule_sets,
            commands::house_rules::save_rule_set,
            commands::house_rules::delete_rule_set,
            commands::custom_data::list_books,
            commands::custom_data::list_custom_data,
            commands::custom_data::add_custom_data,
            commands::custom_data::remove_custom_data,
            commands::custom_data::custom_data_notes,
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
            commands::game_data::load_game_data,
            commands::game_data::get_skills,
            commands::game_data::get_qualities,
            commands::game_data::check_qualities,
            commands::game_data::get_spells,
            commands::game_data::get_adept_powers,
            commands::game_data::get_complex_forms,
            commands::character::update_notes,
            commands::character::update_tradition_name,
            commands::paths::debug_check_file,
            commands::paths::get_campaigns_dir,
            commands::paths::get_recent_campaigns,
            commands::paths::record_recent_campaign,
            commands::details::get_details,
            commands::details::save_details,
            commands::details::add_portrait,
            commands::details::remove_portrait,
            commands::details::make_main_portrait,
            commands::sheets::preview_sheet,
            commands::sheets::save_sheet,
            commands::sheets::print_sheet,
            commands::sheets::list_own_sheets,
            commands::sheets::write_example_sheet,
            commands::import_export::export_character_json,
            commands::import_export::import_character_json,
            commands::import_export::import_chummer_character,
            commands::import_export::export_chummer_character,
        ])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    configure(tauri::Builder::default())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
