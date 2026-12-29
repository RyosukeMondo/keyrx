// What the reader of a settings file says is wrong, in Japanese. The reader
// speaks English, for the command line, too; the words of the file stay as they
// are written there. `tests/unit/problems.test.ts` breaks a file in thousands
// of ways and wants an answer here for each.

type Say = string | ((...parts: string[]) => string);

const FORMS = 'キー（"Escape"）、組み合わせ（"LCtrl+C"）、または { tap, hold か hold_layer }・{ layer }・{ toggle }・{ once }・{ type } のどれか';

/** What the file expects at a place, as the reader names it. */
const THINGS: Record<string, string> = {
  'a new line': '改行', newline: '改行', nothing: '', month: '月', key: '名前', value: '値', digits: '数字', numbers: '数字', letters: '文字', characters: '文字',
  'basic string': '" " で囲んだ文字', 'literal string': "' ' で囲んだ文字", 'multi-line basic string': '""" """ で囲んだ文字',
  'multi-line literal string': "''' ''' で囲んだ文字", 'unicode hexadecimal value': '16進数の文字番号',
  'non-double-quote visible characters': '" 以外の文字', 'non-single-quote visible characters': "' 以外の文字",
  'non-single-quote characters': "' 以外の文字", 'printable characters': '目に見える文字',
};

/** Mistakes in how the file is written: `next/config/src/syntax.rs`. */
const WRITTEN: Record<string, string> = {
  'cannot recurse further; max recursion depth met': '括弧の中の括弧が深すぎます',
  'carriage return must be followed by newline': '改行の文字が正しくありません',
  'extra `=`': '「=」が余分です',
  'extra assignment between key-value pairs': '「=」が余分です',
  'extra comma in array': '[ ] の中の「,」が余分です',
  'extra comma in inline table': '{ } の中の「,」が余分です',
  'integers with a radix cannot be signed': 'この書き方の数には「+」「-」を付けられません',
  'invalid comment character': '注釈に使えない文字があります',
  'invalid inline table element': '{ } の中に、読めないものがあります',
  'invalid key-value pair': '「名前 = 値」の形になっていません',
  'invalid unquoted key': '「=」の左の名前に、使えない文字があります。" " で囲んでください',
  'invalid value': '「=」の右の値が読めません',
  'keys cannot be multi-line basic strings': '「=」の左の名前は、1行で書きます',
  'keys cannot be multi-line literal strings': '「=」の左の名前は、1行で書きます',
  'key with no value': '名前だけで、「= 値」がありません',
  '`_` may only go between digits': '「_」は数字の間にだけ書けます',
  'missing array opening': '「[」がありません',
  'missing assignment between key-value pairs': '名前と値の間に「=」がありません',
  'missing comma between array elements': '[ ] の中で、「,」がぬけています',
  'missing comma between key-value pairs': '{ } の中で、「,」がぬけています',
  'missing comment start': '注釈の始まりの「#」がありません',
  'missing escaped value': '「\\」のあとの文字がありません',
  'missing inline table opening': '「{」がありません',
  'missing key for inline table element': '{ } の中で、「=」の左の名前がありません',
  'missing opening quote': '始まりの引用符がありません',
  'missing table open': '「[」がありません',
  'missing value': '値がありません',
  'missing value for key': '「=」の右に値がありません',
  'radix must be lowercase': '「0x」などの文字は、小文字で書きます',
  'redundant integer number prefix': '数の前の印が余分です',
  'redundant numeric sign': '数の「+」「-」が余分です',
  'string values must be quoted': '「=」の右の文字は、" " で囲みます',
  'too few unicode value digits': '文字番号の桁が足りません',
  'unclosed array': '「[」に対する「]」がありません',
  'unclosed array table': '「[[」に対する「]]」がありません',
  'unclosed inline table': '「{」に対する「}」がありません',
  'unclosed table': '「[」に対する「]」がありません',
  'unexpected content': 'ここに書けないものがあります',
  'unexpected content between comment and newline': '注釈のあとに、書けないものがあります',
  'unexpected `=` in array': '[ ] の中に「=」は書けません',
  'unexpected key or value': 'ここに書けない名前か値があります。改行がぬけているかもしれません',
  'unexpected leading zero': '数の先頭の 0 が余分です',
  'unexpected sign': 'ここに「+」「-」は書けません',
  'unquoted keys cannot be empty': '「=」の左に名前がありません',
  'invalid escape sequence': '「\\」のあとに書けない文字があります。「\\」そのものは「\\\\」と書きます',
  'invalid basic string': '" " の中に使えない文字があるか、終わりの「"」がありません',
  'invalid literal string': "' ' の中に使えない文字があるか、終わりの「'」がありません",
  'invalid multi-line basic string': '""" """ の中に使えない文字があるか、終わりの「"""」がありません',
  'invalid multi-line literal string': "''' ''' の中に使えない文字があるか、終わりの「'''」がありません",
  'invalid string': '文字の書き方が正しくありません',
  'invalid key': '「=」の左の名前が正しくありません',
  'invalid table': '[ ] の行が正しくありません',
  'invalid boolean': '「=」の右の値が読めません。文字は " " で囲みます',
  'invalid date-time': '日付としては読めません。文字は " " で囲みます',
  'invalid date': '日付としては読めません。文字は " " で囲みます',
  ...Object.fromEntries(['mantissa', 'fraction', 'float', 'exponent', 'integer number', 'octal number', 'binary number', 'hexadecimal number'].map((what) => [`invalid ${what}`, '数の書き方が正しくありません'])),
  'duplicate key': '同じ名前が、前にもあります',
  'floating-point number overflowed': '数が大きすぎます',
  'integer number overflowed': '数が大きすぎます',
  'recursion limit': '括弧の中の括弧が深すぎます',
};

