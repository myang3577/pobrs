//! What depends on how pobrs is installed and launched: the folder of its game data, the link
//! schemes that a packaged app opens, the single running instance, and the updates of a packaged
//! app.

pub mod bundled_data;
pub mod instance;
pub mod link_handler;
pub mod updater;
