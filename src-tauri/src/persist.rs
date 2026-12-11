//! State that survives restarts: saved builds, settings, build files, and the bundled game data.

/// Makes the handler of the given commands and of the commands that read and write builds.
macro_rules! with_build_file_commands {
    ($($command:tt)*) => {
        tauri::generate_handler![
            $($command)*
            import::link::find_build_link,
            import::link::download_build_link,
            close_guard::close_app,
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
            build_files::export_build_file
        ]
    };
}

pub(crate) mod build_files;
pub(crate) mod bundled_data;
pub(crate) mod close_guard;
pub(crate) mod saved_builds;
pub(crate) mod settings;

#[cfg(test)]
mod saved_builds_tests;
#[cfg(test)]
mod settings_tests;
