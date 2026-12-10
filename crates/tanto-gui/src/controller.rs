use crate::backend::{Inventory, Target, discover};
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QUrl};
use serde_json::json;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::mpsc::{Receiver, TryRecvError};
use tanto_driver::profile::{Macro, MacroEvent, Profile, import_windows_macro};
use tanto_driver::protocol::PreparedProfile;
use tanto_driver::{ACTIONS, BUTTON_NAMES};

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, status)]
        #[qproperty(QString, devices_json)]
        #[qproperty(bool, busy)]
        type Editor = super::EditorRust;

        #[qinvokable]
        fn main_profile(self: &Editor) -> QString;
        #[qinvokable]
        fn controls(self: &Editor) -> QString;
        #[qinvokable]
        fn is_demo(self: &Editor) -> bool;
        #[qinvokable]
        fn refresh(self: Pin<&mut Editor>);
        #[qinvokable]
        fn poll_job(self: Pin<&mut Editor>);
        #[qinvokable]
        fn load_profile(self: Pin<&mut Editor>, url: &QUrl) -> QString;
        #[qinvokable]
        fn save_profile(self: Pin<&mut Editor>, url: &QUrl, data: &QString) -> bool;
        #[qinvokable]
        fn prepare(self: Pin<&mut Editor>, device_index: i32, data: &QString) -> bool;
        #[qinvokable]
        fn apply_prepared(self: Pin<&mut Editor>);
        #[qinvokable]
        fn cancel_prepared(self: Pin<&mut Editor>);
        #[qinvokable]
        fn import_macro(self: Pin<&mut Editor>, url: &QUrl, data: &QString) -> QString;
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
    Write(Result<String, String>),
}

pub struct EditorRust {
    status: QString,
    devices_json: QString,
    busy: bool,
    demo: bool,
    targets: Vec<Option<Target>>,
    prepared: Option<(Target, PreparedProfile)>,
    job: Option<Receiver<JobResult>>,
}

impl Default for EditorRust {
    fn default() -> Self {
        Self {
            status: QString::default(),
            devices_json: QString::from("[]"),
            busy: false,
            demo: std::env::args().any(|arg| arg == "--mock" || arg == "--smoke-test"),
            targets: Vec::new(),
            prepared: None,
            job: None,
        }
    }
}

impl ffi::Editor {
    fn main_profile(&self) -> QString {
        QString::from(&Profile::main().to_json().expect("valid Main preset"))
    }

    fn controls(&self) -> QString {
        let actions: Vec<_> = ACTIONS
            .iter()
            .map(
                |(id, label, wire)| json!({"code": id, "label": label, "writable": wire.is_some()}),
            )
            .collect();
        QString::from(&json!({"buttons": BUTTON_NAMES, "actions": actions}).to_string())
    }

    fn is_demo(&self) -> bool {
        self.rust().demo
    }

    fn refresh(mut self: Pin<&mut Self>) {
        if self.rust().busy {
            return;
        }
        self.as_mut().rust_mut().prepared = None;
        let demo = self.rust().demo;
        self.as_mut()
            .set_status(QString::from("Looking for Tanto T4 devices…"));
        self.start_job(move || JobResult::Devices(discover(demo)));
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
            Err(error) => self.set_status(QString::from(&format!(
                "Could not start operation: {error}"
            ))),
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
            Ok(JobResult::Devices(inventory)) => {
                let status = if inventory.entries.is_empty() {
                    "No Fury Tanto T4 detected. Connect by USB to configure it."
                } else if self.rust().demo {
                    "Demo mode. No hardware access."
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
                self.as_mut().set_status(QString::from(&message));
            }
            Ok(JobResult::Write(result)) => {
                self.as_mut()
                    .set_status(QString::from(&result.unwrap_or_else(|error| error)));
            }
            Err(_) => self
                .as_mut()
                .set_status(QString::from("Device operation ended unexpectedly.")),
        }
        self.set_busy(false);
    }

    fn load_profile(self: Pin<&mut Self>, url: &QUrl) -> QString {
        let result = local_path(url)
            .and_then(|path| Profile::load(&path))
            .and_then(|profile| profile.to_json());
        self.profile_result(result, "Profile loaded into the editor; mouse unchanged.")
    }

    fn save_profile(self: Pin<&mut Self>, url: &QUrl, data: &QString) -> bool {
        let result = local_path(url).and_then(|mut path| {
            if path.extension().is_none() {
                path.set_extension("json");
            }
            decode(data)?.save(&path)
        });
        let saved = result.is_ok();
        self.set_status(QString::from(&result.map_or_else(
            |error| error,
            |()| "Profile saved locally; mouse unchanged.".into(),
        )));
        saved
    }

    fn prepare(mut self: Pin<&mut Self>, device_index: i32, data: &QString) -> bool {
        if self.rust().busy {
            return false;
        }
        let target = usize::try_from(device_index)
            .ok()
            .and_then(|index| self.rust().targets.get(index))
            .and_then(Clone::clone)
            .ok_or("Select a wired configuration interface.".to_owned());
        let result = target.and_then(|target| {
            let prepared = PreparedProfile::new(&decode(data)?)?;
            Ok((target, prepared))
        });
        match result {
            Ok(prepared) => {
                self.rust_mut().prepared = Some(prepared);
                true
            }
            Err(error) => {
                self.as_mut().rust_mut().prepared = None;
                self.set_status(QString::from(&error));
                false
            }
        }
    }

    fn apply_prepared(mut self: Pin<&mut Self>) {
        if self.rust().busy {
            return;
        }
        if let Some((target, profile)) = self.as_mut().rust_mut().prepared.take() {
            self.as_mut().set_status(QString::from("Applying profile…"));
            self.start_job(move || JobResult::Write(target.write(&profile)));
        }
    }

    fn cancel_prepared(self: Pin<&mut Self>) {
        self.rust_mut().prepared = None;
    }

    fn import_macro(self: Pin<&mut Self>, url: &QUrl, data: &QString) -> QString {
        let result = decode(data).and_then(|mut profile| {
            let entry = import_windows_macro(&local_path(url)?)?;
            if profile
                .macros
                .iter()
                .any(|existing| existing.name == entry.name)
            {
                return Err(
                    "A macro with this name already exists. Rename it before importing.".into(),
                );
            }
            profile.macros.push(entry);
            profile.to_json()
        });
        self.profile_result(result, "Macro imported for local editing only.")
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
        self.profile_result(result, "Macro updated in this local profile.")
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
        self.profile_result(result, "Macro removed from this local profile.")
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

fn decode(data: &QString) -> Result<Profile, String> {
    Profile::from_json(data.to_string().as_bytes())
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
