use std::ffi::OsString;

use remote_agent_project::cli::args::{Command, Parsed, parse};

fn parse_args(args: &[&str]) -> Result<Parsed, remote_agent_project::error::CliError> {
    let mut full = vec![OsString::from("rap")];
    full.extend(args.iter().map(OsString::from));
    parse(&full)
}

#[test]
fn the_removed_remote_listener_arguments_are_rejected_as_unknown_arguments() {
    let Parsed::Run(defaults) = parse_args(&["serve"]).unwrap() else {
        panic!()
    };
    defaults.validate().unwrap();
    assert!(matches!(defaults.command, Command::Serve(_)));

    for argv in [
        vec!["serve", "--remote-port", "8001"],
        vec!["serve", "--remote-origin", "https://board.example"],
        vec![
            "serve",
            "--remote-port",
            "8001",
            "--remote-origin",
            "https://board.example",
        ],
        vec!["serve", "--monitor", "ngrok", "--remote-port", "8001"],
    ] {
        match parse_args(&argv) {
            Err(error) => {
                assert_eq!(error.exit_code(), 2, "{argv:?}");
                assert!(error.message().contains("--remote"), "{argv:?}");
            }
            Ok(_) => panic!("accepted a removed argument: {argv:?}"),
        }
    }
}

#[test]
fn the_google_sign_in_arguments_are_rejected_as_unknown_arguments() {
    for (argv, name) in [
        (
            vec![
                "serve",
                "--monitor",
                "ngrok",
                "--ngrok-allow-email",
                "me@example.com",
            ],
            "--ngrok-allow-email",
        ),
        (
            vec![
                "serve",
                "--monitor",
                "ngrok",
                "--ngrok-oauth-app",
                "managed",
            ],
            "--ngrok-oauth-app",
        ),
    ] {
        match parse_args(&argv) {
            Err(error) => {
                assert_eq!(error.exit_code(), 2, "{argv:?}");
                assert!(error.message().contains(name), "{argv:?}");
            }
            Ok(_) => panic!("accepted a removed argument: {argv:?}"),
        }
    }
    // The monitor needs nothing else on the command line.
    assert!(matches!(
        parse_args(&["serve", "--monitor", "ngrok"]),
        Ok(Parsed::Run(_))
    ));
}
