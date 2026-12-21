//! [`Local`]: the contract of the port, and what one file adds to it.

mod contract;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use contract::{Fixture, batch};
use hone_protocol::{Event, Id, Part, Scope};
use hone_store::{Effect, EventStore, Local, Outcome, Selection, StoreError};
use serde_json::{Value, json};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("hone-store-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temporary directory");
        Self(root)
    }

    fn history(&self) -> PathBuf {
        self.0.join("tenant.hone")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

struct OneFile {
    store: Local,
    projects: [Id; 2],
    _scratch: Scratch,
}

impl Fixture for OneFile {
    fn store(&self) -> &dyn EventStore {
        &self.store
    }

    fn projects(&self) -> [Id; 2] {
        self.projects
    }

    fn note(&self, scope: Scope, payload: Value) -> Event {
        note(scope, payload)
    }
}

/// A well-formed event whose signature is not real: a store does not verify it.
fn note(scope: Scope, payload: Value) -> Event {
    static WRITER: OnceLock<[Id; 2]> = OnceLock::new();
    let [account, device] = WRITER.get_or_init(|| [Id::generate(), Id::generate()]);
    Event::from_value(json!({
        "id": Id::generate().to_string(),
        "scope": scope.to_string(),
        "type": "x-note",
        "account": account.to_string(),
        "device": device.to_string(),
        "payload": payload,
        "signatures": {
            "device": { "algorithm": "ed25519", "value": format!("{}==", "A".repeat(86)) }
        }
    }))
    .expect("a valid envelope")
}

#[test]
fn local_keeps_the_contract() {
    contract::run("local", |case| {
        let scratch = Scratch::new(&format!("contract-{case}"));
        OneFile {
            store: Local::open(&scratch.history()).expect("a new history"),
            projects: [Id::generate(), Id::generate()],
            _scratch: scratch,
        }
    });
}

#[test]
fn a_history_outlives_its_process() {
    let scratch = Scratch::new("reopened");
    let event = note(Scope::Tenant, json!({"text": "kept"}));
    let store = Local::open(&scratch.history()).expect("a new history");
    store.submit(&batch(&[&event])).expect("submit");
    drop(store);
    let store = Local::open(&scratch.history()).expect("the same history");
    let page = store.read(&Selection::All, 0, 10).expect("readable");
    assert_eq!(page.records[0].event.as_ref(), Some(&event));
}

#[cfg(unix)]
#[test]
fn only_the_owner_reads_the_files() {
    use std::os::unix::fs::PermissionsExt as _;

    let scratch = Scratch::new("private");
    let store = Local::open(&scratch.history()).expect("a new history");
    store
        .submit(&batch(&[&note(Scope::Tenant, json!({}))]))
        .expect("submit");
    let mut files = 0;
    for entry in std::fs::read_dir(&scratch.0).expect("directory") {
        let entry = entry.expect("entry");
        let mode = entry.metadata().expect("metadata").permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{}", entry.path().display());
        files += 1;
    }
    assert!(files > 1, "the write-ahead log is checked too");
}

#[test]
fn other_files_are_refused_and_left_alone() {
    let scratch = Scratch::new("foreign");
    let text = scratch.0.join("notes.txt");
    let notes = "no database, only some notes".repeat(100);
    std::fs::write(&text, &notes).expect("written");
    assert!(matches!(Local::open(&text), Err(StoreError::Unreadable(_))));
    assert_eq!(std::fs::read_to_string(&text).expect("readable"), notes);

    let database = scratch.0.join("other.db");
    let other = rusqlite::Connection::open(&database).expect("a database");
    other
        .execute_batch("CREATE TABLE mine (value TEXT)")
        .expect("a table");
    assert!(matches!(
        Local::open(&database),
        Err(StoreError::Unreadable(_))
    ));
}

#[test]
fn erased_content_stands_in_no_file() {
    let scratch = Scratch::new("erased");
    let store = Local::open(&scratch.history()).expect("a new history");
    let secret = "correct-horse-battery-staple";
    let scope = Scope::Part {
        project: Id::generate(),
        part: Part::Page(Id::generate()),
    };
    // Large enough to need pages of its own beside the record.
    let long = secret.repeat(1000);
    for text in [secret, &long] {
        store
            .submit(&batch(&[&note(scope, json!({ "text": text }))]))
            .expect("submit");
    }
    let holds_secret = || {
        std::fs::read_dir(&scratch.0)
            .expect("directory")
            .map(|entry| std::fs::read(entry.expect("entry").path()).expect("readable"))
            .any(|bytes| {
                bytes
                    .windows(secret.len())
                    .any(|part| part == secret.as_bytes())
            })
    };
    assert!(holds_secret());
    store
        .apply(&Effect::Erase {
            scope,
            at: 2,
            remains: Value::Null,
        })
        .expect("erased");
    assert!(!holds_secret());
}

/// Closing any other handle of the file would drop the locks SQLite holds for this process.
#[cfg(target_os = "linux")]
#[test]
fn opening_again_keeps_the_locks() {
    use std::os::unix::fs::MetadataExt as _;

    let scratch = Scratch::new("locks");
    let store = Local::open(&scratch.history()).expect("a new history");
    store
        .submit(&batch(&[&note(Scope::Tenant, json!({}))]))
        .expect("submit");
    let inode = format!(
        ":{} ",
        std::fs::metadata(scratch.history())
            .expect("metadata")
            .ino()
    );
    let locks = || {
        let all = std::fs::read_to_string("/proc/locks").expect("readable");
        all.lines().filter(|line| line.contains(&inode)).count()
    };
    let before = locks();
    assert!(before > 0, "the open history is locked");
    let again = Local::open(&scratch.history()).expect("the same history");
    // A lost lock stays lost, but the list can lack one while other processes change it.
    let kept = (0..100).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        locks() >= before
    });
    assert!(kept);
    drop((store, again));
}

const WRITER: &str = "HONE_STORE_TEST_HISTORY";
const EVENTS: usize = 50;

/// Does nothing on its own; [`processes_share_one_order`] starts it as a process of its own.
#[test]
fn writer_process() {
    let Some(path) = std::env::var_os(WRITER) else {
        return;
    };
    let store = Local::open(&PathBuf::from(path)).expect("the shared history");
    for number in 0..EVENTS {
        let outcome = store
            .submit(&batch(&[&note(Scope::Tenant, json!({ "number": number }))]))
            .expect("submit");
        assert!(matches!(outcome, Outcome::Positioned(_)));
    }
}

#[test]
fn processes_share_one_order() {
    let scratch = Scratch::new("shared");
    let writers: Vec<_> = (0..4)
        .map(|_| {
            Command::new(std::env::current_exe().expect("this test"))
                .args(["--exact", "writer_process"])
                .env(WRITER, scratch.history())
                .stdout(Stdio::null())
                .spawn()
                .expect("a second process")
        })
        .collect();
    for mut writer in writers {
        assert!(writer.wait().expect("finished").success());
    }
    let store = Local::open(&scratch.history()).expect("the shared history");
    let page = store
        .read(&Selection::All, 0, usize::MAX)
        .expect("readable");
    let positions: Vec<_> = page.records.iter().map(|record| record.position).collect();
    let all = u64::try_from(4 * EVENTS).expect("small");
    assert_eq!(positions, (1..=all).collect::<Vec<_>>());
    assert!(page.records.is_sorted_by_key(|record| record.time));
}
