//! State that survives restarts: saved builds, settings, build files, and the bundled game data.

/// Makes the handler of the given commands and of the commands that read and write builds.
macro_rules! with_build_file_commands {
    ($($command:tt)*) => {
        tauri::generate_handler![
            $($command)*
            import::link::find_build_link,
            import::link::download_build_link,
            close_guard::close_app,
            shared_item_sets::list_shared_item_sets,
            shared_item_sets::share_item_set,
            shared_item_sets::add_shared_item_set,
            shared_item_sets::edit_shared_item_set,
            shared_items::list_shared_items,
            shared_items::share_item,
            shared_items::share_item_text,
            shared_items::add_shared_item,
            shared_items::delete_shared_item,
            saved_builds::list_saved_builds,
            saved_builds::save_build,
            saved_builds::load_saved_build,
            saved_builds::evaluate_saved_build,
            saved_builds::compare_saved_build,
            saved_builds::create_saved_folder,
            saved_builds::rename_saved,
            saved_builds::copy_saved,
            saved_builds::delete_saved,
            build_files::import_build_file,
            build_files::export_build_file,
            build_planner::build_planner_file_path,
            build_planner::build_planner_display_file_path,
            build_planner::export_build_planner_file,
            build_planner::export_build_planner_loadouts,
            build_planner::open_build_planner_folder,
            view_state::set_view_state
        ]
    };
}

pub(crate) mod build_files;
pub(crate) mod build_planner;
pub(crate) mod bundled_data;
pub(crate) mod close_guard;
pub(crate) mod saved_builds;
pub(crate) mod settings;
pub(crate) mod shared_item_sets;
pub(crate) mod shared_items;
#[cfg(test)]
mod shared_items_tests;
pub(crate) mod view_state;

#[cfg(test)]
mod saved_builds_tests;
#[cfg(test)]
mod settings_tests;
