//! Resolving the target project for a command and dispatching it to its
//! handler, for the commands that work on a board.

use crate::business::store::FileStore;
use crate::cli::args::{
    Cli, Command, EpicCommand, MessageCommand, OrchestrateCommand, ProjectCommand, ResultCommand,
    VersionCommand,
};
use crate::cli::{Context, Env, Outcome, Target, commands};
use crate::clock::SystemClock;
use crate::domain::validate_project_name;
use crate::error::CliError;

/// How a command uses the projects, which decides how its target is resolved.
enum Access {
    /// Reads one project; the project must exist.
    ReadProject,
    /// Reads the project bound to the current folder when no name is given.
    ReadBoundProject,
    /// Reads the catalog; without a shared folder the list is empty.
    ReadCatalog,
    /// Changes one project that must already exist.
    ChangeProject,
    /// `init`: change the project, or create it if it is missing.
    ChangeOrCreateProject,
    /// Changes the catalog or runs without a project (`project create`).
    Catalog,
}

fn access(command: &Command) -> Access {
    match command {
        // The list of every project reads the catalog and names no project.
        Command::Ls(args) if args.all_projects => Access::ReadCatalog,
        Command::Ls(_)
        | Command::Show(_)
        | Command::Snapshot(_)
        | Command::Workspace(_)
        | Command::Agent(_) => Access::ReadProject,
        Command::Epic(args) => match args.command {
            EpicCommand::Ls | EpicCommand::Show(_) => Access::ReadProject,
            EpicCommand::Add(_)
            | EpicCommand::Edit(_)
            | EpicCommand::Rm(_)
            | EpicCommand::Send(_)
            | EpicCommand::Plan(_)
            | EpicCommand::Assign(_) => Access::ChangeProject,
        },
        Command::Project(args) => match args.command {
            ProjectCommand::Ls => Access::ReadCatalog,
            ProjectCommand::Create(_) | ProjectCommand::Bind(_) => Access::Catalog,
            ProjectCommand::Rename(_) | ProjectCommand::Rm => Access::ChangeProject,
        },
        Command::Message(args) => match args.command {
            MessageCommand::Ls(_) | MessageCommand::Show(_) | MessageCommand::Wait(_) => {
                Access::ReadProject
            }
            _ => Access::ChangeProject,
        },
        Command::Orchestrate(args) => match args.command {
            OrchestrateCommand::Status
            | OrchestrateCommand::Run(_)
            | OrchestrateCommand::RunEpic(_)
            | OrchestrateCommand::Stop(_)
            | OrchestrateCommand::Rm(_)
            | OrchestrateCommand::Assign(_)
            | OrchestrateCommand::Send(_) => Access::ReadProject,
            OrchestrateCommand::Request(_) | OrchestrateCommand::End => Access::ChangeProject,
        },
        Command::Result(args) => match args.command {
            ResultCommand::Ls(_) => Access::ReadProject,
            ResultCommand::Add(_) | ResultCommand::Return(_) => Access::ChangeProject,
        },
        Command::Version(args) => match args.command {
            VersionCommand::Ls => Access::ReadProject,
            VersionCommand::Release(ref release) if release.version.is_none() && !release.clear => {
                Access::ReadProject
            }
            VersionCommand::Add(_) | VersionCommand::Release(_) => Access::ChangeProject,
        },
        Command::Release(_) => Access::ChangeProject,
        Command::Spec(_) => Access::ReadProject,
        Command::Init(_) => Access::ChangeOrCreateProject,
        Command::Add(_)
        | Command::Attachment(_)
        | Command::Edit(_)
        | Command::Acceptance(_)
        | Command::Mv(_)
        | Command::State(_)
        | Command::History(_)
        | Command::Decision(_)
        | Command::Rm(_) => Access::ChangeProject,
        Command::Progress(_) | Command::Open(_) | Command::Mode(_) => Access::ReadBoundProject,
        Command::Serve(_)
        | Command::Stop(_)
        | Command::Setup(_)
        | Command::Update(_)
        | Command::Hook(_)
        | Command::Lamp(_)
        | Command::Provider(_)
        | Command::Skills(_) => Access::Catalog,
    }
}

