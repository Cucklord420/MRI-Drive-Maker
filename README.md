# MRI Drive Maker

**Packaged download:** See [GitHub Releases](https://github.com/Cucklord420/MRI-Drive-Maker/releases). For Kanguru drives reporting serial `0`, choose **v0.3.1 or newer**; for the streamlined menu and preserved build-concurrency setting, choose **v0.3.2 or newer**. Confirm that the versioned ZIP is attached before downloading. The [older v0.3.0 ZIP](https://github.com/Cucklord420/MRI-Drive-Maker/raw/refs/heads/main/downloads/MRI-Drive-Maker-v0.3.0.zip) remains unchanged and **does not have the serial-less USB fix**. If the updated release is not available, the [repository source](https://github.com/Cucklord420/MRI-Drive-Maker) can be downloaded from **Code → Download ZIP**. For a source ZIP, build `mri-copy` and `mri-release` from its extracted root, then run `cargo run --locked --manifest-path rust/mri-release/Cargo.toml -- --stage-copy-worker` before launching. The Rust helper is required and copying stops safely if it is absent. The verifier embeds the helper's SHA-256 at build time and refuses runtime packages if the helper is missing or replaced. Then right-click **START-MRI-DRIVE-MAKER.cmd → Run as administrator**.

**Downloaded ZIP startup (Windows):** Windows may label files extracted from an Internet-downloaded ZIP as downloaded from the Internet. Because the launcher uses PowerShell `RemoteSigned`, unsigned extracted scripts may be blocked before the menu starts. If you have verified and trust the download from this repository's GitHub Releases, right-click the **downloaded ZIP** in File Explorer, choose **Properties → General → Unblock** (if available), apply the change, and **extract the ZIP again** before launching. Do not unblock files from an untrusted source. If an organization-managed policy still prevents execution, contact your IT administrator; do **not** disable script protections or switch to `Bypass`. [Microsoft: execution policies](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_execution_policies?view=powershell-5.1) and [Unblock-File](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.utility/unblock-file?view=powershell-5.1).

Lists USBs, cleans the drives you select, formats them as FAT32, and copies your source folder's contents directly to each USB root. Several drives build at once. No BDE utility or setup batch is required.

## Use it

1. Choose **1** and select the extracted MRI folder. Select the folder whose contents should appear at the USB root. An actual ISO or ZIP file is also supported.
2. Choose **2**, check the displayed USB models, serials and disk numbers, then enter the intended numbers separated by commas. If none are connected, it returns to the menu without requesting disk numbers.
3. Type the displayed confirmation, for example **ERASE 6,7,8**. **This deletes all files and partitions on those selected USBs.** Approval applies only to this batch; registration is unnecessary.
4. Leave the drives connected until **READY**. The batch finishes after every selected drive succeeds or fails. Use Windows **Safely Remove Hardware** before unplugging.

New configurations allow **4 simultaneous builds**. Menu **1** chooses or changes the source without re-prompting for concurrency; the saved limit is retained. Choose menu **4** whenever you want to set **1–30**. Remaining selected drives wait for a slot. Shared hubs and USB controllers share bandwidth, so 30 slots is not a measured 30-drive speedup. Press **Q** during a session to cancel unfinished builds.

Versioned release ZIPs contain the launcher, quick guide, license/notices, and editable source/tests inside **App/**. Release v0.3.2 adds the streamlined script menu and keeps the serial-less Kanguru manual-selection fix introduced in v0.3.1. The repository source ZIP keeps those files at the repository root. Configuration and **Data/** are created beside the launcher. Historical launchers and test reports stay in this repository, outside the download.

## What happens to a drive

The selected batch cleans existing partitions, creates one active MBR/FAT32 partition using up to **32,000,000,000 bytes**, and copies the source contents to its root. Additional drive capacity remains unused. Each copied file is checked with SHA-256 after writes are flushed; failed or interrupted builds never receive a new success receipt. No report or marker is added to the USB.

Drive identity is checked again before storage operations. System/boot disks, source/application disks, non-USB disks, offline/write-protected disks, and ambiguous identities are blocked. For the manually selected **menu 2** batch only, a USB without a usable serial (for example, two identical Kanguru FLASHBLU drives reporting `0`) can use an unambiguous Windows connection path plus PNP ID, model and size. This is **not permanent hardware identity**: do not unplug, swap, or move these drives during a build, and verify the displayed disk numbers before typing `ERASE`. A missing connection path or changed disk number blocks the build. The registered automatic watcher continues to require usable unique hardware serials.

Empty sources, files larger than FAT32 permits, insufficient capacity, unsafe paths, source links/junctions, and filesystems without a usable file identity are rejected. ISO files are mounted read-only; ZIP files use a temporary extraction cache. A selected folder's contents are copied exactly, without silently flattening a child directory.

## Automatic watcher and compatibility

**A Advanced** retains registration and continuous watching for successive groups of drives. That mode ignores unregistered USBs and refuses unexpected existing files even on erase-enabled drives. It does not inherit the selected batch's one-time erase approval. Verified unchanged watcher media can report **ALREADY_READY** without copying again.

Existing command-line actions and optional setup-batch recipes remain available. See [advanced settings](docs/ADVANCED.md), [source review](docs/SOURCE-REVIEW.md), and [validation](VALIDATION.txt). Old launcher aliases are archived as non-executable text under `legacy/compatibility/`.

## Rust source-release generator

The runnable candidate download is generated and verified by Rust on Windows directly from the pinned Git revision. Build the `mri-copy` executable first, then build `mri-release`; the verifier embeds the exact helper bytes and their SHA-256, then checks the packaged helper against those embedded bytes. Verification does not depend on a mutable neighboring executable. The packaged copy worker cannot verify release archives. Keep both executables from the same trusted checkout. `--source-only` exists for cross-platform packaging tests and omits the runtime helper; it does not produce a runnable download.

```text
cargo build --locked --manifest-path rust/mri-release/Cargo.toml --bin mri-copy
cargo build --locked --manifest-path rust/mri-release/Cargo.toml --bin mri-release
cargo run --locked --manifest-path rust/mri-release/Cargo.toml -- --stage-copy-worker
cargo test --locked --manifest-path rust/mri-release/Cargo.toml
cargo run --locked --manifest-path rust/mri-release/Cargo.toml -- --output candidate.zip
cargo run --locked --manifest-path rust/mri-release/Cargo.toml -- --verify candidate.zip
```

Without `--version`, the builder uses `dev-<full Git commit ID>` from the exact revision it packages. The ZIP root, manifest and default output filename use that label. For a release, pass one explicit `--version` from the reviewed release metadata. Repeated version arguments are rejected. `--output` selects the file location independently. The builder refuses to overwrite an existing archive.

The Rust program is the only supported release builder and verifier. The former Python entry point was retired after the Rust archive passed byte-for-byte parity checks during the migration; it is no longer present in the working tree or used by CI. CI tests the Rust CLI in debug and optimized release builds, then opens the generated download on Windows using the shipped launcher and startup tests. The older v0.3.0 ZIP remains unchanged; download v0.3.1 or newer for the serial-less USB fix. No proprietary MRI source files or physical USB media are used in packaging tests.

The Rust verifier limits compressed ZIP input to **128 MiB**, member count to **4,096**, any expanded member to **16 MiB**, aggregate expanded data to **64 MiB**, and `RELEASE.json` to **1 MiB**. It checks declared sizes before expansion, then streams each member while checking actual byte counts, CRC, and SHA-256. Only the bounded manifest and per-member hashes and sizes are retained.

## Validation, license and cost

Windows CI checks real entry points, selection/confirmation, simulated failures, ISO mounting, native process cancellation, and FAT32/copy/hash operations on owned disposable virtual disks. Four actual copy-worker lifetimes overlap in the concurrency test. The selected-batch check also cleans existing multi-partition contents and ends without writing permanent erase registrations. See [Actions](https://github.com/Cucklord420/MRI-Drive-Maker/actions) for results tied to source revisions.

**READY verifies copied files; it does not establish MRI bootability.** Physical USB throughput, firmware booting and exact BDE-to-USB equivalence have not been tested. No proprietary MRI files or BDE program are included.

Based on [JStone21/MRI-Creation](https://github.com/JStone21/MRI-Creation), upstream revision `aa7bdc528eb95952be3c95710e277025b3eea5be` (12-03-2023). Original V3/V4 bytes remain in `legacy/`. The unchanged [LICENSE](LICENSE) is **GPL-3.0-only**; [NOTICE.md](NOTICE.md) records modifications. No affiliation with Best Buy or Geek Squad is claimed.

**Additional TCO:** $0 software/subscription fees using the existing workstation and USBs. Staff time, electricity and hardware costs vary.

Sources: JStone21 — 12-03-2023 — https://github.com/JStone21/MRI-Creation
