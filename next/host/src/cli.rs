//! The program `keyrx`. A backend calls [`main`] with its system.

mod apps;
mod long;
mod record;

use std::path::PathBuf;
use std::process::{Command as Program, ExitCode};
use std::sync::Arc;
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum};

use crate::client::Client;
use crate::files::lock;
use crate::in_front::{May, Where};
use crate::load::{read_for_another, Loader, ProfileFiles, READER};
use crate::notice::Showing;
use crate::options::{Folders, RunOptions};
use crate::os::{Keyboard, Os, OsError};
use crate::platform::Platform;
use crate::print;
use crate::profiles::Profiles;
use crate::protocol::{
    Answer, Ask, Body, Device, DeviceState, Fault, FaultKind, Profile as Listed, Reply,
};
use crate::say::say;
use crate::session::Watching;
use crate::supervise::{Start, Supervisor};
use crate::{answers, worker};

/// What a backend has to bring for the whole program.
pub struct System<O> {
    /// Opens the output. Only the service does that.
    pub open: fn() -> Result<O, OsError>,
    /// The keyboards, without opening anything.
    pub list: fn() -> Result<Vec<Keyboard>, OsError>,
    /// Called first in every process that has a [`Role`]: whatever keeps it
    /// alive, together with the other and private.
    pub prepare: fn(Role),
    /// Watches whether the user is there.
    pub session: Watching,
    /// Shows on the screen that somebody records or asks to:
    /// [`crate::notice::nowhere`] if there is no way.
    pub notices: Showing,
    pub in_front: Where,
    /// Everything that is not about keys.
    pub platform: &'static dyn Platform,
}

/// The processes of the service.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Watchdog,
    /// It handles the keys.
    Worker,
    /// It reads one profile, which can be a program, and ends.
    Reader,
}

/// Gives keys new meanings. Nothing is changed until `keyrx run` is told which
/// keyboard to use. Emergency: both Ctrl keys and Esc together, or Esc alone
/// for five seconds, give the plain keyboard back.
#[derive(Parser)]
#[command(name = "keyrx", version)]
struct Cli {
    #[command(flatten)]
    folders: Folders,
    /// Print JSON for other programs.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the service (and the watchdog that watches it).
    Run(RunOptions),
    #[command(hide = true)]
    Worker { start: String, settings: String },
    /// See [`crate::load::READER`].
    #[command(hide = true, name = READER)]
    ReadProfile { limit_ms: u64, file: PathBuf },
    /// Say how the service is doing.
    Status {
        /// Say it again after every change.
        #[arg(long)]
        follow: bool,
    },
    /// Print the rules that are running as a settings file.
    Rules,
    /// List the keyboards.
    Devices {
        /// Only their names, one a line, without asking the service.
        #[arg(long)]
        names: bool,
    },
    /// List, try and keep profiles.
    #[command(subcommand)]
    Profiles(ProfileCommand),
    /// Give all keyboards back until `resume`.
    Pause,
    /// Use the keyboards again, after a pause, the emergency keys or crashes.
    Resume,
    /// Keep the latest typing in memory for ten minutes and answer questions
    /// about it. It begins when Enter and Space are held together on the
    /// keyboard for a second, and ends with this command.
    Record {
        /// `off` ends the recording of any program.
        #[arg(default_value = "on")]
        switch: Switch,
        /// Speak Japanese, also in the notice on the screen.
        #[arg(long)]
        ja: bool,
    },
    /// Say whether the service starts at sign-in, or change that. For this user
    /// only; no administrator is needed.
    Autostart { switch: Option<Switch> },
    /// Tell the service which program is in front, for rules that ask for one.
    /// It runs as long as the desktop session, which starts it.
    Apps {
        /// Only print the names here, to see what to write into a rule.
        #[arg(long)]
        show: bool,
        /// Do not ask KDE on Wayland. Its protocol is meant for its own programs
        /// and can change with an update of KDE. Rules for single programs are
        /// off there then.
        #[arg(long, env = "KEYRX_WITHOUT_KDE", value_parser = clap::builder::FalseyValueParser::new())]
        without_kde: bool,
    },
    /// The screen was locked: stop recording and forget.
    Lock,
    /// End the service.
    Stop,
}

