//! The app window, named in a way that other programs understand. The file dialogs of
//! the desktop need this to stay in front of it.
//!
//! See <https://flatpak.github.io/xdg-desktop-portal/docs/window-identifiers.html>.
use std::error::Error;
use wayland_client::backend::Backend;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_keyboard, wl_registry, wl_seat, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::xdg::foreign::zv2::client::{zxdg_exported_v2, zxdg_exporter_v2};

#[cxx::bridge(namespace = "tanto")]
mod qt {
    unsafe extern "C++" {
        include!("app_window.h");

        /// The `wl_display` of the app, or 0 outside Wayland.
        #[cxx_name = "waylandDisplay"]
        fn wayland_display() -> usize;
        /// The X11 window in use, or 0 outside X11.
        #[cxx_name = "x11Window"]
        fn x11_window() -> u64;
    }
}

/// Where to find the window. Qt gives this only to its own thread.
pub struct Window {
    display: usize,
    x11: u64,
}

impl Window {
    pub fn current() -> Self {
        Self {
            display: qt::wayland_display(),
            x11: qt::x11_window(),
        }
    }

    /// The name of the window. Without one, the dialog opens on its own.
    pub fn export(&self) -> Exported {
        if self.x11 != 0 {
            return Exported {
                name: format!("x11:{:x}", self.x11),
                wayland: None,
            };
        }
        if self.display != 0 {
            if let Ok(exported) = export_wayland(self.display) {
                return exported;
            }
        }
        Exported {
            name: String::new(),
            wayland: None,
        }
    }
}

/// The name is valid until this is dropped.
pub struct Exported {
    pub name: String,
    wayland: Option<(Connection, zxdg_exported_v2::ZxdgExportedV2)>,
}

impl Drop for Exported {
    fn drop(&mut self) {
        if let Some((connection, exported)) = &self.wayland {
            exported.destroy();
            let _ = connection.flush();
        }
    }
}

#[derive(Default)]
struct Found {
    has_keyboard: bool,
    surface: Option<wl_surface::WlSurface>,
    handle: Option<String>,
}

/// Older Qt versions do not tell which Wayland surface belongs to the window. But Wayland
/// tells every new keyboard object which surface of the app has the keyboard. That is the
/// window, because the app was just used and draws its menus inside of it.
fn export_wayland(display: usize) -> Result<Exported, Box<dyn Error>> {
    // SAFETY: Qt keeps the display open for as long as the app runs. The events for the
    // objects here go to a queue of their own, so they do not mix with those of Qt.
    let backend = unsafe { Backend::from_foreign_display(display as *mut _) };
    let connection = Connection::from_backend(backend);
    let (globals, mut queue): (_, EventQueue<Found>) = registry_queue_init(&connection)?;
    let objects = queue.handle();
    let exporter: zxdg_exporter_v2::ZxdgExporterV2 = globals.bind(&objects, 1..=1, ())?;
    let seat: wl_seat::WlSeat = globals.bind(&objects, 5..=5, ())?;
    let mut found = Found::default();
    queue.roundtrip(&mut found)?;
    if found.has_keyboard {
        let keyboard = seat.get_keyboard(&objects, ());
        queue.roundtrip(&mut found)?;
        keyboard.release();
    }
    seat.release();

    let exported = found
        .surface
        .take()
        .map(|surface| exporter.export_toplevel(&surface, &objects, ()));
    exporter.destroy();
    queue.roundtrip(&mut found)?;
    let exported = exported.ok_or("The app window is not in use.")?;
    let handle = found.handle.ok_or("The window has no name.")?;
    Ok(Exported {
        name: format!("wayland:{handle}"),
        wayland: Some((connection, exported)),
    })
}

impl Dispatch<wl_seat::WlSeat, ()> for Found {
    fn event(
        found: &mut Self,
        _: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            found.has_keyboard = capabilities.contains(wl_seat::Capability::Keyboard);
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Found {
    fn event(
        found: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { surface, .. } => found.surface = Some(surface),
            wl_keyboard::Event::Leave { .. } => found.surface = None,
            _ => {}
        }
    }
}

impl Dispatch<zxdg_exported_v2::ZxdgExportedV2, ()> for Found {
    fn event(
        found: &mut Self,
        _: &zxdg_exported_v2::ZxdgExportedV2,
        event: zxdg_exported_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v2::Event::Handle { handle } = event {
            found.handle = Some(handle);
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Found {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Found: zxdg_exporter_v2::ZxdgExporterV2);
