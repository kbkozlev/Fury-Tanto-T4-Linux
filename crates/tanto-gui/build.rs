use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("Tanto.Workbench").qml_file("qml/Main.qml"))
        .file("src/controller.rs")
        .build();
}