pub(super) fn prepare_and_run(
    cli: &Cli,
    env: &mut Env,
) -> Result<(Option<Context>, Outcome), CliError> {
    let mut ctx = prepare(cli, env)?;
    let outcome = dispatch(&mut ctx, &cli.command)?;
    Ok((Some(ctx), outcome))
}

/// Resolve the command's project and build its context.
pub(crate) fn prepare(cli: &Cli, env: &mut Env) -> Result<Context, CliError> {
    // The name is normalized once. `--project` is absent only for commands
    // that work on the catalog; nothing is chosen for a command that lacks it.
    let name = match cli.project() {
        Some(raw) => Some(validate_project_name(raw)?),
        None => None,
    };
    let access = access(&cli.command);
    let files = FileStore::open(&env.shared_dir);
    let target = match name {
        Some(name) => match files.project_by_name(&name) {
            Ok(meta) => Target::Existing(meta),
            // `init` creates a project that does not exist yet.
            Err(CliError::ProjectNotFound { .. })
                if matches!(access, Access::ChangeOrCreateProject) =>
            {
                Target::Missing { name }
            }
            Err(error) => return Err(error),
        },
        None if matches!(access, Access::ReadBoundProject) => {
            let cwd = std::env::current_dir()
                .map_err(|_| CliError::FolderUnbound { folder: ".".into() })?;
            Target::Existing(crate::system::worktree::folders::project_for_folder(
                &files, &cwd,
            )?)
        }
        None => Target::Catalog,
    };
    Ok(Context {
        files,
        target,
        // The clock moves into the context; a second run with the same Env
        // would use the system clock.
        clock: std::mem::replace(&mut env.clock, Box::new(SystemClock)),
        json: cli.json,
        interactive: false,
    })
}

fn dispatch(ctx: &mut Context, command: &Command) -> Result<Outcome, CliError> {
    // A command line is a session, so its task writes are checked against its connection. The
    // server (`serve`) is where a person acts and is never checked.
    let _session = (!matches!(command, Command::Serve(_))).then(|| {
        crate::business::store::enter_session_writes(
            crate::agent::connection_store::load_write_secret,
        )
    });
    match command {
        Command::Project(args) => commands::project::run(ctx, args),
        Command::Init(args) => commands::init::run(ctx, args),
        Command::Add(args) => commands::add::run(ctx, args),
        Command::Attachment(args) => commands::attachment::run(ctx, args),
        Command::Result(args) => commands::result::run(ctx, args),
        Command::Epic(args) => commands::epic::run(ctx, args),
        Command::Edit(args) => commands::edit::run(ctx, args),
        Command::Acceptance(args) => commands::acceptance::run(ctx, args),
        Command::Mv(args) => commands::mv::run(ctx, args),
        Command::State(args) => commands::state::run(ctx, args),
        Command::Agent(args) => commands::agent::agent(ctx, args),
        Command::History(args) => commands::history::run(ctx, args),
        Command::Decision(args) => commands::decision::run(ctx, args),
        Command::Mode(args) => commands::mode::run(ctx, args),
        Command::Rm(args) => commands::rm::run(ctx, args),
        Command::Ls(args) => commands::ls::run(ctx, args),
        Command::Show(args) => commands::show::run(ctx, args),
        Command::Snapshot(_) => commands::snapshot::run(ctx),
        Command::Workspace(_) => commands::workspace::run(ctx),
        Command::Progress(args) => commands::progress::run(ctx, args),
        Command::Version(args) => commands::version::run(ctx, args),
        Command::Release(args) => commands::release::run(ctx, args),
        Command::Spec(args) => commands::spec::run(ctx, args),
        Command::Open(args) => commands::open::run(ctx, args),
        Command::Hook(_)
        | Command::Lamp(_)
        | Command::Skills(_)
        | Command::Message(_)
        | Command::Orchestrate(_)
        | Command::Serve(_)
        | Command::Stop(_)
        | Command::Provider(_)
        | Command::Setup(_)
        | Command::Update(_) => {
            unreachable!("serve, setup, and the agent commands are handled before store setup")
        }
    }
}
