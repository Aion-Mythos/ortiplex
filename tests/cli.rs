use std::process::Command;

#[test]
fn cheat_prints_sheet_and_exits_zero() {
    let out = Command::new(env!("CARGO_BIN_EXE_ortiplex"))
        .arg("cheat")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("install"));
}

#[test]
fn screenshot_outside_hyprland_errors() {
    let out = Command::new(env!("CARGO_BIN_EXE_ortiplex"))
        .arg("screenshot")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: not running inside Hyprland\n"
    );
}

#[test]
fn daemon_does_not_need_home() {
    let out = Command::new(env!("CARGO_BIN_EXE_ortiplex"))
        .arg("daemon")
        .env_remove("HOME")
        .output()
        .unwrap();
    // A normal user is refused for not being root, not for a missing HOME.
    assert!(String::from_utf8_lossy(&out.stderr).contains("must run as root"));
}
