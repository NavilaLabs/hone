//! The replication contract (concept Section 4, "Replication"): the read and sync test cases
//! under `schemas/design-1/tests/read/` and `schemas/design-1/tests/sync/`, convergence of two devices through a
//! shared folder, and the untrusted paths of a folder.

use std::path::{Path, PathBuf};

use hone_core::{
    Author, Change, Cursor, Peer, ProcessError, ProcessStore, StepStatus, SyncCode, SyncReport,
};
use serde_json::{Value, json};

const PROJECT: &str = "prj-8m2k4d7q";
const TICKET: &str = "tk-9f2x4a8m";

fn schemas() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/design-1")
}

// A temporary directory with a project that names the scope of the test cases, removed on drop.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("hone-replication-{}-{name}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("removable");
        }
        std::fs::create_dir_all(root.join("project/.hone")).expect("creatable");
        std::fs::write(
            root.join("project/.hone/config.yaml"),
            format!("workspace: local\nproject: {PROJECT}\n"),
        )
        .expect("writable");
        Self { root }
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn folder(&self) -> PathBuf {
        self.root.join("folder")
    }

    fn local_store(&self) -> PathBuf {
        self.data().join("local").join(PROJECT)
    }

    fn store(&self) -> ProcessStore {
        ProcessStore::locate(&self.root.join("project"), Some(&self.data())).expect("locatable")
    }

    fn folder_store(&self) -> ProcessStore {
        ProcessStore::locate(&self.root.join("project"), Some(&self.folder())).expect("locatable")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn copy_directory(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("creatable");
    for entry in std::fs::read_dir(from).expect("readable") {
        let entry = entry.expect("readable entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_directory(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copyable");
        }
    }
}

fn cases(kind: &str) -> Vec<(String, PathBuf)> {
    let mut cases: Vec<(String, PathBuf)> = std::fs::read_dir(schemas().join("tests").join(kind))
        .expect("readable")
        .map(|entry| entry.expect("readable entry"))
        .map(|entry| {
            (
                entry.file_name().into_string().expect("UTF-8"),
                entry.path(),
            )
        })
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no {kind} cases");
    cases
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).expect("readable")).expect("JSON")
}

fn cursor_of(value: &Value) -> Cursor {
    serde_json::from_value(value.clone()).expect("a cursor")
}

fn canonical_lines(events: &[Value]) -> String {
    // The fixtures are written by `jq -cS`, which matches RFC 8785 for these events.
    events.iter().map(|event| format!("{event}\n")).collect()
}

#[test]
fn read_cases_return_the_events_after_the_cursor() {
    for (name, case) in cases("read") {
        let scratch = Scratch::new(&format!("read-{name}"));
        copy_directory(&case.join("store"), &scratch.local_store());
        let cursor = cursor_of(&read_json(&case.join("cursor.json")));
        let events = scratch.store().read(&cursor).expect("readable");
        let expected = std::fs::read_to_string(case.join("expected.ndjson")).expect("readable");
        assert_eq!(canonical_lines(&events), expected, "case {name}");
    }
}

fn problem_lines(report: &SyncReport, scratch: &Scratch) -> String {
    let mut lines: Vec<String> = report
        .problems
        .iter()
        .map(|problem| {
            let path = Path::new(&problem.path);
            let path = if let Ok(rest) = path.strip_prefix(scratch.folder()) {
                Path::new("folder").join(rest)
            } else if let Ok(rest) = path.strip_prefix(scratch.local_store()) {
                Path::new("local").join(rest)
            } else {
                path.to_path_buf()
            };
            let code = serde_json::to_value(problem.code).expect("serializable");
            let line = problem.line.map_or("-".to_owned(), |line| line.to_string());
            format!(
                "{} {} {line}\n",
                code.as_str().expect("a string"),
                path.display()
            )
        })
        .collect();
    lines.sort();
    lines.concat()
}

