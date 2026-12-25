//! Running a script and the files it loads, within the limits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rhai::{
    Dynamic, Engine, EvalAltResult, Module, ModuleResolver, NativeCallContext, Position, Scope, AST,
};

use crate::api::{self, Answer, Shared};
use crate::compile::{sizes, Compiler};
use crate::dropped;
use crate::errors::{explain, innermost, Fatal};
use crate::finish::finish;
use crate::limits::{
    Host, Imported, Limits, CALLS_DEEP, FILES_DEEP, FILE_STEPS, IMPORTS_DEEP, VARIABLES,
};
use crate::place::Problem;
use crate::state::State;
use crate::{Script, FILE_ENDING};

/// Memory is asked for again after this many steps, and after [`CLOSELY`] once
/// the script uses [`MUCH`]: a step can double what there is.
const NOW_AND_THEN: u64 = 16;
const CLOSELY: u64 = 4;
const MUCH: usize = 1024 * 1024;
const CLOCK_EVERY: u64 = 1024;

/// Counts what all files of a script use together.
struct Meter {
    host: Host,
    limits: Limits,
    steps: Cell<u64>,
    started: Duration,
    memory_before: usize,
    look_again: Cell<u64>,
}

impl Meter {
    fn new(host: Host, limits: Limits) -> Self {
        Self {
            started: host.clock.as_ref().map(|now| now()).unwrap_or_default(),
            memory_before: host.memory.as_ref().map(|used| used()).unwrap_or_default(),
            host,
            limits,
            steps: Cell::new(0),
            look_again: Cell::new(0),
        }
    }

    /// Takes `steps`; an error when a limit is reached.
    fn spend(&self, steps: u64) -> Result<(), String> {
        let before = self.steps.get();
        let now = before.saturating_add(steps);
        self.steps.set(now);
        if now > self.limits.steps {
            return Err(format!(
                "the script takes more than {} steps; does a loop never end?",
                self.limits.steps
            ));
        }
        if now / CLOCK_EVERY != before / CLOCK_EVERY {
            self.check_time()?;
        }
        if now >= self.look_again.get() {
            self.check_memory(now)?;
        }
        Ok(())
    }

    /// After something that takes no steps.
    fn check(&self) -> Result<(), String> {
        self.check_time()?;
        self.check_memory(self.steps.get())
    }

    fn check_time(&self) -> Result<(), String> {
        let Some(clock) = &self.host.clock else {
            return Ok(());
        };
        if clock().saturating_sub(self.started) <= self.limits.time {
            return Ok(());
        }
        Err(format!(
            "the script runs longer than {} seconds; does it handle very long lists or texts?",
            self.limits.time.as_secs_f32()
        ))
    }

    fn check_memory(&self, now: u64) -> Result<(), String> {
        let Some(memory) = &self.host.memory else {
            self.look_again.set(u64::MAX);
            return Ok(());
        };
        let used = memory().saturating_sub(self.memory_before);
        if used > self.limits.memory {
            return Err(format!(
                "the script needs more than {} MB of memory; does a list or text grow without \
                 an end?",
                self.limits.memory / 1024 / 1024
            ));
        }
        let pause = if used > MUCH { CLOSELY } else { NOW_AND_THEN };
        self.look_again.set(now + pause);
        Ok(())
    }
}

/// What a run is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LookFor {
    Rules,
    /// The place of a calculation that fails: every operator knows its place,
    /// which takes longer. Rhai has two ways to calculate, and they differ in
    /// how close two numbers with a point must be to be equal; so this is only
    /// for looking a place up.
    Calculation,
    /// The place of the first variable that is not the one it should be.
    Swapped,
}

/// How a run ended.
struct Ended {
    result: Result<Script, Problem>,
    /// Rhai did not say where the problem is.
    lost: bool,
    /// See [`dropped`].
    swapped: bool,
}

/// Everything one run shares between its files.
#[derive(Clone)]
struct Run {
    state: Shared,
    compiler: Rc<Compiler>,
    meter: Rc<Meter>,
    /// Files being run now, the outermost first.
    running: Rc<RefCell<Vec<String>>>,
    /// How many of them came by `import`.
    imports: Rc<Cell<usize>>,
    /// The last problem inside a loaded file, and where that file was loaded.
    deeper: Rc<RefCell<Option<(Problem, Position)>>>,
    /// Whether Rhai did not say where the last problem is.
    lost: Rc<Cell<bool>>,
    /// Whether Rhai gave the script another variable than it asked for.
    swapped: Rc<Cell<bool>>,
    look_for: LookFor,
}

