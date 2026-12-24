//! Running a script and the files it loads, within the limits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rhai::{
    Dynamic, Engine, EvalAltResult, Module, ModuleResolver, NativeCallContext, OptimizationLevel,
    Position, Scope, AST,
};

use crate::api::{self, Answer, Shared};
use crate::errors::{explain, innermost, Fatal};
use crate::finish::finish;
use crate::limits::{
    Host, Imported, Limits, CALLS_DEEP, EXPRESSION_DEEP, FILES_DEEP, FILE_STEPS, FUNCTIONS,
    IMPORTS_DEEP, LIST_ENTRIES, MAP_ENTRIES, TEXT_BYTES, VARIABLES,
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

/// Everything one run shares between its files.
#[derive(Clone)]
struct Run {
    state: Shared,
    meter: Rc<Meter>,
    /// Files being run now, the outermost first.
    running: Rc<RefCell<Vec<String>>>,
    /// How many of them came by `import`.
    imports: Rc<Cell<usize>>,
    /// The last problem inside a loaded file, and where that file was loaded.
    deeper: Rc<RefCell<Option<(Problem, Position)>>>,
}

/// Runs the script in this thread, which needs [`crate::STACK_BYTES`].
pub fn run_here(name: &str, text: &str, host: &Host, limits: &Limits) -> Result<Script, Problem> {
    let run = Run {
        state: Rc::new(RefCell::new(State::new(limits.clone()))),
        meter: Rc::new(Meter::new(host.clone(), limits.clone())),
        running: Rc::default(),
        imports: Rc::default(),
        deeper: Rc::default(),
    };
    let file = Imported {
        name: name.to_owned(),
        text: text.to_owned(),
    };
    run.file(&file, CALLS_DEEP)
        .map_err(|(problem, _)| problem)?;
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
}

impl Run {
    /// Runs one file; an error says whether the script may go on after it.
    fn file(&self, file: &Imported, calls: usize) -> Result<(), (Problem, bool)> {
        self.state.borrow_mut().file(&file.name);
        self.running.borrow_mut().push(file.name.clone());
        let engine = self.engine(&file.name, calls);
        let result = self.compile(&engine, file).and_then(|ast| {
            let mut scope = Scope::new();
            let result = engine.run_ast_with_scope(&mut scope, &ast);
            result.map_err(|error| self.problem(&error, &file.name, &ast))
        });
        self.running.borrow_mut().pop();
        result
    }

    fn compile(&self, engine: &Engine, file: &Imported) -> Result<AST, (Problem, bool)> {
        let problem = |message| Problem {
            place: crate::Place {
                file: file.name.clone(),
                line: 0,
            },
            message,
        };
        let most = self.meter.limits.file_bytes;
        if file.text.len() > most {
            let message = format!(
                "the file is larger than {} KB, the most allowed",
                most / 1024
            );
            return Err((problem(message), true));
        }
        let bytes = u64::try_from(file.text.len()).unwrap_or(u64::MAX);
        let paid = self.meter.spend(bytes.saturating_add(FILE_STEPS));
        paid.map_err(|message| (problem(message), true))?;
        let text = file.text.strip_prefix('\u{feff}').unwrap_or(&file.text);
        let mut ast = engine.compile(text).map_err(|error| {
            let error = EvalAltResult::from(error);
            explain(&error, &file.name, &[])
        })?;
        ast.set_source(file.name.as_str());
        let in_time = self.meter.check_time();
        in_time.map_err(|message| (problem(message), true))?;
        Ok(ast)
    }

    /// `error` for a person. A problem in a loaded file went through Rhai as
    /// a text; here it gets its place back.
    fn problem(&self, error: &EvalAltResult, file: &str, ast: &AST) -> (Problem, bool) {
        let functions = ast.iter_functions().map(|f| f.name.to_owned());
        let (problem, fatal) = explain(error, file, &functions.collect::<Vec<_>>());
        let position = innermost(error, file).0.position();
        match self.deeper.take() {
            // Otherwise the script caught it and went on.
            Some((deeper, at)) if at == position && deeper.message == problem.message => {
                (deeper, fatal)
            }
            _ => (problem, fatal),
        }
    }

    fn engine(&self, file: &str, calls: usize) -> Engine {
        let mut engine = Engine::new();
        // It takes minutes for some large files, and a script runs only once.
        engine.set_optimization_level(OptimizationLevel::None);
        engine.set_max_expr_depths(EXPRESSION_DEEP, EXPRESSION_DEEP);
        engine.set_max_call_levels(calls);
        engine.set_max_string_size(TEXT_BYTES);
        engine.set_max_array_size(LIST_ENTRIES);
        engine.set_max_map_size(MAP_ENTRIES);
        engine.set_max_variables(VARIABLES);
        engine.set_max_functions(FUNCTIONS);
        let meter = Rc::clone(&self.meter);
        engine.on_progress(move |_| {
            let stopped = meter.spend(1).err()?;
            Some(Dynamic::from(Fatal {
                message: stopped,
                place: None,
            }))
        });
        api::register(&mut engine, &self.state);
        let number = self.state.borrow_mut().file(file);
        api::printing(&mut engine, &self.state, number);
        engine.set_module_resolver(Imports(self.clone()));
        let run = self.clone();
        engine.register_fn("load", move |ctx: NativeCallContext, path: &str| {
            run.load(&ctx, path)
        });
        engine
    }

    /// `load("file")`: its rules go where the call stands.
    fn load(&self, ctx: &NativeCallContext, path: &str) -> Answer {
        let from = ctx.call_source().unwrap_or_default();
        let refuse = |refused| api::refuse(&self.state, ctx, refused);
        let file = self.find(from, path).map_err(|e| refuse(e.into()))?;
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

    /// The text of another file, unless it is running already.
    fn find(&self, from: &str, path: &str) -> Result<Imported, String> {
        if self.running.borrow().len() >= FILES_DEEP {
            return Err(format!(
                "files load each other more than {FILES_DEEP} deep; does one load itself?"
            ));
        }
        let most = self.meter.limits.file_bytes;
        let file = self.meter.host.importer.import(from, path, most)?;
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
        source: Option<&str>,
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
        let file = run.find(source.unwrap_or_default(), &path).map_err(stop)?;
        run.running.borrow_mut().push(file.name.clone());
        run.imports.set(run.imports.get() + 1);
        let module = run.compile(engine, &file).and_then(|ast| {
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
