//! A preview of hone on its new event store, until the new command line exists: create a tenant,
//! add accounts and members, show the history, serve, and join.

mod home;
mod keys;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};
use hone_node::Node;
use hone_protocol::{Id, Scope};
use hone_store::{EventStore, Position, Selection};
use serde_json::{Value, json};

use crate::home::{Home, Signed};

/// A preview of hone. Nothing it writes is kept compatible.
#[derive(Parser)]
struct Arguments {
    /// The directory of this device for one tenant. It holds the keys of the device
    #[arg(long, env = "HONE_NEXT_HOME", global = true)]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Creates a tenant on this machine, or right on a server
    Create {
        /// The name of the tenant
        tenant: String,
        /// Your name
        #[arg(long)]
        name: String,
        /// Your SSH public key. The private one lies beside it or in the SSH agent
        #[arg(long)]
        ssh_key: PathBuf,
        /// The address of the server
        #[arg(long)]
        server: Option<String>,
    },
    /// Moves the tenant of this machine with its whole history to a server
    Move {
        /// The address of the server
        server: String,
    },
    /// Adds an account for a person
    AddAccount {
        /// The name of the person
        name: String,
        /// The person's SSH public key
        #[arg(long)]
        ssh_key: PathBuf,
    },
    /// Makes an account a member of the top layer
    AddMember {
        /// The ID of the account
        account: Id,
    },
    /// Certifies a device that asked for it
    Certify {
        /// The ID of the device
        device: Id,
    },
    /// Asks a server to let this device in for an account
    Join {
        /// The address of the server
        server: String,
        /// The ID of the tenant
        tenant: Id,
        /// The ID of your account
        account: Id,
        /// Your SSH public key
        #[arg(long)]
        ssh_key: PathBuf,
    },
    /// Shows the accounts with their devices, and the layers
    Show,
    /// Shows every event with its verdict
    History {
        /// Goes on showing what comes
        #[arg(long)]
        follow: bool,
    },
    /// Runs a server
    Serve {
        /// Its configuration, a YAML file
        configuration: PathBuf,
    },
}

fn main() -> ExitCode {
    match run(Arguments::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: Arguments) -> Result<(), String> {
    if let Command::Serve { configuration } = arguments.command {
        let configuration = hone_server::Config::load(&configuration)?;
        return hone_server::serve(configuration).map_err(|error| error.to_string());
    }
    let directory = arguments
        .home
        .ok_or("--home or HONE_NEXT_HOME names the directory of this device")?;
    let open = || Home::open(&directory);
    match arguments.command {
        Command::Create {
            tenant,
            name,
            ssh_key,
            server,
        } => {
            let mut home = Home::create(&directory, &ssh_key, &tenant, &name)?;
            println!("tenant {}", home.tenant()?);
            server.map_or(Ok(()), |server| moved(&mut home, &server))
        }
        Command::Move { server } => moved(&mut open()?, &server),
        Command::AddAccount { name, ssh_key } => {
            let home = open()?;
            let key = keys::ssh_public(&ssh_key)?;
            let payload = json!({ "kind": "person", "name": name, "keys": [key] });
            let event = home.event(
                Scope::Tenant,
                "account.created",
                &payload,
                Signed::ByAccount,
            )?;
            println!("account {}", event.id());
            home.write(event)
        }
        Command::AddMember { account } => {
            let home = open()?;
            let scope = Scope::Layer(home.tenant()?);
            let payload = json!({ "account": account.to_string() });
            home.write(home.event(scope, "member.added", &payload, Signed::ByAccount)?)
        }
        Command::Certify { device } => certify(&open()?, device),
        Command::Join {
            server,
            tenant,
            account,
            ssh_key,
        } => {
            let home = Home::join(&directory, &ssh_key, &server, tenant, account)?;
            println!("device {}", home.device()?);
            home.write(home.request()?)
        }
        Command::Show => show(&open()?),
        Command::History { follow } => history(&open()?, follow),
        Command::Serve { .. } => unreachable!("handled above"),
    }
}

fn moved(home: &mut Home, server: &str) -> Result<(), String> {
    home.hand_over(server)?;
    println!("moved to {server}");
    Ok(())
}

fn accounts(node: &Node) -> impl Iterator<Item = Value> {
    node.accounts().filter_map(|account| node.account(account))
}

fn certify(home: &Home, device: Id) -> Result<(), String> {
    let node = home.history()?.judged()?;
    let device = device.to_string();
    let payload = accounts(&node)
        .find_map(|account| {
            let key = account["devices"].get(&device)?["key"].clone();
            Some(json!({ "account": account["account"], "device": device, "key": key }))
        })
        .ok_or("no such device asked to be certified")?;
    drop(node);
    home.write(home.event(
        Scope::Tenant,
        "device.certified",
        &payload,
        Signed::ByAccountAndAuthority,
    )?)
}

fn show(home: &Home) -> Result<(), String> {
    let node = home.history()?.judged()?;
    let text = |value: &Value| printable(value.as_str().unwrap_or_default());
    for account in accounts(&node) {
        println!(
            "account {} {}",
            text(&account["account"]),
            text(&account["name"])
        );
        for (id, device) in account["devices"].as_object().into_iter().flatten() {
            let state = if device["certified"] == true {
                "certified"
            } else {
                "waits to be certified"
            };
            println!("  device {id} {state}");
        }
    }
    for layer in node.layers().filter_map(|layer| node.layer(layer)) {
        println!(
            "{} {} {}",
            text(&layer["kind"]),
            text(&layer["layer"]),
            text(&layer["name"])
        );
        for member in layer["members"].as_array().into_iter().flatten() {
            println!("  member {}", text(member));
        }
    }
    Ok(())
}

fn history(home: &Home, follow: bool) -> Result<(), String> {
    let text = |error: hone_store::StoreError| error.to_string();
    let history = home.history()?;
    let store = history.store();
    let mut node = history.judged()?;
    let mut shown = print(store.as_ref(), &node, 0).map_err(text)?;
    if !follow {
        return Ok(());
    }
    loop {
        let seen = node.seen();
        let now = store.wait(seen, Duration::from_secs(60)).map_err(text)?;
        node.advance().map_err(text)?;
        if !now.continues(seen) {
            println!("what this account may read has changed; from the beginning:");
            shown = 0;
        }
        shown = print(store.as_ref(), &node, shown).map_err(text)?;
    }
}

/// Prints the judged events after a position and returns the last position.
fn print(
    store: &dyn EventStore,
    node: &Node,
    after: Position,
) -> Result<Position, hone_store::StoreError> {
    let mut last = after;
    for record in store.read(&Selection::All, after, usize::MAX)?.records {
        let Some(verdict) = node.verdict(record.position) else {
            break;
        };
        let event = record.event.as_ref();
        println!(
            "{} {} {} {} {verdict}",
            record.position,
            record.time,
            event.map_or("(erased)", |event| event.event_type()),
            record.scope,
        );
        last = record.position;
    }
    Ok(last)
}

/// A text of somebody else without characters that control a terminal.
fn printable(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() {
                char::REPLACEMENT_CHARACTER
            } else {
                character
            }
        })
        .collect()
}
