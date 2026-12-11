//! Ortiplex's desktop window. Package downloads are not here on purpose: they
//! stay in the terminal (`ortiplex install`, `ortiplex update`, `ortiplex get`).

mod backend;
mod bridge;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

fn main() {
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(mut app) = app.as_mut() {
        app.as_mut()
            .set_application_name(&QString::from("Ortiplex"));
        app.as_mut().set_organization_name(&QString::from("Wernix"));
    }
    QGuiApplication::set_desktop_file_name(&QString::from("ortiplex-gui"));

    if let Some(mut engine) = engine.as_mut() {
        // LEIX_QML_DIR points at a checkout's leix/ folder to try QML edits without rebuilding.
        let leix = std::env::var("LEIX_QML_DIR").unwrap_or_else(|_| "qrc:/leix".into());
        engine.as_mut().add_import_path(&QString::from(&leix));
        let main = std::env::var("ORTIPLEX_GUI_QML")
            .map(|d| format!("file://{d}/Main.qml"))
            .unwrap_or_else(|_| "qrc:/ortiplex/Main.qml".into());
        engine.load(&QUrl::from(&main));
    }

    if let Some(app) = app.as_mut() {
        std::process::exit(app.exec());
    }
}
