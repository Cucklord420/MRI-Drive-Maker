// SPDX-License-Identifier: GPL-3.0-only
//! Exercise the actual watcher scheduler with synthetic arrivals and inert jobs.
//! Rust owns fixtures and assertions. The explicitly authorized PowerShell bridge
//! loads only the watcher and its pure helpers; no storage or copy code is loaded.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

const BRIDGE: &str = r#"
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
function Read-Definitions {
    param([string]$Path, [string[]]$Names)
    $tokens=$null; $errors=$null
    $ast=[Management.Automation.Language.Parser]::ParseFile($Path,[ref]$tokens,[ref]$errors)
    if ($errors.Count) { throw 'Production PowerShell did not parse.' }
    foreach ($name in $Names) {
        $definitions=@($ast.FindAll({ param($node)
            $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name
        },$true))
        if ($definitions.Count -ne 1) { throw "Expected one production definition of $name." }
        $definitions[0].Extent.Text
    }
}
foreach ($definition in @(Read-Definitions $env:MRI_TEST_MODULE @(
    'Update-MRIArrivals','Select-MRIBuilds','Set-MRIOutcome','Get-MRIDriveBlockReason',
    'Get-MRINoSerialDriveKey','Get-MRIHash','Write-MRIJson','Read-MRIJson','Set-MRIState'))) {
    . ([scriptblock]::Create($definition))
}
$watcher=Read-Definitions $env:MRI_TEST_WATCHER @('Watch-Media')
# Dynamically loaded functions have no file-based PSScriptRoot. Bind only that
# environmental value; the production scheduler and its conditionals are intact.
. ([scriptblock]::Create($watcher.Replace('$PSScriptRoot','$script:FixtureAppRoot')))

