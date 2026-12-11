use cxx_qt_build::{CxxQtBuilder, QResource, QResources, QmlModule};
use std::path::Path;

/// Every file in `dir` with one of `exts`, sorted, as paths relative to the crate.
fn files(dir: &str, exts: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("reading {dir}: {e}"))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            exts.iter().any(|x| {
                p.extension().is_some_and(|e| e == *x) || p.file_name().is_some_and(|n| n == *x)
            })
        })
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    out.sort();
    println!("cargo::rerun-if-changed={dir}");
    out
}

fn resource(prefix: &str, dir: &str, exts: &[&str]) -> QResource {
    let mut r = QResource::new().prefix(prefix);
    for f in files(dir, exts) {
        let alias = Path::new(&f)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        r = r.file(qt_build_utils_file(&f, &alias));
    }
    r
}

fn qt_build_utils_file(path: &str, alias: &str) -> qt_build_utils::QResourceFile {
    qt_build_utils::QResourceFile::new(path).alias(alias)
}

fn main() {
    // The shared Leix library lives at the repo root so other apps (opix) can use it.
    let leix = resource("/leix/Leix", "../leix/Leix", &["qml", "js", "qmldir"]);
    let app = resource("/ortiplex", "qml", &["qml", "js"]);

    CxxQtBuilder::new_qml_module(QmlModule::new("org.wernix.ortiplex"))
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .file("src/bridge.rs")
        .qrc_resources(QResources::new().resource(leix).resource(app))
        .build();
}
