// SPDX-License-Identifier: GPL-3.0-only
use std::ffi::OsStr;
use std::path::Path;

pub(crate) fn profile_dir_from_out_dir<'a>(out_dir: &'a Path, profile: &OsStr) -> Option<&'a Path> {
    out_dir
        .ancestors()
        .find(|ancestor| ancestor.file_name() == Some(profile))
}

#[cfg(test)]
mod tests {
    use super::profile_dir_from_out_dir;
    use std::ffi::OsStr;
    use std::path::Path;

    #[test]
    fn finds_profile_directory_in_supported_cargo_out_dir_layouts() {
        let profile = OsStr::new("debug");
        let layouts = [
            Path::new("target/debug/build/mri-release-abcd/out"),
            Path::new("target/debug/build/mri-release/abcd/out"),
        ];

        for out_dir in layouts {
            let found = profile_dir_from_out_dir(out_dir, profile)
                .expect("Cargo build output should be inside the profile directory");
            assert_eq!(found, Path::new("target/debug"));
        }
    }
}
