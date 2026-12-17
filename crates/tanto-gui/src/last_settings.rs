use std::fs;
use std::path::{Path, PathBuf};
use tanto_driver::profile::Profile;

/// The settings that this app last read from or saved to the mouse, in a file. Over
/// Bluetooth the mouse cannot be read, so they are the best guess there.
#[derive(Clone)]
pub struct LastSettings(Option<PathBuf>);

impl LastSettings {
    /// Without a file, nothing is remembered.
    pub fn new(file: Option<PathBuf>) -> Self {
        Self(file)
    }

    pub fn load(&self) -> Option<Profile> {
        Profile::load(self.0.as_ref()?).ok()
    }

    /// All settings were read.
    pub fn replace(&self, profile: &Profile) {
        let Some(file) = &self.0 else {
            return;
        };
        if save(profile, file).is_err() {
            // Old settings would be wrong now.
            let _ = fs::remove_file(file);
        }
    }

    /// One block was saved. Blocks that were never read or saved count as those of Main.
    pub fn update(&self, saved: &Profile, report_id: u8) {
        let mut profile = self.load().unwrap_or_else(Profile::main);
        copy_block(saved, &mut profile, report_id);
        self.replace(&profile);
    }
}

fn save(profile: &Profile, file: &Path) -> Result<(), String> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    profile.save(file)
}

/// Copy the settings that this report contains.
fn copy_block(from: &Profile, to: &mut Profile, report_id: u8) {
    let from = from.clone();
    match report_id {
        0x04 => {
            to.stages = from.stages;
            to.active_stage = from.active_stage;
            to.advanced.angle_snapping = from.advanced.angle_snapping;
            to.advanced.ripple_control = from.advanced.ripple_control;
        }
        0x05 => {
            to.advanced.hibernation_minutes = from.advanced.hibernation_minutes;
            to.advanced.sleep_seconds = from.advanced.sleep_seconds;
            to.advanced.debounce_ms = from.advanced.debounce_ms;
        }
        0x06 => to.polling_hz = from.polling_hz,
        0x08 => {
            to.other_actions = from.other_actions;
            to.forward_action = from.forward_action;
            to.back_action = from.back_action;
            to.shortcuts = from.shortcuts;
            to.temporary_dpi = from.temporary_dpi;
            to.macros = from.macros;
            to.macro_bindings = from.macro_bindings;
            to.macro_repeats = from.macro_repeats;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tanto_driver::profile::{DpiStage, MACRO, Macro, MacroEvent, MacroRepeat};
    use tanto_driver::protocol::prepare_block;

    /// Differs from Main in every block.
    fn other() -> Profile {
        let mut profile = Profile::main();
        profile.stages[0] = DpiStage {
            dpi: Some(400),
            enabled: true,
        };
        profile.active_stage = Some(3);
        profile.advanced.angle_snapping = Some(true);
        profile.advanced.ripple_control = Some(false);
        profile.advanced.hibernation_minutes = Some(20);
        profile.advanced.sleep_seconds = Some(60);
        profile.advanced.debounce_ms = Some(4);
        profile.polling_hz = Some(500);
        profile.other_actions[2] = Some(2);
        profile.back_action = Some(1);
        profile.forward_action = Some(MACRO);
        profile.macro_bindings[4] = Some("A macro with a name of over 20 letters".into());
        profile.macro_repeats[4] = MacroRepeat::WhileHeld;
        let event = |pressed| MacroEvent {
            code: 4,
            pressed,
            delay_ms: 10,
        };
        profile.macros.push(Macro {
            name: "A macro with a name of over 20 letters".into(),
            events: vec![event(true), event(false)],
        });
        profile
    }

    #[test]
    fn remembers_each_block_that_was_saved() {
        let scratch = std::env::temp_dir().join(format!("tanto-last-{}", std::process::id()));
        let last = LastSettings::new(Some(scratch.join("data/last-settings.json")));
        assert_eq!(last.load(), None);
        let blocks = [0x04, 0x05, 0x06, 0x08];
        for (index, block) in blocks.into_iter().enumerate() {
            last.update(&other(), block);
            let known = last.load().unwrap();
            for (position, block) in blocks.into_iter().enumerate() {
                let expected = if position <= index {
                    other()
                } else {
                    Profile::main()
                };
                let bytes = |profile| format!("{:?}", prepare_block(profile, block).unwrap());
                assert_eq!(bytes(&known), bytes(&expected), "{block:#04x}");
            }
        }
        assert_eq!(last.load(), Some(other()));
        last.replace(&Profile::main());
        assert_eq!(last.load(), Some(Profile::main()));

        // A damaged file is the same as none.
        fs::write(scratch.join("data/last-settings.json"), "{").unwrap();
        assert_eq!(last.load(), None);
        fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn remembers_nothing_without_a_file() {
        let last = LastSettings::new(None);
        last.update(&other(), 0x04);
        last.replace(&other());
        assert_eq!(last.load(), None);
    }
}
