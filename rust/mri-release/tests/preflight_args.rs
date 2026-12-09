use std::process::Command;

use tempfile::tempdir;

#[test]
fn preflight_without_source_root_fails_without_filesystem_side_effects() {
    let temp = tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mri-copy"))
        .arg("--preflight")
        .current_dir(temp.path())
        .output()
        .expect("the Rust copy worker must start its preflight mode");
    let output_text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(
        !output.status.success(),
        "preflight without a source root unexpectedly succeeded: {output_text}"
    );
    assert!(output_text.contains("Usage: mri-copy"));
    assert_eq!(temp.path().read_dir().unwrap().count(), 0);
}
