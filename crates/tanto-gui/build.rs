use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    println!("cargo:rerun-if-changed=include/window_icon.h");
    let builder = CxxQtBuilder::new_qml_module(QmlModule::new("Tanto.Workbench").qml_files([
        "qml/Main.qml",
        "qml/DpiPanel.qml",
        "qml/MouseMap.qml",
        "qml/WorkbenchPanel.qml",
    ]))
    .qrc_resources([
        "assets/io.github.kbkozlev.FuryTantoT4.svg",
        "assets/tanto-t4-top.svg",
        "assets/trash.svg",
    ])
    .files(["src/controller.rs", "src/main.rs"]);
    // SAFETY: Only add the directory for our own header; keep compiler and ABI settings intact.
    unsafe {
        builder.cc_builder(|build| {
            build.include("include");
        })
    }
    .build();
}