/// Runs the script in this thread, which needs [`crate::STACK_BYTES`].
pub fn run_here(name: &str, text: &str, host: &Host, limits: &Limits) -> Result<Script, Problem> {
    let meter = Meter::new(host.clone(), limits.clone());
    let started = meter.started;
    // Does all of it again to find a place that Rhai did not tell.
    let again = |look_for| {
        let mut meter = Meter::new(host.clone(), limits.clone());
        meter.started = started;
        attempt(name, text, meter, look_for)
    };
    let first = attempt(name, text, meter, LookFor::Rules);
    if first.swapped {
        let found = again(LookFor::Swapped);
        return match (first.result, found.result) {
            (Ok(mut script), Err(warning)) if found.swapped => {
                script.notes.insert(0, warning);
                Ok(script)
            }
            // What went wrong later probably comes from it.
            (Err(_), Err(cause)) if found.swapped => Err(cause),
            (result, _) => result,
        };
    }
    match first.result {
        Err(problem) if first.lost => {
            let found = again(LookFor::Calculation);
            match found.result {
                Err(again) if !found.lost && again.message == problem.message => Err(again),
                _ => Err(problem),
            }
        }
        result => result,
    }
}

fn attempt(name: &str, text: &str, meter: Meter, look_for: LookFor) -> Ended {
    let run = Run {
        state: Shared::new(State::new(meter.limits.clone())),
        compiler: Rc::new(Compiler::new()),
        meter: Rc::new(meter),
        running: Rc::default(),
        imports: Rc::default(),
        deeper: Rc::default(),
        lost: Rc::default(),
        swapped: Rc::default(),
        look_for,
    };
    let file = Imported {
        name: name.to_owned(),
        text: text.to_owned(),
    };
    let result = run.file(&file, CALLS_DEEP);
    let result = result.map_err(|(problem, _)| problem).and_then(|()| {
        let mut state = run.state.borrow_mut();
        if let Err((message, at)) = state.check_end() {
            let place = state.place(at);
            return Err(Problem { place, message });
        }
        let (keymap, places) = finish(&mut state);
        Ok(Script {
            keymap,
            places,
            notes: std::mem::take(&mut state.notes),
        })
    });
    Ended {
        result,
        lost: run.lost.get(),
        swapped: run.swapped.get(),
    }
}

impl Run {
    /// Runs one file; an error says whether the script may go on after it.
    fn file(&self, file: &Imported, calls: usize) -> Result<(), (Problem, bool)> {
        self.running.borrow_mut().push(file.name.clone());
        let run = Self {
            state: self.state.for_another(),
            ..self.clone()
        };
        let result = run.compile(file).and_then(|ast| {
            let engine = run.engine(calls);
            let result = engine.run_ast_with_scope(&mut Scope::new(), &ast);
            result.map_err(|error| run.problem(&error, &file.name, &ast))
        });
        self.running.borrow_mut().pop();
        result
    }

    fn compile(&self, file: &Imported) -> Result<AST, (Problem, bool)> {
        let problem = |message| {
            let place = crate::Place {
                file: file.name.clone(),
                line: 0,
            };
            (Problem { place, message }, true)
        };
        let most = self.meter.limits.file_bytes;
        if file.text.len() > most {
            let message = format!(
                "the file is larger than {} KB, the most allowed",
                most / 1024
            );
            return Err(problem(message));
        }
        let bytes = u64::try_from(file.text.len()).unwrap_or(u64::MAX);
        let paid = self.meter.spend(bytes.saturating_add(FILE_STEPS));
        paid.map_err(problem)?;
        let text = file.text.strip_prefix('\u{feff}').unwrap_or(&file.text);
        let number = self.state.borrow_mut().file(&file.name);
        let above = self.state.lines.borrow_mut().above(number, text);
        let read = self.compiler.read(above.map_err(problem)?, text);
        let (ast, steps) = read.map_err(|error| {
            let error = EvalAltResult::from(error);
            explain(&error, &self.state, &file.name, &[])
        })?;
        let paid = steps.and_then(|steps| self.meter.spend(steps));
        paid.map_err(problem)?;
        // It gets no name (`set_source`): scripts would see it in what `catch` gives.
        let ast = self.compiler.shorten(ast);
        self.meter.check().map_err(problem)?;
        Ok(ast)
    }

    /// `error` for a person. A problem in a loaded file went through Rhai as
    /// a text; here it gets its place back.
    fn problem(&self, error: &EvalAltResult, file: &str, ast: &AST) -> (Problem, bool) {
        let functions = ast.iter_functions().map(|f| f.name.to_owned());
        let functions: Vec<_> = functions.collect();
        let (problem, fatal) = explain(error, &self.state, file, &functions);
        let position = innermost(error).0.position();
        match self.deeper.take() {
            // Otherwise the script caught it and went on.
            Some((deeper, at)) if at == position && deeper.message == problem.message => {
                (deeper, fatal)
            }
            _ => {
                self.lost.set(position.is_none());
                (problem, fatal)
            }
        }
    }

