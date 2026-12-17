use crate::portal::{self, Dialog, Mode};
use crate::window::Window;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn trash_profile(path: &Path) -> Result<(), String> {
    let output = Command::new("gio")
        .args(["trash", "--"])
        .arg(path)
        .output()
        .map_err(|error| format!("Could not open the Trash: {error}"))?;
    if output.status.success() {
        return Ok(());
    }

    let detail = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "Could not move the profile to Trash: {}",
        detail.trim()
    ))
}

/// The program and the page that show the desktop's own mouse settings.
/// `desktops` is `XDG_CURRENT_DESKTOP`, such as `KDE` or `ubuntu:GNOME`.
fn mouse_settings_command(desktops: &str) -> Option<[&'static str; 2]> {
    desktops.split(':').find_map(|desktop| match desktop {
        "KDE" => Some(["systemsettings", "kcm_mouse"]),
        "GNOME" => Some(["gnome-control-center", "mouse"]),
        _ => None,
    })
}

/// The command for this desktop, if its program is installed.
pub fn mouse_settings() -> Option<[&'static str; 2]> {
    let command = mouse_settings_command(&std::env::var("XDG_CURRENT_DESKTOP").ok()?)?;
    std::env::split_paths(&std::env::var_os("PATH")?)
        .any(|folder| folder.join(command[0]).is_file())
        .then_some(command)
}

pub fn open_mouse_settings() -> Result<(), String> {
    let [program, page] =
        mouse_settings().ok_or("Open the mouse settings from your desktop's menu.")?;
    let mut window = Command::new(program)
        .arg(page)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Could not open the mouse settings: {error}"))?;
    // Nothing depends on how it ends, but a finished process must be waited for.
    std::thread::spawn(move || window.wait());
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Picker {
    OpenProfile,
    SaveProfile,
    AddFolder,
    ImportMacro,
    ExportMacro,
    ExportProfile,
}

impl Picker {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "open" => Some(Self::OpenProfile),
            "save" => Some(Self::SaveProfile),
            "folder" => Some(Self::AddFolder),
            "macro" => Some(Self::ImportMacro),
            "export-macro" => Some(Self::ExportMacro),
            "export-profile" => Some(Self::ExportProfile),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::OpenProfile => "open",
            Self::SaveProfile => "save",
            Self::AddFolder => "folder",
            Self::ImportMacro => "macro",
            Self::ExportMacro => "export-macro",
            Self::ExportProfile => "export-profile",
        }
    }

    /// Show the file dialog of the desktop in front of `window`. `None` means that the user cancelled.
    /// `name` is the suggested name of the file without its ending, or empty.
    pub fn pick(
        self,
        window: &Window,
        start: &Path,
        name: &str,
    ) -> Result<Option<PathBuf>, String> {
        let window = window.export();
        portal::choose(&self.dialog(name), start, &window.name)
    }

    fn dialog(self, name: &str) -> Dialog {
        let (mode, title, filter) = match self {
            Self::OpenProfile => (
                Mode::Open,
                "Open Tanto profile",
                Some(("Tanto profiles", &["json", "pro"][..])),
            ),
            Self::SaveProfile => (
                Mode::Save,
                "Save Tanto profile",
                Some(("Tanto profiles", &["json"][..])),
            ),
            Self::AddFolder => (Mode::Folder, "Add folder of Tanto profiles", None),
            Self::ImportMacro => (
                Mode::Open,
                "Import Windows macro",
                Some(("Windows macros", &["macro"][..])),
            ),
            Self::ExportMacro => (
                Mode::Save,
                "Export Windows macro",
                Some(("Windows macros", &["macro"][..])),
            ),
            Self::ExportProfile => (
                Mode::Save,
                "Export Windows profile",
                Some(("Windows profiles", &["pro"][..])),
            ),
        };
        let name = match filter {
            // The name of a macro may contain a slash, but that of a file may not.
            Some((_, [ending, ..])) if !name.is_empty() => {
                format!("{}.{ending}", name.replace('/', "-"))
            }
            _ => String::new(),
        };
        Dialog {
            mode,
            title,
            filter,
            name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Picker, mouse_settings_command};

    #[test]
    fn suggests_a_name_with_the_ending_of_the_export() {
        for (kind, name, suggested) in [
            ("export-profile", "testing", "testing.pro"),
            ("export-profile", "v1.5", "v1.5.pro"),
            ("export-macro", "Copy/paste", "Copy-paste.macro"),
            ("save", "", ""),
            ("folder", "testing", ""),
        ] {
            let picker = Picker::from_name(kind).unwrap();
            assert_eq!(picker.dialog(name).name, suggested, "{kind} {name}");
        }
    }

    #[test]
    fn knows_the_mouse_settings_of_kde_and_gnome() {
        let kde = Some(["systemsettings", "kcm_mouse"]);
        let gnome = Some(["gnome-control-center", "mouse"]);
        for (desktops, command) in [
            ("KDE", kde),
            ("GNOME", gnome),
            ("ubuntu:GNOME", gnome),
            ("XFCE", None),
            ("", None),
        ] {
            assert_eq!(mouse_settings_command(desktops), command, "{desktops}");
        }
    }
}
