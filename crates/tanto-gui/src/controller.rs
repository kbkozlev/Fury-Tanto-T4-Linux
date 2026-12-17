use crate::backend::{Inventory, MouseMonitor, Target, WriteError, discover, watch};
use crate::files::{Picker, mouse_settings, open_mouse_settings, trash_profile};
use crate::last_settings::LastSettings;
use crate::library::ProfileLibrary;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QUrl};
use serde_json::json;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::mpsc::{Receiver, TryRecvError};
use tanto_driver::profile::{
    CUSTOM_SHORTCUT, MACRO, MACRO_EVENT_LIMIT, Macro, MacroEvent, Profile, TEMPORARY_DPI,
    WINDOWS_MACRO_NAME_LIMIT, export_windows_macro, export_windows_profile, import_windows_macro,
};
use tanto_driver::protocol::{Updates, check_macro, prepare_block};
use tanto_driver::readback::MouseSettings;
use tanto_driver::{ACTIONS, BUTTON_NAMES, LINUX_KEYS, MACRO_EXTRA_KEYS, SHORTCUT_KEYS};

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
    }

    impl cxx_qt::Threading for Editor {}

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, status)]
        #[qproperty(QString, devices_json)]
        #[qproperty(QString, profiles_json)]
        #[qproperty(bool, busy)]
        #[qproperty(i32, live_dpi_stage)]
        #[qproperty(bool, watching_dpi)]
        #[qproperty(i32, battery_percent)]
        #[qproperty(bool, battery_charging)]
        #[qproperty(bool, live_writing)]
        type Editor = super::EditorRust;

        #[qinvokable]
        fn main_profile(self: &Editor) -> QString;
        #[qinvokable]
        fn controls(self: &Editor) -> QString;
        #[qinvokable]
        fn is_demo(self: &Editor) -> bool;
        #[qinvokable]
        fn has_mouse_settings(self: &Editor) -> bool;
        #[qinvokable]
        fn open_mouse_settings(self: Pin<&mut Editor>);
        #[qinvokable]
        fn refresh(self: Pin<&mut Editor>);
        #[qsignal]
        fn devices_refreshed(self: Pin<&mut Editor>);
        #[qinvokable]
        fn refresh_profiles(self: Pin<&mut Editor>);
        #[qinvokable]
        fn profile_key(self: &Editor, url: &QUrl) -> QString;
        #[qinvokable]
        fn poll_job(self: Pin<&mut Editor>);
        #[qinvokable]
        fn watch_device(self: Pin<&mut Editor>, device_index: i32);
        #[qinvokable]
        fn poll_mouse(self: Pin<&mut Editor>);
        #[qinvokable]
        fn choose_file(self: Pin<&mut Editor>, kind: &QString);
        #[qsignal]
        fn file_picked(self: Pin<&mut Editor>, kind: &QString, file: &QUrl);
        #[qinvokable]
        fn load_profile(self: Pin<&mut Editor>, url: &QUrl) -> QString;
        #[qinvokable]
        fn save_profile(self: Pin<&mut Editor>, url: &QUrl, data: &QString) -> QUrl;
        #[qinvokable]
        fn export_profile(self: Pin<&mut Editor>, url: &QUrl, data: &QString);
        #[qinvokable]
        fn rename_profile(self: Pin<&mut Editor>, url: &QUrl, name: &QString) -> QUrl;
        #[qinvokable]
        fn remove_profile(self: Pin<&mut Editor>, url: &QUrl, trash: bool);
        #[qsignal]
        fn profile_removed(self: Pin<&mut Editor>, file: &QUrl);
        #[qinvokable]
        fn apply_live(
            self: Pin<&mut Editor>,
            device_index: i32,
            data: &QString,
            report_id: i32,
        ) -> bool;
        /// Read the settings of the mouse, or look up the last known ones if it cannot
        /// be read. False if there is nothing to show. `current` is the profile shown now.
        #[qinvokable]
        fn read_mouse(self: Pin<&mut Editor>, device_index: i32, current: &QString) -> bool;
        /// `found` is what the profile shown should be: see `find_profile`.
        #[qsignal]
        fn mouse_read(self: Pin<&mut Editor>, found: &QString);
        #[qsignal]
        fn read_failed(self: Pin<&mut Editor>);
        #[qsignal]
        fn write_failed(self: Pin<&mut Editor>, message: &QString, silent: bool);
        #[qsignal]
        fn mouse_heard(self: Pin<&mut Editor>);
        #[qinvokable]
        fn import_macro(self: Pin<&mut Editor>, url: &QUrl, data: &QString) -> QString;
        #[qinvokable]
        fn export_macro(self: Pin<&mut Editor>, url: &QUrl, data: &QString, index: i32);
        #[qinvokable]
        fn read_macro(self: &Editor, text: &QString) -> QString;
        #[qinvokable]
        fn edit_macro(
            self: Pin<&mut Editor>,
            data: &QString,
            index: i32,
            name: &QString,
            text: &QString,
        ) -> QString;
        #[qinvokable]
        fn remove_macro(self: Pin<&mut Editor>, data: &QString, index: i32) -> QString;
    }
}

