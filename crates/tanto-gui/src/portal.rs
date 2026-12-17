//! The file dialogs of the desktop, through the XDG desktop portal.
//!
//! See <https://flatpak.github.io/xdg-desktop-portal/docs/>. The portal returns a
//! request at once and sends a `Response` signal for it when the dialog closes.
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use zbus::blocking::{Connection, MessageIterator, fdo::DBusProxy};
use zbus::message::Type;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, Message};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const FILE_CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";
const BUS: &str = "org.freedesktop.DBus";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Open,
    Save,
    Folder,
}

pub struct Dialog {
    pub mode: Mode,
    pub title: &'static str,
    /// The name of a file type and its endings, such as `json`.
    pub filter: Option<(&'static str, &'static [&'static str])>,
    /// The suggested name of a file to save. Empty for none.
    pub name: String,
}

/// Show the dialog in front of `window` and wait for it. `None` means that the user cancelled.
pub fn choose(dialog: &Dialog, start: &Path, window: &str) -> Result<Option<PathBuf>, String> {
    let connection = Connection::session().map_err(|error| failed(&error))?;
    ask(&connection, dialog, start, window)
}

fn ask(
    connection: &Connection,
    dialog: &Dialog,
    start: &Path,
    window: &str,
) -> Result<Option<PathBuf>, String> {
    // Listen first: the answer may come before the call returns.
    let messages = MessageIterator::from(connection);
    if connection.inner().is_bus() {
        subscribe(connection).map_err(|error| failed(&error))?;
    }
    let method = match dialog.mode {
        Mode::Save => "SaveFile",
        Mode::Open | Mode::Folder => "OpenFile",
    };
    let request: OwnedObjectPath = connection
        .call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(FILE_CHOOSER),
            method,
            &(window, dialog.title, options(dialog, start)),
        )
        .and_then(|reply| reply.body().deserialize())
        .map_err(|error| failed(&error))?;

    for message in messages {
        let message = message.map_err(|error| failed(&error))?;
        if portal_closed(&message) {
            break;
        }
        if let Some((code, results)) = response(&message, &request) {
            return match code {
                0 => chosen_path(&results).map(Some),
                1 => Ok(None),
                _ => break,
            };
        }
    }
    Err("The file dialog closed unexpectedly.".into())
}

fn subscribe(connection: &Connection) -> zbus::Result<()> {
    let bus = DBusProxy::new(connection)?;
    bus.add_match_rule(
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(PORTAL)?
            .interface(REQUEST)?
            .member("Response")?
            .build(),
    )?;
    // Without this, a crash of the portal would keep the app waiting.
    bus.add_match_rule(
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(BUS)?
            .interface(BUS)?
            .member("NameOwnerChanged")?
            .arg(0, PORTAL)?
            .build(),
    )?;
    Ok(())
}

fn options(dialog: &Dialog, start: &Path) -> HashMap<&'static str, Value<'static>> {
    let mut options = HashMap::new();
    if dialog.mode == Mode::Folder {
        options.insert("directory", Value::from(true));
    }
    if let Some((name, endings)) = dialog.filter {
        // 0 marks a name pattern. Not all desktops ignore case in them.
        let patterns: Vec<(u32, String)> = endings
            .iter()
            .flat_map(|ending| [ending.to_lowercase(), ending.to_uppercase()])
            .map(|ending| (0, format!("*.{ending}")))
            .collect();
        options.insert("filters", Value::from(vec![(name, patterns)]));
    }
    if !dialog.name.is_empty() {
        options.insert("current_name", Value::from(dialog.name.clone()));
    }
    if start.is_absolute() {
        let mut folder = start.as_os_str().as_bytes().to_vec();
        folder.push(0);
        options.insert("current_folder", Value::from(folder));
    }
    options
}

fn is_signal(message: &Message, interface: &str, member: &str) -> bool {
    let header = message.header();
    message.message_type() == Type::Signal
        && header.interface().is_some_and(|name| name == interface)
        && header.member().is_some_and(|name| name == member)
}

fn response(
    message: &Message,
    request: &OwnedObjectPath,
) -> Option<(u32, HashMap<String, OwnedValue>)> {
    if !is_signal(message, REQUEST, "Response")
        || message.header().path()?.as_str() != request.as_str()
    {
        return None;
    }
    // Code 2 stands for a dialog that ended in some other way.
    Some(
        message
            .body()
            .deserialize()
            .unwrap_or_else(|_| (2, HashMap::new())),
    )
}

fn portal_closed(message: &Message) -> bool {
    is_signal(message, BUS, "NameOwnerChanged")
        && message
            .body()
            .deserialize::<(&str, &str, &str)>()
            .is_ok_and(|(name, _, owner)| name == PORTAL && owner.is_empty())
}

fn chosen_path(results: &HashMap<String, OwnedValue>) -> Result<PathBuf, String> {
    let uris = results
        .get("uris")
        .and_then(|uris| uris.try_clone().ok())
        .and_then(|uris| Vec::<String>::try_from(uris).ok())
        .unwrap_or_default();
    let path = uris
        .first()
        .and_then(|uri| path_from_uri(uri))
        .ok_or("Choose a file on this computer.")?;
    if path.to_str().is_none() {
        return Err("The file name is not valid UTF-8.".into());
    }
    Ok(path)
}

fn path_from_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let encoded = rest.strip_prefix("localhost").unwrap_or(rest);
    if !encoded.starts_with('/') {
        return None;
    }
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut left = encoded.as_bytes();
    while let Some((&first, rest)) = left.split_first() {
        if first == b'%' {
            let digits = std::str::from_utf8(rest.get(..2)?).ok()?;
            bytes.push(u8::from_str_radix(digits, 16).ok()?);
            left = &rest[2..];
        } else {
            bytes.push(first);
            left = rest;
        }
    }
    Some(OsString::from_vec(bytes).into())
}

