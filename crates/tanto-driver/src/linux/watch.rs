//! Tells when a mouse may have been connected or disconnected.
use super::bluez;
use nix::errno::Errno;
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::Builder;
use std::time::Duration;

/// Connecting a mouse causes a burst of events. Its device node also gets its
/// permissions a moment after it appears.
const SETTLE_TIME: Duration = Duration::from_millis(700);

/// Call `changed` after each change, until it returns false. Blocks meanwhile, and
/// returns early if neither USB nor Bluetooth can be watched. A change may also
/// come from another device, so discover the mice again to find out.
pub fn watch_devices(mut changed: impl FnMut() -> bool) {
    let (usb, events) = channel();
    let bluetooth = usb.clone();
    // A thread that cannot start or watch ends, and the other one continues.
    let _ = Builder::new()
        .name("tanto-usb-watch".into())
        .spawn(move || {
            let _ = watch_nodes(Path::new("/dev"), || usb.send(()).is_ok());
        });
    let _ = Builder::new()
        .name("tanto-bluetooth-watch".into())
        .spawn(move || {
            let _ = bluez::watch_connections(|| bluetooth.send(()).is_ok());
        });
    while wait_until_settled(&events, SETTLE_TIME) && changed() {}
}

/// Wait for an event and then for a pause. Returns false when no more can come.
fn wait_until_settled(events: &Receiver<()>, pause: Duration) -> bool {
    if events.recv().is_err() {
        return false;
    }
    loop {
        match events.recv_timeout(pause) {
            Ok(()) => {}
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return true,
        }
    }
}

fn watch_nodes(dev: &Path, mut changed: impl FnMut() -> bool) -> nix::Result<()> {
    let watcher = Inotify::init(InitFlags::IN_CLOEXEC)?;
    let kinds = AddWatchFlags::IN_CREATE | AddWatchFlags::IN_DELETE | AddWatchFlags::IN_ATTRIB;
    watcher.add_watch(dev, kinds)?;
    loop {
        let events = match watcher.read_events() {
            Err(Errno::EINTR) => continue,
            events => events?,
        };
        let found = events.iter().any(|event| {
            let name = event.name.as_ref();
            name.is_some_and(|name| name.as_bytes().starts_with(b"hidraw"))
        });
        if found && !changed() {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, create_dir, remove_dir_all, remove_file};

    const LIMIT: Duration = Duration::from_secs(5);

    #[test]
    fn reports_only_hid_nodes_that_appear_or_disappear() {
        let dev = std::env::temp_dir().join(format!("tanto-watch-{}", std::process::id()));
        create_dir(&dev).unwrap();
        let (sender, events) = channel();
        let watched = dev.clone();
        std::thread::spawn(move || watch_nodes(&watched, || sender.send(()).is_ok()));
        // The thread needs a moment to start watching.
        let node = dev.join("hidraw7");
        for attempt in 0.. {
            File::create(&node).unwrap();
            if events.recv_timeout(Duration::from_millis(100)).is_ok() {
                break;
            }
            assert!(attempt < 50, "the new node was not reported");
            remove_file(&node).unwrap();
        }
        while events.recv_timeout(Duration::from_millis(100)).is_ok() {}

        File::create(dev.join("ttyUSB0")).unwrap();
        assert!(events.recv_timeout(Duration::from_millis(200)).is_err());
        remove_file(&node).unwrap();
        assert!(events.recv_timeout(LIMIT).is_ok());
        remove_dir_all(&dev).unwrap();
    }

    #[test]
    fn a_burst_of_events_counts_once() {
        let (sender, events) = channel();
        for _ in 0..5 {
            sender.send(()).unwrap();
        }
        assert!(wait_until_settled(&events, Duration::from_millis(10)));
        assert!(events.try_recv().is_err());
        sender.send(()).unwrap();
        drop(sender);
        assert!(wait_until_settled(&events, LIMIT));
        assert!(!wait_until_settled(&events, LIMIT));
    }
}
