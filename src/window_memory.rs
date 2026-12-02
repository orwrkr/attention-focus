//! The last window position and size that can be restored.
//!
//! Hiding to the tray minimizes the window first, and Windows reports a minimized window far outside the
//! screen with an empty client area. eframe saves whatever the window reports, so exiting from the tray
//! stored that, and the next start fell back to the default size in the center. See ADR-0044.

use egui_winit::{WindowSettings, winit::window::Window};

/// The key under which eframe saves and loads its own window settings.
const KEY: &str = "window";

#[derive(Default)]
pub struct WindowMemory(Option<WindowSettings>);

impl WindowMemory {
    pub fn restore(storage: Option<&dyn eframe::Storage>) -> Self {
        let saved = storage.and_then(|storage| eframe::get_value(storage, KEY));
        Self(saved.filter(usable))
    }

    /// Call on every frame of the window. A minimized window keeps the previous settings.
    pub fn observe(&mut self, zoom_factor: f32, window: &Window) {
        let minimized = window.is_minimized().unwrap_or(false);
        self.update(minimized, |normal| {
            WindowSettings::from_window(zoom_factor, window, normal)
        });
    }

    fn update(
        &mut self,
        minimized: bool,
        read: impl FnOnce(Option<egui_winit::WindowGeometry>) -> WindowSettings,
    ) {
        if minimized {
            return;
        }
        // A maximized window keeps the geometry it had before, to return to.
        let settings = read(self.0.map(|settings| settings.normal_geometry()));
        if usable(&settings) {
            self.0 = Some(settings);
        }
    }

    /// Call from `App::save`, which runs after eframe has stored its own value.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        match &self.0 {
            Some(settings) => eframe::set_value(storage, KEY, settings),
            // Never shown and nothing usable saved: start with the default size in the center.
            None => storage.remove_string(KEY),
        }
    }
}

/// eframe raises an empty size to 64 points, so nothing at or below that was a real window.
fn usable(settings: &WindowSettings) -> bool {
    let size = settings.inner_size_points();
    size.x > 64.0 && size.y > 64.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::Storage;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Memory(HashMap<String, String>);
    impl Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    fn settings(x: f32, y: f32, width: f32, height: f32, maximized: bool) -> WindowSettings {
        serde_json::from_value(serde_json::json!({
            "normal_geometry": {
                "outer_position_pixels": {"x": x, "y": y},
                "scale_factor": 1.5,
                "inner_size_points": {"x": width, "y": height},
            },
            "fullscreen": false,
            "maximized": maximized,
        }))
        .unwrap()
    }
    /// What eframe stores for a window that is minimized in the tray.
    fn minimized() -> WindowSettings {
        settings(-32000.0, -32000.0, 0.0, 0.0, false)
    }
    fn text(settings: &WindowSettings) -> String {
        let mut storage = Memory::default();
        eframe::set_value(&mut storage, KEY, settings);
        storage.get_string(KEY).unwrap()
    }

    #[test]
    fn exiting_from_the_tray_saves_the_geometry_from_before_it_was_hidden() {
        let placed = settings(300.0, 200.0, 700.0, 900.0, false);
        let mut storage = Memory::default();
        let mut memory = WindowMemory::restore(Some(&storage));
        memory.update(false, |_| placed);
        memory.update(true, |_| minimized());
        eframe::set_value(&mut storage, KEY, &minimized());
        memory.save(&mut storage);
        assert_eq!(storage.get_string(KEY).unwrap(), text(&placed));
        // A run that starts hidden and exits without showing the window keeps it as well.
        let memory = WindowMemory::restore(Some(&storage));
        eframe::set_value(&mut storage, KEY, &minimized());
        memory.save(&mut storage);
        assert_eq!(storage.get_string(KEY).unwrap(), text(&placed));
    }

    #[test]
    fn a_maximized_window_keeps_the_geometry_to_return_to() {
        let placed = settings(300.0, 200.0, 700.0, 900.0, false);
        let mut memory = WindowMemory::default();
        memory.update(false, |_| placed);
        memory.update(false, |normal| {
            assert_eq!(
                format!("{normal:?}"),
                format!("{:?}", Some(placed.normal_geometry()))
            );
            settings(300.0, 200.0, 700.0, 900.0, true)
        });
        let mut storage = Memory::default();
        memory.save(&mut storage);
        let saved = storage.get_string(KEY).unwrap();
        assert_eq!(
            saved,
            text(&settings(300.0, 200.0, 700.0, 900.0, true)),
            "the maximized flag and the geometry behind it"
        );
    }

    #[test]
    fn geometry_saved_by_earlier_versions_in_the_tray_is_dropped() {
        for broken in [minimized(), settings(0.0, 0.0, 64.0, 64.0, false)] {
            let mut storage = Memory::default();
            eframe::set_value(&mut storage, KEY, &broken);
            let memory = WindowMemory::restore(Some(&storage));
            assert!(memory.0.is_none());
            memory.save(&mut storage);
            assert!(storage.get_string(KEY).is_none(), "the next start centers");
        }
    }
}