#[test]
fn sync_cases_reach_the_expected_cursors_and_problems() {
    for (name, case) in cases("sync") {
        let scratch = Scratch::new(&format!("sync-{name}"));
        if case.join("local").exists() {
            copy_directory(&case.join("local"), &scratch.local_store());
        }
        copy_directory(&case.join("folder"), &scratch.folder());
        let store = scratch.store();

        let report = store.sync(Peer::Folder(&scratch.folder())).expect("syncs");
        let expected = std::fs::read_to_string(case.join("expected.txt")).expect("readable");
        assert_eq!(problem_lines(&report, &scratch), expected, "case {name}");
        let cursors = read_json(&case.join("cursor.json"));
        assert_eq!(
            store.cursor().expect("local cursor"),
            cursor_of(&cursors["local"]),
            "local cursor of case {name}"
        );
        assert_eq!(
            scratch.folder_store().cursor().expect("folder cursor"),
            cursor_of(&cursors["folder"]),
            "folder cursor of case {name}"
        );
        assert!(
            !scratch.local_store().join("device").exists() || case.join("local/device").exists(),
            "case {name}: a sync must not create a device ID"
        );

        let again = store
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs again");
        assert!(
            again.received.is_empty() && again.sent.is_empty(),
            "case {name}: a second sync moves nothing: {again:?}"
        );
        assert_eq!(again.problems, report.problems, "case {name}");
    }
}

#[test]
fn sync_counts_what_it_moves() {
    let case = schemas().join("tests/sync/exchange");
    let scratch = Scratch::new("counts");
    copy_directory(&case.join("local"), &scratch.local_store());
    copy_directory(&case.join("folder"), &scratch.folder());
    let report = scratch
        .store()
        .sync(Peer::Folder(&scratch.folder()))
        .expect("syncs");
    assert_eq!(
        serde_json::to_value(&report.received).expect("JSON"),
        json!({ "dev-7q2m8x4c": 3 })
    );
    assert_eq!(
        serde_json::to_value(&report.sent).expect("JSON"),
        json!({ "dev-3k9a5h2t": 2 })
    );
    let pushed = scratch
        .folder()
        .join("local")
        .join(PROJECT)
        .join("log/dev-3k9a5h2t/1.ndjson");
    assert_eq!(
        std::fs::read(pushed).expect("pushed"),
        std::fs::read(case.join("local/log/dev-3k9a5h2t/1.ndjson")).expect("readable"),
        "the own log is written byte for byte"
    );
}

#[test]
fn a_missing_folder_is_unavailable_and_creates_nothing() {
    let scratch = Scratch::new("missing-folder");
    let outcome = scratch.store().sync(Peer::Folder(&scratch.folder()));
    assert!(
        matches!(&outcome, Err(ProcessError::Unavailable { message }) if message.contains("no shared folder")),
        "{outcome:?}"
    );
    assert!(!scratch.data().exists(), "no local store is created");
    assert!(!scratch.folder().exists());
}

// Two devices with their own data directories and a copy of one gate test project each.
struct Device {
    root: PathBuf,
}

impl Device {
    fn new(scratch: &Scratch, name: &str) -> Self {
        let root = scratch.root.join(name);
        copy_directory(
            &schemas().join("tests/check/steps-complete-incomplete/project"),
            &root.join("project"),
        );
        Self { root }
    }

    fn store(&self) -> ProcessStore {
        ProcessStore::locate(&self.root.join("project"), Some(&self.root.join("data")))
            .expect("locatable")
    }

    fn set_step(&self, author: &str, status: StepStatus) -> Value {
        let author = Author {
            name: author.into(),
            role: "human".into(),
        };
        let change = Change::SetStep {
            ticket: TICKET.into(),
            step: "decision".into(),
            status,
            reason: None,
        };
        self.store()
            .append(&author, change)
            .expect("appended")
            .event
    }

    fn order(&self) -> Vec<Value> {
        self.store()
            .events(TICKET)
            .expect("readable")
            .events
            .iter()
            .map(|event| event["id"].clone())
            .collect()
    }
}

