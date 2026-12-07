use super::*;

#[test]
fn port_in_use_names_what_holds_the_port() {
    let board = CliError::PortInUse {
        port: 7420,
        holder: crate::error::PortHolder::AgentBoard { pid: 41235 },
    };
    assert_eq!(
        board.reason(),
        "Port 7420 is used by another Agent Board server (pid 41235) with a different data folder. Choose another port with --port."
    );
    let other = CliError::PortInUse {
        port: 7420,
        holder: crate::error::PortHolder::OtherProgram,
    };
    assert_eq!(
        other.reason(),
        "Port 7420 is used by another program. Choose another port with --port."
    );
}

#[test]
fn already_serving_says_when_the_server_was_started_automatically() {
    let auto = CliError::AlreadyServing {
        port: 52114,
        auto: true,
    };
    assert!(
        auto.reason().contains("started automatically"),
        "{}",
        auto.reason()
    );
    assert!(
        auto.reason().contains("agboard serve -d"),
        "{}",
        auto.reason()
    );
}
