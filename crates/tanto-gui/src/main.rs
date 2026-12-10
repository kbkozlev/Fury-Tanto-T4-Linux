mod backend;
mod controller;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn main() {
    cxx_qt::init_qml_module!("Tanto.Workbench");
    let mut app = QGuiApplication::new();
    app.pin_mut()
        .set_application_name(&QString::from("Fury Tanto T4"));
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
    if !std::env::args().any(|arg| arg == "--smoke-test") {
        let code = app.pin_mut().exec();
        if code != 0 {
            std::process::exit(code);
        }
    }
}
