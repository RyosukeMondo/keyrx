# yamy: running beside it, and moving over from it

Proposal of 2026-12-25. *I* = our inference. It comes from reading source code and was not tried on Windows at that time.

**What became of it (2026-12-30).** The owner does not want a converter: "no reading of the files, make a file of keyrx". So `examples/dvorak_jis_layers.toml` was
written by hand in the words of keyrx, and it was compared, not converted:

| Compared | Cases | Differ |
|---|---:|---:|
| a model of the setup against the real yamy64, typed on the keyboard of the test VM | 8,013 | 0 in what is pressed; 21 in the order of the last releases, or in a release that Windows itself drops or turns round |
| the file against the model: every key, every layer, every set of Shift, Ctrl, Alt, Win | 15,152 | 8, all Shift+M+Q (`}` for `]`) |
| two layer keys held together, a third typed | 7,830 | 0 |
| rolling over two layer keys | 7,832 | 18: rolled into the key 変換 the layer key types its tap |
| made-up fast typing | 20,000 | 204 (1 %): M held, N (Shift) pressed, then a key |
| keyrx itself in the VM against the model, every tenth case of the first line | 1,497 | 1, Shift+M+Q |

Built for it: features 1 and 3b of part E (`held`, `!Shift+`, `exact_modifiers`, `typing = "at_once"`, `after = "never"`; `22-changed-behaviour.md`, E to G), the input method as a condition on
Windows, and in the tray "go back to yamy" (`29-windows-host.md`). **keyrx still ends no other program by itself**: it asks, and ends yamy only after a yes. Not built: `keyrx-migrate yamy`,
combinations in a row, prefix keymaps, window actions, the mouse.

Read: **yamy** 0.03 (github.com/byplayer/yamy `031e57e`, 2010), meant by every file:line without a mark; **N** = nyamy
(github.com/vmi/nyamy `4a3d057`, 2026-08-17), a living successor that keeps `.mayu`. Licence of both and of mayu: BSD, 3 clauses
(`readme.txt` part 6; N `LICENSE.txt`). None of their code or samples is copied; the converter is written new.

**In short:** 1. Two remappers at once cannot work well; yamy's own readme says so (part 4). keyrx stands by while yamy
runs, and says it. 2. The samples need rules that ask for held modifiers (`C-A = Home`), which keyrx does not have at all.
That feature comes first. 3. `keyrx-migrate yamy FILE` writes TOML and a report with one entry for every statement.

## A. How yamy works

| Point | Fact | Where |
|---|---|---|
| Hook | `WH_KEYBOARD_LL` and `WH_MOUSE_LL`, each on a thread of its own that does nothing else | `hook.cpp:866-890`, `engine.cpp:1633-1648` |
| What it stops | **every** real key, with or without a rule; the hook only queues it, a third thread decides | `engine.cpp:766-789`, `967-1184` |
| What it lets through | keys with the "injected" flag, and all keys while paused | `engine.cpp:766-767` |
| How it sends | `SendInput`, scan codes, one key per call; `&VK` by `keybd_event`. **No mark of its own**: `dwExtraInfo` is 0, so its keys look like those of any program, and the mark of our driver (`27-windows-driver.md`) is lost | `engine.cpp:720-736`, called with `NULL` at `292`, `1036`; `function.cpp:1163-1167` |
| Window | a DLL in every program (`WH_GETMESSAGE`, `WH_CALLWNDPROC`) reports the focused control as `C:\...\notepad.exe:Notepad:Edit`, its title, IME and lock keys | `hook.cpp:300-349`, `586-776`, `834-838` |
| `yamyd32` | only puts the 32-bit DLL into 32-bit programs; ends with yamy | `yamyd.cpp:11-18`, `mayu.cpp:1144-1163` |
| `&Sync` | sends the release of a key nobody has (0x7e) and waits up to **5 s** until the DLL sees it arrive | `function.cpp:828-854`, `hook.cpp:628-630` |
| Keymaps | all windows whose regular expression fits, **the one defined last first**; then its parents, then the next window | `keymap.cpp:519-537`, `function.cpp:732-789` |
| All keys up | it releases every key it believes to be down, and forgets one-shot state | `engine.cpp:1167-1180` |
| Scan code map | CapsLock/英数, 半角/全角, ひらがな, 無変換 do not reach a hook properly on a Japanese layout. `workaround.reg` moves them to codes `E0-xx`; the option `escapeNLSKeys` (off) does so while yamy runs, by a thread inside `winlogon.exe` | `readme.txt` 3.2, `fixscancodemap.cpp:187`, `304-400`, `mayu.cpp:1031` |
| Administrator windows (yamy with ordinary rights) | in front of them its hook is not called and `SendInput` is thrown away | N `doc/input-injection.md`, "measured 2026-08-16" |
| Seen from outside | window class `mayuTasktray`, mutex `{46269F4D-...}`, the same in nyamy; a message can pause it, **nothing tells whether it is paused** (so a paused yamy counts as running) | `mayu.cpp:1064`, `1359`, `720-741`; N `mayu.h:10`, `mayu.cpp:195` |