#[test]
fn two_devices_converge_through_a_shared_folder() {
    let scratch = Scratch::new("converge");
    std::fs::create_dir_all(scratch.folder()).expect("creatable");
    let alice = Device::new(&scratch, "alice");
    let bob = Device::new(&scratch, "bob");
    alice.set_step("alice", StepStatus::Done);
    bob.set_step("bob", StepStatus::Skipped);
    alice.set_step("alice", StepStatus::Open);

    assert!(
        alice
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs")
            .problems
            .is_empty()
    );
    assert!(
        bob.store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs")
            .problems
            .is_empty()
    );
    let answer = bob.set_step("bob", StepStatus::Done);
    assert!(
        bob.store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs")
            .problems
            .is_empty()
    );
    assert!(
        alice
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs")
            .problems
            .is_empty()
    );

    let order = alice.order();
    assert_eq!(order.len(), 4);
    assert_eq!(order, bob.order(), "both devices order the same set alike");
    assert_eq!(
        order.last(),
        Some(&answer["id"]),
        "bob's answer knew every event"
    );
    assert_eq!(
        alice.store().cursor().expect("cursor"),
        bob.store().cursor().expect("cursor")
    );
    let steps = alice.store().events(TICKET).expect("readable").steps;
    assert_eq!(steps["decision"].status, StepStatus::Done);
}

#[cfg(unix)]
mod links {
    use std::os::unix::fs::symlink;

    use super::*;

    fn codes(report: &SyncReport) -> Vec<SyncCode> {
        report.problems.iter().map(|problem| problem.code).collect()
    }

    #[test]
    fn a_linked_segment_is_neither_read_nor_imported() {
        let case = schemas().join("tests/sync/fresh-local-store");
        let scratch = Scratch::new("linked-segment");
        let outside = scratch.root.join("outside");
        copy_directory(
            &case
                .join("folder/local")
                .join(PROJECT)
                .join("log/dev-7q2m8x4c"),
            &outside,
        );
        let device = scratch
            .folder()
            .join("local")
            .join(PROJECT)
            .join("log/dev-7q2m8x4c");
        std::fs::create_dir_all(&device).expect("creatable");
        symlink(outside.join("1.ndjson"), device.join("1.ndjson")).expect("linkable");

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(codes(&report), [SyncCode::UnsafePath]);
        assert_eq!(
            report.problems[0].path,
            device.join("1.ndjson").display().to_string()
        );
        assert!(report.received.is_empty(), "{report:?}");
    }

    #[test]
    fn a_linked_project_directory_is_not_written() {
        let case = schemas().join("tests/sync/exchange");
        let scratch = Scratch::new("linked-project");
        copy_directory(&case.join("local"), &scratch.local_store());
        let outside = scratch.root.join("outside");
        std::fs::create_dir_all(&outside).expect("creatable");
        std::fs::create_dir_all(scratch.folder().join("local")).expect("creatable");
        symlink(&outside, scratch.folder().join("local").join(PROJECT)).expect("linkable");

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(codes(&report), [SyncCode::UnsafePath]);
        assert!(report.sent.is_empty());
        assert_eq!(
            std::fs::read_dir(&outside).expect("readable").count(),
            0,
            "nothing is written outside the folder"
        );
    }

    #[test]
    fn a_linked_own_device_directory_is_not_written() {
        let case = schemas().join("tests/sync/exchange");
        let scratch = Scratch::new("linked-device");
        copy_directory(&case.join("local"), &scratch.local_store());
        let outside = scratch.root.join("outside");
        std::fs::create_dir_all(&outside).expect("creatable");
        let log = scratch.folder().join("local").join(PROJECT).join("log");
        std::fs::create_dir_all(&log).expect("creatable");
        symlink(&outside, log.join("dev-3k9a5h2t")).expect("linkable");

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert!(codes(&report).contains(&SyncCode::UnsafePath), "{report:?}");
        assert!(report.sent.is_empty());
        assert_eq!(std::fs::read_dir(&outside).expect("readable").count(), 0);
    }

