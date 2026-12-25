//! Writes random scripts that use every function, with loops, functions,
//! variables, blocks and files that load files.

use keyrx_migrate::random::Random;

const KEYS: &[&str] = &[
    "A",
    "S",
    "D",
    "F",
    "J",
    "VK_K",
    "Num1",
    "2",
    "Space",
    "CapsLock",
    "CAPS",
    "LShift",
    "Tab",
    "Esc",
    "Zenkaku",
    "Grave",
    "カタカナ",
    "KatakanaHiragana",
    "無変換",
    "F13",
    "Numpad3",
    "RGUI",
    "102nd",
    "DOT",
    "Yen",
];
const SENT: &[&str] = &[
    "VK_A",
    "VK_B",
    "VK_Num1",
    "VK_7",
    "VK_Escape",
    "VK_ESC",
    "VK_LEFT",
    "VK_LShift",
    "VK_LCtrl",
    "VK_RALT",
    "VK_Katakana",
    "VK_Hangul",
    "VK_半角",
    "VK_VolumeUp",
    "VK_F24",
    "VK_LMeta",
];
const MODIFIERS: &[&str] = &["VK_LShift", "VK_RCTL", "VK_LAlt", "VK_RMeta"];
const LAYERS: &[&str] = &["MD_00", "MD_01", "MD_0a", "MD_0A", "MD_2", "MD_FE"];
const LOCKS: &[&str] = &["LK_00", "LK_01", "LK_fe"];
const LANGUAGES: &[&str] = &[
    "LANG_ja",
    "LANG_JA",
    "LANG_en-US",
    "LANG_en",
    "LANG_ja_jp",
    "LANG_ja-JP",
    "LANG_Japanese",
];
const PATTERNS: &[&str] = &[
    "*", "usb*", "*Numpad*", "K b", "USB*kbd", "*a*b", "", "usb-1",
];
const TIMES: &[&str] = &["1", "150", "200", "65535", "base", "base * 2 + 5"];

/// The main script and the files it loads.
pub struct Written {
    pub main: String,
    pub files: Vec<(String, String)>,
}

pub struct Generator<'r> {
    pub(super) r: &'r mut Random,
    files: Vec<(String, String)>,
    pub(super) names: usize,
}

const HEAD: &str = "const LAYER = \"MD_00\";
let base = 100;
fn remap(key, to) {
    map(key, to);
}
fn hold(key, tap, layer) {
    let time = 180;
    if tap == \"VK_A\" { time += 20; }
    tap_hold(key, tap, layer, time);
}
fn all(keys, to) {
    for key in keys {
        remap(key, to);
    }
}
fn name(prefix, n) { prefix + n }
fn on(layer, keys, to) {
    when_start(layer);
    all(keys, to);
    when_end();
}
";

/// Ends of lines that say which function made the rule.
pub const RULE_CALLS: &[&str] = &[
    "map(",
    "tap_hold(",
    "tap_hold_timeout_only(",
    "hold_only(",
    "one_shot(",
    "sequence(",
];

/// Writes the script number `seed`.
pub fn write(r: &mut Random) -> Written {
    let mut generator = Generator {
        r,
        files: Vec::new(),
        names: 0,
    };
    let mut main = String::from(HEAD);
    let mut patterns = PATTERNS.to_vec();
    for _ in 0..=generator.r.below(3) {
        let at = generator.r.below(patterns.len() as u64) as usize;
        let pattern = patterns.swap_remove(at);
        generator.device(&mut main, pattern);
    }
    if generator.r.chance(8) {
        generator.mistake(&mut main);
    }
    Written {
        main,
        files: generator.files,
    }
}