foreach ($name in @('Get-Disk','Get-Partition','Get-Volume','Get-CimInstance','Clear-Disk',
    'Initialize-Disk','New-Partition','Format-Volume','Mount-DiskImage','Dismount-DiskImage',
    'Start-Job','Invoke-MRIBuild','Initialize-MRITarget','Invoke-MRICopy','Invoke-MRICommand')) {
    Set-Item -Path ('Function:\'+$name) -Value { throw 'UNEXPECTED_STORAGE_OR_COPY_CALL' }
}
function Assert-WindowsAdmin { }
function Get-Config { $script:Case.Config }
function Get-Records { $script:Case.Records }
function Open-MRISource { param($Config,$CachePath)
    [pscustomobject]@{Path=$Config.SourcePath;Stamp=$null}
}
function Close-MRISource { param($Source) }
function Assert-MRIPlainDirectory { param($Path) }
function Assert-MRISourceSeparation { param($Source,$Application) }
function Get-MRIManifest { param($Path); $script:Case.Manifest }
function Get-MRIProtectedKeys { param($Paths,$Inventory) }
function Write-Host { }
function Start-Sleep { }
function Get-MRIInventory {
    $script:Poll++
    if ($script:Poll -eq 0) { return $script:Case.Inventory }
    if ($script:Poll -gt $script:Case.Frames.Count) { throw 'FIXTURE_END' }
    $frame=$script:Case.Frames[$script:Poll-1]
    foreach ($completion in @($frame.Complete)) {
        if ($script:FixtureJobs.ContainsKey($completion.Key)) {
            $job=$script:FixtureJobs[$completion.Key]
            $job.State='Completed'; $job.Success=[bool]$completion.Success
            $stage=$(if ($job.Success) { 'READY' } else { 'FAILED' })
            Set-MRIState $job.StatePath $job.Record $stage 'Synthetic job result.'
        }
    }
    $script:Case.Inventory | Where-Object { $_.Key -in @($frame.Present) }
}
function Start-MRIBuildJob {
    param($ModulePath,$Record,$ConfigPath,$ConfigHash,$ManifestPath,$ManifestHash,
        $ProtectedKeys,$StatePath,$ReceiptPath,$WorkPath,$CancelPath,
        [Nullable[int]]$ApprovedEraseNumber=$null,$ProtectedPaths=@())
    $job=[pscustomobject]@{Key=$Record.Key;Record=$Record;State='Running';Success=$false;StatePath=$StatePath}
    $script:FixtureJobs[$Record.Key]=$job
    $script:Dispatches.Add([pscustomobject]@{Key=$Record.Key;Poll=$script:Poll;
        ApprovedEraseNumber=$ApprovedEraseNumber;Active=$script:FixtureJobs.Count})
    Set-MRIState $StatePath $Record 'CHECKING' 'Synthetic job; no disk worker starts.'
    $job
}
function Receive-Job { [CmdletBinding()] param($Job)
    [pscustomobject]@{Success=$Job.Success;Label=$Job.Record.Label}
}
function Remove-Job { [CmdletBinding()] param($Job,[switch]$Force)
    $script:FixtureJobs.Remove($Job.Key)
}
function Stop-Job { [CmdletBinding()] param($Job)
    if ($Job.State -ne 'Completed') { $Job.State='Stopped' }
}
function Wait-Job { [CmdletBinding()] param([Parameter(ValueFromPipeline=$true)]$Job,$Timeout)
    process { $Job }
}

$results=New-Object 'System.Collections.Generic.List[object]'
foreach ($case in @(Read-MRIJson $env:MRI_TEST_CASES)) {
    $script:Case=$case; $script:Poll=-1; $script:FixtureJobs=@{}
    $script:Dispatches=New-Object 'System.Collections.Generic.List[object]'
    $script:FixtureAppRoot=$case.ApplicationPath; $DataPath=$case.DataPath
    $errorText=''
    try {
        if ($case.Manual) { Watch-Media -SessionRecords @($case.Records) }
        else { Watch-Media }
    } catch { $errorText=$_.Exception.Message }
    $summaries=@(Get-ChildItem -LiteralPath $DataPath -Filter summary.json -Recurse |
        ForEach-Object { Read-MRIJson $_.FullName })
    $results.Add([pscustomobject]@{Name=$case.Name;Dispatches=$script:Dispatches.ToArray();
        Poll=$script:Poll;Error=$errorText;Summaries=$summaries})
}
[IO.File]::WriteAllText($env:MRI_TEST_RESULTS,
    (ConvertTo-Json -InputObject $results.ToArray() -Depth 20),[Text.UTF8Encoding]::new($false))
"#;

#[derive(Clone, Copy)]
enum Flow {
    AfterReady,
    SamePoll { success: bool },
    Watcher,
}

struct Case {
    name: &'static str,
    parallel: usize,
    serialless: bool,
    flow: Flow,
}

fn fixture(case: &Case, root: &Path, mut config: Value) -> Value {
    let count = match case.flow {
        Flow::AfterReady => case.parallel + 1,
        Flow::SamePoll { .. } => 2,
        Flow::Watcher => 1,
    };
    let directory = root.join(case.name);
    let source = directory.join("Source");
    let application = directory.join("Application");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&application).unwrap();
    fs::write(source.join("payload.txt"), b"owned fixture").unwrap();
    config["SourcePath"] = json!(source);
    config["StablePolls"] = json!(2);
    config["PollSeconds"] = json!(1);
    config["MaxParallel"] = json!(case.parallel);
    let inventory: Vec<Value> = (0..count)
        .map(|index| {
            let pnp = format!("SYNTHETIC-PNP-{index}");
            let path = format!("SYNTHETIC-CONNECTION-{index}");
            let key = if case.serialless {
                format!(
                    "NS-{:X}",
                    Sha256::digest(format!("{pnp}\n{path}\nFIXTURE USB\n8000000000"))
                )
            } else {
                format!("FIXTURE-{index}")
            };
            json!({"Key":key,"Number":index+10,"Serial":if case.serialless {
                "0".to_owned()
            } else { format!("SERIAL-{index}") },"PnpId":pnp,"DiskPath":path,
                "SessionNoSerial":case.serialless,"Model":"FIXTURE USB","Size":8_000_000_000_u64,
                "IsBoot":false,"IsSystem":false,"IsReadOnly":false,"IsOffline":false,
                "BusType":"USB","IdentityError":""})
        })
        .collect();
    let records: Vec<Value> = inventory
        .iter()
        .enumerate()
        .map(|(index, drive)| {
            let mut record = drive.clone();
            record["Label"] = json!(format!("MRI_{:02}", index + 1));
            record["AllowErase"] = json!(true);
            record["ExpectedNumber"] = drive["Number"].clone();
            record
        })
        .collect();
    let all: Vec<Value> = inventory.iter().map(|drive| drive["Key"].clone()).collect();
    let without_first = all[1..].to_vec();
    let complete = |indexes: Vec<usize>, success| -> Vec<Value> {
        indexes
            .into_iter()
            .map(|index| json!({"Key":all[index],"Success":success}))
            .collect()
    };
    let frame = |present: &Vec<Value>, completed: Vec<Value>| json!({"Present":present,"Complete":completed});
    let mut frames = vec![frame(&all, vec![]), frame(&all, vec![])];
    match case.flow {
        Flow::AfterReady | Flow::Watcher => {
            frames.extend([
                frame(&all, complete(vec![0], true)),
                frame(&without_first, vec![]),
                frame(&all, vec![]),
                frame(&all, complete((1..count).collect(), true)),
                frame(&all, complete(vec![0], true)),
            ]);
        }
        Flow::SamePoll { success } => {
            frames.extend([
                frame(&without_first, vec![]),
                frame(&all, vec![]),
                frame(&all, complete(vec![0], success)),
                frame(&all, complete(vec![0, 1], true)),
            ]);
        }
    }
    json!({"Name":case.name,"Manual":!matches!(case.flow,Flow::Watcher),"Config":config,
        "ApplicationPath":application,"DataPath":directory.join("Data"),"Inventory":inventory,
        "Records":records,"Frames":frames,"Manifest":{"Entries":[{"RelativePath":"payload.txt",
        "IsDirectory":false,"Length":13,"Sha256":"synthetic"}],"TotalBytes":13,"Digest":"synthetic"}})
}