    fn engine(&self, calls: usize) -> Engine {
        let mut engine = Engine::new();
        sizes(&mut engine);
        engine.set_max_call_levels(calls);
        engine.set_max_variables(VARIABLES);
        engine.set_fast_operators(self.look_for != LookFor::Calculation);
        dropped::watch(
            &mut engine,
            &self.swapped,
            self.look_for == LookFor::Swapped,
        );
        let meter = Rc::clone(&self.meter);
        engine.on_progress(move |_| {
            let stopped = meter.spend(1).err()?;
            Some(Dynamic::from(Fatal {
                message: stopped,
                place: None,
            }))
        });
        api::register(&mut engine, &self.state);
        engine.set_module_resolver(Imports(self.clone()));
        let run = self.clone();
        engine.register_fn("load", move |ctx: NativeCallContext, path: &str| {
            run.load(&ctx, path)
        });
        engine
    }

    /// `load("file")`: its rules go where the call stands.
    fn load(&self, ctx: &NativeCallContext, path: &str) -> Answer {
        let refuse = |refused| api::refuse(&self.state, ctx, refused);
        let file = self.find(ctx.call_position(), path);
        let file = file.map_err(|e| refuse(e.into()))?;
        let left = CALLS_DEEP.min(ctx.engine().max_call_levels());
        let left = left.saturating_sub(ctx.call_level());
        self.file(&file, left.max(1))
            .map_err(|(problem, fatal)| self.raise(problem, fatal, ctx.call_position()))
    }

    /// Hands a problem inside another file to the script that asked for it.
    fn raise(&self, problem: Problem, fatal: bool, position: Position) -> Box<EvalAltResult> {
        if fatal {
            let fatal = Fatal {
                message: problem.message,
                place: Some(problem.place),
            };
            return EvalAltResult::ErrorTerminated(Dynamic::from(fatal), position).into();
        }
        let message = problem.message.clone();
        self.deeper.replace(Some((problem, position)));
        EvalAltResult::ErrorRuntime(message.into(), position).into()
    }

    /// The text of the file that the script calls `path` at `position`, unless
    /// it is running already.
    fn find(&self, position: Position, path: &str) -> Result<Imported, String> {
        if self.running.borrow().len() >= FILES_DEEP {
            return Err(format!(
                "files load each other more than {FILES_DEEP} deep; does one load itself?"
            ));
        }
        let from = self.state.borrow().place(self.state.at(position)).file;
        if from.is_empty() {
            return Err(format!(
                "it is not clear in which folder to look for \"{path}\"; write load(\"{path}\") \
                 itself instead of handing load over"
            ));
        }
        let most = self.meter.limits.file_bytes;
        let file = self.meter.host.importer.import(&from, path, most)?;
        if self.running.borrow().contains(&file.name) {
            return Err(format!("\"{path}\" loads itself, so this would never end"));
        }
        Ok(file)
    }
}

/// `import "file" as name;` for functions and constants of another file.
struct Imports(Run);

impl ModuleResolver for Imports {
    fn resolve(
        &self,
        engine: &Engine,
        _: Option<&str>,
        path: &str,
        position: Position,
    ) -> Result<rhai::Shared<Module>, Box<EvalAltResult>> {
        let run = &self.0;
        let stop = |message: String| -> Box<EvalAltResult> {
            EvalAltResult::ErrorRuntime(message.into(), position).into()
        };
        if run.imports.get() >= IMPORTS_DEEP {
            return Err(stop(format!(
                "files import each other more than {IMPORTS_DEEP} deep"
            )));
        }
        let ending = format!(".{FILE_ENDING}");
        let path = if path.ends_with(&ending) {
            path.to_owned()
        } else {
            format!("{path}{ending}")
        };
        let file = run.find(position, &path).map_err(stop)?;
        run.running.borrow_mut().push(file.name.clone());
        run.imports.set(run.imports.get() + 1);
        let module = run.compile(&file).and_then(|ast| {
            Module::eval_ast_as_new(Scope::new(), &ast, engine)
                .map_err(|error| run.problem(&error, &file.name, &ast))
        });
        run.imports.set(run.imports.get() - 1);
        run.running.borrow_mut().pop();
        module
            .map(Into::into)
            .map_err(|(problem, fatal)| run.raise(problem, fatal, position))
    }
}
