//! Every sentence of an explanation, in both languages, with names for its
//! blanks: written down a second time, so that a blank in the wrong place or a
//! sentence without a check is noticed.

use std::collections::BTreeMap;

/// Name, English, Japanese.
pub const SENTENCES: &[(&str, &str, &str)] = &[
    ("no_rule", "No rule for this key on this keyboard, so it was sent as it is.", "このキーボードでは、このキーの規則はないので、そのまま送りました。"),
    ("no_rule_alone", "No rule for this key alone on this keyboard, so it was sent as it is.", "このキーボードでは、このキーだけの規則はないので、そのまま送りました。"),
    ("unchanged", "Sent as it is. Not used: {rule} — {but}.", "そのまま送りました。使わなかった規則: {rule} — {but}だったため。"),
    ("skipped", "Not used: {rule} — {but}", "使わなかった規則: {rule} — {but}だったため"),
    ("was_tap_hand", "{first} was down when this key was pressed, but {other} of the same hand made it a tap, so it did not switch the layer on.", "押した時に {first} も押されていましたが、同じ手の {other} が打たれて軽く押した扱いになったので、レイヤーは切り替わりませんでした。"),
    ("was_tap_soon", "{first} was down when this key was pressed, but was a tap because a key was typed just before it, so it did not switch the layer on.", "押した時に {first} も押されていましたが、その直前に別のキーが打たれて軽く押した扱いになったので、レイヤーは切り替わりませんでした。"),
    ("was_tap_early", "{first} was down when this key was pressed, but was released too soon to switch the layer on.", "押した時に {first} も押されていましたが、早く離されたので、レイヤーは切り替わりませんでした。"),
    ("by_rule", "Did what the rule says: {rule}.", "規則どおり: {rule}。"),
    ("matched", "Used: {rule}", "使った規則: {rule}"),
    ("tap_hand", "Tap: {other} of the same hand was typed {after} ms after it, which makes it a tap.", "軽く押した扱い: 同じ手の {other} が打たれたからです（{after} ミリ秒後）。"),
    ("nothing_hand", "Nothing: {other} of the same hand was typed {after} ms after it, so it is no hold, and it has no tap key.", "何も送らず: 同じ手の {other} が打たれたので（{after} ミリ秒後）、押し続けた扱いではありません。軽く押した時のキーは決まっていません。"),
    ("tap_soon", "Tap at once: a key was typed only {ago} ms before (a hold needs a pause of {pause} ms).", "すぐに軽く押した扱い: {ago} ミリ秒前に別のキーを打ったばかりでした（押し続けた扱いには {pause} ミリ秒の間が必要です）。"),
    ("nothing_soon", "Nothing: a key was typed only {ago} ms before (a hold needs a pause of {pause} ms), and it has no tap key.", "何も送らず: {ago} ミリ秒前に別のキーを打ったばかりで（押し続けた扱いには {pause} ミリ秒の間が必要です）、軽く押した時のキーは決まっていません。"),
    ("tap", "Tap: released after {after} ms. {short} ms more would have made it a hold (limit {limit} ms).", "軽く押した扱い: {after} ミリ秒で離しました。あと {short} ミリ秒長ければ「押し続けた」扱いでした（境目は {limit} ミリ秒）。"),
    ("nothing", "Nothing: released after {after} ms, before the {limit} ms limit, and it has no tap key.", "何も送らず: {after} ミリ秒で離しました。境目の {limit} ミリ秒より前で、軽く押した時のキーは決まっていません。"),
    ("tap_never", "Tap: released after {after} ms, and no other key was pressed meanwhile.", "軽く押した扱い: {after} ミリ秒で離すまで、ほかのキーは押されませんでした。"),
    ("nothing_never", "Nothing: released after {after} ms, no other key was pressed meanwhile, and it has no tap key.", "何も送らず: {after} ミリ秒で離すまで、ほかのキーは押されませんでした。軽く押した時のキーは決まっていません。"),
    ("hold_pressed", "Hold: {other} was pressed while it was down, after {after} ms, which decides at once.", "押し続けた扱い: 押している間に {other} が押されたからです（{after} ミリ秒の時点。すぐに決まります）。"),
    ("rolled", "Tap after all: released before {over}, which was pressed after it.", "軽く押した扱いに変更: 後から押された {over} より先に離されました。"),
    ("hold_rolled", "Hold: {other}, pressed before it, was released first and is the one tapped.", "押し続けた扱い: 先に押された {other} が先に離され、そちらが軽く押した扱いになりました。"),
    ("hold_other_never", "Hold: {other} was pressed and released while it was down, after {after} ms.", "押し続けた扱い: 押している間に {other} が押されて離されました（{after} ミリ秒の時点）。"),
    ("hold_many_never", "Hold: too many keys were waiting ({after} ms).", "押し続けた扱い: 待っているキーが多すぎました（{after} ミリ秒）。"),
    ("hold_other", "Hold: {other} was pressed and released while it was down, after {after} ms (the {limit} ms limit did not matter).", "押し続けた扱い: 押している間に {other} が押されて離されました（{after} ミリ秒の時点。境目の {limit} ミリ秒は待っていません）。"),
    ("hold_many", "Hold: too many keys were waiting ({after} ms, limit {limit} ms).", "押し続けた扱い: 待っているキーが多すぎました（{after} ミリ秒、境目 {limit} ミリ秒）。"),
    ("hold", "Hold: it was still down at the {limit} ms limit.", "押し続けた扱い: 境目の {limit} ミリ秒の時点で、まだ押されていました。"),
    ("waits_other", "Pressed, but waited: {behind} on another keyboard was not yet a tap or a hold, and it could change this key.", "押されたが待った: 別のキーボードの {behind} がまだどちらか決まっていない。このキーの働きも変わりうる。"),
    ("waits", "Pressed, but waited: {behind} was not yet a tap or a hold.", "押されたが待った: {behind} がまだどちらか決まっていない。"),
    ("waits_chord", "Pressed, but waited: {behind} could still begin a chord.", "押されたが待った: {behind} がまだ同時押しの始まりかもしれない。"),
    ("up_waits", "Released, still waiting for {behind}.", "離された。まだ {behind} を待っている。"),
    ("gathers", "It can begin a chord, so it waits up to {within} ms for the other keys.", "同時押しの始まりかもしれないので、ほかのキーを {within} ミリ秒まで待つ。"),
    ("alone_time", "No chord: not complete within {within} ms: {chords}.", "同時押しではない: {within} ミリ秒以内にそろわなかった組は {chords}。"),
    ("alone_taken", "No chord: a key of each of these had gone to another chord: {chords}.", "同時押しではない: これらの組のキーは、先に別の同時押しに使われた: {chords}。"),
    ("alone_unfit", "No chord: the conditions of the chord no longer hold.", "同時押しではない: 組の条件に合わなくなった。"),
    ("alone_released", "No chord: {other} was released before it was complete.", "同時押しではない: そろう前に {other} が離された。"),
    ("alone_elsewhere", "No chord: {other} was pressed on another keyboard, and a chord is made on one keyboard.", "同時押しではない: 別のキーボードの {other} が押された。同時押しは1台のキーボードの中だけ。"),
    ("alone_other", "No chord: {other} was pressed, and no chord here has it together with {with}.", "同時押しではない: {other} が押されたが、ここには {with} と一緒の組がない。"),
    ("alone_many", "No chord: too many keys were waiting.", "同時押しではない: 待っているキーが多すぎた。"),
    ("joins", "Part of a chord with {first}, which did the work: {rule}.", "{first} との同時押し。働いた規則: {rule}。"),
    ("too_late", "{late} came {after} ms after {first}: {short} ms too late for the chord {rule} (limit {within} ms).", "{late} は {after} ミリ秒後（{first} の後）に押されたので、{short} ミリ秒遅れて同時押し {rule} になりませんでした（境目は {within} ミリ秒）。"),
    ("release_waits", "Released, but {behind} was pressed before that and is not decided, so what this key does ends after it.", "離された。ただし {behind} はその前に押されていてまだ決まっていないので、このキーの働きはその後で終わる。"),
    ("still", "{other} was released first, but still counts: it was down when this key was pressed.", "先に離された {other} も、このキーを押した時に押されていたので有効です。"),
    ("still_chord", "{other} was released first, but still counts: its chord with {first} began before this key.", "先に離された {other} も、{first} との同時押しがこのキーより前に始まったので有効です。"),
    ("resumes", "The wait is over.", "待ち終わり。"),
    ("unplugged", "Never decided: the keyboard was unplugged.", "決まらないまま、キーボードが外されました。"),
    ("undecided", "Not decided yet: this key is still waiting.", "まだ決まっていません。待っています。"),
    ("released", "Released.", "離された。"),
    ("repeat", "Repeated by the keyboard.", "キーボードの自動の繰り返し。"),
    ("layer_stays", "Layer {layer} stays on: something else keeps it on.", "レイヤー {layer} はオンのまま。ほかの操作でもオンになっている。"),
    ("layer_on", "Layer {layer} on.", "レイヤー {layer} がオンになった。"),
    ("layer_off", "Layer {layer} off.", "レイヤー {layer} がオフになった。"),
    ("latched", "{modifier} stays down for the next key.", "{modifier} を次のキーまで押したままにする。"),
    ("once_used", "Another key was typed while it was down, so {modifier} ends here and does not wait for the next key.", "押している間に別のキーが打たれたので、{modifier} はここで終わり。次のキーは待たない。"),
    ("once_elsewhere", "A key was typed on another keyboard while it was down, so {modifier} ends here and does not wait for the next key.", "押している間に別のキーボードで打たれたので、{modifier} はここで終わり。次のキーは待たない。"),
    ("once_held", "Held for {after} ms, so this was an ordinary {modifier}: it does not wait for the next key (a tap is shorter than {limit} ms).", "{after} ミリ秒押し続けたので、ふつうの {modifier} として働きました。次のキーは待ちません（軽く押した扱いは {limit} ミリ秒より短い時）。"),
    ("once_again", "Pressed again: {modifier} was waiting for a key and no longer does.", "もう一度押されたので、次のキーを待っていた {modifier} を取り消しました。"),
    ("outlasts", "The time of {modifier} is over, but {behind} was pressed in time and is not decided, so it stays until then.", "{modifier} の時間は過ぎたが、間に合って押された {behind} がまだ決まっていないので、それまで残す。"),
    ("in_time", "{modifier} was waiting for a key, and this one was pressed in time.", "次のキーを待っていた {modifier} に、このキーは間に合った。"),
    ("latch_used", "{modifier} was for one key only and ends.", "1キー分の {modifier} が終わり。"),
    ("latch_time", "{modifier} ends: its time ran out.", "時間が来たので、{modifier} は終わり。"),
    ("latch_again", "{modifier} no longer waits for a key: its key was pressed again.", "同じキーがもう一度押されたので、{modifier} は次のキーを待つのをやめた。"),
    ("latch_cancelled", "{modifier} is taken back.", "{modifier} を取り消した。"),
    ("sent_down", "Sent: {key} down.", "送った: {key} を押す。"),
    ("sent_up", "Sent: {key} up.", "送った: {key} を離す。"),
    ("again", "Something else holds {key}, so it goes up and down again to be typed.", "{key} はほかの操作で押されたままなので、一度離して押し直す。"),
    ("shared_down", "{key} is already down; nothing sent.", "{key} はもう押されているので送らない。"),
    ("shared_up", "Something else still holds {key}; nothing sent.", "{key} はほかの操作でも押されているので離さない。"),
];

