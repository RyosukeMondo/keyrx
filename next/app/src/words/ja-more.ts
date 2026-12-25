// The texts of the dialogs and the frame in Japanese; `ja.ts` has the rest.

export const jaMore = {
  demo: {
    title: 'これは見本です',
    points: [
      '本物のキーボードには反映しません。変えたルールは、このページの中だけで働きます。',
      '設定ファイルも見本です。ページを開き直すと、はじめに戻ります。',
      '記録は、このページの中で打ったキーだけです。',
      '「ファイルを開く」では、エディタの代わりに中身だけを見せます。',
      '困った時のキー（非常キー）は、ここでは動きません。',
    ],
  },

  record: {
    off: '記録: していません',
    start: '記録を始める',
    on: '記録中',
    onNote: (n: number) => `打ったキーを、このパソコンのメモリにだけ残しています（${n}キー）`,
    stop: '止めて消す',
    save: 'ファイルに保存…',
    lead: '「さっきの打ち間違いはなぜ？」を調べるために、これから打つキーを覚えておきます。',
    facts: [
      ['残すもの', 'どのキーを、いつ押して、いつ離したか。文字のキーも、ほかのアプリで打ったキーも入ります。'],
      ['残す場所', 'このパソコンのメモリだけです。ファイルに書いたり、インターネットに送ったりしません。「ファイルに保存」を選んだ時だけ、ファイルになります。'],
      ['残す長さ', '新しい方から約2分ぶんです。それより古いものは、順に消えます。'],
      ['消し方', '「止めて消す」か、キーボードの Pause キーを押すと、すぐに全部消えます。この画面を閉じた時と、一時停止した時も消えます。'],
    ] as [string, string][],
    warning: 'パスワードも、ほかの文字と同じように残ります。打つ前に止めてください。',
    demo: 'この見本では、このページの中で打ったキーだけを残します。',
    startTitle: '打ったキーの記録を始める',
    next: 'このあと、本人が始めたことを確かめるために、キーボードのキーを2つ、一緒に押し続けてもらいます。',
    holdTitle: 'キーボードで確かめます',
    hold: (keys: string[], seconds: number) => `キーボードの ${keys.join(' と ')} を、一緒に${seconds}秒押し続けてください。記録が始まると、この窓は閉じます。`,
    holdWhy: '記録を始めるのが、キーボードの前にいる人だと確かめるためです。これが無いと、ほかのプログラムが、知らないうちに記録を始められてしまいます。',
    holdLeft: (n: number) => `あと${n}秒待ちます。それまでに押されなければ、記録は始めません。`,
    holdCancel: 'キーボードでは Esc キーでやめられます。',
    unconfirmed: '2つのキーが押されなかったので、記録は始めていません。',
    saveTitle: '記録をファイルに保存する',
    saveLead: '打った文字が分からないように、キーの名前を伏せて保存します。ただし、次のキーだけは名前が残ります（ルールがどう働いたかを調べるのに要るため）。',
    saveNoLetters: '打った文字が分からないように、キーの名前を全部伏せて保存します。',
    saveHand: '伏せたキーも、左右どちらの手のキーかは残ります（「反対の手」のルールがあるため）。',
    saveRhythm: 'いつ打ったか（リズム）も残ります。そこから、打った内容を推測できる場合があります。',
    agree: (keys: string) => `${keys} の名前が残ってよい`,
    saveButton: '保存する',
    saved: (where: string) => `保存しました: ${where}`,
    nothing: 'まだ1キーも記録していません。',
    middle: 'キーを押したまま記録が始まったので、そのキーを離すまでの理由は、違っているかもしれません。',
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
    uses: (block: string) => `${block}の割り当てを使います`,
    none: 'つながっているキーボードはありません。',
    own: 'このキーボードだけ別にする',
    copies: (from: string) => `${from}の割り当てを写します`,
    noneFits: 'どの割り当ても使いません。キーは刻印どおりです',
    dropOwn: '別にするのをやめる',
    notTaken: 'keyrx はこのキーボードを使っていません',
  },

  script: {
    readOnly: (file: string) => `この設定はスクリプト「${file}」が作っています。ここでは見るだけで、変えられません。`,
    open: (line: number) => `スクリプトの ${line}行目を開く`,
    openFile: 'スクリプトを開く',
    where: (file: string, line: number) => (file ? `${file} の ${line}行目` : `${line}行目`),
    opened: 'エディタで開きました。保存すると、ここに読み込み直します',
    shown: '見本なので、ファイルの中身を見せました',
    copy: '変えられる写しを作る（TOML）…',
    copyTitle: '変えられる写しを作る',
    copyLead: (from: string, to: string) => `「${from}」の結果を、ここで変えられる新しい設定「${to}」に写します。`,
    copyPoints: [
      'くり返しや変数は、結果が1行ずつ書き出されます。',
      '2つのファイルは、もうつながりません。スクリプトを直しても、写しは変わりません。',
      '使う設定はスクリプトのままです。写しを使うには、あとで切り替えます。',
    ],
    copyMake: '写しを作る',
    copied: (name: string) => `「${name}」を作りました。使う設定はまだ前のままです`,
  },

  problems: {
    title: (n: number) => `この設定には直す所が ${n}つあり、使えません`,
    before: '直すまで、いまの設定で動き続けます。',
    where: (file: string, line: number) => (line ? `${file} ${line}行目` : file),
    open: 'エディタで開く',
    notes: '気になる所',
    failed: 'うまくいきませんでした',
  },

  demoEditor: (file: string) => `${file}（見本: ここでは見るだけ）`,

  look: { title: '表示', language: '言葉', theme: '明るさ', auto: 'パソコンに合わせる', light: '明るい', dark: '暗い', layout: 'キーボードの絵', jis: '日本語（JIS）', us: '英語（US）' },

  foot: {
    trouble: '困った時',
    emergency: (combo: string, single: string) => `${combo} を一緒に、または ${single} だけ3秒で、いつものキーボードに戻ります`,
    demo: 'この見本では動きません',
  },
};
