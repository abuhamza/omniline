use std::io;

use omniline::env::SystemEnv;

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let stderr = io::stderr();
    let code = omniline::run(
        std::env::args_os(),
        stdin.lock(),
        &mut stdout.lock(),
        &mut stderr.lock(),
        &SystemEnv,
    );
    std::process::exit(code);
}