enum JobResult {
    Devices(Inventory),
    Write(Result<String, WriteError>),
    Read(Result<Box<FoundProfile>, String>),
    File(Picker, Result<Option<Picked>, String>),
    Trash(PathBuf, Result<(), String>),
}

/// The profile that is on the mouse.
struct FoundProfile {
    source: ProfileSource,
    profile: Profile,
    stage: Option<u8>,
    lost_macro: bool,
}

enum ProfileSource {
    /// The one that was shown already.
    Current,
    Main,
    File(PathBuf),
    /// No known profile has these settings.
    Mouse,
    /// The same, for a mouse that cannot be read.
    LastKnown,
}

/// Find the profile with the settings of the mouse, which does not keep its name.
fn find_profile(settings: &MouseSettings, current: Profile, files: &[PathBuf]) -> FoundProfile {
    let matches = |profile: &Profile| settings.matches(profile);
    let (source, profile) = find_match(matches, current, files)
        .unwrap_or_else(|| (ProfileSource::Mouse, settings.profile().clone()));
    FoundProfile {
        source,
        profile,
        stage: settings.profile().active_stage,
        lost_macro: settings.lost_macro(),
    }
}

/// The same for a mouse that cannot be read. The polling rate does not count, because
/// it cannot be saved over Bluetooth.
fn find_last_known(known: Profile, current: Profile, files: &[PathBuf]) -> FoundProfile {
    let settings = MouseSettings::after_applying(&known);
    let matches = |profile: &Profile| {
        let mut profile = profile.clone();
        profile.polling_hz = known.polling_hz;
        settings
            .as_ref()
            .is_ok_and(|settings| settings.matches(&profile))
    };
    let found = find_match(matches, current, files);
    let lost_macro = known.lacks_macro();
    let (source, profile) = found.unwrap_or((ProfileSource::LastKnown, known));
    FoundProfile {
        source,
        profile,
        // A button can have changed it since.
        stage: None,
        lost_macro,
    }
}

fn find_match(
    matches: impl Fn(&Profile) -> bool,
    current: Profile,
    files: &[PathBuf],
) -> Option<(ProfileSource, Profile)> {
    if matches(&current) {
        return Some((ProfileSource::Current, current));
    }
    if matches(&Profile::main()) {
        return Some((ProfileSource::Main, Profile::main()));
    }
    files.iter().find_map(|path| {
        let profile = Profile::load(path).ok()?;
        matches(&profile).then(|| (ProfileSource::File(path.clone()), profile))
    })
}

enum Picked {
    File(PathBuf),
    Folder(Vec<PathBuf>),
}

pub struct EditorRust {
    status: QString,
    devices_json: QString,
    profiles_json: QString,
    busy: bool,
    live_dpi_stage: i32,
    watching_dpi: bool,
    /// -1 until the selected mouse reports its level.
    battery_percent: i32,
    battery_charging: bool,
    live_writing: bool,
    monitor: Option<MouseMonitor>,
    demo: bool,
    targets: Vec<Option<Target>>,
    job: Option<Receiver<JobResult>>,
    watching_connections: bool,
    /// Found by the watcher while a job was running.
    found_inventory: Option<Inventory>,
    library: ProfileLibrary,
    last_settings: LastSettings,
}

impl Default for EditorRust {
    fn default() -> Self {
        let demo = std::env::args().any(|arg| arg == "--mock" || arg == "--smoke-test");
        let library = ProfileLibrary::new();
        // The demo has no mouse to remember.
        let last_settings = library.last_settings_file().filter(|_| !demo);
        Self {
            status: QString::default(),
            devices_json: QString::from("[]"),
            profiles_json: QString::from("[]"),
            busy: false,
            live_dpi_stage: 0,
            watching_dpi: false,
            battery_percent: -1,
            battery_charging: false,
            live_writing: false,
            monitor: None,
            demo,
            targets: Vec::new(),
            job: None,
            watching_connections: false,
            found_inventory: None,
            library,
            last_settings: LastSettings::new(last_settings),
        }
    }
}