/// Conditions as they were instead.
const CONDITIONS: &[(&str, &str, &str)] = &[
    ("layer_on", "layer {of} on", "レイヤー {of} がオン"),
    ("layer_off", "layer {of} off", "レイヤー {of} がオフ"),
    ("ime_on", "input method on", "日本語入力がオン"),
    ("ime_off", "input method off", "日本語入力がオフ"),
    (
        "app_is_not",
        "application not \"{of}\"",
        "前面のアプリが「{of}」以外",
    ),
    ("app_unknown", "application not known", "前面のアプリが不明"),
    ("app_is", "application \"{of}\"", "前面のアプリが「{of}」"),
    (
        "board_is_not",
        "keyboard not \"{of}\"",
        "キーボードが「{of}」以外",
    ),
];

/// What a sentence says: its name, and what is in its blanks.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Said {
    pub name: &'static str,
    pub with: BTreeMap<&'static str, String>,
}

impl Said {
    pub fn get(&self, blank: &str) -> &str {
        self.with.get(blank).map_or("", String::as_str)
    }

    /// The line of the rule, which names it in every language.
    pub fn line(&self) -> usize {
        self.get("rule").parse().unwrap()
    }
}

/// Every way in which `text` is one of the sentences and something after it.
fn begins(text: &str, all: &'static [(&str, &str, &str)], japanese: bool) -> Vec<(Said, String)> {
    let fits = |&(name, en, ja): &(&'static str, &'static str, &'static str)| {
        let (mut form, mut rest) = (if japanese { ja } else { en }, text);
        let mut with = BTreeMap::new();
        loop {
            let (before, after) = form.split_once('{').unwrap_or((form, ""));
            rest = rest.strip_prefix(before)?;
            let Some((blank, next)) = after.split_once('}') else {
                break;
            };
            let end = next.split('{').next().unwrap();
            let at = if end.is_empty() {
                rest.len()
            } else {
                rest.find(end)?
            };
            with.insert(blank, plain(blank, &rest[..at], japanese)?);
            (form, rest) = (next, &rest[at..]);
        }
        Some((Said { name, with }, rest.trim_start().to_owned()))
    };
    all.iter().filter_map(fits).collect()
}

/// What is in a blank, the same in both languages.
fn plain(blank: &str, text: &str, japanese: bool) -> Option<String> {
    match blank {
        "rule" => {
            let line = text.rsplit_once('[')?.1.trim_end_matches(']');
            let line = line.trim_start_matches("line ").trim_end_matches("行目");
            line.parse::<usize>().ok().map(|n| n.to_string())
        }
        "but" => {
            let all = begins(text, CONDITIONS, japanese);
            let (said, _) = all.into_iter().find(|(_, rest)| rest.is_empty())?;
            Some(format!("{} {}", said.name, said.get("of")))
        }
        // Names and numbers have no spaces; a list of chords has.
        "chords" => Some(text.to_owned()),
        _ => (!text.contains(' ') && !text.is_empty()).then(|| text.to_owned()),
    }
}

/// The sentences that `text` is made of.
pub fn read(text: &str, japanese: bool) -> Option<Vec<Said>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    begins(text, SENTENCES, japanese)
        .into_iter()
        .find_map(|(said, rest)| {
            let mut all = vec![said];
            all.extend(read(&rest, japanese)?);
            Some(all)
        })
}
