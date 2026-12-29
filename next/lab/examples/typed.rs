//! Types keys under a configuration and shows what comes out: for comparing it with another program.
//!
//!   typed CONFIG < cases      each line is one case, such as `+B +W -W -B`; `ime` in it switches
//!                             the input method on; each starts with everything as at the beginning
use std::io::{BufRead as _, Write as _};
use std::sync::Arc;

use anyhow::{Context as _, Result};
use keyrx_engine::{Emit, Engine, Key, Silent};

fn main() -> Result<()> {
    let path = std::env::args().nth(1).context("typed CONFIG")?;
    let loaded = keyrx_profile::load(std::path::Path::new(&path));
    let loaded = loaded.map_err(|e| anyhow::anyhow!("{path}: {e:?}"))?;
    let keymap = Arc::new(loaded.keymap);
    let mut answers = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let mut engine = Engine::new(Arc::clone(&keymap));
        let keyboard = engine.attach(vec!["any".into()]);
        let mut out: Vec<Emit> = Vec::new();
        for (at, word) in (1..).zip(line?.split_whitespace()) {
            let at = at * 10_000;
            if word == "ime" {
                engine.set_ime(at, true, "ja", &mut out, &mut Silent);
                continue;
            }
            let (sign, name) = word.split_at_checked(1).context("an empty word")?;
            let key = Key::from_name(name).with_context(|| format!("no key {name}"))?;
            engine.key(at, keyboard, key, sign == "+", &mut out, &mut Silent);
        }
        let words = out.iter().map(|e| {
            let sign = if e.press { '+' } else { '-' };
            format!("{sign}{}", e.key.name().unwrap_or("?"))
        });
        writeln!(answers, "{}", words.collect::<Vec<_>>().join(" "))?;
    }
    Ok(())
}
