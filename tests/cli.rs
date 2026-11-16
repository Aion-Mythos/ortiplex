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
