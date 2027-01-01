// The texts of the dialogs and the frame in Japanese; `ja.ts` has the rest.
import { leftOf } from '../model/time.ts';
import { withoutJa as without } from './without.ts';

/** What was typed under other rules before is in files beside it. */
const files = (where: string, before: number) => (before ? `${where}（ルールが変わる前の分は、同じ場所の別のファイル ${before}個）` : where);

export const jaMore = {
  chords: {
    title: '一緒に押すルール',
    within: (ms: number) => `最初のキーから ${ms} ミリ秒以内に全部を押した時に働きます。`,
    mark: '同時',
    make: 'ほかのキーと一緒に押すルールを作る',
    makeAny: '2つ以上のキーを一緒に押すルールを作る',
    gather: '一緒に押すキーを選ぶ',
    lead: '実物のキーを1つずつ（または一緒に）押すか、絵のキーをクリックします。2個から 10個まで選べます。',
    chosen: '選んだキー',
    leave: (key: string) => `${key} を外す`,
    tooFew: 'あと1つ以上選んでください。',
    exists: (keys: string) => `${keys} には、もうルールがあります。`,
    openIt: 'そのルールを開く',
    decide: 'このキーに決める',
    change: '一緒に押すキーを変える',
    remove: 'このルールを消す',
    noHold: '「軽く／押し続け」と「次の1キーだけ」は、1つのキーだけのルールで使えます。',
    time: '全部を押し終えるまでの時間',
    price: (keys: string[], ms: number) => `その代わり、${keys.join('・')} は、1つだけ押した時も、残りのキーを最大 ${ms} ミリ秒待ってから届きます（早く離せば、その時に届きます）。`,
    longer: (keys: string, others: string[], ms: number) => `${others.join('、')} のルールもあるので、${keys} を押し終えても、最大 ${ms} ミリ秒まで続きのキーを待ちます。`,
    all: (n: number) => `この時間は、この割り当ての、一緒に押すルール ${n}個すべてに使われます。`,
    late: (keys: string, gap: number, within: number) => `${keys} は、押し終えるまでに ${gap} ミリ秒かかり、同時押しになりませんでした（境目は ${within} ミリ秒）。一緒に押したつもりなら、こう変えられます。`,
    rolled: (keys: string, gap: number) => `${keys} は、${gap} ミリ秒で押し終えたので、同時押しになりました。続けて打ったつもりなら、こう変えられます。`,
    setTo: (ms: number) => `押し終えるまでの時間を ${ms} ミリ秒にする`,
    priceMore: (keys: string, ms: number) => `続けて打ったつもりの ${keys} も、${ms} ミリ秒以内なら同時押しになります。1つだけ押した時も、最大 ${ms} ミリ秒待ってから届きます`,
    priceLess: (keys: string, ms: number) => `${keys} を ${ms} ミリ秒以内に押し終えないと、同時押しになりません`,
    changed: (ms: number) => `一緒に押すルールの、押し終えるまでの時間: ${ms} ミリ秒`,
    was: (ms: number) => `← ${ms} ミリ秒`,
  },

  demo: {
    title: 'これはお試し版です',
    points: [
      '本物のキーボードは変わりません。変えたルールは、このページの中だけで働きます。',
      '設定ファイルも、お試し用に作ったものです。',
      '記録は、このページの中で打ったキーだけです。「えらぶ」「ためす」の欄で打ったキーは入りません。',
      '「ファイルを開く」では、エディタの代わりに中身だけを見せます。',
      '困った時のキー（非常キー）は、ここでは動きません。',
    ],
    keeps: 'ページを読み込み直しても、反映して使い続けたルールは、このタブの中に残ります。',
    keepsNot: 'このブラウザーでは保存できないので、ページを読み込み直すと、はじめに戻ります。',
  },

  record: {
    off: '記録: していません',
    start: '記録を始める',
    on: '記録中',
    /** How long it still goes on. */
    left: (seconds: number) => {
      const left = leftOf(seconds);
      return 'minutes' in left ? `あと${left.minutes}分` : `あと${left.seconds}秒`;
    },
    onNote: (n: number, left: string) => `打ったキーを、このパソコンのメモリにだけ残しています（${n}キー、長くて${left}）`,
    onNoteSaved: (n: number, left: string, where: string, before: number) => `打ったキーをメモリに残しています（${n}キー、長くて${left}）。保存した時までの分は、ファイル ${files(where, before)} にもあります`,
    /** It was not begun here: what it has can only be read there. */
    others: (program: string) => `${program || 'ほかのプログラム'} が、打ったキーを記録しています`,
    stopOther: 'その記録を止めて消す',
    because: { time: '10分たったので、', away: '画面がロックされたか、使う人が替わったので、', stopped: '', asked: '' },
    erased: '記録を止めて、メモリと「ためす」から消しました',
    fileStays: (where: string, before: number) => `。保存したファイル ${files(where, before)} は残っています`,
    /** Rules that ran when these keys were typed; null: there were none. */
    judged: (name: string | null, again: boolean) => `${again ? 'ここでルールが変わりました。ここから' : ''}${name === null ? 'ルールなし' : `「${name}」のルール`}で判定`,
    stop: '止めて消す',
    save: 'ファイルに保存…',
    lead: '「さっきの打ち間違いはなぜ？」を調べるために、これから打つキーを覚えておきます。',
    what: '残すもの',
    /** What the service sees, and what a page sees. */
    whatOf: {
      host: 'どのキーを、いつ押して、いつ離したか。文字のキーも、ほかのアプリで打ったキーも入ります。この画面の「えらぶ」「ためす」の欄で打ったキーは入りません。',
      lab: 'どのキーを、いつ押して、いつ離したか。文字のキーも入ります。お試し版では、このページの中で打ったキーだけです。「えらぶ」「ためす」の欄で打ったキーは入りません。',
    },
    facts: [
      ['残す場所', 'このパソコンのメモリだけです。ファイルに書いたり、インターネットに送ったりしません。「ファイルに保存」を選んだ時だけ、ファイルになります。'],
      ['残す長さ', '新しい方から約2分ぶんです。それより古いものは、順に消えます。始めてから10分たつと記録は終わり、全部消えます。終わる3分前から、もう10分に延ばせます。'],
      ['消し方', '「止めて消す」か、キーボードの Pause キーを押すと、すぐに全部消えます。この画面を閉じた時と、keyrx を一時停止した時も、全部消えます。ルールを変えても消えません。'],
    ] as [string, string][],
    warning: 'パスワードも、ほかの文字と同じように残ります。打つ前に止めてください。',
    startTitle: '打ったキーの記録を始める',
    next: 'このあと、本人が始めたことを確かめるために、キーボードのキーを2つ、一緒に押し続けてもらいます。',
    holdTitle: 'キーボードで確かめます',
    hold: (keys: string[], seconds: number) => `キーボードの ${keys.join(' と ')} を、一緒に${seconds}秒押し続けてください。記録が始まると、この窓は閉じます。`,
    holdWhy: '記録を始めるのが、キーボードの前にいる人だと確かめるためです。これが無いと、ほかのプログラムが、知らないうちに記録を始められてしまいます。',
    holdNotice: '記録しようとしているプログラムの名前を、keyrx 本体も画面の通知に出しています。',
    holdLeft: (n: number) => `あと${n}秒待ちます。それまでに押されなければ、記録は始めません。`,
    holdCancel: 'キーボードでは Esc キーでやめられます。',
    /** Why it did not start. */
    refused: {
      time: '2つのキーが押されなかったので、記録は始めていません。',
      away: '画面がロックされていたか、別の人が使っていたので、記録は始めていません。',
      stopped: '待っている間に keyrx が止まったか、設定が変わったので、記録は始めていません。もう一度始められます。',
      busy: 'いまは始められません。別のプログラムが記録しているか、前の確かめが終わらなかったためです。少し待って、もう一度押してください。',
      unknown: '画面がロックされたかを調べる仕組み（logind）がこのパソコンに無いので、記録は始められません。',
      no_keyboard: 'keyrx がいま使っているキーボードが無いので、記録できません。一時停止中なら再開し、そうでなければ、先にルールのある設定を使い始めてください。',
    },
    saveTitle: '記録をファイルに保存する',
    saveLead: '打った文字が分からないように、キーの名前を伏せて保存します。ただし、次のキーだけは名前が残ります（ルールがどう働いたかを調べるのに要るため）。',
    saveNoLetters: '打った文字が分からないように、キーの名前を全部伏せて保存します。',
    saveHand: '伏せたキーも、左右どちらの手のキーかは残ります（「反対の手」のルールがあるため）。',
    saveRhythm: 'いつ打ったか（リズム）も残ります。そこから、打った内容を推測できる場合があります。',
    agree: (keys: string) => `${keys} の名前が残ってよい`,
    saveButton: '保存する',
    saved: (where: string, before: number) => `保存しました: ${files(where, before)}`,
    nothing: 'まだ1キーも記録していません。',
    middle: 'キーを押したまま記録が始まったので、そのキーを離すまでの理由は、違っているかもしれません。',
  },

  renew: {
    button: 'もう10分に延ばす…',
    /** For a screen reader, once. */
    soon: '記録は、あと3分以内に終わります。「もう10分に延ばす」で続けられます。',
    title: '記録をもう10分に延ばす',
    lead: '延ばしても、いま残っているキーはそのままです。',
    hold: (keys: string[], seconds: number) => `キーボードの ${keys.join(' と ')} を、一緒に${seconds}秒押し続けてください。延ばせると、この窓は閉じます。`,
    why: '記録を続けるのが、キーボードの前にいる人だと確かめるためです。',
    wait: (n: number) => `あと${n}秒待ちます。それまでに押されなければ、延ばしません。`,
    else: (left: string) => `延ばさない時は、${left}で記録は終わり、全部消えます。この窓を閉じても、記録は止まりません。`,
    refused: '延ばしていません。すぐにはもう一度できないことがあります。その時は、少し待って押してください。',
    again: 'もう一度',
  },

  profiles: {
    title: '設定を選ぶ',
    lead: '選ぶと中身を見られます。使い始めるのは「この設定に切り替える」を押した時です。',
    inUse: '使用中',
    script: 'スクリプト',
    changed: '変更あり',
    broken: '直す所あり',
    fresh: '新しい設定を作る',
    freshName: '名前',
    freshMake: '作る',
    badName: '名前には文字・数字・「-」「_」・空白を使えます。同じ名前は使えません。',
  },

  keyboards: {
    title: 'どのキーボードの割り当てか',
    every: 'すべてのキーボード',
    /** When some have rules of their own. */
    rest: '個別設定のないキーボード',
    only: (name: string) => `「${name}」だけ`,
    rules: (n: number) => `ルール ${n}個`,
    connected: 'つながっているキーボード',
    now: (block: string) => `いま: ${block}の割り当て`,
    nowOther: (profile: string, block: string) => `いま: 設定「${profile}」の、${block}の割り当て`,
    nowNone: (others: string[]) => (others.length ? `いま: どの割り当ても使わず、${without(others)}` : 'いま: どの割り当ても使わず、刻印どおり'),
    nowPrinted: (others: string[]) => (others.length ? `いま: ${without(others)}` : 'いま: 刻印どおり'),
    nowStandingBy: 'いま: keyrx のルールは使っていません（待機中）',
    then: (block: string) => `この画面を反映すると: ${block}の割り当て`,
    thenNone: (others: string[]) => (others.length ? `この画面を反映すると: ${without(others)}` : 'この画面を反映すると: 刻印どおり'),
    changed: '未反映の変更あり',
    none: 'つながっているキーボードはありません。',
    unknown: 'keyrx 本体が答えないので、どのキーボードがつながっているかは分かりません。',
    own: 'このキーボードだけ別にする',
    copies: '「別にする」を押すと、今のルールを写して始めます',
    copiesPicture: '「別にする」を押すと、この画面のルールを写して始めます（未反映の変更も入ります）',
    dropOwn: '別にするのをやめる',
    notTaken: 'keyrx はこのキーボードを使っていません',
  },

  script: {
    readOnly: (file: string) => `この設定はスクリプト「${file}」が作っています。ここでは見るだけで、変えられません。`,
    open: (line: number) => `スクリプトの ${line}行目を開く`,
    openFile: 'スクリプトを開く',
    openList: (key: string, line: number) => `「${key}」が書いてある ${line}行目を開く`,
    inList: (key: string, line: number) => `（「${key}」は ${line}行目）`,
    where: (file: string, line: number) => (file ? `${file} の ${line}行目` : `${line}行目`),
    opened: 'エディタで開きました。保存すると、ここに読み込み直します',
    shown: 'お試し版なので、ファイルの中身を見せました',
    copy: '変えられる写しを作る（TOML）…',
    copyTitle: '変えられる写しを作る',
    copyLead: (from: string, to: string) => `「${from}」の結果を、ここで変えられる新しい設定「${to}」に写します。`,
    copyPoints: [
      'くり返しや変数は、結果が1行ずつ書き出されます。',
      '2つのファイルは、もうつながりません。スクリプトを直しても、写しは変わりません。',
    ],
    copyUsing: (name: string) => `使う設定は「${name}」のまま変わりません。写しを使うには、あとで切り替えます。`,
    copyNone: '写しは、まだ使い始めません。使うには、あとで切り替えます。',
    copyMake: '写しを作る',
    copied: (name: string) => `「${name}」を作りました`,
    stillUsed: (name: string) => `。使っている設定は、まだ「${name}」です`,
  },

  /** What the system does not let keyrx do. */
  notices: {
    /** In front of a sentence of the service. */
    service: 'keyrx 本体から:',
    failed: (name: string) => `keyrx は、キーボード「${name}」を使えません。`,
    full: 'keyrx 本体は動いていますが、つながっているプログラムの数がいっぱいで、この画面には何も知らせてくれません。使っていない keyrx の画面や keyrx コマンドを閉じると、この画面はひとりでにつながります。',
    stuck: (keys: string[]) => `キーボードの本物の ${keys.join('、')} を一度押して離してください。Windows の中で押されたままです。`,
    /** Empty: nobody knows which program. */
    hidden: (by: string) => `${by || 'あるプログラム'}がパスワードなどの入力を守っているので、macOS は keyrx にキーを渡しません。いまは、どのキーも刻印どおりです。何も入力していないのに続く時は、${by || 'そのプログラム'}を終了して開き直してください。`,
    off: (match: string, rules: number, at: string | null) => `「${match}」だけのルール ${rules}個${at === null ? '' : `（${at}）`}は、いま働きません:`,
    offline: 'keyrx 本体が答えません。この画面は、ひとりでに1秒ごとにつなぎ直しています。ここでの変更は残ります。続く時は、keyrx 本体が止まっています。Linux では、端末で「systemctl status keyrx@ユーザー名」と打つと理由が分かり、status を start にすると始まります。Windows では、端末で「keyrx run」と打つと始まります。',
    lines: (file: string, from: number, to: number) => (from === to ? `${file} ${from}行目` : `${file} ${from}〜${to}行目`),
  },

  problems: {
    title: (n: number) => `この設定には直す所が ${n}つあり、使えません`,
    others: (name: string) => `直すまで使えません。キーボードは、設定「${name}」で動いています。`,
    itself: 'キーボードは、直す前に読んだこの設定のルールで動いています。',
    printed: (others: string[]) => `直すまで使えません。いまは、${without(others)}${others.length ? '' : 'です'}。`,
    standingBy: '直すまで使えません。keyrx は、キーを変えるほかのプログラムが動いているので待機中です。',
    noKeyboard: '直すまで使えません。いま keyrx が使えるキーボードはありません。',
    draftStays: (n: number) => `この画面で変えて、まだ反映していない所 ${n}件は、残っています。ファイルを直すと、また出ます。`,
    where: (file: string, line: number) => (line ? `${file} ${line}行目` : file),
    open: 'エディタで開く',
    notes: '気になる所',
  },

  demoEditor: (file: string) => `${file}（お試し版: ここでは見るだけ）`,

  inspect: {
    refresh: '実効配列を更新',
    reopen: '配列を取得できません。サービスの状態を確認し、K から開き直してください。',
    freshness: '表示日時は配列の取得時刻です。3分以上更新しなかった場合は K から開き直してください。',
    open: '実効配列を見る',
    unavailable: '実効配列を取得できません。',
    count: (n: number) => `${n} ルール`,
    help: '取得時点の割り当てです。図のキーを選ぶと条件ごとに比較できます。',
    compare: (key: string) => `${key} の割り当てを比較`,
    key: 'キー',
    assignment: '割り当て',
    all: '一覧に戻る',
    file: '配列ファイルを開く',
    invalid: 'このファイルを読めません。keyrx rules の出力か TOML を選んでください。',
    choose: '「配列ファイルを開く」で TOML または keyrx rules の出力を選んでください。ファイルはこの画面内だけで読み込みます。',
    snapshot: '配列の確認（閲覧専用）',
  },
  look: { title: '表示', language: '言葉', theme: '明るさ', auto: 'パソコンに合わせる', light: '明るい', dark: '暗い', layout: 'キーボードの絵', jis: '日本語（JIS）', us: '英語（US）', mac: 'Mac の日本語（JIS）', macus: 'Mac の英語（US）' },

  foot: {
    trouble: '困った時',
    emergency: (combo: string, single: string) => `${combo} を一緒に、または ${single} だけ5秒で、いつものキーボードに戻ります`,
    demo: 'お試し版では動きません',
  },
};