const near = (hint: string | undefined) => {
  const name = hint && /did you mean "(.*)"\?$/.exec(hint)?.[1];
  return name ? `。「${name}」のことですか？` : '';
};

const SAID: [RegExp, Say][] = [
  // action.rs
  [/^there is no key "(.*)"; it is called "(.*)" here$/, (name, ours) => `「${name}」というキーはありません。ここでは「${ours}」と書きます`],
  [/^there is no key "(.*?)"(; did you mean .*)?$/, (name, hint) => `「${name}」というキーはありません${near(hint)}`],
  [/^there is no key$/, '「=」の左にキーがありません'],
  [/^"(.*)" is a combination; only one key can stand here$/, (name) => `「${name}」は組み合わせです。ここに書けるキーはひとつだけです`],
  [/^expected a key \("Escape"\), a combination /, `「=」の右に書けるのは、${FORMS}です`],
  [/^"(.*)" is twice in it; to type/, (name) => `「${name}」が2回あります。いくつかのキーを順に打つには { type = [...] } と書きます`],
  [/^"(.*)" cannot be the name of a layer:/, (name) => `「${name}」は layer の名前にできません。先頭の「!」と、前後の空白は使えません`],
  [/^"once" takes a modifier: (.*)$/, (list) => `"once" に書けるのは、修飾キー（${list.replace(' or ', ', ')}）だけです`],
  [/^"type" takes a list of keys$/, '"type" には、キーを [ ] に並べて書きます'],
  [/^"typing" is /, '"typing" に書けるのは "decides"、"at_once"、"ignored"、"other_hand" のどれかです'],
  [/^only "!Shift\+" can stand in front of a key,/, '「!」でキーの前に書けるのは "!Shift+" だけです。そのキーは Shift を外して送ります'],
  [/^"(.*)" asks for Shift and for no Shift$/, (text) => `「${text}」は、Shift を付けることと外すことの両方を求めています`],
  [/^"(.*)" does not go with "(.*)"; (.*)$/, (other, kind, hint) => {
    const these = /^these do: (.*)$/.exec(hint)?.[1];
    return `「${other}」は「${kind}」と一緒に書けません${these ? `。書けるのは ${these} です` : near(hint)}`;
  }],
  [/^"(.*)" takes a name in quotes$/, (name) => `"${name}" には、" " で囲んだ名前を書きます`],
  [/^"(.*)" takes milliseconds, 0 to 65535, or "never"$/, (name) => `"${name}" には、0 から 65535 までのミリ秒か "never" を書きます`],
  [/^"(.*)" takes milliseconds, 0 to 65535$/, (name) => `"${name}" には、0 から 65535 までのミリ秒を書きます`],
  // check.rs
  [/^line (\d+) already says what (.*) does then$/, (line, keys) => `同じ場合の「${keys}」の働きは、${line}行目にもう書いてあります`],
  [/^(.*) is twice in the chord (.*)$/, (key, keys) => `一緒に押すキー「${keys}」に、「${key}」が2回あります`],
  [/^a chord has at most (\d+) keys$/, (most) => `一緒に押すキーは、${most}個までです`],
  [/^(.*) is a chord, which cannot be tapped/, (keys) => `「${keys}」のように一緒に押すキーには、「軽く押すと・押し続けると」と「次のキーにだけ効く」は使えません。キーを送る、順に打つ、layer と toggle は使えます`],
  [/^0 ms for chords leaves no time to press (.*) together$/, (keys) => `chord_within が 0 なので、「${keys}」を一緒に押す時間がありません`],
  // layers.rs
  [/^no key switches on layer "(.*?)"(; did you mean .*)?$/, (name, hint) => `layer「${name}」に切り替えるキーがありません${near(hint)}`],
  // notes.rs
  [/^layer "(.*)" is only switched on by keys on that layer, so never$/, (name) => `layer「${name}」に切り替えるキーが、その layer の中にしかないので、入れません`],
  [/^no rule is for layer "(.*)", so switching it does nothing$/, (name) => `layer「${name}」にはルールがないので、切り替えても何も変わりません`],
  [/^no key switches on layer "(.*)", so it is always off$/, (name) => `layer「${name}」に切り替えるキーがないので、いつもオフです`],
  [/^all conditions must hold at once, and these never do$/, '条件は全部がそろった時だけ働きますが、この条件がそろうことはありません'],
  [/^this key belongs to neither hand,/, 'このキーはどちらの手のキーでもないので、typing = "other_hand" は "decides" と同じです'],
  [/^after = 0 is a hold at once,/, 'after = 0 では、押してすぐ「押し続け」になるので、軽く押した時の働きは使えません'],
  [/^without a tap key, pause means/, '軽く押した時のキー（tap）がないので、pause があると、続けて打っている途中では何も起きません'],
  [/^after = 0 is never a tap,/, 'after = 0 では、軽く押したことにならないので、次のキーに効きません'],
  [/^no key has typing = "other_hand",/, 'typing = "other_hand" を使うキーがないので、どちらの手で打つか（hands）を書いても何も変わりません'],
  [/^(.*) is also the beginning of (.*) \(line (\d+)\), so it comes up to (\d+) ms/, (short, long, line, ms) => `「${short}」は「${long}」（${line}行目）の一部でもあるので、最初のキーから最大 ${ms} ミリ秒おくれて働きます`],
  // next/os-windows: why rules for one keyboard are off
  [/^Windows does not say which keyboard a key is from;/, 'Windows は、どのキーボードのキーかを教えません。キーボードごとのルールには、追加のドライバーが要ります。ほかは全部使えます。'],
  [/^the driver that says which keyboard a key is from is there, but it marks no keyboard;/, 'どのキーボードのキーかを教えるドライバーはありますが、どのキーボードにも印を付けていません。ほかは全部使えます。'],
  [/^two keyboards have the same number,/, '2台のキーボードの番号が同じなので、どちらのキーか決められません。'],
  // next/os-linux, next/os-windows: what they say of the program in front without a kind
  [/^this is no desktop session:/, 'デスクトップのセッションではありません（WAYLAND_DISPLAY も DISPLAY もありません）。'],
  [/^(Wayland|X11) \((.*?)\): (.*)$/, (desktop, name, why) => problemInJapanese(why) ?? `${desktop}（${name}）に聞けませんでした: ${why}`],
  // next/os-macos: why keys are not changed, or not for one keyboard
  [/^macOS did not say which keyboard the latest key came from,/, 'macOS が、最後のキーがどのキーボードのものかを教えなかったので、そのキーには、すべてのキーボード用のルールだけが働きます。'],
  [/^macOS does not allow keyrx to change keys yet:/, 'macOS がまだ許可していません。「システム設定」→「プライバシーとセキュリティ」→「アクセシビリティ」で keyrx をオンにすると、ひとりでに動き始めます。'],
  // next/os-macos/src/os.rs
  [/^macOS did not say which keyboard the latest key came from, /, '最後のキーがどのキーボードのものかを、macOS が知らせませんでした。すべてのキーボードのルールだけが働きます'],
  [/^macOS did not say which keyboard the latest key came from; /, '最後のキーがどのキーボードのものかを、macOS が知らせませんでした。ひとつのキーボードだけのルールと、caps lock が働かないことがあります'],
  [/^macOS had switched the keyboard tap off, and it was switched on again \((\d+) times\)$/, (times) => `macOS が keyrx への入力を止めたので、つなぎ直しました（${times}回）`],
  // syntax.rs
  [/^the text that begins here with three quotation marks never ends$/, 'ここで始まる、3つの引用符で囲んだ文字列が、終わっていません'],
  // parse.rs
  [/^a file has at most (\d+) (.*); the rest is not read$/, (most, what) => `ひとつのファイルに書けるのは、${({ 'rules and conditions': 'ルールと条件を合わせて', layers: 'layer は', '[[keyboard]]': '[[keyboard]] は' })[what] ?? `${what} は`} ${most}個までです。残りは読んでいません`],
  [/^unknown setting "(.*?)"; expected (.*)$/, (name, all) => `「${name}」という項目はありません。書けるのは ${all} です`],
  [/^unknown setting "(.*?)"(; did you mean .*)$/, (name, hint) => `「${name}」という項目はありません${near(hint)}`],
  [/^the file must say version = 1$/, 'ファイルのはじめに version = 1 と書きます'],
  [/^write \[\[keyboard\]\] with two brackets/, '[[keyboard]] は、括弧を2つずつ付けて書きます'],
  [/^there is no \[\[keyboard\]\]$/, '[[keyboard]] がありません'],
  [/^this \[\[keyboard\]\] is never used: the one in line (\d+) /, (line) => `この [[keyboard]] は使われません。${line}行目のものが、同じキーボードに先に当てはまります。範囲のせまい名前を先に書いてください`],
  [/^"match" takes a keyboard name in quotes$/, '"match" には、" " で囲んだキーボードの名前を書きます'],
  [/^this \[\[keyboard\.when\]\] has no \[keyboard\.when\.keys\]$/, 'この [[keyboard.when]] には [keyboard.when.keys] がありません'],
  [/^write conditions as \[\[keyboard\.when\]\]$/, '条件は [[keyboard.when]] と書きます'],
  [/^"hands" is a table: /, '"hands" は left = ["B"] のように書きます。ほかに right と either があります'],
  [/^(.*) is given a hand twice$/, (name) => `「${name}」を打つ手が、2回書いてあります`],
  [/^"keys" is a table of Key = action$/, '"keys" には「キー = 働き」を並べて書きます'],
  [/^write it in one line: ([^]*) = \{ \.\.\. \}$/, (name) => `1行で「${name} = { ... }」と書きます`],
  [/^"exact_modifiers" is true or false$/, '"exact_modifiers" に書けるのは true か false です'],
  [/^"held" takes Shift, Ctrl, Alt or Meta,/, '"held" に書けるのは Shift、Ctrl、Alt、Meta です。"!Shift" は押していない時です'],
  [/^"ime" is true or false$/, '"ime" に書けるのは true か false です'],
  [/^"(.*)" is not a language tag such as /, (tag) => `「${tag}」は言語の印ではありません。"ja" や "en-US" のように書きます`],
  [/^"device" takes one name;/, '"device" に書ける名前はひとつです。キーボードごとに [[keyboard.when]] を分けて書いてください'],
  [/^\[\[keyboard\.when\]\] needs a condition,/, '[[keyboard.when]] には条件が要ります。例: layer = "nav"'],
  [/^"!" needs the name of an application/, '「!」のあとには、アプリの名前が要ります'],
  [/^"(.*)" takes at most (\d+) names$/, (setting, most) => `"${setting}" に書ける名前は、${most}個までです`],
  [/^"(.*)" takes a name or a list of names$/, (setting) => `"${setting}" には、名前か、名前を [ ] に並べたものを書きます`],
];

function writing(message: string): string | null {
  const [, what = message, expected] = /^(.*?), expected (.*)$/.exec(message) ?? [];
  const said = WRITTEN[what];
  if (said === undefined) return null;
  if (expected === undefined) return said;
  const names = expected.split(', ').map((name) => /^`(.*)`$/.exec(name)?.[1] ?? THINGS[name] ?? '').filter(Boolean);
  if (!names.length) return said;
  return `${said}（ここに書けるもの: ${[...new Set(names)].join(' ')}）`;
}

/** `null`: there are no words for it here. */
export function problemInJapanese(message: string): string | null {
  for (const [pattern, say] of SAID) {
    // A name can have a new line in it.
    const found = new RegExp(pattern, 's').exec(message);
    if (found) return typeof say === 'string' ? say : say(...found.slice(1));
  }
  return writing(message);
}
