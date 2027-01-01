# The app

Status (2026-12-25): the screens work in a browser with the real engine, and as a
program (Tauri 2) against a pretend service. The shell without its window is tested with
the real service on a pretend computer. **Not tried: the window with the real service, a
real keyboard, an input method, a screen reader, or people.**

```
 screens (React)            Backend            who does the work
 +-------------+   +--------------------+
 | picture     |   | lab.ts   (browser) |-- engine in WebAssembly, files in memory
 | sentence    |---| host.ts  (program) |-- wire.ts -- 8 commands -- src-tauri/core
 | try, "why?" |   +--------------------+               |-- socket of the service
 +-------------+                                        |-- profile folder
        \__ try field: always the engine in the page    `-- editor
```

## Build and look

```sh
cd next/app
pnpm install && pnpm wasm && pnpm build:demo
python3 -m http.server 8942 --bind 127.0.0.1 --directory dist-demo   # static files, any server

pnpm check                       # types, lint, unit tests
pnpm walk                        # the walks below; needs port 8941
```

### Read-only layout view

During remapping, **View running rules** opens the service snapshot already in
the window. A draft stays where it is. Reopen the view to see a more recent
snapshot. The menu chooses a condition, and selecting a key compares its
assignments across conditions, including chords. The table includes keys
outside the drawing. These are the rules as written. Applying simultaneous
conditions and timing remains the engine's job.

The same React picture and comparison also work as one local HTML file.
After installing the dependencies and building the WebAssembly engine above,
choose one command in `next/app`:

```sh
pnpm build:viewer                                   # open a TOML file in the browser
pnpm build:viewer ../../examples/dvorak_jis_layers.toml
keyrx rules | pnpm build:viewer --stdin              # capture the running rules
```

Each command writes `dist-viewer/KeyRx.html`. Open it directly on Windows,
macOS or Linux. It needs no server. A file or stdin argument embeds the
entire input, including comments, so keep personal copies private. The file
picker reads UTF-8 TOML locally. For a script profile use the expanded output
of `keyrx rules`. Choosing a different file or keyboard only changes the view.

The program, on a machine without WebKitGTK (from `next/app`):

```sh
pnpm build
docker build -t keyrx-app-build .
run="docker run --rm --init -u $(id -u):$(id -g) -v $(git rev-parse --show-toplevel):/work -v /etc/passwd:/etc/passwd:ro keyrx-app-build"
$run cargo build --release                                # target/app-docker/release/keyrx-app
mkdir -p ../../target/app-run
node tests/shell/service.ts ../../target/app-run 15 &     # pretend service, no keyboard
$run ../tests/shell/look.sh /work/target/app-run ../tests/shell/walk.sh /work/target/app-docker/release/keyrx-app 16
$run ../tests/shell/look.sh /work/target/app-run ../tests/shell/close.sh /work/target/app-docker/release/keyrx-app
```

## Decisions

| Question | Decision | Why |
|---|---|---|
| Which mockup | A, with B's sentence beside it and B's list | the owner's choice |
| Way out of a field that listens | **Tab and Shift+Tab always leave.** It listens only with the focus and says so. "Tab も試す" lets Tab be tried; then Esc held for 1.5 s leaves | the same way out as from every other control; no trap |
| Cost of that | the Tab key is chosen in the picture or list, not by pressing it | |
| Trial | the question lies over the field for choosing, which rests then; no dialog | one has to type to judge it, and nothing on the screen may move under the pointer |
| A trial nobody keeps | old settings back, the change stays on the screen | |
| Undo during a trial | back to the rules before it: the trial ends, and やり直す brings the change back. Undoing something that was changed after it began leaves the trial alone | nobody can keep rules that are not on the screen |
| Applying while paused | the rules run on trial and the button says so (再開して、キーボードに反映する). Going back brings the pause back, これで使う ends it. The service does the same | one has to type to judge a trial |
| Changes | counted from the file, during a trial from the rules on trial. Each names its keyboard as soon as they differ; a keyboard that gets or loses rules of its own is one line, and so is each rule that differs by it | |
| Keys for the try field | `plain_keys` while a field of the window has the focus. It ends with the connection, and in the shell also when the page has not renewed it for 6 s. A trial and a recording go on meanwhile | else a remapped key would be remapped twice; a window that dies leaves nothing paused |
| Which rules really run | one line above the picture says it always, with the names of the keyboards if they differ; a key that differs says "今 …" or "未反映". All of it is worked out in one place, see "In force" | the picture is of the draft, not of the keyboard |
| "All keyboards" | is called 個別設定のないキーボード as soon as one keyboard has rules of its own, and names those that have | it is then not about all |
| Rules of its own for a keyboard | begin as a copy of what this keyboard uses now, never of what is on view | |
| Going back without "これで使う" | rules are kept at once, without a trial to confirm, **only if they are known to be livable: no rules at all, or rules somebody kept earlier in this session**. Everything else is on trial | the trial protects from rules one cannot type with; these were typed with, or are the bare keyboard |
| Mending a slip | up to three settings that would have read the same press the other way: the limit, what another key does, a pause in the middle of text. The engine judges the whole field again for each; each says its price and every other try that changes, before its button. A tap less than 300 ms after another key is taken as text and nothing is offered (`src/typing/advice.ts`, `tests/unit/advice.test.ts`) | each of them has a price, and only the user knows what was meant |
| Rules for keys pressed together | made from a key or from the list: the keys are chosen with real keys or on the picture (2 to 10), then what they do, as for one key. Their keys can be changed in one step, and the rule removed. Keys that have such a rule already lead to it, never over it. Tap or hold and one-shot are not offered, as the engine has none for them (`src/store/chord-edit.ts`, `src/ui/Gather.tsx`) | the same sentence, blanks and ways as for one key |
| Their time, `chord_within` | one number for all such rules of a keyboard, changed beside each of them, with the price: each of these keys waits that long, also alone. It is a change of its own in the list. A key a moment too late, or two letters of a text that became one, offer another time (20 to 200 ms), if the engine then reads the same typing the other way (`src/typing/chord-advice.ts`) | nobody would see why a key became slow |
| What a draft is | **changes over the file as it was last read**, not a keymap of its own (`src/store/doc.ts`). A file saved elsewhere moves the base, and the changes are made in the new one. See "The file" | so neither side can take away what the other wrote |
| `hands`, `app` | shown (list, picture, "why?"), not editable. Every edit keeps them | `other_hand`, `pause` and `after` of one-shot are editable in the sentence |
| Rule for an application | shown, with one of three notes: **known**; **not known**, how many rules are off, those for "every app but this one" (`!name`) too, and the reason the service gives (`app_rules_off`); **not in use**, so nobody has asked yet. A rule that is off now says so beside itself | each is another state of the computer; the page of the demo can see no application and says that |
| What a recording keeps | the latest two minutes, for ten at most; not what is typed into the two fields. The demo has the recorder of the service itself (`Keeper` in `next/web`), and a test compares the limits | |
| A real key for a blank | a click on a blank gives the field for choosing the focus, so the next key fills it. With Tab and Enter the list below is next, and it says how to use a real key | |
| Texts of the two fields | as large as the longer of two (`src/ui/Either.tsx`) | a click takes the focus from a field first; when its text then needed one line less, the button under the mouse moved away and got no click. Found by the walks, there since the texts of the fields differ |
| Mistakes in a file | in the language of the screen (`src/words/ja-problems.ts`). A test breaks a file in some thousand ways and wants Japanese for each message; one that is new would show in English | the reader speaks English for the command line |
| Consent to recording | what, where, how long, how to erase; then two keys held on the keyboard. If it does not begin, the dialog says why (not in time, locked, stopped, another program, no logind, no keyboard) | |
| Scripts | read-only: `Backend.apply` takes an `EditableProfile`, which cannot be made of a script; the store, both backends and the shell each refuse as well | each guard was removed once: a test failed each time |
| Running scripts | browser: a worker with the larger engine, loaded at the first script. Program: a process of its own (`keyrx_profile::apart`) | a script can end what runs it |
| Editable copy | the text comes from `keyrx_profile::editable_copy`, never over an existing file | |
| Port, network | none. Strict CSP, 10 commands and 3 events (`service`, `profile-changed`, `close-asked`), one window | |

## The file

`next/web/src/edit.rs` makes a change in a file and touches only the lines concerned; it
also says what differs between two files and moves changes to another base. `src/backend/changes.ts`
is the only place that calls it. What the app does with it:

- **Reading again**, whenever the file changes. The base moves, the changes of this window are made in it. What both sides
  changed to the same is no change any more, but comes back when the other side was only a
  trial that ended. What both changed differently is asked with both values; until somebody
  chooses nothing is applied, and the draft has the side of the file.
- **It is said at once**, also during a trial: what changed, what it was before, and that the
  rules on trial do not have it. "わかった" ends it; so does changing the file back.
- **Applying** reads the file once more, makes the changes in that, and asks if there is
  something to choose now. The shell gets the text that the change was made in (`was`), and
  refuses (`changed`) if the file is another one by then: nothing is written and no trial ends.
  Then all of it is done again, three times at most, and the window says why nothing was applied.
- **The shell** writes the new text beside the file first, then compares, then gives it the name
  (`Ready::put_over` in `core/src/replace.rs`). So does the end of a trial, and a refusal of the
  service: what was saved meanwhile stays. Between the last look and the new name are two calls
  of the system; who saves in just that moment is lost. No system here closes that gap without a
  lock that editors would have to respect.
- **What a change drags along.** Rules of a set of keys that no key switches to go with the
  switch. The list names them, and `src/store/fit.ts` remembers them as part of the change. If the
  file then has one there that was not in it (added or changed elsewhere), the switch stays and
  somebody is asked: take this window's (they go, and the list says which) or the file's.
- **A comment that was not listed is not removed.** If the file is saved between the list and
  "apply" with another comment on a line that goes, nothing is applied; the list shows it then.
- **The end of a trial** that nobody keeps takes out only what the trial put in
  (`keyrx_config::take_back`, used by the shell, the demo and the made-up service). If somebody
  saved the file meanwhile, it is a merge of three texts by lines, given out only if it means what
  the old file means with their changes. The change is then in the window again, not applied.
  If both wrote the same lines, the file is left as saved: the window says that only the keyboard
  is back, lists what the file still has and the comments that are not back, and offers to put
  the old rules into the picture.
- **Undo brings comments back.** The window remembers the last 20 texts it wrote. When rules of
  one of them are back, as they were, that write is taken back in the text first and the other
  changes are made in that (`src/store/returned.ts`).
- **If the change cannot be made in place**, the reason is said and the draft stays: the whole
  file is never written anew. Only a new profile is written as a whole.
- **Limits**: if both sides changed the *order* of rules for one key, that of this window is made
  without a question; the order between two different chords is not told apart.
- **Comments.** A comment goes only with the line it belongs to. The button, the question before
  taking all rules away, the trial and the note afterwards say how many go, and which.
- **A page that is read again in a trial** has what was tried as a change again, and says so.

## In force

What works now is told by the backend only (`Status.running`: profile, rules, on trial or
not) and never remembered by the store. `src/store/inforce.ts` compares it with the
picture, once for each connected keyboard, because a keyboard gets the first block that
fits its name (asked of the engine: `fits` in `next/web/src/files.rs`). The line above the picture,
the marks on the keys, the button for applying, the try-it field, the heading over each
verdict and "a copy of what?" all read from there. The try-it field gets exactly the block of the
picture; typing goes on when the block changes.

`tests/unit/inforce.test.ts` does random work with two keyboards and two profiles (split,
join, edit, undo, redo, apply, keep, run out, type, pause, open) on both backends. After
every step it types on an engine of its own for each keyboard, with the files on disk and
with the draft, and compares that with what the screen claims.

## What the screen claims

Every text of `src/words/ja.ts` is one of three: a **claim** about the state, with a judge
in `tests/unit/claims.ts`; a **label** (a name, a question, a fixed fact); or a claim with
a test of its own, named there. A text that is none of them fails the unit tests, and so
does a claim that is missing below.

Two tests draw the whole window after every step and ask for each claim that is in it
whether it is true. The judge asks the world: engines of its own, the files, the
recorder, the made-up service. It never asks the state that the text was made of, except
for what only the window knows (which picture is open, which field listens).

- `tests/unit/pairs.test.ts` brings **every two states together, in both orders**. The states
  (`states.ts`): service there, back, gone, full; trial none, running, expired, taken back,
  kept; remapping, paused, emergency, gave up, standing by, plain keys, no profile; screen
  locked; rules that cannot work; keyboards ok, none, failed, one of two failed, unplugged, not
  chosen; a draft; a file changed, broken, mended elsewhere, seen or not; a choice between two
  changes; another remapper beside keyrx; this profile in use or another;
  one keyboard or all; recording here or elsewhere. Pairs that cannot be are listed with
  the reason, and the test fails if one of them turns up, or if another is never met.
- `tests/unit/truth.test.ts` works at random on both backends (40 and 60 seeds, 48 steps each),
  so that more than two come together.

**Unknown is not none.** `Status.keyboards` is `null` while the service does not answer.

Both tests hold a second property: **no order of events takes a change away without a
question**, neither a change of this window nor a line or a comment that somebody else
wrote. `tests/unit/ledger.ts` keeps account from the files alone: others add rules with
comments, replace the file, break it, apply or only try rules in a second window. A line of
theirs has to stay in the file until it is taken away on purpose; after each step that nobody
did in this window every change has to be in the draft, in the file or in an open question; a
comment may only go after the window said so. And "is there something to lose?" (`store/leaving.ts`, asked before the window closes)
has to agree with the files. A file that gets mistakes while there are changes in the window
keeps them; they are back when it is mended. The window of the program asks before it closes,
a page in a browser through the browser.

A third is held in a browser (`tests/walk/reach.spec.ts`): in nine states, at 113 widths from
480 to 1481 pixels, four heights and both languages, the button of that state is there, and it and every
other button, field and row can be scrolled to and is not covered (`elementFromPoint` at
five points of each).

The test before these had five of the texts on a list of "tested elsewhere", keyboards that
never failed, and no question about drafts; so it could not find what a fourth walk found.

| Claim | True when | Worked out in |
|---|---|---|
| `top.working` `top.keyboards` | keys go through rules; that many keyboards are used | `Status` |
| `top.noKeyboard` `top.failed` `top.leftAlone` `running.noKeyboard` `problems.noKeyboard` | no keyboard is connected; those that are cannot be used; none of them is for keyrx: rules are in use and reach nobody | `State.works` |
| `running.failing` `notices.failed` | the keyboards that get this block cannot be used, although others can; this keyboard cannot be used, and why | `Status.keyboards` |
| `keyboards.none` `keyboards.unknown` `keyboards.notTaken` | no keyboard is connected; nobody knows, because the service does not answer; keyrx does not use this one | `Status.keyboards`, `null` for unknown |
| `keyboards.nowNone` `keyboards.thenNone` | no rules are for this keyboard, now or after applying | `getsOf` |
| `top.emergency` `top.crashed` `top.unused` | the emergency keys were pressed; it gave up after crashes; no profile is in use | `Status.mode` |
| `notices.off` | these rules cannot work on this computer | `Status.rulesOff` |
| `top.paused` `top.plainKeys` `top.offline` | paused; another program wants plain keys; the service does not answer | `Status` |
| `notices.offline` | the service does not answer; the window tries again by itself every second | `Status.mode` |
| `top.full` `notices.full` | the service answers, but too many programs are connected to it, so it tells this window nothing | `Status.full` |
| `top.standingBy` `top.anyway` `running.standingBy` `keyboards.nowStandingBy` `problems.standingBy` `bar.useWaits` | these other programs change keys and keyrx leaves the keyboards alone; rules that are applied wait, too | `Status.others` |
| `top.resume` `top.resumeWith` `bar.useEnds` | it is paused; resuming means "beside these programs", too, if there are any | `Status.others` |
| `notices.stuck` | Windows does not let keyrx release these keys | `Status.stuck` |
| `running.same` `running.trial` | each keyboard that is named does what the picture says; on trial or not | `store/inforce.ts` |
| `running.changes` `running.trialOther` `running.file` | each keyboard that is named does something else, because of a change, a change since the trial began, or a file saved elsewhere | `store/inforce.ts` |
| `running.also` `running.unknown` | these other programs change keys, too; plain keys are on, so the service does not say what comes after | `Status.others`, `ui/Running.tsx` |
| `running.nothing` `running.offline` `running.unused` `running.other` `running.own` | no rules work; nobody knows; no keyboard gets this block; another profile is in use; some keyboards have rules of their own | `store/inforce.ts` |
| `board.notYet` `board.runs` | the key does something else on a keyboard that gets this block | `store/inforce.ts` |
| `keyboards.now` `keyboards.nowOther` `keyboards.nowPrinted` | the engine takes this block, of this profile, for the keyboard **now** | `getsOf` |
| `keyboards.then` | it would take this other block once the picture is applied | `getsOf` |
| `keyboards.rules` `keyboards.changed` | rules in the block; it differs from what is applied | `store/pending.ts` |
| `keyboards.copies` `keyboards.copiesPicture` | the picture is, or is not, what the keyboard does now | `getsOf` |
| `bar.nothing` `bar.count` `bar.listTitle` `profiles.changed` | the picture against the **file**, rule by rule and keyboard by keyboard | `store/pending.ts` |
| `bar.trying` `bar.tryingStopped` `bar.countSince` `bar.listSince` | on trial: the picture against the **rules on trial** | `store/pending.ts` |
| `bar.file` | the file is not what runs, and the picture has no changes | `Bar.tsx` |
| `bar.addedBlock` `bar.removedBlock` `panel.notYet` | this keyboard, this rule is in one and not in the other | `store/pending.ts` |
| `bar.apply` `bar.use` `bar.useChanged` `bar.applyResume` `bar.useResume` `bar.useChangedResume` | what the button will do: apply, switch to another profile, or both, and end a pause | `Bar.tsx` |
| `bar.toChoose` `elsewhere.conflict` `elsewhere.first` | so many places were changed here and in the file, not to the same; nothing is applied before somebody chooses | `Doc.conflicts` |
| `elsewhere.title` `elsewhere.changed` `elsewhere.sameRules` | the file is another one than was seen here; its rules differ, or only comments and order | `Doc.news` |
| `elsewhere.kept` `elsewhere.notTried` | so many changes of this window are still there; the rules on trial are not those of the file | `ui/Elsewhere.tsx` |
| `comments.goes` `comments.line` | applying takes so many comments out of the file; this one, in this line | `writingOf` |
| `comments.gone` `comments.went` | they are gone from the file as it is on trial; these are gone for good | `OnTrial.removed` |
| `bar.undone` `bar.redone` `bar.dropped` | that was the last thing done, and the picture is still that | `store/notes.ts` |
| `trial.title` `trial.titleStopped` | rules are on trial; and nothing works meanwhile | `Trial.tsx` |
| `trial.left` `trial.leftStopped` | so many seconds are left; the pause comes back, too | `Trial.tsx` |
| `trial.kept` `trial.safePlain` `trial.safeAgain` | these rules run, nobody will take them back; no rules; rules that somebody kept before | `store/notes.ts` |
| `trial.lasts.service` `trial.lasts.page` `trial.lasts.nothing` | a new start begins with these rules, or it cannot | `Backend.keeps`, only after "keep" was answered |
| `trial.ended.time` `trial.ended.asked` `trial.ended.other` `trial.stoppedAgain` | what ran before runs again, paused if it was; the time was over, somebody here asked, or it ended with the service or by another window | `store/notes.ts` |
| `trial.stays` `trial.takenBack` | so many changes are still in the picture; "redo" has them | `store/notes.ts` |
| `start.switches` | another profile is in use, so this also changes to this one | `Dialogs.tsx` |
| `start.lead` `start.leadNone` `start.resumes` | there are rules to lose; it is paused | `Dialogs.tsx` |
| `panel.all` `panel.none` | rules in this block of the picture | the picture |
| `panel.pressOr` `panel.pickOnly` `ear.on` `ear.off` `tryIt.on` | the field has the focus, and the keys come to it as printed | `State.listening` |
| `tryIt.judged` | the profile that a key was judged by, and whether changes that were not applied were in it when it was typed | `tryingOf` |
| `tryIt.notTyped` `tryIt.stopped` | a key is not typed because of a rule that works; no rules work, so these are what would arrive | `State.works` |
| `tryIt.draft` | the picture is not what is applied | `tryingOf` |
| `tryIt.offScreen` | no key typed here is in the recorder or in a file | the backend gives no keys to the recorder meanwhile |
| `record.off` `record.on` `record.erased` | the recorder is empty and off, or runs | `Status.recording` |
| `record.onNote` `record.onNoteSaved` | so many keys, all from the last two minutes; and there is no file, or this one | `Status.recording`, `State.saved` |
| `record.saved` `record.fileStays` `record.nothing` | the file was written; nothing was typed yet | `State.saved` |
| `record.judged` | the rules changed while it recorded, and the keys below were judged by those of this profile | `Backend.recorded`, a part for each set of rules |
| `top.notCounted` | the service does not count its crashes, so it changes nothing | `Status.notes` |
| `top.keysLost` | it stopped because more was typed in a hang than the computer keeps | `Status.notes` |
| `notices.service` | the service says so now, and no other line on the screen does | `Status.notes` |
| `record.because.away` `record.refused.away` `record.refused.no_keyboard` | the screen is locked; there is no keyboard to record | `Status.ended`, `Status.refused` |
| `record.left` | the recording ends by itself after so many minutes that have begun, in the last minute seconds | `Status.recordingLeft`, `model/time.ts` |
| `renew.button` `renew.soon` | it ends within three minutes | the same |
| `renew.hold` `renew.wait` `renew.refused` | the two keys are waited for, or not any more, and the recording runs on | `Status.confirming`, `Status.refused` |
| `renew.else` | it still runs, whatever becomes of the question | `Status.recording` |
| `record.others` `record.stopOther` | another program records, by the name the service gives it | `Status.recordingFor` |
| `record.because.time` | the recording ran for its 10 minutes | `Status.ended` |
| `record.holdNotice` | the service itself shows who asks | `Confirming.notice` |
| `record.hold` `record.holdLeft` `record.refused.time` `record.refused.stopped` | the two keys are waited for; it was given up | `Status` |
| `profiles.inUse` `profiles.script` `profiles.broken` | the profile in use; the kind of file; it has mistakes | `Status`, the file |
| `script.readOnly` `script.copyUsing` `script.copied` `script.stillUsed` | a script; this profile is in use; the copy is there | the file, `Status` |
| `script.opened` `script.shown` | the editor, or the page, was asked to show it | the last note |
| `problems.draftStays` | so many changes in this window wait until the file is mended | `store/pending.ts` |
| `problems.title` `problems.others` `problems.itself` `problems.printed` | mistakes in the file; what the keyboards do meanwhile | the file, `Status` |
| `chords.within` | the engine makes one of keys within this time, and not after it | the picture |
| `chords.price` `chords.longer` | so long each key waits alone, or all of them for a longer rule: undecided a millisecond before, decided one after | the picture |
| `chords.all` `chords.exists` `chords.tooFew` | so many rules have this time; the chosen keys have a rule; one key is no chord | the picture |
| `chords.late` `chords.rolled` | these keys were typed with this time between them, more or less than the limit | `State.offer` |
| `chords.priceMore` `chords.priceLess` | the same as the price, with the time that is offered | `State.offer` |
| `chords.changed` `chords.was` | the time in the picture is another one than in the file, or on trial | `store/pending.ts` |
| `demo.keeps` `demo.keepsNot` | the browser can store the rules for this tab, or not | `Backend.keeps` |

The note beside the buttons is kept as what happened, not as a text (`store/notes.ts`).
When it is drawn it is asked again whether it is still so; if not, it is gone. Every
sentence that comes from an event and not from a state has its end:

| Said | Until |
|---|---|
| undone, redone, dropped, "the page was read again", "changed elsewhere just before" | the picture is another one, or another profile is open |
| kept | a trial begins, other rules run, or something is changed |
| went back | a trial begins, or other rules run |
| copied; shown | another profile is open or in use; another is open |
| recording saved; erased | the recording ends; another begins, or the service is gone |
| "the service did not answer" | it answers |
| anything else that did not work | the picture, the profile, the trial or the mode is another one |
| the file changed elsewhere | "わかった", the file is as before, or it was applied over |

**"As printed" is not "keyrx does nothing".** Every text that says it is judged by what comes
out of a key after *all* programs that change keys (`Truth.others`; the made-up service has two
that do). With another remapper running it says that keyrx changes nothing and which one runs.

Not claimed any more, because it was not so: that a pause outlives applying (applying ends
it, and the button says so), that a copy leaves "the script" in use, that the rules of the
demo are gone after a reload (they stay in the tab).

## The service

`host.ts` asks for `news` once and is then told; only while a recording runs does it ask
`why` every second, because no news come with a key. The rules that run are those of
`rules`, by their `fingerprint`: whatever the file says and whoever put them to use. The
seconds of a trial count down in the page. When the connection is lost the page asks again
every second, and a field that still listens gets plain keys from the next service, too.
Where the service is, `keyrx_host::options::Folders` says to the shell, as it does to the
commands: the first of its places that answers is taken.

A **recording** belongs to the connection that asked, so the page tells one of its own from
that of another program: the first can be read here, of the second only the name is shown,
and both can be stopped. When the window closes the shell closes the connection, which ends
a trial, plain keys and its recording; it no longer sends "stop", which would end the
recording of somebody else. After ten minutes the note says why it ended.

In its last three minutes a recording offers **ten more** (`src/ui/Renew.tsx`): `record` again,
and the same two keys. Nothing is forgotten; if nobody holds the keys it runs to its end.
The service cannot take back only the question, so closing that window leaves it open for
its 15 seconds, and the window says that the recording goes on.

**No place.** The service talks to eight programs; the ninth is refused with `busy`. The top and
a line above the picture say so, and the page asks again every second. The shell closes such a
connection at once: it would never get a place, and it is the one way in that is left for
whoever has to pause keyrx. A window that starts while the service is away or full begins as
soon as it is answered; before, it stayed empty.

**What a system does not allow** (only Windows says so) is above the picture
(`src/ui/Notices.tsx`): keys that stay down, and rules for one keyboard that do not work,
with file, lines and reason. While another remapper runs the button at the top uses keyrx all
the same. A mode that this page does not know is told as "not known".

`tests/unit/locks.test.ts` fails when `Cargo.lock` and `src-tauri/Cargo.lock` differ in what
reads a profile or a script: `rhai`, its macros and strings, `toml_edit`, `toml_parser`,
`toml_datetime`, `winnow`. A new dependency of `keyrx-config` or `keyrx-script` has to be added
to that list or the test fails, too.

`src-tauri/core/src/link.rs` passes on everything that comes without a question as the
event `service`, with `gone` for a lost connection. The answers of the real service are
written down by a test of the shell (`tests/unit/service-answers.json`) and read by a test
of the page, so neither side can change alone.

**Reasons** are made of `facts`, not of the text on the cards. `src/typing/why.ts` turns
them into named sentences with blanks, `src/words/ja-why.ts` and `en-why.ts` have the
words. The facts in the page and in the service come from the same code,
`next/journal/src/facts.rs`. Two tests compare with texts that somebody else wrote:
`tests/unit/reason-table.test.ts` every sentence with the table of `next/journal`
(`tests/truth/table.rs`: names, blanks, words; what the screen says otherwise is listed
there), `tests/unit/reason.test.ts` every reason and step of 2,000 random series with the
cards of the engine, in both languages, and the modifiers that were down with the order in
which the engine sent them.

## Advice

"You nearly had it" (`src/store/offers.ts`, `src/typing/advice.ts`) is there for the try-it field, for
what was recorded, and for a script; there it names the line to change, because a script
is only read. For a recording it is there while the open profile is the one that ran and the
rule is still the one that was typed with. A pause that was accepted ("light in the middle of a
text") has a way back: who holds the key on purpose soon after another gets a shorter pause,
or none, offered.

**A recording goes on when the rules change**, also by a trial. The service gives a part for
each set of rules (`why`: the last one, and those `before`), and `rules_of` the text a part was
judged by. The window shows them as one list, with a line where the rules changed, and works out
every reason with the rules of its own part. "Nearly" is offered only for keys since the last
change: a mended rule is not to be mended again. A key that was down at a change has the fact
`rules_changed`, and its reason says so. The page of the demo keeps its parts in the same way
(`src/backend/parts.ts`). Saved are all of them: the latest in the file that is named, those
before in files beside it, `….before-1.jsonl` and so on, and the note says how many.

**What the service says** comes with a `reason`, a kind and its facts; the shell passes it on
unread. `src/words/ja-service.ts` has the Japanese for every kind of document 21. The kind
`other`, a kind this page does not know and a sentence without one are shown in English, as a
quotation of the service. `src/ui/Notices.tsx` shows a sentence that no other line has said yet.

## Where things are

- `src/words/ja.ts`, `en.ts`: every text. `sentence.ts`: a new kind of action does
  not compile until it has a sentence, and a test compares with the engine's list.
- `src/store/`: the only state. `src/backend/types.ts`: the interface.
- `src-tauri/core`: the shell without a window, tested without WebKitGTK.
  `src-tauri/src/main.rs`: only the window.

Files are written under a name nobody can guess, made with `create_new`, then renamed
(`core/src/replace.rs`): a link in the way is never followed, so it cannot lead a write
into a script.

The shell puts the text of a trial back when the service refuses it, when nobody
keeps it, when the service goes away, and at the next start if the window died. A
file saved by somebody else meanwhile keeps what they wrote and loses only what the trial had
put in; see "The file".

## Counted, not judged

An action is a click or a key press that steers the program, as in
`03-first-time-user.md`; typing to test is not counted. The numbers are asserted in
`tests/walk/jobs.spec.ts`. The mockups had nothing to apply; here applying and keeping
take 2 of the actions, in job 5 none. The characters are of the first version; the
texts have changed since. **These are the shortest ways, walked by a script that knows
them.** The numbers of the other columns are of walkers who did not, so they are not the
same measure. A walk by somebody new is still to be done.

| Job | before | A | B | app, shortest way | characters to read | at 500 a minute |
|---|---:|---:|---:|---:|---:|---:|
| 1. is it working | 5 | ? | ? | 1 | about 60 | 7 s |
| 2. one key | 10 | 3 | 4 | 4 (2 to apply) | about 105 | 13 s |
| 3. tap, hold, H | 20 | 8 | 10 | 8 (2 to apply) | about 240 | 29 s |
| 4. why, and mend it | 16 | 4 | 2 | 0 to see why, 3 to steps, rule and mending | about 170 | 20 s |
| 5. back to the start | 12 | 3 | 7 | 2 | not counted again | ? |

Characters are counted by hand from the texts on the shortest way; 500 a minute is
an assumption.

| Job | Mistakes that are possible | What happens then |
|---|---|---|
| 1 | typing without a field that listens | nothing; both fields say "まだ受付していません" |
| 2 | forgetting to apply; not keeping in time | "まだ反映していません"; old settings back, the change stays |
| 3 | pressing H before choosing "while held" | H becomes the key for holding; one undo |
| 4 | taking an offered setting without reading its price | the offer names it; one undo |
| 5 | going back to the start by mistake | a list first, then undo; the old rules were kept before, so they work again at once |

## Measured

On um690-01, a desktop in use, in the container with software drawing:

| | | command |
|---|---:|---|
| start to window | 101 to 278 ms, median 150, 15 starts | `tests/shell/times.sh` through `look.sh` |
| start to keyboard drawn | 333 to 856 ms, **median 525** | the same |
| an empty page in the same shell, drawn | 474 to 693 ms, 5 starts | the same |
| program | 6.2 MB (3.9 before scripts) | `ls -l target/app-docker/release/keyrx-app` |
| page, gzip | 112 kB code, 257 kB engine, 5 kB style | `pnpm build` |
| engine for scripts, browser only | 2.6 MB, not compressed | `ls -l src/engine-scripts` |

The goal of 500 ms holds for the window. The keyboard was drawn within it in 7 of 15
starts; an empty page needs about as long, so little of it is ours (other work was
running, load 11 on 16 threads). The very first start in a new home folder took more than 4 s, while the system
listed its fonts. Not measured: a real desktop, Windows, macOS, memory.
In the real window these were seen: choosing and trying keys, a trial that nobody keeps with
the file put back, a second window refused, a script with its lines, the editor asked for the
file. Keeping a trial, recording and closing in the usual way were only tested without the window.

The times of the window are of the first version, not measured again.

Checks of 2026-12-26, after a recording that goes on across changes and the kinds of the
sentences of the service (`pnpm check`, `pnpm walk`):

| Check | Result |
|---|---|
| unit tests | the last whole run had one failure, a claim that the random work of the demo did not reach (repaired in the test, that file passed alone since); a whole run after it is still to come |
| more random work (`KEYRX_FIRST=61 KEYRX_SEEDS=300 vitest run tests/unit/truth.test.ts`) | seeds 61 to 300 in both worlds, 48 steps each. Seeds 48, 77, 98 and 111 found four faults, repaired since; after the last change 61 to 110 and 161 to 300 were run again, clean |
| walks in a browser | 149 of 149; axe 0 violations |
| engine for the page | 11 of 11 |
| shell without a window, some with the real service on a pretend computer | all passed, clippy clean; not run again after the merge of the newest service |
| the real window (`tests/shell/close.sh`) | asks before it closes with a change, stays, closes when told so, and at once with nothing to lose |
| parts broken on purpose, one at a time | 5 of 5 in the shell noticed. In the page 43: 14 were missed at first and 6 not tried by the long run (4 texts to break had changed, 2 came after its end); with new tests each of these 20 was noticed when tried alone |

Not covered: a window that dies, or a page that is read again, during a trial whose file cannot
be taken back does not say so afterwards. What the window wrote is forgotten when it closes, so
undo cannot bring comments back across a restart. A rule that comes back with another action does
not get its old comment.

## Needed from others

1. **Facts of the service**: whether the program in front was known when a key of a
   recording went down. The reasons use what is known now.
2. **`scripts/release/build-app.sh`** was not tried with this app.

Not built: editing hands and conditions on applications.

## The sixth fresh walk, 26 December

Two Claudes that had not made it: one walked ten jobs without a manual, one read the repairs since the
fifth walk and tried to break them. **Blocking: 2, both repaired**, each with a test that failed before.

| Finding | Now | Test |
|---|---|---|
| blocking: a rule in a set of keys whose key was put back was called "in the list of changes"; that list could not be opened, and closing the window lost the rule without a question | listed as a rule without a use, with the reason; closing asks; the picture of such a set does not say that the keyboard works like it | `a rule that no key leads to` |
| blocking: "Put the old ones into this window" brought the rules back and took the list of their comments away, which are to be copied by hand | the comments stay in sight until the file has them or somebody has read them | `comments survive ...` |
| with two switches held back, the question named one key and decided both | one question for each key | `two switches: ...` |
| closing a dialog, and a button that switched itself off, left the focus nowhere | the browser gives it back; else what is beside it gets it (`src/ui/keep-focus.ts`), only for who does not use a mouse | `a dialog gives the focus back ...`, `a button that goes ...` |
| two moves of the focus before one drawing: the first counted | the second | from reading, no test |

On Linux the window said "Windows holds it" of a key that stays down; now the sentence of the service stands alone.
Left, minor: on a narrow window the choices for a key are below the edge; the text size of the browser
does nothing; the page begins in Japanese in an English browser. Four mistakes that no test had noticed
(in `reread`, `otherwise`, `NotBack` and the memory of writes after going back) are now noticed by one each.

### The repairs looked at by another one

A third Claude attacked these repairs: **1 blocking, 6 important. The blocking one and five are repaired**, all with
tests in `outside.test.ts` and `told.test.ts` that failed before (15 failures, now 0):

- blocking: the list of comments that did not come back went with the next trial that nobody kept; now it stays,
  also over several trials, and closing the window asks while it is there
- a comment counted as back when the same words stood above another rule; now they are counted
- a rule whose key was removed during a trial of something else was dropped when that was kept
- a switch inside the keys of another: known rules were called new, and one answer undid what was done to the other key
- "these rules do nothing" while the keyboard still did them
- one sentence of macOS twice, and in English in the Japanese window

Not repaired: a set of keys with an off switch inside it (`Q = { toggle = "nav" }` in `nav`) whose way in was removed
stays in the file, and the window does not say that nothing leads there. Nothing is lost by it.

### And once more

A fourth one, on the repairs of those: **2 blocking, 2 important, all repaired**, tests in `left-behind.test.ts`.

- blocking: with three switches in each other, one answer took away what another had promised to keep. The questions are
  now made from what would be gone if everything of this window were written. A random test (`questions.test.ts`) had
  121 cases in 64,139 where a new rule went unnamed; now 0
- blocking: rules listed as not back were no reason to ask before closing
- keeping something else took that list away; now only the places that were kept
- comments could drop out of the list when the file was unreadable as the trial ended

The walk of this round (12 jobs): 0 blocking. It found that applying with Enter could put the focus on "undo" instead of on the
answer: the new keeper of the focus and the question ran against each other. Now what the keeper gave is nobody's choice
(`kept.spec.ts`, `chord.spec.ts` and `access.spec.ts` 8 times each). Before, these failed in some of the runs.

A fifth Claude ran 2,808 random sequences with 35,756 actions (rules, undo, trials, saves by others also during a trial, broken files, answers)
and asked after each what was gone without a word: **0 blocking, 0 important**, 2 minor. The same test finds the faults of the
versions before. One minor was repaired: typing into a field that got the focus by itself counts as choosing it (from reading, no walk).
Left: in the demo a file that was broken unseen is refused as another kind of error than by the service. Not in that test: chords, several
keyboards, several profiles, recordings, a real window.

The random test of what the window says (`truth.test.ts`) runs seeds 1 to 60. With more seeds two wrong pictures are known; both were
there before these repairs (same seeds on 5785873f), nothing is lost by them, and they are **not repaired**:

- seed 164: another program asks for plain keys while keyrx is stopped by the emergency keys and a field of the window listens. When it goes on,
  the window takes that for its own wish and says "working", until its next look at who asked
- seed 313: with keyboards that differ and rules switched off for some, the picture still names what a key does now
