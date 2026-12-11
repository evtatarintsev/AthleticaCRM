//! Разбор аргументов `athletica` до чтения конфигурации сервера.

use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{Parser, Subcommand};

/// Запуск веб-сервера AthleticaCRM.
#[derive(Debug, Parser)]
#[command(name = "athletica", disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// Режим работы приложения.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Запустить веб-сервер.
    Serve,
}

/// Команда из аргументов процесса. Справка, в том числе при вызове группы без подкоманды, печатается в stdout
/// с кодом 0; ошибка разбора — в stderr с кодом 1, как у clikt (clap по умолчанию выходит с 2 и справку без
/// подкоманды пишет в stderr).
pub fn parse() -> Result<Command, ExitCode> {
    Cli::try_parse().map(|cli| cli.command).map_err(|err| {
        if err.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
            print!("{}", err.render());
            return ExitCode::SUCCESS;
        }
        let _ = err.print();
        if err.use_stderr() {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    })
}
