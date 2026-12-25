//! From the text of a file to what Rhai runs.
//!
//! Rhai leaves out what has no effect before it runs a script: `CapsLock;` or
//! `if nosuch {}` is no mistake. Scripts were always read like that, so they
//! are here. But nothing can stop Rhai while it does so, and it can take
//! minutes and gigabytes. [`Cost`] says before how much it will be.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use rhai::{Engine, OptimizationLevel, ParseError, Scope, Token, AST};

use crate::limits::{
    BLOCK_WORK, CONSTANT_BYTES, EXPRESSION_DEEP, FUNCTIONS, LIST_ENTRIES, MAP_ENTRIES, STEP_WORK,
    TEXT_BYTES,
};

/// Counts words of a file while Rhai reads them.
#[derive(Default)]
struct Cost {
    blocks: u64,
    statements: u64,
    /// Whether a `;` now would end nothing, as in `;;`: Rhai keeps no such
    /// statement. After `}` it may end one, as in `#{};`.
    nothing: bool,
    /// The size of each constant, with the constants it is made of; of two with
    /// the same name the larger.
    constants: BTreeMap<String, u64>,
    /// Constants that begin before the current word, and whether the name of
    /// the last one comes next.
    open: Vec<(String, u64)>,
    name_next: bool,
    /// What constants need, each time one is used.
    bytes: u64,
}

impl Cost {
    fn word(&mut self, token: &Token) {
        let mut size = 16;
        let nothing = self.nothing;
        self.nothing = matches!(token, Token::SemiColon | Token::LeftBrace);
        match token {
            Token::SemiColon if nothing => return,
            Token::LeftBrace => self.blocks += 1,
            Token::SemiColon => {
                self.statements += 1;
                if let Some((name, size)) = self.open.pop() {
                    let known = self.constants.entry(name).or_default();
                    *known = size.max(*known);
                }
                return;
            }
            Token::Const => {
                self.name_next = true;
                return;
            }
            Token::Identifier(name) if self.name_next => {
                self.name_next = false;
                self.open.push((name.to_string(), 0));
                return;
            }
            Token::Identifier(name) => {
                size += self.constants.get(name.as_str()).unwrap_or(&0);
                self.bytes = self.bytes.saturating_add(size);
            }
            Token::StringConstant(text) | Token::InterpolatedString(text) => {
                size += u64::try_from(text.len()).unwrap_or(u64::MAX);
            }
            _ => {}
        }
        if let Some((_, whole)) = self.open.last_mut() {
            *whole = whole.saturating_add(size);
        }
    }

    /// How long leaving out takes: Rhai moves all statements for every block
    /// that stands among them, and some for every one it leaves out.
    fn work(&self) -> u64 {
        let all = self.statements + self.blocks;
        let blocks = all.saturating_mul(self.blocks);
        blocks.saturating_add(all.saturating_mul(all) / 64)
    }
}

/// Reads files for every engine of a script.
pub struct Compiler {
    engine: Engine,
    cost: Rc<RefCell<Cost>>,
}

impl Compiler {
    pub fn new() -> Self {
        let cost: Rc<RefCell<Cost>> = Rc::default();
        let mut engine = Engine::new();
        engine.set_optimization_level(OptimizationLevel::None);
        sizes(&mut engine);
        engine.disable_symbol("eval");
        let count = Rc::clone(&cost);
        // Rhai marks it so because it may change with a new version.
        #[allow(deprecated)]
        engine.on_parse_token(move |token, _, _| {
            count.borrow_mut().word(&token);
            token
        });
        Self { engine, cost }
    }

    /// Reads `text`, `above` lines below the top. The number is what
    /// [`Self::shorten`] will take in steps, or says why it would be too much.
    pub fn read(&self, above: usize, text: &str) -> Result<(AST, Result<u64, String>), ParseError> {
        self.cost.replace(Cost::default());
        let texts = ["\n".repeat(above), text.to_owned()];
        let scope = Scope::new();
        let ast = self.engine.compile_scripts_with_scope(&scope, texts)?;
        let cost = self.cost.borrow();
        let steps =
            if cost.bytes > CONSTANT_BYTES {
                Err("the constants of this file are made of each other and get very large; use let \
                 instead of const"
                .to_owned())
            } else if cost.work() > BLOCK_WORK {
                Err(
                    "this file has too many statements and blocks { }; split it into several"
                        .to_owned(),
                )
            } else {
                Ok(cost.work() / STEP_WORK)
            };
        Ok((ast, steps))
    }

    /// Leaves out what has no effect.
    pub fn shorten(&self, ast: AST) -> AST {
        let level = OptimizationLevel::Simple;
        self.engine.optimize_ast(&Scope::new(), ast, level)
    }
}

/// How large and deep the values and expressions of a script may be.
pub fn sizes(engine: &mut Engine) {
    engine.set_max_expr_depths(EXPRESSION_DEEP, EXPRESSION_DEEP);
    engine.set_max_string_size(TEXT_BYTES);
    engine.set_max_array_size(LIST_ENTRIES);
    engine.set_max_map_size(MAP_ENTRIES);
    engine.set_max_functions(FUNCTIONS);
}