#[test]
#[cfg_attr(
    not(windows),
    ignore = "requires Windows PowerShell or explicit test interpreter"
)]
fn manual_consent_is_once_per_batch_while_registered_watching_rearms() {
    let cases = [
        Case {
            name: "ready_single_slot",
            parallel: 1,
            serialless: false,
            flow: Flow::AfterReady,
        },
        Case {
            name: "ready_four_slots",
            parallel: 4,
            serialless: false,
            flow: Flow::AfterReady,
        },
        Case {
            name: "ready_thirty_slots",
            parallel: 30,
            serialless: false,
            flow: Flow::AfterReady,
        },
        Case {
            name: "same_poll_ready",
            parallel: 4,
            serialless: false,
            flow: Flow::SamePoll { success: true },
        },
        Case {
            name: "same_poll_failed",
            parallel: 4,
            serialless: false,
            flow: Flow::SamePoll { success: false },
        },
        Case {
            name: "serialless_same_poll",
            parallel: 4,
            serialless: true,
            flow: Flow::SamePoll { success: true },
        },
        Case {
            name: "registered_rearm",
            parallel: 1,
            serialless: false,
            flow: Flow::Watcher,
        },
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let temporary = tempfile::tempdir().unwrap();
    let config: Value =
        serde_json::from_slice(&fs::read(root.join("mri-config.example.json")).unwrap()).unwrap();
    let fixtures: Vec<Value> = cases
        .iter()
        .map(|case| fixture(case, temporary.path(), config.clone()))
        .collect();
    let cases_path = temporary.path().join("cases.json");
    let results_path = temporary.path().join("results.json");
    let bridge_path = temporary.path().join("watcher-bridge.ps1");
    fs::write(&cases_path, serde_json::to_vec(&fixtures).unwrap()).unwrap();
    fs::write(&bridge_path, BRIDGE).unwrap();
    let interpreter =
        std::env::var_os("MRI_TEST_POWERSHELL").unwrap_or_else(|| "powershell.exe".into());
    let output = Command::new(interpreter)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "RemoteSigned",
            "-File",
        ])
        .arg(&bridge_path)
        .env("MRI_TEST_MODULE", root.join("MRI.Batch.psm1"))
        .env("MRI_TEST_WATCHER", root.join("MRI-Batch.ps1"))
        .env("MRI_TEST_CASES", &cases_path)
        .env("MRI_TEST_RESULTS", &results_path)
        .output()
        .expect("Windows PowerShell 5.1 or MRI_TEST_POWERSHELL must launch");
    assert!(
        output.status.success(),
        "bridge failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let results: Vec<Value> = serde_json::from_slice(&fs::read(&results_path).unwrap()).unwrap();
    assert_eq!(results.len(), cases.len());
    for ((case, fixture), result) in cases.iter().zip(&fixtures).zip(&results) {
        let dispatches = result["Dispatches"].as_array().unwrap();
        let records = fixture["Records"].as_array().unwrap();
        let watcher = matches!(case.flow, Flow::Watcher);
        assert_eq!(
            dispatches
                .iter()
                .map(|event| event["Active"].as_u64().unwrap())
                .max(),
            Some(case.parallel.min(records.len()) as u64),
            "{}: available build slots were not exercised",
            case.name
        );
        for record in records {
            let attempts: Vec<_> = dispatches
                .iter()
                .filter(|event| event["Key"] == record["Key"])
                .collect();
            assert_eq!(
                attempts.len(),
                if watcher { 2 } else { 1 },
                "{}: consent reused or selected drive skipped: {} observations={result}",
                case.name,
                record["Label"]
            );
            for attempt in attempts {
                assert_eq!(
                    attempt["ApprovedEraseNumber"],
                    if watcher {
                        Value::Null
                    } else {
                        record["ExpectedNumber"].clone()
                    },
                    "{}: erase authorization crossed modes",
                    case.name
                );
                assert!(attempt["Active"].as_u64().unwrap() <= case.parallel as u64);
            }
        }
        assert_eq!(
            dispatches[0]["Poll"], 2,
            "{}: stable arrival gate lost",
            case.name
        );
        assert_eq!(
            result["Poll"],
            if watcher { 8 } else { 6 },
            "{}: terminal timing",
            case.name
        );
        let failed = matches!(case.flow, Flow::SamePoll { success: false });
        let error = result["Error"].as_str().unwrap();
        if watcher {
            assert_eq!(error, "FIXTURE_END");
        } else if failed {
            assert!(
                error.starts_with("Batch failed or cancelled for 1 selected USB"),
                "{}: {error}",
                case.name
            );
        } else {
            assert_eq!(error, "", "{}: unexpected watcher error", case.name);
        }
        let summaries = result["Summaries"].as_array().unwrap();
        assert_eq!(summaries.len(), 1, "{}: final summary missing", case.name);
        assert_eq!(
            summaries[0]["Failed"].as_array().unwrap().len(),
            usize::from(failed)
        );
        assert_eq!(
            summaries[0]["Verified"].as_array().unwrap().len(),
            records.len() - usize::from(failed)
        );
    }
}
