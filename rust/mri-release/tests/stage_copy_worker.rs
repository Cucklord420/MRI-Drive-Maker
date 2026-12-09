#[cfg(windows)]
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::tempdir;

fn run_stage_at(working_directory: &Path, destination: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mri-release"))
        .arg("--stage-copy-worker")
        .arg("--output")
        .arg(destination)
        .current_dir(working_directory)
        .output()
        .expect("the release tool should start")
}

fn run_stage(destination: &Path) -> Output {
    run_stage_at(Path::new("."), destination)
}

#[cfg(windows)]
#[test]
fn stages_the_embedded_copy_worker_to_the_requested_path() {
    let temp = tempdir().unwrap();
    let destination = temp.path().join("mri-copy.exe");

    let output = run_stage(&destination);

    assert!(
        output.status.success(),
        "stage command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(fs::metadata(&destination).unwrap().len() > 0);
    assert!(run_stage(&destination).status.success());
}

#[cfg(windows)]
#[test]
fn stages_a_bare_filename_in_the_current_directory() {
    let temp = tempdir().unwrap();

    let output = run_stage_at(temp.path(), Path::new("mri-copy.exe"));

    assert!(
        output.status.success(),
        "bare-filename staging failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        fs::metadata(temp.path().join("mri-copy.exe"))
            .unwrap()
            .len()
            > 0
    );
}

#[cfg(windows)]
#[test]
fn refuses_to_replace_a_different_existing_copy_worker() {
    let temp = tempdir().unwrap();
    let destination = temp.path().join("mri-copy.exe");
    let existing = b"keep this existing file";
    fs::write(&destination, existing).unwrap();

    let output = run_stage(&destination);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("Refusing to replace an existing copy worker"));
    assert_eq!(fs::read(destination).unwrap(), existing);
}

#[cfg(not(windows))]
#[test]
fn staging_without_a_windows_copy_worker_fails_without_creating_a_file() {
    let temp = tempdir().unwrap();
    let destination = temp.path().join("mri-copy.exe");

    let output = run_stage(&destination);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("No embedded Rust copy worker is available to stage"));
    assert!(!destination.exists());
}