**This concerns keyrx without yamy, too:** for those Japanese keys nyamy invents the release, since the hook only gets the
press (N `engine.cpp:1132-1149`). Our Windows host must be tested with them. And whoever imported `workaround.reg` keeps
the moved codes after leaving yamy: keyrx has to know `E0-29`, `E0-3A`, `E0-70`, `E0-7B` and say when it finds that map.

## B. Both at once

Windows asks the hook that was installed **last** first; if that one stops the key, the other never sees it. Sent keys
pass all hooks again, marked as injected. *Reasoned from the code, not tried.* Assumed: keyrx lets injected keys pass.

| Case | What happens |
|---|---|
| yamy started last | yamy stops every key and sends its own; keyrx sees only injected keys. **keyrx does nothing**, without an error |
| keyrx last, stops every key | the reverse: **yamy does nothing** |
| keyrx last, stops only keys with a rule | both work, on different keys. A CapsLock that keyrx makes Ctrl is unknown to yamy, so its `C-A` rules do not fire |
| keyrx installs its hook again (`13`: a probe key checks that it lives) | keyrx becomes the first: the working tool changes in the middle of typing |
| Endless loop | none, as both ignore injected keys. It needs two tools that both remap the keys of others |
| Key held while yamy starts | its press reached Windows, its release goes to yamy, which never saw the press and sends nothing (`engine.cpp:274-284`): **key stuck** until pressed again, unless it repeated in between. Bad for Shift, Ctrl, Alt. yamy alone does this, too |
| Key held while keyrx starts last | yamy never sees the release and keeps the modifier in mind. It matters when keyrx leaves: `A` is `C-A` until Ctrl is pressed once more. nyamy corrects this itself (N `engine.cpp:1032`) |
| yamy normal, keyrx elevated | in administrator windows only keyrx works, elsewhere whoever came last |

### Proposal

| Moment | keyrx does |
|---|---|
| Start | looks for the window class `mayuTasktray` and for programs by name. Found: **no hook**; state `standing by`, reason `yamy64.exe` |
| While running | looks again once a second. yamy came: release all it holds (`Engine::held`), remove the hook, stand by, one notice. The release is sent even though yamy eats the real one, so nothing of keyrx sticks |
| yamy ended | after 3 s without it, and with no key down, keyrx takes over, with a notice. The 3 s bridge a restart |
| "Use both anyway" | only by a clear word: `keyrx run --beside yamy`, or a button that names the consequence; kept in the settings of this computer, never in a profile |
| **Never** | end yamy, pause it (though a message exists), change its files, its autostart or the registry |

The same words in `keyrx status`, its `--json` (`standing_by: {name, program, since}`), the app and the tray: *"yamy is running
(yamy64.exe). keyrx is standing by and changes no key. To use keyrx: end yamy (icon near the clock, 終了). To see what of your yamy
settings keyrx can do: `keyrx-migrate yamy FILE`."*

The list is data with two levels. Program names are from memory, **not checked**; `yamyd32` alone is no remapper. No list
is complete, so a second sign: if 50 keys in a row were *all* injected, status says "another program takes the keys before keyrx".

| Level | Tools |
|---|---|
| stand by | yamy (`yamy32`, `yamy64`), `nyamy`, `mayu`, kanata, KMonad, PowerToys Keyboard Manager (its own engine process, not all of PowerToys) |
| note only | AutoHotkey: most scripts are no remappers, and nobody can tell from outside; vendor tools for keyboards |
| other systems | Linux: `EVIOCGRAB` fails if somebody has the keyboard, which is the better test; macOS: Karabiner-Elements seizes it, name it the same way |

