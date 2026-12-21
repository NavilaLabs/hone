//! Two people share a tenant with the program alone. Signing needs `ssh-keygen`.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(30);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("hone-next-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temporary directory");
        Self(root)
    }

    fn ssh_key(&self, name: &str) -> String {
        let path = self.0.join(name);
        let made = Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"])
            .arg(&path)
            .status();
        assert!(made.expect("ssh-keygen").success());
        path.with_extension("pub").display().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

struct Serving(Child);

impl Drop for Serving {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

fn program() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hone-next"));
    command.env_remove("HONE_NEXT_HOME").stdin(Stdio::null());
    command
}

fn run(home: &Path, arguments: &[&str]) -> Output {
    let output = program().arg("--home").arg(home).args(arguments).output();
    output.expect("runs")
}

/// The output of a command that succeeds.
fn done(home: &Path, arguments: &[&str]) -> String {
    let output = run(home, arguments);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{arguments:?}: {error}");
    String::from_utf8(output.stdout).expect("text")
}

fn word_after(text: &str, word: &str) -> String {
    let mut words = text.split_whitespace();
    words.find(|found| *found == word).expect(word);
    words.next().expect("a word").to_owned()
}

fn serve(scratch: &Scratch, creator: &str) -> (Serving, String) {
    let free = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = free.local_addr().expect("an address");
    drop(free);
    let url = format!("http://{address}");
    let key = std::fs::read_to_string(creator).expect("a key");
    let key: Vec<&str> = key.split_whitespace().take(2).collect();
    let configuration = scratch.0.join("server.yaml");
    let text = format!(
        "listen: {address}\nurl: {url}\ndata: tenants\ncreators:\n  - {}\n",
        key.join(" ")
    );
    std::fs::write(&configuration, text).expect("written");
    let child = program().arg("serve").arg(&configuration).spawn();
    let serving = Serving(child.expect("runs"));
    let deadline = Instant::now() + PATIENCE;
    while std::net::TcpStream::connect(address).is_err() {
        assert!(Instant::now() < deadline, "the server does not listen");
        std::thread::sleep(Duration::from_millis(20));
    }
    (serving, url)
}

#[test]
fn two_people_share_a_tenant() {
    let scratch = Scratch::new();
    let [anna_key, bob_key] = ["anna.key", "bob.key"].map(|name| {
        let made = scratch.ssh_key(name.trim_end_matches(".key"));
        assert!(Path::new(&made).exists());
        made
    });
    let [anna, bob, second] =
        ["home-anna", "home-bob", "home-second"].map(|home| scratch.0.join(home));

    let created = done(
        &anna,
        &["create", "Acme", "--name", "Anna", "--ssh-key", &anna_key],
    );
    assert!(created.contains("position 1, accepted"), "{created}");
    let tenant = word_after(&created, "tenant");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let context = std::fs::metadata(anna.join("context.json")).expect("a context");
        assert_eq!(context.permissions().mode() & 0o777, 0o600);
    }
    let again = ["create", "Other", "--name", "Anna", "--ssh-key", &anna_key];
    assert!(!run(&anna, &again).status.success(), "one tenant per home");

    let (_serving, url) = serve(&scratch, &anna_key);
    let added = done(&anna, &["add-account", "Bob", "--ssh-key", &bob_key]);
    assert!(added.contains("position 2, accepted"), "alone: {added}");
    let account = word_after(&added, "account");
    let copied = scratch.0.join("context");
    std::fs::copy(anna.join("context.json"), &copied).expect("copied");
    done(&anna, &["move", &url]);
    assert!(!run(&anna, &["move", &url]).status.success(), "once");
    // The program may end before it notes the server.
    std::fs::rename(&copied, anna.join("context.json")).expect("restored");
    done(&anna, &["move", &url]);

    let joined = done(
        &bob,
        &["join", &url, &tenant, &account, "--ssh-key", &bob_key],
    );
    assert!(joined.contains("position 3"), "{joined}");
    let device = word_after(&joined, "device");
    let waiting = format!("device {device} waits to be certified");
    assert!(done(&anna, &["show"]).contains(&waiting));
    let too_early = run(&bob, &["add-member", &account]);
    assert!(!too_early.status.success());

    done(&anna, &["certify", &device]);
    done(&anna, &["add-member", &account]);
    let twice = run(&anna, &["add-member", &account]);
    let error = String::from_utf8_lossy(&twice.stderr).into_owned();
    assert!(error.contains("member-exists"), "{error}");
    let shown = done(&bob, &["show"]);
    assert!(
        shown.contains(&format!("device {device} certified")),
        "{shown}"
    );
    assert!(shown.contains(&format!("member {account}")), "{shown}");
    let history = done(&bob, &["history"]);
    assert_eq!(history, done(&anna, &["history"]));
    assert_eq!(history.lines().count(), 5, "{history}");
    assert!(history.lines().all(|line| line.ends_with("accepted")));

    let direct = done(
        &second,
        &[
            "create",
            "Second",
            "--name",
            "Anna",
            "--ssh-key",
            &anna_key,
            "--server",
            &url,
        ],
    );
    assert!(direct.contains("moved to"), "{direct}");
    assert_eq!(done(&second, &["history"]).lines().count(), 1);
}
