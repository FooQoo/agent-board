// The fake agent CLIs on Windows. The board starts `claude`, `codex`, and the provider as programs
// (`CreateProcess` finds only `.exe` files), and a `.cmd` wrapper cannot take the JSON a launch
// passes as an argument. This program is copied once per command; the file `<name>.shim` beside the
// copy holds the node program, the script, and the environment, one per line (`KEY=value`).
use std::process::{Command, exit};

fn main() {
    let me = std::env::current_exe().expect("the path of the shim");
    let config = std::fs::read_to_string(me.with_extension("shim")).expect("the shim file");
    let mut lines = config.lines();
    let node = lines.next().expect("the node program");
    let entry = lines.next().expect("the script");
    let mut command = Command::new(node);
    command.arg(entry).args(std::env::args_os().skip(1));
    for line in lines {
        if let Some((key, value)) = line.split_once('=') {
            command.env(key, value);
        }
    }
    match command.status() {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("fake shim: {error}");
            exit(127);
        }
    }
}