**Injected keys pass untouched by default.** A loop needs two tools that do otherwise; the sender (yamy, input method, on-screen
keyboard, password manager) already means the final key; a swap A↔B done twice is no swap; holding them back makes yamy's
`&Sync` hang for 5 s. Cost: keys from remote control programs and some vendor tools are not remapped (`?` which). keyrx marks its
own keys in `dwExtraInfo`. If somebody needs it: later a setting that names *one* sender, never "all".

## C. What a .mayu file can say, and where it goes

**direct**: the engine of today. **branch**: with what is on `rebuild/2026-12-engine`. **new**: engine or host work. **outside**: not
keyrx's task. Last column: statements of default, dot and emacsedit.mayu that need it (one can need several; `?` = not counted).

| Feature | Class | In keyrx | Needed by |
|---|---|---|---:|
| `def key`, `def mod`, `def alias`, `def sync` | direct | names and codes become our key names; an unknown code is reported; sync not needed | 5 |
| `def subst` | direct / new | done before the keymaps, so later rules are written for the new key; with modifiers: new | 0 (47 in 104on109, 109on104) |
| `define`, `if`, `else`, `include` | direct | worked out while converting, with the symbols given | 69 |
| `keymap`, parents, `&Default`, `&KeymapParent`, `&KeymapWindow`, `&OtherWindowClass`, `&Keymap`; `keyseq $x` | direct | written out as conditions, child before parent, later window first; a `keyseq` is put in where it is used | ?, 22 |
| `key *A = *B`, `&VK(key)` | direct | same | ? |
| `key A = B` | direct, **differs** | yamy: only if no modifier is held; keyrx: always. Exact after E1 | ? |
| `mod mod0 = X`, `!X`; `L0-`, `&Toggle(Lock0)` | direct | layer, toggle | 0 |
| `IL-` (input method on) | direct | `ime = true` | 1 |
| `window` with regular expressions | branch | `app = [...]`: patterns with `*`; `(a\|b)`, `x?`, `[AW]` are written out, others refused. Host must give `program:class:class` as a name; possible without a DLL (*I*) | 220 |
| **`C-`, `S-`, `A-`, `W-`, `~` on the left** | **new** | nothing asks for held modifiers today, nor takes them away from the output | **245** |
| `&Prefix`, `keymap2`, `&KeymapPrevPrefix`, `&CancelPrefix`, `&EditNextModifier(M-)` | new | a layer for the next key; the last one is what keyrx calls `once` | 143 |
| Several combinations in a row: `S-C-Right C-X` | new | `type` takes single keys only | 51 |
| **`mod shift += !!Space`** (one-shot, SandS), `!!!` (repeats) | branch, **differs**; exact is new | **not** our `once`, but tap-hold. yamy has no clock: Shift with any key pressed meanwhile, a tap even after 5 s. Needs "decides on press" and "no limit" | 4 |
| `U-`, `D-`, `R-` on the left | new | one rule for press, one for release; repeats | 6 |
| `NL-`, `CL-`, `SL-`, `KL-`, `MAX-`, `MIN-`, `MMAX-`, `MMIN-` | new, small | conditions on lock keys and window size, from the host | 2 |
| `IC-` (while composing) | new, no way known | yamy asks from inside the program (`hook.cpp:633-640`). **Every** yamy rule means "not while composing"; keyrx cannot | 4 |
| `&WindowClose`, `...Minimize`, `...Move`, `&SetForegroundWindow` | new, host | window actions; closing is `A-F4` | 52 |
| `&MouseMove`, `&MouseWheel`, `&VK(LButton)`, `mouse-event` | new, host | mouse out; mouse in later | 19 |
| `&Variable`, `&Repeat` (Emacs `C-u 5`) | new | a count in the engine | 24 |
| `&Sync`, `&Wait(ms)` | new | a pause in a sequence; keyrx cannot see what a program has read | 6 |
| `&ShellExecute` | new, host | start a program, with the lock of section E | 0 |
| `&Ignore`, `&Undefined` | direct | `{ type = [] }` does nothing (`keyrx-lab check` takes it); no beep | 9 calls |
| `event prefixed`, `&HelpMessage`, `&HelpVariable` | outside | dropped and said; keyrx could show the layer instead | 13 |
| `T-`, `TS-` (touchpad), `&PostMessage`, `&Clipboard...`, `&EmacsEditKillLine...`, `&Recenter`, `&SetImeStatus`, `&SetImeString`, `&MouseHook`, `&PlugIn`, `&DirectSSTP` | outside | act inside other programs; for some a key does the same (scrolling, IME) | 15 |
| `&LoadSetting`, `&MayuDialog`, `&DescribeBindings`, `&InvestigateCommand`, `&WindowIdentify`, `def option KL-` | outside | belong to yamy; keyrx has its own CLI and app | 3 |

