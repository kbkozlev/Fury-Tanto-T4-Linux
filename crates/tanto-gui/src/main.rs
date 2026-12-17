mod backend;
mod controller;
mod files;
mod library;
mod portal;
mod window;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cxx::bridge(namespace = "tanto")]
mod desktop {
    unsafe extern "C++" {
        include!("window_icon.h");
        #[namespace = ""]
        type QString = cxx_qt_lib::QString;

        #[cxx_name = "setWindowIcon"]
        fn set_window_icon(resource: &QString) -> bool;
    }
}

const DESKTOP_ID: &str = "io.github.kbkozlev.FuryTantoT4";

fn main() {
    let version = env!("CARGO_PKG_VERSION");
    if std::env::args().any(|arg| arg == "--version" || arg == "-V") {
        println!("tanto-gui {version}");
        return;
    }
    cxx_qt::init_qml_module!("Tanto.Workbench");
    let smoke_test = std::env::args().any(|arg| arg == "--smoke-test");
    let mut app = QGuiApplication::new();
    app.pin_mut()
        .set_application_name(&QString::from("Fury Tanto T4"));
    app.pin_mut()
        .set_application_version(&QString::from(version));
    QGuiApplication::set_desktop_file_name(&QString::from(DESKTOP_ID));
    let icon = QString::from(&format!(":/qt/qml/Tanto/Workbench/assets/{DESKTOP_ID}.svg"));
    if !desktop::set_window_icon(&icon) {
        eprintln!("Could not load the Tanto application icon.");
        if smoke_test {
            std::process::exit(1);
        }
    }
    QQuickStyle::set_style(&QString::from("Fusion"));
    let mut engine = QQmlApplicationEngine::new();
    let loaded = Arc::new(AtomicBool::new(false));
    let created = Arc::clone(&loaded);
    let _connection = engine.pin_mut().on_object_created(move |_, object, _| {
        created.store(!object.is_null(), Ordering::Relaxed);
    });
    engine
        .pin_mut()
        .load(&QUrl::from("qrc:/qt/qml/Tanto/Workbench/qml/Main.qml"));
    if !loaded.load(Ordering::Relaxed) {
        eprintln!("Could not load the Tanto Qt workbench.");
        std::process::exit(1);
    }
    if !smoke_test {
        let code = app.pin_mut().exec();
        if code != 0 {
            std::process::exit(code);
        }
    }
}
