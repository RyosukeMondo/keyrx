//! The program `keyrx`. A backend calls [`main`] with its system.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as Program, ExitCode};
use std::sync::Arc;
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum};

use crate::client::Client;
use crate::load::{read_for_another, Loader, ProfileFiles, READER};
use crate::options::{Folders, RunOptions};
use crate::os::{Keyboard, Os, OsError};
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
    /// Called first in the two processes of the service: whatever keeps them
    /// alive, together and private.
    pub prepare: fn(Role),
    /// Watches whether the user is there.
    pub session: Watching,
}

/// The two processes of the service.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Watchdog,
    /// It handles the keys.
    Worker,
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
    Devices,
    /// List, try and keep profiles.
    #[command(subcommand)]
    Profiles(ProfileCommand),
    /// Give all keyboards back until `resume`.
    Pause,
    /// Use the keyboards again, after a pause, the emergency keys or crashes.
    Resume,
    /// Keep the latest typing in memory, for `why` and `save`. It begins when
    /// Enter and Space are held together on the keyboard for a second.
    Record { switch: Switch },
    /// Say for the latest keys what they did and why. Other keys than those
    /// that decide something are hidden.
    #[command(visible_alias = "explain")]
    Why {
        /// Name every key.
        #[arg(long)]
        all_keys: bool,
        /// Explain in Japanese.
        #[arg(long)]
        ja: bool,
    },
    /// Write the recording to a new file.
    Save {
        file: PathBuf,
        /// Write down every key, not only those that decide something.
        #[arg(long)]
        all_keys: bool,
        /// It is all right that some keys that can type are readable.
        #[arg(long)]
        yes: bool,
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
    let cli = Cli::parse();
    match cli.command {
        Command::Run(ref options) => {
            (system.prepare)(Role::Watchdog);
            supervise(&cli.folders, options).unwrap_or_else(|error| {
                say(&error);
                ExitCode::from(2)
            })
        }
        Command::Worker { start, settings } => {
            (system.prepare)(Role::Worker);
            work(system, &start, &settings)
        }
        Command::ReadProfile { limit_ms, file } => {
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
    let (open, session) = (system.open, system.session);
    match loader() {
        Ok(loader) => worker::work(open, loader, session, &folders, &options, &start),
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

fn supervise(folders: &Folders, options: &RunOptions) -> Result<ExitCode, String> {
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
    let mut supervisor = Supervisor::new(command, options.freeze(), good, &state)?;
    supervisor.run().map(ExitCode::from)
}

/// Two services would count each other's crashes and take each other's keys.
fn lock(state: &Path) -> Result<std::fs::File, String> {
    let file = state.join("lock");
    let said = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
    let lock = std::fs::File::create(&file).map_err(|e| said(&e))?;
    lock.try_lock()
        .map_err(|_| said(&"another service runs with this state folder"))?;
    Ok(lock)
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
            Command::Devices => match self.ask(Ask::Devices) {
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
            Command::Record { switch: Switch::On } => return self.record(),
            Command::Record {
                switch: Switch::Off,
            } => Ask::Record { on: false },
            Command::Why { all_keys, ja } => Ask::Why {
                all_keys: *all_keys,
                japanese: *ja,
            },
            Command::Save {
                file,
                all_keys,
                yes,
            } => return self.save(file, *all_keys, *yes),
            Command::Lock => Ask::Lock,
            Command::Stop
            | Command::Run(_)
            | Command::Worker { .. }
            | Command::ReadProfile { .. } => Ask::Stop,
        };
        self.ask(ask).map(|answer| self.show(answer))
    }

    fn show(&self, answer: Answer) -> ExitCode {
        print::body(&Body::Ok(answer), self.json);
        ExitCode::SUCCESS
    }

    fn connect(&self) -> Result<Client, Fault> {
        let none = |message: String| Fault::new(FaultKind::NoService, message);
        let socket = self.folders.socket().map_err(none)?;
        Client::connect(&socket).map_err(|e| {
            let socket = socket.display();
            none(format!("no service answers on {socket}: {e}"))
        })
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

    /// To find out what to say to `keyrx run --device`.
    fn devices_without_service(&self) -> Result<ExitCode, Fault> {
        let found = (self.system.list)().map_err(|e| Fault::new(FaultKind::Files, e.0))?;
        let device = |keyboard: Keyboard| Device {
            name: keyboard.name,
            state: DeviceState::NoService,
            problem: None,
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

    /// Stays until the trial is over: the service goes back when this
    /// connection closes.
    fn try_out(&self, profile: &str) -> Result<ExitCode, Fault> {
        let mut client = self.connect()?;
        let profile = profile.to_owned();
        let begun = answer_of(client.ask(Ask::Use { profile }))?;
        print::body(&Body::Ok(begun), self.json);
        if !self.json && std::io::stdin().is_terminal() {
            print!("Keep it? [y/N] ");
            let _ = std::io::stdout().flush();
            let mut other = self.connect()?;
            std::thread::spawn(move || {
                let mut line = String::new();
                let read = std::io::stdin().lock().read_line(&mut line);
                let yes = matches!(line.trim(), "y" | "Y" | "yes");
                // The outcome is read by the thread that waits for it.
                if read.is_ok() {
                    let _ = other.ask(if yes { Ask::Keep } else { Ask::Back });
                }
            });
        }
        let ended = answer_of(client.hear(None))?;
        let kept = matches!(ended, Answer::TrialEnded { kept: true, .. });
        print::body(&Body::Ok(ended), self.json);
        Ok(ExitCode::from(u8::from(!kept)))
    }

    /// Prints the status after every change until the service ends.
    fn follow(&self) -> Result<ExitCode, Fault> {
        let mut client = self.connect()?;
        let mut news = answer_of(client.ask(Ask::News))?;
        loop {
            self.show(news);
            news = answer_of(client.hear(None))?;
        }
    }

    /// Stays until somebody confirmed it on the keyboard, or nobody did.
    fn record(&self) -> Result<ExitCode, Fault> {
        let mut client = self.connect()?;
        let mut answer = answer_of(client.ask(Ask::Record { on: true }))?;
        if matches!(answer, Answer::ConfirmOnKeyboard { .. }) {
            self.show(answer);
            answer = answer_of(client.hear(None))?;
        }
        let began = matches!(answer, Answer::RecordBegan);
        self.show(answer);
        Ok(ExitCode::from(u8::from(!began)))
    }

    fn save(&self, file: &Path, all_keys: bool, confirmed: bool) -> Result<ExitCode, Fault> {
        let failed = |e: std::io::Error| {
            let message = format!("{}: {e}", file.display());
            Fault::new(FaultKind::Files, message)
        };
        let answer = self.ask(Ask::Save {
            all_keys,
            confirmed,
        })?;
        let Answer::Saved { recording, .. } = &answer else {
            print::body(&Body::Ok(answer), self.json);
            return Ok(ExitCode::FAILURE);
        };
        // Never over an old file. The umask makes it private.
        let mut out = std::fs::File::create_new(file).map_err(failed)?;
        out.write_all(recording.as_bytes()).map_err(failed)?;
        if self.json {
            return Ok(self.show(Answer::Done));
        }
        println!("Written to {}", file.display());
        Ok(ExitCode::SUCCESS)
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