#[derive(Subcommand)]
enum ProfileCommand {
    List,
    /// Try a profile. It goes away again after some seconds, or when this
    /// program ends, unless it is kept.
    Use {
        profile: String,
    },
    /// Keep the profile on trial.
    Keep,
    /// Go back to the profile before the trial.
    Back,
    /// Read a profile and say what is wrong with it.
    Check {
        profile: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Switch {
    On,
    Off,
}

/// Runs the program.
pub fn main<O: Os>(system: &System<O>) -> ExitCode {
    // Whatever is written is for this user only.
    #[cfg(unix)]
    nix::sys::stat::umask(nix::sys::stat::Mode::from_bits_retain(0o077));
    let mut cli = Cli::parse();
    if cli.folders.socket.is_none() {
        cli.folders.socket = system.platform.usual_socket();
    }
    match cli.command {
        Command::Run(ref options) => {
            (system.prepare)(Role::Watchdog);
            supervise(system.platform, &cli.folders, options).unwrap_or_else(|error| {
                say(&error);
                ExitCode::from(2)
            })
        }
        Command::Worker { start, settings } => {
            (system.prepare)(Role::Worker);
            work(system, &start, &settings)
        }
        Command::ReadProfile { limit_ms, file } => {
            (system.prepare)(Role::Reader);
            let limit = Duration::from_millis(limit_ms);
            println!("{}", read_for_another(&file, limit));
            ExitCode::SUCCESS
        }
        ref command => {
            let done = Asking {
                system,
                folders: &cli.folders,
                json: cli.json,
            }
            .run(command);
            done.unwrap_or_else(|fault| {
                print::body(&Body::Error(fault.clone()), cli.json);
                let none = fault.kind == FaultKind::NoService;
                ExitCode::from(if none { 3 } else { 1 })
            })
        }
    }
}

fn work<O: Os>(system: &System<O>, start: &str, settings: &str) -> ExitCode {
    let settings = serde_json::from_str(settings);
    let (Ok((folders, options)), Ok(start)) = (settings, serde_json::from_str(start)) else {
        return ExitCode::from(2);
    };
    match loader() {
        Ok(loader) => {
            let parts = worker::Parts {
                open: system.open,
                platform: system.platform,
                loader,
                session: system.session,
                notices: system.notices,
                in_front: system.in_front,
            };
            worker::work(parts, &folders, &options, &start)
        }
        Err(error) => {
            say(&error);
            ExitCode::FAILURE
        }
    }
}

/// Reads profiles with this same program in another process.
fn loader() -> Result<Arc<dyn Loader>, String> {
    let program = std::env::current_exe();
    let program = program.map_err(|e| format!("this program does not find itself: {e}"))?;
    Ok(Arc::new(ProfileFiles::apart(program)))
}

fn supervise(
    platform: &'static dyn Platform,
    folders: &Folders,
    options: &RunOptions,
) -> Result<ExitCode, String> {
    options.choice()?;
    let folders = Folders {
        socket: Some(folders.socket()?),
        profiles: Some(folders.profiles()?),
        state: Some(folders.state()?),
    };
    let state = folders.state()?;
    std::fs::create_dir_all(&state).map_err(|e| format!("{}: {e}", state.display()))?;
    let _lock = lock(&state)?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let settings = serde_json::to_string(&(&folders, options)).map_err(|e| e.to_string())?;
    let command = |start: &Start| {
        let mut worker = Program::new(&program);
        // It has nothing that could fail.
        let start = serde_json::to_string(start).unwrap_or_default();
        worker.args(["worker", &start, &settings]);
        worker
    };
    let good = Duration::from_millis(options.good_ms);
    let mut supervisor = Supervisor::new(command, options.freeze(), good, &state, platform)?;
    supervisor.run().map(ExitCode::from)
}

/// A command that talks to the service.
struct Asking<'a, O> {
    system: &'a System<O>,
    folders: &'a Folders,
    json: bool,
}

impl<O> Asking<'_, O> {
    fn run(&self, command: &Command) -> Result<ExitCode, Fault> {
        let ask = match command {
            Command::Status { follow: true } => return self.follow(),
            Command::Status { follow: false } => Ask::Status,
            Command::Rules => Ask::Rules,
            Command::Devices { names: true } => return self.names(),
            Command::Devices { names: false } => match self.ask(Ask::Devices) {
                Err(f) if f.kind == FaultKind::NoService => return self.devices_without_service(),
                answer => return answer.map(|a| self.show(a)),
            },
            Command::Profiles(ProfileCommand::Use { profile }) => return self.try_out(profile),
            Command::Profiles(ProfileCommand::List) => match self.ask(Ask::Profiles) {
                Err(f) if f.kind == FaultKind::NoService => return self.list_without_service(),
                answer => return answer.map(|a| self.show(a)),
            },
            Command::Profiles(ProfileCommand::Check { profile }) => {
                let checked = answers::check(&self.profiles()?, profile)?;
                return Ok(self.show(checked));
            }
            Command::Profiles(ProfileCommand::Keep) => Ask::Keep,
            Command::Profiles(ProfileCommand::Back) => Ask::Back,
            Command::Pause => Ask::Pause,
            Command::Resume => Ask::Resume,
            Command::Record {
                switch: Switch::On,
                ja,
            } => return self.record(*ja),
            Command::Record { ja, .. } => Ask::Record {
                on: false,
                japanese: *ja,
            },
            Command::Autostart { switch } => return self.autostart(*switch),
            Command::Apps { show, without_kde } => {
                let ask_kde = !without_kde;
                return self.apps(*show, May { ask_kde });
            }
            Command::Lock => Ask::Lock,
            Command::Stop => return self.stop(),
            Command::Run(_) | Command::Worker { .. } | Command::ReadProfile { .. } => Ask::Stop,
        };
        self.ask(ask).map(|answer| self.show(answer))
    }