    #[test]
    fn a_hard_linked_own_segment_is_not_written() {
        let case = schemas().join("tests/sync/push-completes-torn-line");
        let scratch = Scratch::new("hard-linked-own");
        copy_directory(&case.join("local"), &scratch.local_store());
        let outside = scratch.root.join("outside.ndjson");
        std::fs::write(&outside, "").expect("writable");
        let log = scratch
            .folder()
            .join("local")
            .join(PROJECT)
            .join("log/dev-3k9a5h2t");
        std::fs::create_dir_all(&log).expect("creatable");
        std::fs::hard_link(&outside, log.join("1.ndjson")).expect("linkable");

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert!(codes(&report).contains(&SyncCode::UnsafePath), "{report:?}");
        assert!(report.sent.is_empty());
        assert_eq!(std::fs::read(&outside).expect("readable"), b"");
    }

    #[test]
    fn a_hard_linked_foreign_segment_is_not_imported() {
        let case = schemas().join("tests/sync/fresh-local-store");
        let scratch = Scratch::new("hard-linked-foreign");
        let outside = scratch.root.join("outside.ndjson");
        std::fs::copy(
            case.join("folder/local")
                .join(PROJECT)
                .join("log/dev-7q2m8x4c/1.ndjson"),
            &outside,
        )
        .expect("copyable");
        let log = scratch
            .folder()
            .join("local")
            .join(PROJECT)
            .join("log/dev-7q2m8x4c");
        std::fs::create_dir_all(&log).expect("creatable");
        std::fs::hard_link(&outside, log.join("1.ndjson")).expect("linkable");

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(codes(&report), [SyncCode::UnsafePath]);
        assert!(report.received.is_empty(), "{report:?}");
    }

    #[test]
    fn a_dangling_link_does_not_create_a_file_outside() {
        let case = schemas().join("tests/sync/exchange");
        let scratch = Scratch::new("dangling-link");
        copy_directory(&case.join("local"), &scratch.local_store());
        let outside = scratch.root.join("created-outside.ndjson");
        let log = scratch
            .folder()
            .join("local")
            .join(PROJECT)
            .join("log/dev-3k9a5h2t");
        std::fs::create_dir_all(&log).expect("creatable");
        symlink(&outside, log.join("1.ndjson")).expect("linkable");

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert!(codes(&report).contains(&SyncCode::UnsafePath), "{report:?}");
        assert!(report.sent.is_empty());
        assert!(!outside.exists(), "no file is created through the link");
    }

    #[test]
    fn a_fifo_segment_is_skipped_without_blocking() {
        let scratch = Scratch::new("fifo");
        let log = scratch
            .folder()
            .join("local")
            .join(PROJECT)
            .join("log/dev-7q2m8x4c");
        std::fs::create_dir_all(&log).expect("creatable");
        let status = std::process::Command::new("mkfifo")
            .arg(log.join("1.ndjson"))
            .status()
            .expect("mkfifo runs");
        assert!(status.success());

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(codes(&report), [SyncCode::UnsafePath]);
        assert!(report.received.is_empty());
    }
}

#[cfg(unix)]
mod permissions {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const PLANTED: &str = "dev-5p8r2w6n";

    // Restores the permissions of `path` on drop, so that the scratch directory stays removable.
    struct Locked {
        path: PathBuf,
        mode: u32,
    }

    impl Locked {
        // `None` when the lock has no effect, as for root, which reads everything.
        fn new(path: &Path, mode: u32) -> Option<Self> {
            let original = std::fs::metadata(path)
                .expect("present")
                .permissions()
                .mode();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
                .expect("lockable");
            let locked = Self {
                path: path.to_path_buf(),
                mode: original,
            };
            let readable = mode & 0o444 != 0;
            let effective = match (path.is_dir(), readable) {
                (true, false) => std::fs::read_dir(path).is_err(),
                (true, true) => std::fs::File::create(path.join("probe")).is_err(),
                (false, false) => std::fs::File::open(path).is_err(),
                (false, true) => std::fs::File::options().append(true).open(path).is_err(),
            };
            effective.then_some(locked)
        }
    }

