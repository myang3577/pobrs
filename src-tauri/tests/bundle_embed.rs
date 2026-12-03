//! Verifies that the default desktop build embeds the built frontend assets.

#[test]
#[cfg(feature = "custom-protocol")]
fn release_context_embeds_frontend_bundle() {
    const {
        assert!(!cfg!(dev), "custom-protocol must disable dev-server mode");
    }
    let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
    assert!(
        context
            .assets()
            .get(&tauri::utils::assets::AssetKey::from("index.html"))
            .is_some(),
        "embedded frontendDist must contain index.html"
    );
}