    /// The service may be gone before its answer is out, and that is what was
    /// asked for.
    fn stop(&self) -> Result<ExitCode, Fault> {
        use std::io::ErrorKind::{ConnectionReset, UnexpectedEof};
        let answer = match self.connect()?.ask(Ask::Stop) {
            Err(e) if matches!(e.kind(), UnexpectedEof | ConnectionReset) => Answer::Done,
            reply => answer_of(reply)?,
        };
        Ok(self.show(answer))
    }

    fn autostart(&self, switch: Option<Switch>) -> Result<ExitCode, Fault> {
        let on = switch.map(|switch| matches!(switch, Switch::On));
        let is_on = self.system.platform.at_sign_in(on);
        let is_on = is_on.map_err(|e| Fault::new(FaultKind::Files, e))?;
        if self.json {
            println!("{}", serde_json::json!({ "at_sign_in": is_on }));
        } else if is_on {
            println!("The service starts when you sign in.");
        } else {
            println!("The service does not start when you sign in.");
        }
        Ok(ExitCode::SUCCESS)
    }

    fn show(&self, answer: Answer) -> ExitCode {
        print::body(&Body::Ok(answer), self.json);
        ExitCode::SUCCESS
    }

    fn connect(&self) -> Result<Client, Fault> {
        let client = self.folders.connect(self.system.platform);
        client.map_err(|message| Fault::new(FaultKind::NoService, message))
    }

    fn ask(&self, ask: Ask) -> Result<Answer, Fault> {
        answer_of(self.connect()?.ask(ask))
    }

    fn profiles(&self) -> Result<Profiles, Fault> {
        let folder = self.folders.profiles();
        let folder = folder.map_err(|e| Fault::new(FaultKind::Files, e))?;
        let loader = loader().map_err(|e| Fault::new(FaultKind::Files, e))?;
        Ok(Profiles::new(folder, loader, Duration::from_secs(5)))
    }

    /// For a script. A name that is not one line is none to choose.
    fn names(&self) -> Result<ExitCode, Fault> {
        let found = (self.system.list)().map_err(|e| Fault::new(FaultKind::Files, e.0))?;
        let names = found.iter().map(|k| k.name.as_str());
        let one_line = |name: &&str| !name.contains(char::is_control);
        names.filter(one_line).for_each(|name| println!("{name}"));
        Ok(ExitCode::SUCCESS)
    }

    /// To find out what to say to `keyrx run --device`.
    fn devices_without_service(&self) -> Result<ExitCode, Fault> {
        let found = (self.system.list)().map_err(|e| Fault::new(FaultKind::Files, e.0))?;
        let device = |keyboard: Keyboard| Device {
            name: keyboard.name,
            state: DeviceState::NoService,
            problem: None,
            reason: None,
        };
        let devices = found.into_iter().map(device).collect();
        Ok(self.show(Answer::Devices { devices }))
    }

    fn list_without_service(&self) -> Result<ExitCode, Fault> {
        let listed = |f: crate::profiles::Found| Listed {
            name: f.name,
            form: f.form,
            in_use: false,
        };
        let profiles = self.profiles()?.list()?.into_iter().map(listed).collect();
        Ok(self.show(Answer::Profiles { profiles }))
    }
}

fn answer_of(reply: std::io::Result<Reply>) -> Result<Answer, Fault> {
    let broken = |e: std::io::Error| {
        let message = format!("the service does not answer: {e}");
        Fault::new(FaultKind::NoService, message)
    };
    match reply.map_err(broken)?.body {
        Body::Ok(answer) => Ok(answer),
        Body::Error(fault) => Err(fault),
    }
}