    impl Drop for Locked {
        fn drop(&mut self) {
            let _ =
                std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(self.mode));
        }
    }

    fn exchange(name: &str) -> Scratch {
        let case = schemas().join("tests/sync/exchange");
        let scratch = Scratch::new(name);
        copy_directory(&case.join("local"), &scratch.local_store());
        copy_directory(&case.join("folder"), &scratch.folder());
        scratch
    }

    fn log_of(scratch: &Scratch, device: &str) -> PathBuf {
        scratch
            .folder()
            .join("local")
            .join(PROJECT)
            .join("log")
            .join(device)
    }

    fn problems(report: &SyncReport) -> Vec<(SyncCode, String)> {
        report
            .problems
            .iter()
            .map(|problem| (problem.code, problem.path.clone()))
            .collect()
    }

    fn assert_exchanged(report: &SyncReport) {
        assert_eq!(
            serde_json::to_value(&report.received).expect("JSON"),
            json!({ "dev-7q2m8x4c": 3 }),
            "{report:?}"
        );
        assert_eq!(
            serde_json::to_value(&report.sent).expect("JSON"),
            json!({ "dev-3k9a5h2t": 2 }),
            "{report:?}"
        );
    }

    #[test]
    fn an_unreadable_segment_is_skipped_and_the_rest_synced() {
        let scratch = exchange("unreadable-segment");
        let planted = log_of(&scratch, PLANTED);
        std::fs::create_dir_all(&planted).expect("creatable");
        std::fs::copy(
            log_of(&scratch, "dev-7q2m8x4c").join("1.ndjson"),
            planted.join("1.ndjson"),
        )
        .expect("copyable");
        let Some(_lock) = Locked::new(&planted.join("1.ndjson"), 0o000) else {
            return;
        };

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(
            problems(&report),
            [(
                SyncCode::PermissionDenied,
                planted.join("1.ndjson").display().to_string()
            )]
        );
        assert_exchanged(&report);
    }

    #[test]
    fn an_unreadable_device_directory_is_skipped_and_the_rest_synced() {
        let scratch = exchange("unreadable-device");
        let planted = log_of(&scratch, PLANTED);
        std::fs::create_dir_all(&planted).expect("creatable");
        let Some(_lock) = Locked::new(&planted, 0o000) else {
            return;
        };

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(
            problems(&report),
            [(SyncCode::PermissionDenied, planted.display().to_string())]
        );
        assert_exchanged(&report);
    }

    #[test]
    fn an_unwritable_own_directory_is_reported_and_the_rest_pulled() {
        let scratch = exchange("unwritable-own");
        let own = log_of(&scratch, "dev-3k9a5h2t");
        std::fs::create_dir_all(&own).expect("creatable");
        let Some(_lock) = Locked::new(&own, 0o555) else {
            return;
        };

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(
            problems(&report),
            [(
                SyncCode::PermissionDenied,
                own.join("1.ndjson").display().to_string()
            )]
        );
        assert!(report.sent.is_empty(), "{report:?}");
        assert_eq!(
            serde_json::to_value(&report.received).expect("JSON"),
            json!({ "dev-7q2m8x4c": 3 })
        );
    }

    #[test]
    fn a_read_only_own_segment_is_reported_and_the_rest_pulled() {
        let scratch = exchange("read-only-own-segment");
        let own = log_of(&scratch, "dev-3k9a5h2t");
        std::fs::create_dir_all(&own).expect("creatable");
        let local = scratch.local_store().join("log/dev-3k9a5h2t/1.ndjson");
        let first_line = std::fs::read_to_string(local)
            .expect("readable")
            .lines()
            .next()
            .map(|line| format!("{line}\n"))
            .expect("a line");
        std::fs::write(own.join("1.ndjson"), &first_line).expect("writable");
        let Some(_lock) = Locked::new(&own.join("1.ndjson"), 0o444) else {
            return;
        };

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(
            problems(&report),
            [(
                SyncCode::PermissionDenied,
                own.join("1.ndjson").display().to_string()
            )]
        );
        assert!(report.sent.is_empty(), "{report:?}");
        assert_eq!(
            std::fs::read_to_string(own.join("1.ndjson")).expect("readable"),
            first_line
        );
        assert_eq!(
            serde_json::to_value(&report.received).expect("JSON"),
            json!({ "dev-7q2m8x4c": 3 })
        );
    }

    #[test]
    fn a_read_only_workspace_directory_is_reported_on_push() {
        let case = schemas().join("tests/sync/exchange");
        let scratch = Scratch::new("read-only-workspace");
        copy_directory(&case.join("local"), &scratch.local_store());
        let workspace = scratch.folder().join("local");
        std::fs::create_dir_all(&workspace).expect("creatable");
        let Some(_lock) = Locked::new(&workspace, 0o555) else {
            return;
        };

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(
            problems(&report),
            [(
                SyncCode::PermissionDenied,
                workspace.join(PROJECT).display().to_string()
            )]
        );
        assert!(report.sent.is_empty(), "{report:?}");
    }

    #[test]
    fn an_unexaminable_workspace_directory_is_reported() {
        let scratch = exchange("unexaminable-workspace");
        let workspace = scratch.folder().join("local");
        let Some(_lock) = Locked::new(&workspace, 0o000) else {
            return;
        };

        let report = scratch
            .store()
            .sync(Peer::Folder(&scratch.folder()))
            .expect("syncs");
        assert_eq!(
            problems(&report),
            [(
                SyncCode::PermissionDenied,
                workspace.join(PROJECT).display().to_string()
            )]
        );
        assert!(report.received.is_empty() && report.sent.is_empty());
    }
}