### Measured: share of the statements in the samples

Statements that change a key (`key`, `def subst`, `mod`, `event`), by the hardest thing each needs:

| Files | Statements | direct | branch | new | outside |
|---|---:|---:|---:|---:|---:|
| **default, dot, emacsedit** | 351 | 15 (4 %) | 23 (7 %) | 284 (81 %) | 29 (8 %) |
| 104on109, 109on104 | 48 | 10 (21 %) | 0 | 38 (79 %) | 0 |
| 104, 109, workaround | 24 | 17 (71 %) | 3 (12 %) | 4 (17 %) | 0 |
| contrib (dvorak three times, keitai, ax, 98x1, 109onAX) | 491 | 105 (21 %) | 0 | 386 (79 %) | 0 |

With all statements (`if`, `def key`, `keymap` ...) the first row is 513: 114, 71, 298, 30; the keyboard files are 98 % direct (563 of 573).

**Method.** A throw-away Python script read the yamy originals as CP932, split them into tokens by the prefix list of
`setting.cpp:1426-1441`, joined lines ending in `\`, and gave each statement the set of features it needs, with `$keyseq` replaced
by its content. Both sides of every `if` count. Rules in a keymap used by a window need `app`, in one reached only by `&Prefix`
need `prefix`. Checked: 351 statements and 62 `if` lines agree with a plain `grep`; all of "direct", "branch" and "outside" were
read. **Limits:** a share of lines is not a share of use, and these are samples by mayu's author, not the owner's file.

## D. The way over

`keyrx-migrate yamy FILE [-D SYMBOL]... [--encoding NAME] --out new.toml`

**TOML, not Rhai.** The app can edit it, every problem has a line, and nothing of a `.mayu` file runs while typing: `if`, `include`,
`keyseq` and parents are settled at load. A script would keep names like `$kill-word`, but close the app's editor for the person
who just arrived. Comments keep the names of the keymaps.

- **Parents without copies:** one block per keymap, whose `app` list holds the patterns of all windows that inherit it.
  Children are written before parents and later windows before earlier ones, since keyrx tries equal rules in file order.
- **Order in one keymap:** in yamy the *later* line wins (`keymap.cpp:239-248`), in keyrx the more specific, then the
  earlier. The converter reverses, and reports pairs where "specific first" changes the result.
- **Prefix keymaps:** `C-X = { next_layer = "EmacsC-X" }`, its rules under `layer = "EmacsC-X"` (names are not decided).
- **Includes:** looked for beside FILE, then in folders given with `-I`; a missing one is an error with its line.
  **Symbols:** from `-D`, or from `yamy.ini` if given; the report says which unknown symbol switched off how many lines.
- **Character sets:** UTF-16 by its mark; then strict UTF-8, then CP932 (Shift_JIS). yamy tries CP932 *before* UTF-8
  (`setting.cpp:1306-1402`), so if both fit, the report says which was taken. Decode before looking at `\`: 表 and ソ end in
  that byte in CP932. The file's ending (`.mayu`, `.yamy`) means nothing.
- **The original** is opened for reading only; an existing output file is not replaced.

**The report has one entry per statement**, and a test counts them: entries = statements, or the program fails. Exit code 0 only if
nothing is "not possible"; `--json` for the app, which shows the same list. With invented numbers:

```
taken over           212   my.mayu:7    key *CapsLock = *LControl
taken over, differs   31   my.mayu:14   Space as Shift: a hold needs the next key released, or 200 ms; yamy needs neither
not possible          18   my.mayu:80   &PostMessage: keyrx does not send messages into other programs; try PageUp
switched off          40   my.mayu:9    symbol MAP-ESCAPE-TO-META is not defined
```

### How it is tested without the owner's yamy

| Test | Finds | Outside judge? |
|---|---|---|
| Small own interpreter of `.mayu` meaning, against converter + engine, with made-up files and typing (like `keyrx-migrate fuzz`) | slips of the converter | **no**: same reader, same misreadings |
| nyamy's reader: its tests can print a compiled file (N `tests/scripter/setting_dump.h`); compare with what ours understood | misreadings of the format | yes, for reading; must be built on Windows |
| **The real yamy and nyamy, fed with the same typing**, sent keys written down by a small hook program | misreadings of behaviour | **yes, the one that counts** |

yamy ignores injected keys, so it needs *hardware* keys: a Windows virtual machine whose keyboard QEMU types on, or the Wine
container of the probe (`next/os-windows-probe/tools/wine`) with a pretend X keyboard. Whether yamy in Wine takes such keys as real
is **not tried**: the first experiment. Recordings then stay as test files, so CI needs no yamy. Pass: 0 differences that the report
did not announce, on the samples and 1,000 made-up files; and one rule broken on purpose must be found.

The program and not its manual, because they differ: `keymap2` without a default means "undefined" in the manual and "ask the
parent" in the code (`setting.cpp:651-658`, the second `if` repeats the first).

## E. What is missing, in order

Cumulative share of the 351 statements in default, dot and emacsedit that can then be taken over (# = 2 %):

```
today                                4 % ##
+ app, with window classes          11 % #####
+ 1 held modifiers                  40 % ####################
+ 2 combinations in a row           41 % ####################
+ 3 prefix keymaps                  62 % ###############################
+ 4 window actions                  76 % ######################################
+ 5 mouse out                       81 % ########################################
+ 6 count, pause                    88 % ############################################
+ 7 press/release, lock keys        89 % #############################################
```

| | Feature | Where, rough size (new lines, guessed) | Notes |
|---|---|---|---|
| 0 | class path and title for `app` | host, 150-250 | the branch's rule is ready, no host calls it yet |
| **1** | **held modifiers**: condition `held = ["Ctrl"]` or `["!Ctrl"]`, and the output without them | engine 250-400, config, words | most value, also for people who never saw yamy. `"LCtrl+A"` is already a *chord*, so it needs another spelling. Letting go of Alt or Win alone opens a menu; yamy taps Shift in between (`engine.cpp:370-385`) |
| 2, 3 | combinations in a sequence; prefix: a layer until the next key | engine 200-350 | `type = ["LCtrl+LShift+Right", "LCtrl+X"]`; what ends it besides a key (Esc, time, focus) is to be decided. With 1 this **is** Emacs mode |
| 3b | exact SandS: "decides on press", no limit | engine 50-100 | 4 statements here, but a well known habit; the engine design names it already |
| 4-7 | window actions, mouse out (host 300-400); count, pause, press/release, lock keys, starting programs (350-550) | engine and host | the engine only says "do action NAME"; `IC-` stays open |

After 1 to 3 a person who uses yamy for Emacs keys can move. The converter and the interpreter come with step 1, about 1,000 to
1,500 lines in `next/migrate`; the report is useful even before the features exist: it says what is missing for *this* user.

**Starting programs** makes a profile from the internet as dangerous as a program. So the profile holds only a *name*
(`run = "editor"`); what it means stands in a file of this computer that no import, script or converter fills; program and arguments
as a list, no shell; the first use of a name asks, and again when the entry changed; never with administrator rights, even if keyrx
has them. The converter lists every `&ShellExecute` under "not possible" with its command, and starts nothing.

## F. Questions for the owner

1. **May keyrx stand by whenever yamy runs, so that only one of them works at a time?** Recommended: yes; both together only by a
   clear word of yours, and keyrx never ends or changes yamy.
2. **Held modifiers, combinations and prefix keymaps before window actions and starting programs?** Recommended: yes. They bring the
   sample from 11 % to 62 % and help everybody.
3. **When the converter exists, will you run it on your file yourself and tell us only the numbers of its report?** Recommended: yes.
   It runs on your PC, sends nothing, and its counts decide the order above better than any sample.

**State:** proposal only. Next: the Wine experiment, then step 1. Not checked: everything on Windows, program names of
other tools, the owner's version of yamy, licence and cost of a Windows machine for tests.