impl Generator<'_> {
    pub(super) fn one(&mut self, from: &[&'static str]) -> &'static str {
        self.r.pick(from).unwrap_or("A")
    }

    fn device(&mut self, out: &mut String, pattern: &str) {
        out.push_str(&format!("device_start(\"{pattern}\");\n"));
        let mut keys = KEYS.to_vec();
        for _ in 0..self.r.below(5) {
            self.rules(out, &mut keys, 0);
            if self.r.chance(60) {
                self.block(out);
            }
        }
        if self.r.chance(20) {
            // A block made by a loop over layers.
            let key = self.one(KEYS);
            out.push_str("for n in 0..3 {\nwhen_start(\"MD_0\" + n);\n");
            out.push_str(&format!(
                "map(\"{key}\", name(\"VK_F\", n + 1));\nwhen_end();\n}}\n"
            ));
        }
        self.rules(out, &mut keys, 0);
        // The next device_start closes an open one, too.
        if self.r.chance(97) {
            out.push_str("device_end();\n");
        }
    }

    fn condition(&mut self) -> String {
        let text = match self.r.below(10) {
            0..=4 => self.one(LAYERS),
            5 | 6 => self.one(LOCKS),
            7 => "IME",
            _ => self.one(LANGUAGES),
        };
        format!("\"{text}\"")
    }

    fn block(&mut self, out: &mut String) {
        if self.r.chance(10) {
            let (layer, to) = (self.condition(), self.one(SENT));
            out.push_str(&format!("on({layer}, [\"A\", \"Tab\"], \"{to}\");\n"));
            return;
        }
        let (start, end) = match self.r.below(10) {
            0..=2 => (format!("when_start({})", self.condition()), "when_end"),
            3 => ("when_start(LAYER)".into(), "when_end"),
            4 | 5 => {
                let all: Vec<_> = (0..self.r.below(4)).map(|_| self.condition()).collect();
                (format!("when_start([{}])", all.join(", ")), "when_end")
            }
            6 | 7 => {
                let start = format!("when_not_start({})", self.condition());
                (start, "when_not_end")
            }
            _ => {
                let pattern = self.one(&["*numpad*", "usb*", "B"]);
                (
                    format!("when_device_start(\"{pattern}\")"),
                    "when_device_end",
                )
            }
        };
        // The old compiler takes any end for any start.
        let end = if self.r.chance(5) { "when_end" } else { end };
        out.push_str(&format!("{start};\n"));
        let mut keys = KEYS.to_vec();
        for _ in 0..self.r.below(4) {
            self.rules(out, &mut keys, 0);
        }
        out.push_str(&format!("{end}();\n"));
    }

    /// Up to `most` different keys that have no rule in this block yet.
    fn free(&mut self, keys: &mut Vec<&'static str>, most: u64) -> Vec<&'static str> {
        let wanted = 1 + self.r.below(most);
        let mut found = Vec::new();
        for _ in 0..wanted {
            if keys.is_empty() {
                break;
            }
            let at = self.r.below(keys.len() as u64) as usize;
            let key = keys.swap_remove(at);
            let same = |a: &str| {
                let class: &[&[&str]] = &[
                    &["CapsLock", "CAPS"],
                    &["Zenkaku", "Grave"],
                    &["カタカナ", "KatakanaHiragana"],
                ];
                class.iter().any(|c| c.contains(&a) && c.contains(&key))
            };
            // Two names of one key are a mistake on purpose, but a rare one.
            if self.r.chance(99) {
                keys.retain(|k| !same(k));
            }
            found.push(key);
        }
        found
    }

    /// Some rules, written in one of many ways.
    fn rules(&mut self, out: &mut String, keys: &mut Vec<&'static str>, depth: u32) {
        if self.r.chance(25) {
            let odd = self.odd();
            out.push_str(&odd);
        }
        let free = self.free(keys, 4);
        let list = |keys: &[&str]| {
            let quoted: Vec<_> = keys.iter().map(|k| format!("\"{k}\"")).collect();
            format!("[{}]", quoted.join(", "))
        };
        match self.r.below(18) {
            0..=2 => {
                for key in free {
                    let rule = self.rule(&format!("\"{key}\""));
                    out.push_str(&format!("{rule};\n"));
                }
            }
            3 => {
                let rule = self.rule("key");
                out.push_str(&format!("for key in {} {{\n{rule};\n}}\n", list(&free)));
            }
            4 => {
                let to = self.one(SENT);
                out.push_str(&format!("all({}, \"{to}\");\n", list(&free)));
            }
            5 => {
                let layer = self.one(LAYERS);
                for key in free {
                    let tap = self.one(SENT);
                    out.push_str(&format!("hold(\"{key}\", \"{tap}\", \"{layer}\");\n"));
                }
            }
            6 => {
                let rule = self.rule("this");
                let list = list(&free);
                out.push_str(&format!("{list}.for_each(|n| {{\n{rule};\n}});\n"));
            }
            7 => {
                let (yes, no) = (self.rule("key"), self.rule("key"));
                let test = self.one(&["key == \"A\"", "key.len() > 3", "true", "n % 2 == 0"]);
                let list = list(&free);
                out.push_str(&format!(
                    "let n = 0;\nfor key in {list} {{\nn += 1;\nif {test} {{\n{yes};\n}} else \
                     {{\n{no};\n}}\n}}\n"
                ));
            }
            8 => {
                let rule = self.rule("list[n]");
                let list = list(&free);
                out.push_str(&format!(
                    "let list = {list};\nlet n = 0;\nwhile n < list.len() {{\n{rule};\nn += \
                     1;\n}}\n"
                ));
            }
            9 => {
                // A call that is refused and caught changes nothing.
                let wrong = self.one(&["map(\"Nokey\", \"VK_A\")", "map(\"A\", \"B\")"]);
                out.push_str(&format!("try {{\n{wrong};\n}} catch {{ }}\n"));
                let rule = self.rule(&format!("\"{}\"", free.first().unwrap_or(&"A")));
                out.push_str(&format!("try {{\n{rule};\n}} catch (e) {{ print(e); }}\n"));
            }
            10 => {
                let table = free
                    .iter()
                    .map(|k| format!("\"{k}\": \"{}\"", self.one(SENT)));
                let table: Vec<_> = table.collect();
                out.push_str(&format!(
                    "let table = #{{ {} }};\nfor key in table.keys() {{\nmap(key, \
                     `${{table[key]}}`);\n}}\n",
                    table.join(", ")
                ));
            }
            11 => {
                let (one, other) = (self.rule("key"), self.rule("key"));
                let list = list(&free);
                out.push_str(&format!(
                    "for (key, n) in {list} {{\nswitch n {{\n0 | 2 => {{\n{one};\n}}\n_ => \
                     {{\n{other};\n}}\n}}\n}}\n"
                ));
            }
            12..=14 => {
                let rules: Vec<_> = free
                    .iter()
                    .map(|key| self.rule(&format!("\"{key}\"")))
                    .collect();
                out.push_str(&self.under_conditions(&rules));
            }
            _ if depth < 3 => self.file(out, keys, depth),
            _ => {}
        }
    }

    fn file(&mut self, out: &mut String, keys: &mut Vec<&'static str>, depth: u32) {
        self.names += 1;
        // In the folder, and in `stdlib` beside it.
        let folder = if self.r.chance(50) { "stdlib/" } else { "" };
        let name = format!("file{}.rhai", self.names);
        let mut text = String::from(HEAD);
        for _ in 0..self.r.below(3) {
            // From a file in stdlib, files beside it are in stdlib/, too.
            let deeper = if folder.is_empty() { depth + 1 } else { 9 };
            self.rules(&mut text, keys, deeper);
        }
        self.files.push((format!("{folder}{name}"), text));
        out.push_str(&format!("load(\"{name}\");\n"));
    }

    fn rule(&mut self, key: &str) -> String {
        let (to, tap) = (self.one(SENT), self.one(SENT));
        let modifier = self.one(MODIFIERS);
        let (layer, lock) = (self.one(LAYERS), self.one(LOCKS));
        let time = self.one(TIMES).replace("base", "100");
        match self.r.below(16) {
            0..=2 => format!("map({key}, \"{to}\")"),
            3 => format!("map({key}, \"{layer}\")"),
            4 => format!("map({key}, \"{lock}\")"),
            5 => {
                let with = self.one(&["with_shift", "with_ctrl", "with_alt", "with_win"]);
                format!("map({key}, {with}(\"{to}\"))")
            }
            6 => {
                let flags: Vec<_> = (0..4).map(|_| self.r.chance(50).to_string()).collect();
                format!("map({key}, with_mods(\"{to}\", {}))", flags.join(", "))
            }
            7 | 8 => format!("tap_hold({key}, \"{tap}\", \"{layer}\", {time})"),
            9 => format!("tap_hold({key}, \"{tap}\", \"{to}\", {time})"),
            10 => format!("tap_hold_timeout_only({key}, \"{tap}\", \"{to}\", {time})"),
            11 => format!("hold_only({key}, \"{layer}\")"),
            12 => format!("hold_only({key}, \"{to}\", {time})"),
            13 => format!("one_shot({key}, \"{modifier}\")"),
            14 => format!("one_shot({key}, \"{modifier}\", {time})"),
            _ => {
                let keys: Vec<_> = (0..=self.r.below(8)).map(|_| self.one(SENT)).collect();
                format!("sequence({key}, [\"{}\"])", keys.join("\", \""))
            }
        }
    }

    /// Changes one place of the script into something wrong.
    fn mistake(&mut self, main: &mut String) {
        const SWAPS: &[(&str, &str)] = &[
            ("device_end();\n", ""),
            ("when_end();\n", ""),
            ("when_start(", "when_start(\"LK_00\"); when_start("),
            ("\"VK_", "\"VK"),
            ("\"MD_", "\"MD_F"),
            ("device_start(", "device_end(); device_start("),
            ("load(\"", "load(\"../"),
            ("\"*\"", "\"usb*\""),
            (");\n", ")\n"),
            ("one_shot(", "one_shot(\"Q\", \"VK_A\"); one_shot("),
            ("sequence(", "sequence(\"Q\", []); sequence("),
            (" 200)", " 0)"),
            ("LANG_ja", "LANG_"),
            ("map(", "mapp("),
            ("map(", "map(\"Q\", \"VK_Q\"); map("),
        ];
        let at = self.r.below(SWAPS.len() as u64) as usize;
        if let Some((from, to)) = SWAPS.get(at) {
            let body = main.split_off(HEAD.len());
            main.push_str(&body.replacen(from, to, 1));
        }
    }
}
