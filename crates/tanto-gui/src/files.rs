use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn trash_profile(path: &Path) -> Result<(), String> {
    let output = Command::new("gio")
        .args(["trash", "--"])
        .arg(path)
        .output()
        .map_err(|error| format!("Could not open the desktop Trash: {error}"))?;
    if output.status.success() {
        return Ok(());
    }

    let detail = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "Could not move the profile to Trash: {}",
        detail.trim()
    ))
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

    pub fn pick(self, start: &Path) -> Result<Option<PathBuf>, String> {
        let (mode, title, filter) = match self {
            Self::OpenProfile => (
                "--getopenfilename",
                "Open Tanto profile",
                Some("Tanto profiles (*.json *.pro *.JSON *.PRO)"),
            ),
            Self::SaveProfile => (
                "--getsavefilename",
                "Save Tanto profile",
                Some("Tanto profiles (*.json *.JSON)"),
            ),
            Self::AddFolder => (
                "--getexistingdirectory",
                "Add folder of Tanto profiles",
                None,
            ),
            Self::ImportMacro => (
                "--getopenfilename",
                "Import Windows macro",
                Some("Windows macros (*.macro *.MACRO)"),
            ),
            Self::ExportMacro => (
                "--getsavefilename",
                "Export Windows macro",
                Some("Windows macros (*.macro *.MACRO)"),
            ),
            Self::ExportProfile => (
                "--getsavefilename",
                "Export Windows profile",
                Some("Windows profiles (*.pro *.PRO)"),
            ),
        };

        // On Plasma KDialog uses the Qt KDE platform integration for the file browser.
        let output = Command::new("kdialog")
            .env("QT_QPA_PLATFORMTHEME", "kde")
            .args(["--title", title, mode])
            .arg(start)
            .args(filter)
            .output()
            .map_err(|error| {
                if error.kind() == io::ErrorKind::NotFound {
                    "Install kdialog to use the native KDE file picker.".into()
                } else {
                    format!("Could not open the native KDE file picker: {error}")
                }
            })?;
        match output.status.code() {
            Some(0) => {
                let path = String::from_utf8(output.stdout)
                    .map_err(|_| "The file name is not valid UTF-8.")?;
                let path = PathBuf::from(path.strip_suffix('\n').unwrap_or(&path));
                if !path.is_absolute() {
                    return Err("The native file picker did not return a local path.".into());
                }
                Ok(Some(path))
            }
            Some(1) => Ok(None), // The user cancelled.
            _ => Err("The native KDE file picker exited unexpectedly.".into()),
        }
    }
}
