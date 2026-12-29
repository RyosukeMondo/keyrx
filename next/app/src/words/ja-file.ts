// The texts about the file of a profile that others can change, too, about
// what did not work, and about rules for one application, in Japanese.
export const jaFile = {
  /** The file was saved elsewhere. */
  elsewhere: {
    title: '設定ファイルが、この画面の外で変わりました',
    changed: 'ファイルで変わった所:',
    /** Comments and order only. */
    sameRules: 'ルールは前と同じです（注釈や並び方だけの変更）。',
    kept: (n: number) => `この画面で変えた ${n}件は、残っています。`,
    /** The rules of the trial are those from before that. */
    notTried: 'いま試しているルールには、まだ入っていません。',
    seen: 'わかった',
    /** Of one line: what it said before. */
    before: (what: string) => `前: ${what}`,
    added: (name: string) => `「${name}」だけの割り当てができた`,
    removed: (name: string) => `「${name}」だけの割り当てがなくなった`,
    hand: (key: string, hand: string | null) => (hand === null ? `${key} を打つ手は、ふつうどおり` : `${key} を打つ手: ${hand}`),
    exact: (on: boolean): string => (on ? '割り当てた修飾キーだけを、正確に付けて送る（exact_modifiers）' : '修飾キーは、ふつうどおりに送る'),
    more: (n: number) => `ほかのルールが ${n}個ある`,

    conflict: (n: number) => `同じ所が、この画面とファイルの両方で変わりました（${n}か所）。どちらにするか選んでください`,
    here: 'この画面',
    file: 'ファイル',
    takeHere: 'この画面のほうにする',
    takeFile: 'ファイルのほうにする',
    /** The other side took away what it was about. */
    onlyFile: 'この画面の変更は、いまのファイルには入れられません。',
    first: '先に、上でどちらにするか選んでください',
    /** Rules that would go along, and that nobody here has seen. */
    unknown: (list: string) => `このキーは残ります。ここで変えた時にはなかったルールがファイルにあるためです（この画面のほうにすると、これも消えます）: ${list}`,
    overtaken: '反映する直前に、ファイルがほかで変わったので、まだ反映していません。変わった所を上で確かめて、もう一度反映してください',
  },

  /** A trial that could not be taken out of the file. */
  unreturned: {
    title: 'キーボードは前の設定に戻しましたが、ファイルは戻していません。試している間に、同じ所がほかで書き換わったためです',
    /** The rules are there or decided, the comments are not. */
    titleComments: 'ファイルから消えたままの注釈があります',
    rules: 'ファイルに戻っていないもの:',
    comments: '戻っていない注釈（必要なら手で書き足してください）:',
    put: '前の内容を画面に入れる',
    leave: 'ファイルはそのままにする',
    read: '注釈は、なくてよい',
    /** Behind what is said of the end of the trial. */
    note: '（キーボードだけです。ファイルは戻していません）',
  },

  /** Comments in the file that go with a rule. */
  comments: {
    goes: (n: number) => `反映すると、ファイルの注釈が ${n}行消えます`,
    list: '一緒に消える、ファイルの注釈（付いていたルールと一緒に消えます）:',
    line: (line: number, text: string) => `${line}行目 ${text}`,
    /** On trial. */
    gone: (n: number) => `使い続けると、ファイルの注釈も ${n}行消えます（前に戻せば戻ります）`,
    /** What was in them, for whoever wants it back. */
    went: (texts: string[]) => `。ファイルから消えた注釈: ${texts.slice(0, 3).map((text) => `「${text}」`).join('')}${texts.length > 3 ? ` ほか ${texts.length - 3}行` : ''}`,
  },

  failed: {
    lead: 'うまくいきませんでした: ',
    said: (what: string) => `（${what}）`,
    /** By the word of the service, of the shell, or of `edit` for a file. */
    because: {
      no_service: 'keyrx 本体が答えなかったので、できませんでした',
      busy: 'keyrx 本体がいま忙しいので、できませんでした。少し待って、もう一度押してください',
      files: 'ファイルを読み書きできませんでした',
      bad_profile: '設定に直す所があるので、使えませんでした',
      no_such_profile: 'その設定のファイルが見つかりません',
      no_profile: 'まだ使う設定がないので、できませんでした',
      no_trial: '試している間が、もう終わっていました',
      not_recording: '記録は、もう止まっていました',
      other_version: 'この画面と keyrx 本体の版が違うので、できませんでした',
      no_editor: 'ファイルを開くエディタが見つかりません',
      open: 'エディタを開けませんでした',
      // Only the lines concerned are ever written, never the whole file.
      not_in_place: 'この変更は、ファイルのほかの行を書き直さないと入れられないので、書いていません。変更はここに残っています。ファイルをエディタで直すこともできます',
      cannot_say: 'この変更は、設定ファイルに書ける形ではないので、書いていません。変更はここに残っています',
      would_not_read: 'この変更を入れるとファイルが読めなくなるので、書いていません。変更はここに残っています',
      not_read: 'いまのファイルが読めないので、書いていません。変更はここに残っています',
      unfit: 'ファイルが別のものに変わっていたので、書いていません。変更はここに残っています',
    },
  },

  /** Rules for one application. */
  apps: {
    /** Why such a rule did not apply. */
    was: (names: string) => `前面のアプリが${names}以外だった`,
    wasOne: (names: string) => `前面のアプリが${names}だった`,
    wasUnknown: '前面のアプリが不明だった',
    notNow: 'いまは働きません',
    /** Also those for all applications but some. */
    unknown: (off: number) => `前面のアプリが分からないので、アプリを指定したルール ${off}個は、いま働きません（「…以外のアプリ」のルールも）。`,
    /** `because` is said by the service. */
    because: { off: '理由: ', page: 'お試し版のページからは、ほかのアプリが見えないためです。' },
    /** Not in use, so the service does not say whether it is known. */
    depends: 'アプリごとのルールは、keyrx が前面のアプリを見分けられる時だけ働きます。使い始めると、見分けられない時はここに出ます。',
    /** The program as the service names it. */
    from: (program: string) => `keyrx に前面のアプリを知らせているのは ${program} です。`,
    inTry: '「ためす」では、いつも、前面のアプリが分からないものとして判定します。',
  },
};
