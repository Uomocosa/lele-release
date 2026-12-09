use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};

use lele_release::Bump;
use lele_release::Error;
use lele_release::Logging;
use lele_release::PinsMode;
use lele_release::Selection;
use lele_release::fleet::Fleet;

#[derive(Parser, Debug)]
#[command(
    name = "lele-release",
    version,
    about = "Release the lele fleet from one command"
)]
struct Args {
    #[arg(
        long,
        global = true,
        default_value = ".",
        help = "Fleet directory (the folder holding the sibling repos)"
    )]
    root: PathBuf,

    #[command(subcommand)]
    command: Cli,
}

#[derive(Subcommand, Debug)]
enum Cli {
    Status,
    Release {
        #[arg(value_parser = Cli::parse_bump)]
        level: Bump,
        #[arg(long, value_delimiter = ',', conflicts_with = "exclude")]
        only: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        exclude: Vec<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long, help = "Do not reinstall lele-release after releasing it")]
        no_install: bool,
    },
    Setup,
    #[command(hide = true)]
    Pins {
        #[arg(value_parser = Cli::parse_mode)]
        mode: PinsMode,
        path: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let args = Args::parse();
    let subcommand = args.command.label();
    let _ = Logging::init();
    let span = tracing::info_span!(
        "lele-release",
        pid = std::process::id(),
        subcommand = subcommand
    );
    let outcome = span.in_scope(|| {
        let started = Instant::now();
        tracing::info!(args = ?args, "start");
        let outcome = args.run();
        match &outcome {
            Ok(()) => tracing::info!(
                elapsed_secs = started.elapsed().as_secs_f64(),
                exit_code = 0,
                "finish"
            ),
            Err(error) => tracing::warn!(
                error = %error,
                elapsed_secs = started.elapsed().as_secs_f64(),
                exit_code = 1,
                "finish"
            ),
        }
        outcome
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lele-release: {}", error.with_causes());
            ExitCode::FAILURE
        }
    }
}

#[rustfmt::skip]
impl Args {
    pub(crate) fn run(self) -> Result<(), Error> {
        let root = Self::fleet_root(&self.root);
        match self.command {
            Cli::Status => {
                let fleet = Fleet::try_from(root.as_path())?;
                let result = fleet.status();
                fleet.warn_if_behind();
                result
            }
            Cli::Release { level, only, exclude, dry_run, no_install } => {
                Fleet::try_from(root.as_path())?.release(level, &Cli::selection(only, exclude), dry_run, no_install)
            }
            Cli::Setup => Fleet::try_from(root.as_path())?.setup(),
            Cli::Pins { mode, path } => Fleet::filter_stdin_or_pass_through(mode, path.as_deref(), &root),
        }
    }
    pub(crate) fn fleet_root(repo_or_fleet_dir: &Path) -> PathBuf {
        let absolute = repo_or_fleet_dir.canonicalize().unwrap_or_else(|_| repo_or_fleet_dir.to_path_buf());
        if absolute.join(".git").exists() {
            return absolute.parent().unwrap_or(absolute.as_path()).to_path_buf();
        }
        absolute
    }
}

#[rustfmt::skip]
impl Cli {
    pub(crate) const fn label(&self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Release { .. } => "release",
            Self::Setup => "setup",
            Self::Pins { .. } => "pins",
        }
    }
    pub(crate) fn selection(only: Vec<String>, exclude: Vec<String>) -> Selection {
        if !only.is_empty() {
            return Selection::Only(only);
        }
        if !exclude.is_empty() {
            return Selection::Exclude(exclude);
        }
        Selection::All
    }
    pub(crate) fn parse_bump(value: &str) -> Result<Bump, String> {
        match value {
            "patch" => Ok(Bump::Patch),
            "minor" => Ok(Bump::Minor),
            "major" => Ok(Bump::Major),
            other => Err(format!("expected patch|minor|major, got `{other}`")),
        }
    }
    pub(crate) fn parse_mode(value: &str) -> Result<PinsMode, String> {
        match value {
            "clean" => Ok(PinsMode::Clean),
            "smudge" => Ok(PinsMode::Smudge),
            other => Err(format!("expected clean|smudge, got `{other}`")),
        }
    }
}
