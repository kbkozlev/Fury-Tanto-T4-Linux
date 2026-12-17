use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    println!("cargo:rerun-if-changed=include");
    let builder = CxxQtBuilder::new_qml_module(
        QmlModule::new("Tanto.Workbench")
            .qml_file(QmlFile::from("qml/Theme.qml").singleton(true))
            .qml_files([
                "qml/Main.qml",
                "qml/AboutDialog.qml",
                "qml/ActionMenu.qml",
                "qml/ActionPicker.qml",
                "qml/ActionSetting.qml",
                "qml/ButtonPanel.qml",
                "qml/DpiPanel.qml",
                "qml/EditHistory.qml",
                "qml/MacroManager.qml",
                "qml/MacroRecorder.qml",
                "qml/MacroSetting.qml",
                "qml/MacroSteps.qml",
                "qml/MouseMap.qml",
                "qml/Notice.qml",
                "qml/NumericSetting.qml",
                "qml/ProfilePicker.qml",
                "qml/BluetoothDialog.qml",
                "qml/RemoveProfileDialog.qml",
                "qml/RenameProfileDialog.qml",
                "qml/SettingChoice.qml",
                "qml/SettingsPanel.qml",
                "qml/ShortcutDialog.qml",
                "qml/StatusBar.qml",
                "qml/WorkbenchButton.qml",
                "qml/WorkbenchCombo.qml",
                "qml/WorkbenchMenu.qml",
                "qml/WorkbenchPanel.qml",
            ]),
    )
    .qrc_resources([
        "assets/io.github.kbkozlev.FuryTantoT4.svg",
        "assets/info.svg",
        "assets/redo.svg",
        "assets/rename.svg",
        "assets/tanto-t4-top.svg",
        "assets/trash.svg",
        "assets/undo.svg",
    ])
    .files(["src/controller.rs", "src/main.rs", "src/window.rs"]);
    // SAFETY: Only add the directory for our own header; keep compiler and ABI settings intact.
    unsafe {
        builder.cc_builder(|build| {
            build.include("include");
        })
    }
    .build();
}
