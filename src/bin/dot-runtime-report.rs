use dot_runtime_desktop::status;
use std::{io, path::PathBuf, process::ExitCode};

fn run() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let cmd = args.next().unwrap_or_default();
    if matches!(cmd.to_str(), Some("-h" | "--help")) {
        println!("dot-runtime-report <init|publish|status-path> [--status-file ABSOLUTE_PATH]\npublish reads the complete V1 snapshot from stdin. No networking.");
        return Ok(());
    }
    let path = match (args.next(), args.next(), args.next()) {
        (None, None, None) => status::default_status()?,
        (Some(flag), Some(path), None)
            if flag == "--status-file" && PathBuf::from(&path).is_absolute() =>
        {
            path.into()
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Use --status-file ABSOLUTE_PATH",
            ))
        }
    };
    match cmd.to_str() {
        Some("status-path") => println!("{}", path.display()),
        Some("init" | "publish") => {
            if path == status::default_status()? {
                status::create_private_dir(path.parent().expect("default path has a parent"))?;
            }
            if cmd == "init" {
                status::initialize(&path)?;
                println!("Status ready");
            } else {
                status::publish(&path, io::stdin().lock())?;
                println!("Status published");
            }
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Use init, publish or status-path",
            ))
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Status rejected: {e}");
            ExitCode::FAILURE
        }
    }
}