fn failed(error: &zbus::Error) -> String {
    if let zbus::Error::MethodError(name, _, _) = error {
        // Nothing offers the portal, or the desktop has no file dialog for it.
        if [
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "org.freedesktop.DBus.Error.UnknownInterface",
            "org.freedesktop.DBus.Error.UnknownMethod",
        ]
        .contains(&name.as_str())
        {
            return "Install the xdg-desktop-portal of your desktop to choose files.".into();
        }
    }
    format!("Could not open the file dialog: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::thread;
    use zbus::Guid;
    use zbus::blocking::connection::Builder;

    const REQUEST_PATH: &str = "/org/freedesktop/portal/desktop/request/1_1/test";
    const PROFILES: Dialog = Dialog {
        mode: Mode::Open,
        title: "Open profile",
        filter: Some(("Profiles", &["json", "pro"])),
        name: String::new(),
    };

    /// What the portal was asked for: the method, the title and the options.
    type Asked = (String, String, HashMap<String, OwnedValue>);

    /// Ask a stand-in for the portal, which handles one call with `answer`.
    fn ask_portal(
        dialog: &Dialog,
        start: &str,
        answer: impl FnOnce(&Connection, &Message) + Send + 'static,
    ) -> (Result<Option<PathBuf>, String>, Asked) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (ready, listening) = std::sync::mpsc::channel();
        let portal = thread::spawn(move || {
            let connection = Builder::unix_stream(theirs)
                .server(Guid::generate())
                .unwrap()
                .p2p()
                .build()
                .unwrap();
            let mut calls = MessageIterator::from(&connection);
            ready.send(()).unwrap();
            let call = calls.next().unwrap().unwrap();
            let header = call.header();
            assert_eq!(header.destination().unwrap().as_str(), PORTAL);
            assert_eq!(header.path().unwrap().as_str(), PORTAL_PATH);
            assert_eq!(header.interface().unwrap().as_str(), FILE_CHOOSER);
            let method = header.member().unwrap().to_string();
            let (window, title, options): (String, String, HashMap<String, OwnedValue>) =
                call.body().deserialize().unwrap();
            assert_eq!(window, "wayland:test");
            answer(&connection, &call);
            (method, title, options)
        });
        let connection = Builder::unix_stream(ours).p2p().build().unwrap();
        // A call that arrives before the portal listens would be lost.
        listening.recv().unwrap();
        let result = ask(&connection, dialog, Path::new(start), "wayland:test");
        (result, portal.join().unwrap())
    }

    fn accept(connection: &Connection, call: &Message) {
        let path = OwnedObjectPath::try_from(REQUEST_PATH).unwrap();
        connection.reply(&call.header(), &path).unwrap();
    }

    fn respond(connection: &Connection, path: &str, code: u32, uris: &[&str]) {
        let results = HashMap::from([("uris", Value::from(uris.to_vec()))]);
        connection
            .emit_signal(None::<&str>, path, REQUEST, "Response", &(code, results))
            .unwrap();
    }

    fn answer_with(code: u32, uri: &'static str) -> Result<Option<PathBuf>, String> {
        ask_portal(&PROFILES, "", move |connection, call| {
            accept(connection, call);
            respond(connection, REQUEST_PATH, code, &[uri]);
        })
        .0
    }

    #[test]
    fn opens_the_chosen_file() {
        let (result, (method, title, options)) =
            ask_portal(&PROFILES, "/data/profiles", |connection, call| {
                accept(connection, call);
                // Another request must not be mistaken for this one.
                respond(connection, "/other/request", 0, &["file:///wrong.json"]);
                respond(
                    connection,
                    REQUEST_PATH,
                    0,
                    &["file:///data/My%20caf%C3%A9.json"],
                );
            });
        assert_eq!(result, Ok(Some("/data/My café.json".into())));
        assert_eq!(
            (method.as_str(), title.as_str()),
            ("OpenFile", "Open profile")
        );
        assert_eq!(options.len(), 2);
        assert_eq!(options["filters"].value_signature(), "a(sa(us))");
        let filters: Vec<(String, Vec<(u32, String)>)> =
            options["filters"].try_clone().unwrap().try_into().unwrap();
        let patterns = ["*.json", "*.JSON", "*.pro", "*.PRO"];
        assert_eq!(
            filters,
            [(
                "Profiles".into(),
                patterns.map(|text| (0, text.into())).into()
            )]
        );
        let folder: Vec<u8> = options["current_folder"]
            .try_clone()
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!(folder, b"/data/profiles\0");
    }

    #[test]
    fn answer_before_the_reply_is_not_lost() {
        let (result, _) = ask_portal(&PROFILES, "", |connection, call| {
            respond(connection, REQUEST_PATH, 0, &["file:///early.json"]);
            accept(connection, call);
        });
        assert_eq!(result, Ok(Some("/early.json".into())));
    }

    #[test]
    fn saves_and_chooses_folders() {
        let save = Dialog {
            mode: Mode::Save,
            name: "testing.pro".into(),
            ..PROFILES
        };
        let folder = Dialog {
            mode: Mode::Folder,
            title: "Add folder",
            filter: None,
            name: String::new(),
        };
        let answer = |connection: &Connection, call: &Message| {
            accept(connection, call);
            respond(connection, REQUEST_PATH, 0, &["file:///data"]);
        };
        let (_, (method, _, options)) = ask_portal(&save, "", answer);
        assert_eq!(method, "SaveFile");
        assert_eq!(
            <&str>::try_from(&options["current_name"]),
            Ok("testing.pro")
        );
        assert!(!options.contains_key("directory"));
        assert!(!options.contains_key("current_folder"));
        let (_, (method, _, options)) = ask_portal(&folder, "", answer);
        assert_eq!(method, "OpenFile");
        assert_eq!(bool::try_from(&options["directory"]), Ok(true));
        assert!(!options.contains_key("filters"));
    }

    #[test]
    fn cancelled_failed_and_unusable_answers() {
        assert_eq!(answer_with(1, "file:///a.json"), Ok(None));
        let unexpected = Err("The file dialog closed unexpectedly.".to_owned());
        assert_eq!(answer_with(2, "file:///a.json"), unexpected);
        let remote = Err("Choose a file on this computer.".to_owned());
        for uri in [
            "smb://server/a.json",
            "file://server/a.json",
            "file:///a%2",
            "",
        ] {
            assert_eq!(answer_with(0, uri), remote, "{uri}");
        }
        assert_eq!(
            answer_with(0, "file:///a%FF.json"),
            Err("The file name is not valid UTF-8.".into())
        );
        assert_eq!(
            answer_with(0, "file://localhost/a.json"),
            Ok(Some("/a.json".into()))
        );
    }

    #[test]
    fn portal_that_disappears_ends_the_wait() {
        let (result, _) = ask_portal(&PROFILES, "", |connection, call| {
            accept(connection, call);
            connection
                .emit_signal(
                    None::<&str>,
                    "/org/freedesktop/DBus",
                    BUS,
                    "NameOwnerChanged",
                    &(PORTAL, ":1.5", ""),
                )
                .unwrap();
        });
        assert_eq!(
            result,
            Err("The file dialog closed unexpectedly.".to_owned())
        );
    }

    #[test]
    fn missing_portal_says_what_to_install() {
        for name in ["ServiceUnknown", "UnknownInterface", "UnknownMethod"] {
            let (result, _) = ask_portal(&PROFILES, "", move |connection, call| {
                connection
                    .reply_error(
                        &call.header(),
                        format!("org.freedesktop.DBus.Error.{name}").as_str(),
                        &"nothing here",
                    )
                    .unwrap();
            });
            assert_eq!(
                result,
                Err("Install the xdg-desktop-portal of your desktop to choose files.".into())
            );
        }
    }
}
