//! The one object QML sees. Quick calls answer at once; slow ones (the root
//! daemon, the shell) run on a worker thread and answer through `done`.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type Backend = super::BackendRust;

        /// A quick call; returns `{"ok": bool, "data"|"error": ...}` as JSON.
        #[qinvokable]
        fn call(self: &Backend, method: &QString, arg: &QString) -> QString;

        /// A slow call; the answer arrives later through `done`.
        #[qinvokable]
        fn start(self: Pin<&mut Backend>, method: &QString, arg: &QString);

        #[qsignal]
        fn done(self: Pin<&mut Backend>, method: QString, arg: QString, result: QString);
    }

    impl cxx_qt::Threading for Backend {}
}

use crate::backend;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use ortiplex::paths::Paths;
use ortiplex::runner::SystemRunner;

pub struct BackendRust {
    paths: Option<Paths>,
}

impl Default for BackendRust {
    fn default() -> Self {
        BackendRust {
            paths: Paths::from_system().ok(),
        }
    }
}

const NO_HOME: &str = r#"{"ok":false,"error":"HOME is not set"}"#;

impl qobject::Backend {
    fn call(&self, method: &QString, arg: &QString) -> QString {
        let Some(paths) = self.rust().paths.as_ref() else {
            return QString::from(NO_HOME);
        };
        QString::from(&backend::call(
            &SystemRunner,
            paths,
            &method.to_string(),
            &arg.to_string(),
        ))
    }

    fn start(self: Pin<&mut Self>, method: &QString, arg: &QString) {
        let method = method.to_string();
        let arg = arg.to_string();
        let paths = self.rust().paths.clone();
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let result = match paths {
                Some(p) => backend::call_slow(&SystemRunner, &p, &method, &arg),
                None => NO_HOME.to_string(),
            };
            // If the window closed meanwhile there is nobody to tell.
            let _ = qt.queue(move |obj| {
                obj.done(
                    QString::from(&method),
                    QString::from(&arg),
                    QString::from(&result),
                );
            });
        });
    }
}