mod git_branch {
    use std::process::Command;

    use super::*;

    const BRANCH: &str = "hone/process";

    fn git(directory: &Path, arguments: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(arguments)
            .output()
            .expect("git runs");
        assert!(
            output.status.success(),
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    // A Git repository holding the project, with `remote` as `origin`.
    fn repository(scratch: &Scratch, remote: &Path) {
        let project = scratch.root.join("project");
        git(&project, &["init", "--quiet", "--initial-branch", "main"]);
        git(&project, &["config", "user.name", "hone test"]);
        git(&project, &["config", "user.email", "test@example.invalid"]);
        git(&project, &["add", "."]);
        git(&project, &["commit", "--quiet", "-m", "project"]);
        git(
            &project,
            &["remote", "add", "origin", &remote.display().to_string()],
        );
    }

    fn peer() -> Peer<'static> {
        Peer::Git {
            remote: "origin",
            branch: BRANCH,
        }
    }

    #[test]
    fn two_devices_exchange_through_a_branch() {
        let remote_scratch = Scratch::new("git-remote");
        let remote = remote_scratch.root.join("remote.git");
        git(
            &remote_scratch.root,
            &["init", "--quiet", "--bare", "remote.git"],
        );
        let case = schemas().join("tests/sync/exchange");

        let alice = Scratch::new("git-alice");
        repository(&alice, &remote);
        copy_directory(&case.join("local"), &alice.local_store());
        let report = alice.store().sync(peer()).expect("syncs");
        assert_eq!(
            serde_json::to_value(&report.sent).expect("JSON"),
            json!({ "dev-3k9a5h2t": 2 })
        );
        let pushed = git(
            &remote,
            &[
                "show",
                &format!("{BRANCH}:local/{PROJECT}/log/dev-3k9a5h2t/1.ndjson"),
            ],
        );
        assert_eq!(
            pushed.as_bytes(),
            std::fs::read(case.join("local/log/dev-3k9a5h2t/1.ndjson")).expect("readable"),
            "the own log is committed byte for byte"
        );
        assert_eq!(git(&remote, &["rev-list", "--count", BRANCH]).trim(), "1");

        let again = alice.store().sync(peer()).expect("syncs again");
        assert!(
            again.sent.is_empty() && again.received.is_empty(),
            "{again:?}"
        );
        assert_eq!(
            git(&remote, &["rev-list", "--count", BRANCH]).trim(),
            "1",
            "nothing new, no commit"
        );

        let bob = Scratch::new("git-bob");
        repository(&bob, &remote);
        let report = bob.store().sync(peer()).expect("syncs");
        assert_eq!(
            serde_json::to_value(&report.received).expect("JSON"),
            json!({ "dev-3k9a5h2t": 2 })
        );
        assert!(
            report.sent.is_empty() && report.problems.is_empty(),
            "{report:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_rejected_push_is_retried_after_a_rebase() {
        let remote_scratch = Scratch::new("git-race-remote");
        let remote = remote_scratch.root.join("remote.git");
        git(
            &remote_scratch.root,
            &["init", "--quiet", "--bare", "remote.git"],
        );
        let case = schemas().join("tests/sync/exchange");
        let alice = Scratch::new("git-race-alice");
        repository(&alice, &remote);
        copy_directory(&case.join("local"), &alice.local_store());
        // Another device creates the branch after Alice's checkout and before her first push, so
        // that push is rejected. The hook runs inside Git, which sets `GIT_DIR` for it.
        let raced = remote_scratch.root.join("raced");
        let hook = alice.root.join("project/.git/hooks/pre-push");
        std::fs::write(
            &hook,
            format!(
                "#!/bin/sh\n\
                 [ -e '{raced}' ] && exit 0\n\
                 touch '{raced}'\n\
                 unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY\n\
                 cd '{remote}' || exit 1\n\
                 blob=$(printf 'other\\n' | git hash-object -w --stdin)\n\
                 tree=$(printf '100644 blob %s\\tother.txt\\n' \"$blob\" | git mktree)\n\
                 commit=$(git -c user.name=other -c user.email=other@example.invalid \
                 commit-tree \"$tree\" -m 'other device')\n\
                 git update-ref refs/heads/{BRANCH} \"$commit\"\n",
                raced = raced.display(),
                remote = remote.display(),
            ),
        )
        .expect("writable");
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&hook).expect("exists").permissions();
        PermissionsExt::set_mode(&mut permissions, 0o755);
        std::fs::set_permissions(&hook, permissions).expect("executable");

        let report = alice.store().sync(peer()).expect("syncs");

        assert!(raced.exists(), "the other device pushed first");
        assert_eq!(
            serde_json::to_value(&report.sent).expect("JSON"),
            json!({ "dev-3k9a5h2t": 2 })
        );
        assert_eq!(
            git(&remote, &["log", "--format=%s", BRANCH]),
            "hone: log of dev-3k9a5h2t\nother device\n",
            "Alice's commit sits on top of the other device's"
        );
        assert_eq!(
            git(&remote, &["show", &format!("{BRANCH}:other.txt")]),
            "other\n"
        );
        let pushed = git(
            &remote,
            &[
                "show",
                &format!("{BRANCH}:local/{PROJECT}/log/dev-3k9a5h2t/1.ndjson"),
            ],
        );
        assert_eq!(
            pushed.as_bytes(),
            std::fs::read(case.join("local/log/dev-3k9a5h2t/1.ndjson")).expect("readable"),
        );
    }

    #[test]
    fn a_branch_name_like_an_option_is_rejected() {
        let scratch = Scratch::new("git-option");
        let outcome = scratch.store().sync(Peer::Git {
            remote: "origin",
            branch: "--upload-pack=touch",
        });
        let Err(ProcessError::Invalid { message }) = outcome else {
            panic!("expected an invalid request, got {outcome:?}");
        };
        assert!(
            message.starts_with("`origin` / `--upload-pack=touch` is not"),
            "{message}"
        );
        assert!(
            !scratch.local_store().join("git").exists(),
            "nothing is created"
        );
    }
}