/// A submenu's title and its groups of entries, split by separators.
type Submenu = (&'static str, &'static [&'static [MenuEntry]]);
/// Action code, and a shorter label where the submenu already gives the context.
type MenuEntry = (u8, Option<&'static str>);

/// Submenus for choosing a button action. Macro and Disabled are not in a
/// submenu; the menu itself adds them.
const ACTION_MENU: &[Submenu] = &[
    (
        "Main functions",
        &[&[
            (0x01, None),
            (0x02, None),
            (0x03, None),
            (0x09, None),
            (0x0a, None),
            (0x04, None),
            (0x05, None),
        ]],
    ),
    (
        "Scroll wheel",
        &[&[
            (0x0b, None),
            (0x0c, None),
            (0x0d, Some("Tilt left")),
            (0x0e, Some("Tilt right")),
        ]],
    ),
    (
        "DPI",
        &[&[(0x06, None), (0x07, None), (0x08, None), (0x16, None)]],
    ),
    (
        "Shortcuts",
        &[
            &[(0x10, None)],
            &[
                (0x20, None),
                (0x21, None),
                (0x22, None),
                (0x27, None),
                (0x26, None),
                (0x28, None),
                (0x25, None),
            ],
            &[(0x23, None), (0x24, None), (0x29, None)],
            &[
                (0x2b, None),
                (0x2a, None),
                (0x2c, None),
                (0x2e, None),
                (0x32, None),
                (0x2d, None),
            ],
        ],
    ),
    (
        "Media",
        &[&[
            (0x41, None),
            (0x43, None),
            (0x44, None),
            (0x42, Some("Stop")),
            (0x45, None),
            (0x46, None),
            (0x47, None),
        ]],
    ),
    (
        "Browser",
        &[&[
            (0x53, Some("Back")),
            (0x52, Some("Forward")),
            (0x55, Some("Refresh")),
            (0x54, Some("Stop loading")),
            (0x50, Some("Home")),
            (0x56, Some("Search")),
            (0x51, Some("Bookmarks (Ctrl+Shift+O)")),
        ]],
    ),
    (
        "Applications",
        &[&[
            (0x59, Some("File manager")),
            (0x58, Some("Calculator")),
            (0x57, Some("Email")),
            (0x40, Some("Media player")),
        ]],
    ),
];

fn controls_json() -> String {
    let named = |keys: &[(u8, &str)]| -> Vec<_> {
        let keys = keys.iter();
        keys.map(|(code, label)| json!({"code": code, "label": label}))
            .collect()
    };
    let keys = named(SHORTCUT_KEYS);
    let macro_keys = [named(MACRO_EXTRA_KEYS), keys.clone()].concat();
    let actions: Vec<_> = ACTIONS
        .iter()
        .map(|(id, label, wire)| {
            json!({
                "code": id,
                "label": label,
                "writable": wire.is_some() || [CUSTOM_SHORTCUT, MACRO, TEMPORARY_DPI].contains(id),
            })
        })
        .collect();
    let menu: Vec<_> = ACTION_MENU
        .iter()
        .map(|(title, groups)| {
            let groups: Vec<Vec<_>> = groups
                .iter()
                .map(|group| {
                    group
                        .iter()
                        .map(|(code, label)| json!({"code": code, "label": label}))
                        .collect()
                })
                .collect();
            json!({"title": title, "groups": groups})
        })
        .collect();
    json!({
        "buttons": BUTTON_NAMES,
        "actions": actions,
        "menu": menu,
        "keys": keys,
        "macro_keys": macro_keys,
        "linux_keys": LINUX_KEYS,
    })
    .to_string()
}

impl ffi::Editor {
    fn main_profile(&self) -> QString {
        QString::from(&Profile::main().to_json().expect("valid Main preset"))
    }

    fn controls(&self) -> QString {
        QString::from(&controls_json())
    }

    fn is_demo(&self) -> bool {
        self.rust().demo
    }

    fn has_mouse_settings(&self) -> bool {
        mouse_settings().is_some()
    }

    fn open_mouse_settings(self: Pin<&mut Self>) {
        if let Err(error) = open_mouse_settings() {
            self.set_status(QString::from(&error));
        }
    }

    fn refresh(mut self: Pin<&mut Self>) {
        if self.rust().busy {
            return;
        }
        self.as_mut().watch_connections();
        let demo = self.rust().demo;
        self.as_mut()
            .set_status(QString::from("Looking for the mouse…"));
        self.start_job(move || JobResult::Devices(discover(demo)));
    }

    fn watch_connections(mut self: Pin<&mut Self>) {
        if self.rust().demo || self.rust().watching_connections {
            return;
        }
        let window = self.qt_thread();
        // Without this thread, the refresh button still works.
        self.as_mut().rust_mut().watching_connections = std::thread::Builder::new()
            .name("tanto-connections".into())
            .spawn(move || {
                watch(|inventory| {
                    window
                        .queue(move |editor| editor.connections_changed(inventory))
                        .is_ok()
                });
            })
            .is_ok();
    }

    fn connections_changed(mut self: Pin<&mut Self>, inventory: Inventory) {
        if self.rust().busy {
            self.as_mut().rust_mut().found_inventory = Some(inventory);
            return;
        }
        // Another device may have caused this, or the mouse may be back already.
        let entries = QString::from(&json!(inventory.entries).to_string());
        if inventory.targets != self.rust().targets || entries != self.rust().devices_json {
            self.show_inventory(inventory);
        } else if !self.rust().watching_dpi {
            self.devices_refreshed();
        }
    }

    fn show_inventory(mut self: Pin<&mut Self>, inventory: Inventory) {
        let status = if inventory.entries.is_empty() {
            "No mouse found."
        } else if self.rust().demo {
            "Demo mode: no mouse is used."
        } else {
            ""
        };
        let message = std::iter::once(status.to_owned())
            .chain(inventory.notes)
            .filter(|note| !note.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        self.as_mut().rust_mut().targets = inventory.targets;
        self.as_mut()
            .set_devices_json(QString::from(&json!(inventory.entries).to_string()));
        self.as_mut().devices_refreshed();
        self.set_status(QString::from(&message));
    }

    fn watch_device(self: Pin<&mut Self>, device_index: i32) {
        let monitor = usize::try_from(device_index)
            .ok()
            .and_then(|index| self.rust().targets.get(index))
            .and_then(Option::as_ref)
            .and_then(Target::monitor);
        self.set_monitor(monitor);
    }

    fn set_monitor(mut self: Pin<&mut Self>, monitor: Option<MouseMonitor>) {
        let watching = monitor.is_some();
        self.as_mut().rust_mut().monitor = monitor;
        self.as_mut().set_live_dpi_stage(0);
        self.as_mut().set_battery_percent(-1);
        self.as_mut().set_battery_charging(false);
        self.set_watching_dpi(watching);
    }

    fn poll_mouse(mut self: Pin<&mut Self>) {
        let result = self
            .as_mut()
            .rust_mut()
            .monitor
            .as_mut()
            .map(MouseMonitor::latest);
        match result {
            Some(Ok(updates)) => {
                if let Some(stage) = updates.stage {
                    self.as_mut().set_live_dpi_stage(i32::from(stage));
                }
                if let Some(battery) = updates.battery {
                    self.as_mut().set_battery_charging(battery.charging);
                    self.as_mut()
                        .set_battery_percent(i32::from(battery.percent));
                }
                if updates != Updates::default() {
                    self.mouse_heard();
                }
            }
            Some(Err(_)) => self.set_monitor(None),
            None => {}
        }
    }

    fn refresh_profiles(self: Pin<&mut Self>) {
        let files: Vec<_> = self
            .rust()
            .library
            .entries()
            .into_iter()
            .filter_map(|path| {
                let name = path.file_stem()?.to_str()?;
                let location = path.to_str()?;
                let url = file_url(&path);
                Some(json!({
                    "name": name,
                    "url": self.profile_key(&url).to_string(),
                    "location": location,
                }))
            })
            .collect();
        self.set_profiles_json(QString::from(&json!(files).to_string()));
    }

    fn profile_key(&self, url: &QUrl) -> QString {
        url.to_qstring()
    }

    fn choose_file(mut self: Pin<&mut Self>, kind: &QString) {
        if self.rust().busy {
            return;
        }
        let Some(picker) = Picker::from_name(&kind.to_string()) else {
            return;
        };
        let start = self.rust().library.picker_folder();
        self.as_mut()
            .set_status(QString::from("Waiting for the file dialog…"));
        self.start_job(move || {
            let result = picker.pick(&start).and_then(|path| {
                path.map(|path| {
                    if matches!(picker, Picker::AddFolder) {
                        ProfileLibrary::find_profiles(&path)
                            .map(Picked::Folder)
                            .map_err(|error| error.to_string())
                    } else {
                        let path = if matches!(picker, Picker::OpenProfile) {
                            path.canonicalize().unwrap_or(path)
                        } else {
                            path
                        };
                        Ok(Picked::File(path))
                    }
                })
                .transpose()
            });
            JobResult::File(picker, result)
        });
    }

    fn start_job(mut self: Pin<&mut Self>, work: impl FnOnce() -> JobResult + Send + 'static) {
        let (sender, receiver) = std::sync::mpsc::channel();
        match std::thread::Builder::new()
            .name("tanto-worker".into())
            .spawn(move || {
                let _ = sender.send(work());
            }) {
            Ok(_) => {
                self.as_mut().rust_mut().job = Some(receiver);
                self.set_busy(true);
            }
            Err(error) => self.set_status(QString::from(&format!("Could not start: {error}"))),
        }
    }

    fn poll_job(mut self: Pin<&mut Self>) {
        let Some(job) = self.rust().job.as_ref() else {
            return;
        };
        let result = match job.try_recv() {
            Err(TryRecvError::Empty) => return,
            result => result,
        };
        self.as_mut().rust_mut().job = None;
        match result {
            Ok(JobResult::Devices(inventory)) => self.as_mut().show_inventory(inventory),
            Ok(JobResult::Write(result)) => {
                let silent = result.as_ref().err().map(|error| error.silent);
                let message = result.unwrap_or_else(|error| error.message);
                let message = QString::from(&message);
                self.as_mut().set_status(message.clone());
                if let Some(silent) = silent {
                    self.as_mut().write_failed(&message, silent);
                }
            }
            Ok(JobResult::Read(Ok(found))) => self.as_mut().show_mouse_settings(&found),
            Ok(JobResult::Read(Err(error))) => {
                self.as_mut().set_status(QString::from(&error));
                self.as_mut().read_failed();
            }
            Ok(JobResult::File(picker, Ok(Some(Picked::File(path))))) => {
                self.as_mut().set_status(QString::default());
                self.as_mut()
                    .file_picked(&QString::from(picker.name()), &file_url(&path));
            }
            Ok(JobResult::File(_, Ok(Some(Picked::Folder(paths))))) => {
                let count = paths.len();
                let mut unsaved = 0;
                for path in paths {
                    if self.as_mut().rust_mut().library.remember(&path).is_err() {
                        unsaved += 1;
                    }
                }
                self.as_mut().refresh_profiles();
                let message = if count == 0 {
                    "No profiles found.".into()
                } else if unsaved > 0 {
                    format!(
                        "Found {count} profile(s). {unsaved} will be gone from the list after a restart."
                    )
                } else {
                    format!("Found {count} profile(s).")
                };
                self.as_mut().set_status(QString::from(&message));
            }
            Ok(JobResult::File(_, Ok(None))) => self.as_mut().set_status(QString::default()),
            Ok(JobResult::File(_, Err(error))) => self.as_mut().set_status(QString::from(&error)),
            Ok(JobResult::Trash(path, Ok(()))) => self.as_mut().finish_removal(&path, true),
            Ok(JobResult::Trash(_, Err(error))) => self.as_mut().set_status(QString::from(&error)),
            Err(_) => {
                let message = QString::from("Something went wrong. Try again.");
                self.as_mut().set_status(message.clone());
                if self.rust().live_writing {
                    self.as_mut().write_failed(&message, false);
                }
            }
        }
        self.as_mut().set_busy(false);
        self.as_mut().set_live_writing(false);
        if let Some(inventory) = self.as_mut().rust_mut().found_inventory.take() {
            self.connections_changed(inventory);
        }
    }

    fn load_profile(self: Pin<&mut Self>, url: &QUrl) -> QString {
        let result = local_path(url).and_then(|path| {
            let data = Profile::load(&path)?.to_json()?;
            Ok((path, data))
        });
        match result {
            Ok((path, profile)) => {
                self.remember_profile(&path, "Profile loaded.");
                QString::from(&profile)
            }
            Err(error) => {
                self.set_status(QString::from(&error));
                QString::default()
            }
        }
    }

    fn save_profile(self: Pin<&mut Self>, url: &QUrl, data: &QString) -> QUrl {
        let result = local_path(url).and_then(|path| {
            let path = with_extension(path, "json")?;
            decode(data)?.save(&path)?;
            Ok(path)
        });
        match result {
            Ok(path) => {
                self.remember_profile(&path, "Profile saved.");
                file_url(&path.canonicalize().unwrap_or(path))
            }
            Err(error) => {
                self.set_status(QString::from(&error));
                QUrl::default()
            }
        }
    }

    fn export_profile(self: Pin<&mut Self>, url: &QUrl, data: &QString) {
        let result = local_path(url).and_then(|path| {
            let path = with_extension(path, "pro")?;
            let lost = export_windows_profile(&decode(data)?, &path)?;
            Ok([vec!["Profile exported.".into()], lost].concat().join(" "))
        });
        self.set_status(QString::from(&result.unwrap_or_else(|error| error)));
    }

    fn remember_profile(mut self: Pin<&mut Self>, path: &std::path::Path, status: &str) {
        let result = self.as_mut().rust_mut().library.remember(path);
        self.as_mut().refresh_profiles();
        let message = result.map_or_else(
            |error| format!("{status} Could not keep it in the list: {error}"),
            |()| status.to_owned(),
        );
        self.set_status(QString::from(&message));
    }

    /// Returns the new file, or an empty URL with the reason in the status.
    fn rename_profile(mut self: Pin<&mut Self>, url: &QUrl, name: &QString) -> QUrl {
        let result = local_path(url).and_then(|path| {
            self.as_mut()
                .rust_mut()
                .library
                .rename(&path, &name.to_string())
        });
        self.as_mut().refresh_profiles();
        match result {
            Ok(path) => {
                self.set_status(QString::from("Profile renamed."));
                file_url(&path)
            }
            Err(error) => {
                self.set_status(QString::from(&error));
                QUrl::default()
            }
        }
    }

    fn remove_profile(mut self: Pin<&mut Self>, url: &QUrl, trash: bool) {
        if self.rust().busy {
            return;
        }
        let Ok(path) = local_path(url) else {
            return;
        };
        if !self.rust().library.entries().contains(&path) {
            self.as_mut().refresh_profiles();
            self.set_status(QString::from("This profile is no longer in the list."));
            return;
        }
        if trash {
            self.as_mut().set_status(QString::from("Moving to Trash…"));
            self.start_job(move || {
                let result = trash_profile(&path);
                JobResult::Trash(path, result)
            });
        } else {
            match self.as_mut().rust_mut().library.hide(&path) {
                Ok(()) => self.finish_removal(&path, false),
                Err(error) => self.set_status(QString::from(&format!(
                    "Could not remove the profile: {error}"
                ))),
            }
        }
    }

    fn finish_removal(mut self: Pin<&mut Self>, path: &std::path::Path, trashed: bool) {
        self.as_mut().refresh_profiles();
        let status = if trashed {
            "Profile moved to Trash."
        } else {
            "Profile removed."
        };
        self.as_mut().set_status(QString::from(status));
        self.profile_removed(&file_url(path));
    }

    fn write_target(&self, device_index: i32) -> Result<Target, String> {
        usize::try_from(device_index)
            .ok()
            .and_then(|index| self.rust().targets.get(index))
            .and_then(Clone::clone)
            .ok_or_else(|| "Select a mouse that can be configured.".to_owned())
    }

    fn apply_live(
        mut self: Pin<&mut Self>,
        device_index: i32,
        data: &QString,
        report_id: i32,
    ) -> bool {
        if self.rust().busy {
            return false;
        }
        let result = self.write_target(device_index).and_then(|target| {
            let report_id = u8::try_from(report_id).map_err(|_| "Unknown mouse settings block.")?;
            let mut profile = decode(data)?;
            if report_id == 0x06 && !target.can_set_polling() {
                return Err("The polling rate can’t be changed over Bluetooth.".into());
            }
            if target.limited_write() {
                match report_id {
                    0x04 => {
                        profile.advanced.angle_snapping = None;
                        profile.advanced.ripple_control = None;
                    }
                    0x05 => {
                        return Err("Power and debounce need the USB cable.".into());
                    }
                    _ => {}
                }
            }
            let reports = prepare_block(&profile, report_id)?;
            Ok((target, profile, report_id, reports))
        });
        match result {
            Ok((target, profile, report_id, reports)) => {
                if report_id == 0x04 {
                    self.as_mut().set_live_dpi_stage(0);
                }
                self.as_mut().set_status(QString::from("Saving…"));
                self.as_mut().set_live_writing(true);
                let last_settings = self.rust().last_settings.clone();
                self.as_mut().start_job(move || {
                    let result = target.write_block(&reports);
                    if result.is_ok() {
                        last_settings.update(&profile, report_id);
                    }
                    JobResult::Write(result)
                });
                if self.rust().busy {
                    true
                } else {
                    self.set_live_writing(false);
                    false
                }
            }
            Err(error) => {
                self.set_status(QString::from(&error));
                false
            }
        }
    }

    fn read_mouse(mut self: Pin<&mut Self>, device_index: i32, current: &QString) -> bool {
        if self.rust().busy {
            return false;
        }
        let (Ok(target), Ok(current)) = (self.write_target(device_index), decode(current)) else {
            return false;
        };
        let files = self.rust().library.entries();
        let last_settings = self.rust().last_settings.clone();
        if !target.can_read() {
            let Some(known) = last_settings.load() else {
                return false;
            };
            self.as_mut().start_job(move || {
                JobResult::Read(Ok(Box::new(find_last_known(known, current, &files))))
            });
            return self.rust().busy;
        }
        self.as_mut()
            .set_status(QString::from("Reading the mouse…"));
        self.as_mut().start_job(move || {
            JobResult::Read(target.read_settings().map(|settings| {
                let found = find_profile(&settings, current, &files);
                last_settings.replace(&Profile {
                    active_stage: found.stage,
                    ..found.profile.clone()
                });
                Box::new(found)
            }))
        });
        self.rust().busy
    }

    fn show_mouse_settings(mut self: Pin<&mut Self>, found: &FoundProfile) {
        let (source, url) = match &found.source {
            ProfileSource::Current => ("current", QUrl::default()),
            ProfileSource::Main => ("main", QUrl::default()),
            ProfileSource::File(path) => ("file", file_url(path)),
            ProfileSource::Mouse => ("mouse", QUrl::default()),
            ProfileSource::LastKnown => ("last-known", QUrl::default()),
        };
        let unnamed = matches!(
            found.source,
            ProfileSource::Mouse | ProfileSource::LastKnown
        );
        let lost_macro = unnamed && found.lost_macro;
        let status = if lost_macro {
            "The macro could not be read. Choose it again before you change a button."
        } else {
            ""
        };
        self.as_mut().set_status(QString::from(status));
        if let Some(stage) = found.stage {
            self.as_mut().set_live_dpi_stage(i32::from(stage));
        }
        let profile = found.profile.to_json().unwrap_or_default();
        let found = json!({
            "source": source,
            "url": url.to_string(),
            "profile": serde_json::from_str::<serde_json::Value>(&profile).unwrap_or_default(),
        });
        self.mouse_read(&QString::from(&found.to_string()));
    }

    fn import_macro(self: Pin<&mut Self>, url: &QUrl, data: &QString) -> QString {
        let result = decode(data).and_then(|mut profile| {
            let entry = import_windows_macro(&local_path(url)?)?;
            if profile
                .macros
                .iter()
                .any(|existing| existing.name == entry.name)
            {
                return Err("A macro with this name already exists. Rename it first.".into());
            }
            profile.macros.push(entry);
            profile.to_json()
        });
        self.profile_result(result, "Macro imported.")
    }

    fn export_macro(self: Pin<&mut Self>, url: &QUrl, data: &QString, index: i32) {
        let result = local_path(url).and_then(|path| {
            let path = with_extension(path, "macro")?;
            let profile = decode(data)?;
            let entry = usize::try_from(index)
                .ok()
                .and_then(|index| profile.macros.get(index))
                .ok_or("Choose a macro to export.")?;
            export_windows_macro(entry, &path)?;
            Ok(
                if entry.name.encode_utf16().count() > WINDOWS_MACRO_NAME_LIMIT {
                    format!(
                        "Macro exported. Its name was cut to {WINDOWS_MACRO_NAME_LIMIT} characters."
                    )
                } else {
                    "Macro exported.".into()
                },
            )
        });
        self.set_status(QString::from(&result.unwrap_or_else(|error| error)));
    }

    fn read_macro(&self, text: &QString) -> QString {
        QString::from(&macro_json(&text.to_string()).to_string())
    }

    fn edit_macro(
        self: Pin<&mut Self>,
        data: &QString,
        index: i32,
        name: &QString,
        text: &QString,
    ) -> QString {
        let result = decode(data).and_then(|mut profile| {
            let name = name.to_string().trim().to_owned();
            let entry = Macro {
                name: name.clone(),
                events: parse_events(&text.to_string())?,
            };
            if let Ok(index) = usize::try_from(index) {
                let previous = profile
                    .macros
                    .get_mut(index)
                    .ok_or("Choose a macro to edit.")?;
                for binding in profile.macro_bindings.iter_mut().flatten() {
                    if *binding == previous.name {
                        *binding = name.clone();
                    }
                }
                *previous = entry;
            } else {
                profile.macros.push(entry);
            }
            profile.to_json()
        });
        self.profile_result(result, "Macro updated.")
    }

    fn remove_macro(self: Pin<&mut Self>, data: &QString, index: i32) -> QString {
        let result = decode(data).and_then(|mut profile| {
            let index = usize::try_from(index).map_err(|_| "Choose a macro to remove.")?;
            let entry = profile
                .macros
                .get(index)
                .ok_or("Choose a macro to remove.")?;
            for binding in &mut profile.macro_bindings {
                if binding.as_deref() == Some(&entry.name) {
                    *binding = None;
                }
            }
            profile.macros.remove(index);
            profile.to_json()
        });
        self.profile_result(result, "Macro removed.")
    }

    fn profile_result(
        self: Pin<&mut Self>,
        result: Result<String, String>,
        success: &str,
    ) -> QString {
        match result {
            Ok(profile) => {
                self.set_status(QString::from(success));
                QString::from(&profile)
            }
            Err(error) => {
                self.set_status(QString::from(&error));
                QString::default()
            }
        }
    }
}

fn local_path(url: &QUrl) -> Result<PathBuf, String> {
    url.to_local_file()
        .map(|file| PathBuf::from(file.to_string()))
        .ok_or_else(|| "Choose a local file.".into())
}

/// Add the extension to a name that was typed without one. The file picker has not
/// asked about replacing that file, so it must not exist yet.
fn with_extension(mut path: PathBuf, extension: &str) -> Result<PathBuf, String> {
    if path.extension().is_none() {
        path.set_extension(extension);
        if path.exists() {
            return Err(format!(
                "That .{extension} file already exists. Select it by its full name to replace it."
            ));
        }
    }
    Ok(path)
}

fn file_url(path: &std::path::Path) -> QUrl {
    QUrl::from_local_file(&QString::from(path.to_string_lossy().as_ref()))
}

fn decode(data: &QString) -> Result<Profile, String> {
    Profile::from_json(data.to_string().as_bytes())
}

/// The steps of a macro written as code. `error` says why the code cannot be used;
/// `problem` says why the mouse could not play it yet.
fn macro_json(text: &str) -> serde_json::Value {
    let events = match parse_events(text) {
        Ok(events) if events.len() > MACRO_EVENT_LIMIT => {
            return json!({"error": format!(
                "Use at most {MACRO_EVENT_LIMIT} steps. This macro has {}.", events.len()
            )});
        }
        Ok(events) => events,
        Err(error) => return json!({"error": error}),
    };
    let entry = Macro {
        name: String::new(),
        events,
    };
    json!({"events": entry.events, "problem": check_macro(&entry).err()})
}

fn parse_events(text: &str) -> Result<Vec<MacroEvent>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let error = || {
                format!(
                    "Line {}: use press/release, a hex code (0x01–0xFF), and a delay (0–65535 ms).",
                    index + 1
                )
            };
            let [kind @ ("press" | "release"), code, delay] = fields.as_slice() else {
                return Err(error());
            };
            let code = u8::from_str_radix(
                code.strip_prefix("0x")
                    .or_else(|| code.strip_prefix("0X"))
                    .ok_or_else(error)?,
                16,
            )
            .ok()
            .filter(|&code| code > 0)
            .ok_or_else(error)?;
            let delay_ms = delay.parse().map_err(|_| error())?;
            Ok(MacroEvent {
                code,
                pressed: *kind == "press",
                delay_ms,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_menu_lists_every_action_once() {
        let mut listed: Vec<u8> = ACTION_MENU
            .iter()
            .flat_map(|(_, groups)| groups.iter().copied().flatten())
            .map(|(code, _)| *code)
            .chain([0x00, 0x11])
            .collect();
        listed.sort_unstable();
        let actions: Vec<u8> = ACTIONS.iter().map(|action| action.0).collect();
        assert_eq!(listed, actions);
    }

    #[test]
    fn finds_the_profile_that_is_on_the_mouse() {
        let scratch = std::env::temp_dir().join(format!("tanto-find-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).unwrap();
        let saved = scratch.join("Work.json");
        let mut work = Profile::main();
        work.polling_hz = Some(500);
        work.save(&saved).unwrap();
        let files = [scratch.join("missing.json"), saved.clone()];
        let on_mouse = |profile: &Profile| MouseSettings::after_applying(profile).unwrap();

        let mut other = Profile::main();
        other.polling_hz = Some(125);
        other.active_stage = Some(4);
        let find = |mouse: &Profile, shown: &Profile| {
            find_profile(&on_mouse(mouse), shown.clone(), &files)
        };
        assert!(matches!(find(&work, &work).source, ProfileSource::Current));
        assert!(matches!(
            find(&Profile::main(), &work).source,
            ProfileSource::Main
        ));
        let found = find(&work, &other);
        assert!(matches!(found.source, ProfileSource::File(path) if path == saved));
        assert_eq!(found.profile, work);
        let found = find(&other, &work);
        assert!(matches!(found.source, ProfileSource::Mouse));
        assert_eq!((found.profile, found.stage), (other.clone(), Some(4)));

        // Over Bluetooth the polling rate does not tell profiles apart.
        work.advanced.sleep_seconds = Some(60);
        work.save(&saved).unwrap();
        let find = |known: &Profile, shown: &Profile| {
            find_last_known(known.clone(), shown.clone(), &files)
        };
        let mut known = work.clone();
        known.polling_hz = Some(1000);
        let found = find(&known, &work);
        assert!(matches!(found.source, ProfileSource::Current));
        assert_eq!((found.profile, found.stage), (work.clone(), None));
        let found = find(&known, &other);
        assert!(matches!(found.source, ProfileSource::File(path) if path == saved));
        assert_eq!(found.profile, work);
        assert!(matches!(find(&other, &work).source, ProfileSource::Main));
        known.advanced.sleep_seconds = Some(90);
        let found = find(&known, &work);
        assert!(matches!(found.source, ProfileSource::LastKnown));
        assert_eq!((&found.profile, found.lost_macro), (&known, false));
        // A macro that could not be read stays missing.
        known.forward_action = Some(MACRO);
        let found = find(&known, &work);
        assert!(matches!(found.source, ProfileSource::LastKnown));
        assert_eq!((found.profile, found.lost_macro), (known, true));
        std::fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn reads_macro_code() {
        let read = macro_json("press 0x04 50\r\n\n  release 0X04 0\n");
        assert_eq!(
            read["events"],
            json!([
                {"code": 4, "pressed": true, "delay_ms": 50},
                {"code": 4, "pressed": false, "delay_ms": 0},
            ])
        );
        assert!(read["problem"].is_null());
        let held = macro_json("press 0xe1 10");
        let problem = held["problem"].as_str().unwrap();
        assert!(problem.contains("Left Shift is pressed but not released"));
        for (code, reason) in [
            ("press 0x04 50\nhold 0x04 50", "Line 2"),
            ("press 4 50", "Line 1"),
            ("press 0x04", "Line 1"),
            ("press 0x00 50", "Line 1"),
        ] {
            let read = macro_json(code);
            assert!(read["error"].as_str().unwrap().contains(reason), "{code}");
        }
        let long = "press 0x04 10\n".repeat(MACRO_EVENT_LIMIT + 1);
        assert!(
            macro_json(&long)["error"]
                .as_str()
                .unwrap()
                .contains("at most 46")
        );
    }

    /// The window tests use these values in place of the controller's.
    #[test]
    fn window_test_fixtures_are_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/qml/support/fixtures.json"
        );
        let controls: serde_json::Value = serde_json::from_str(&controls_json()).unwrap();
        let main: serde_json::Value =
            serde_json::from_str(&Profile::main().to_json().unwrap()).unwrap();
        let expected = json!({"controls": controls, "main_profile": main});
        if std::env::var_os("UPDATE_FIXTURES").is_some() {
            std::fs::write(path, format!("{expected:#}\n")).unwrap();
        }
        let fixtures: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(
            fixtures == expected,
            "run: UPDATE_FIXTURES=1 cargo test -p tanto-gui window_test_fixtures"
        );
    }
}
