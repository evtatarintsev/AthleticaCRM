//! Разбор аргументов в собранном бинарнике без обращения к базе.

use std::process::{Command, Output};

/// Запускает бинарник с [args] и заведомо негодным адресом БД.
fn run(args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_athletica"))
        .args(args)
        .env("POSTGRES_URL", "invalid postgresql url")
        .output()
}

#[test]
fn no_arguments_and_help_print_usage() -> std::io::Result<()> {
    for args in [&[][..], &["--help"][..]] {
        let output = run(args)?;
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert!(String::from_utf8_lossy(&output.stdout).contains("serve"));
    }
    Ok(())
}

#[test]
fn legacy_admin_command_is_rejected_before_connection() -> std::io::Result<()> {
    let output = run(&["admin", "org", "find", "Клуб"])?;
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unrecognized subcommand 'admin'"));
    Ok(())
}
