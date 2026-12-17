use crate::portal::{self, Dialog, Mode};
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

    /// Show the file dialog of the desktop. `None` means that the user cancelled.
    pub fn pick(self, start: &Path) -> Result<Option<PathBuf>, String> {
        portal::choose(&self.dialog(), start)
    }

    fn dialog(self) -> Dialog {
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
        Dialog {
            mode,
            title,
            filter,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mouse_settings_command;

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
