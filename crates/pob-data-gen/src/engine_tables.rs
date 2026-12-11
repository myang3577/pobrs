//! The lookup tables that an engine makes from a game data bundle.

use std::any::Any;
use std::sync::{Arc, OnceLock};

/// The tables of the engine of the game. A calculation reads them many times, and the engine makes
/// them only once for a bundle.
#[derive(Debug, Default)]
pub struct EngineTables(OnceLock<Arc<dyn Any + Send + Sync>>);

impl Clone for EngineTables {
    /// The clone can get other data, so it starts without tables.
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for EngineTables {
    /// The tables follow from the data, so they do not change a comparison of bundles.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl EngineTables {
    /// Returns the tables. The first call makes them.
    pub fn get_or_init<T: Any + Send + Sync>(&self, make: impl Fn() -> T) -> Arc<T> {
        let tables = Arc::clone(self.0.get_or_init(|| Arc::new(make())));
        tables.downcast().unwrap_or_else(|_| Arc::new(make()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_the_tables_once_for_a_bundle() {
        let tables = EngineTables::default();
        let first = tables.get_or_init(|| String::from("a"));
        assert!(Arc::ptr_eq(
            &first,
            &tables.get_or_init(|| String::from("b"))
        ));
        assert_eq!(
            *tables.clone().get_or_init(|| String::from("b")),
            "b".to_owned()
        );
        assert_eq!(*tables.get_or_init(|| 1), 1);
    }
}
