// Why a key came out as it did. `{...}` is a blank that `typing/why.ts` fills.
export const jaWhy = {
  said: {
    unchanged: '{here}では、このキーのルールはないので、そのまま送りました。',
    unchangedFor: 'そのまま送りました。{why}。',
    tooEarly: '押した時に {key} も押されていましたが、早く離されたので、割り当ては切り替わりませんでした。',
    byRule: 'ルールどおり: {rule}。',
    joins: '{key} との同時押し。働いたルール: {rule}。',
    hidden: '隠したキー: 記録には、どのキーか、ルールが使われたかは残っていません。',
    undecided: 'まだ決まっていません。待っています。',

    tap: '軽く押した扱い: {after} ミリ秒で離しました。あと {short} ミリ秒長ければ「押し続けた」扱いでした（境目は {limit} ミリ秒）。',
    tapSameHand: '軽く押した扱い: 次に同じ手の {other} が打たれました（{after} ミリ秒後）。押し続けた扱いになるのは、反対の手のキーの時だけです。',
    tapJustTyped: 'すぐに軽く押した扱い: {ago} ミリ秒前に別のキーを打ったばかりでした（押し続けた扱いには {pause} ミリ秒の間が必要です）。',
    nothing: '何も送らず: {after} ミリ秒で離しました。境目の {limit} ミリ秒より前で、軽く押した時のキーは決まっていません。',
    nothingSameHand: '何も送らず: 次に同じ手の {other} が打たれました（{after} ミリ秒後）。軽く押した時のキーは決まっていません。',
    nothingJustTyped: '何も送らず: {ago} ミリ秒前に別のキーを打ったばかりで（押し続けた扱いには {pause} ミリ秒の間が必要です）、軽く押した時のキーは決まっていません。',
    hold: '押し続けた扱い: 境目の {limit} ミリ秒を過ぎても押されていました。',
    holdOtherKey: '押し続けた扱い: 押している間に {other} が押されて離されました（{after} ミリ秒の時点。境目の {limit} ミリ秒は待っていません）。',
    holdTooMany: '押し続けた扱い: 待っているキーが多すぎました（{after} ミリ秒、境目 {limit} ミリ秒）。',

    waits: '押されたが待った: {key} がまだどちらか決まっていない。',
    waitsForOther: '押されたが待った: 別のキーボードの {key} がまだどちらか決まっていない。このキーの働きも変わりうる。',
    waitsForChord: '押されたが待った: {key} がまだ同時押しの始まりかもしれない。',
    releaseWaits: '離された。まだ {key} を待っている。',
    releaseCountsLater: '離された。ただし {key} はその前に押されていてまだ決まっていないので、このキーの働きはその後で終わる。',
    stillCounts: '先に離された {key} も、このキーを押した時に押されていたので有効です。',
    resumes: '待ち終わり。',
    released: '離された。',
    repeat: 'キーボードの自動の繰り返し。',

    skipped: '使わなかったルール: {rule} — {but}だったため',
    skippedLayer: '使わなかったルール: {rule} — {but}ため',
    matched: '使ったルール: {rule}',
    gathers: '同時押しの始まりかもしれないので、ほかのキーを {within} ミリ秒まで待つ。',
    aloneTime: '同時押しではない: ほかのキーが {within} ミリ秒以内に続かなかった。',
    aloneReleased: '同時押しではない: そろう前に {other} が離された。',
    aloneOtherKey: '同時押しではない: 組にない {other} が押された。',

    layerOn: '{set}に切り替わった。',
    layerOff: '{set}が終わった。',
    layerStays: '{set}のまま。ほかの操作でもオンになっている。',

    latched: '{key} を次のキーまで押したままにする。',
    onceUsed: '押している間に別のキーが打たれたので、{key} はここで終わり。次のキーは待たない。',
    onceUsedElsewhere: '押している間に別のキーボードで打たれたので、{key} はここで終わり。次のキーは待たない。',
    onceHeld: '{after} ミリ秒押し続けたので、ふつうの {key} として働きました。次のキーは待ちません（軽く押した扱いは {limit} ミリ秒まで）。',
    oncePressedAgain: 'もう一度押されたので、次のキーを待っていた {key} を取り消しました。',
    outlasts: '{key} の時間は過ぎたが、間に合って押された {behind} がまだ決まっていないので、それまで残す。',
    inTimeFor: '次のキーを待っていた {key} に、このキーは間に合った。',
    latchUsed: '1キー分の {key} が終わり。',
    latchTimeUp: '時間が来たので、{key} は終わり。',
    latchPressedAgain: '同じキーがもう一度押されたので、{key} は次のキーを待つのをやめた。',
    latchCancelled: '{key} を取り消した。',

    sentDown: '送った: {key} を押す。',
    sentUp: '送った: {key} を離す。',
    sharedDown: '{key} はもう押されているので送らない。',
    sharedUp: '{key} はほかの操作でも押されているので離さない。',
    again: '{key} はほかの操作で押されたままなので、一度離して押し直す。',
  },

  /** A condition as it was, where it should have been otherwise. */
  layer: (set: string, on: boolean) => (on ? `「${set}」に切り替わっていた` : `「${set}」に切り替わっていなかった`),
  ime: (on: boolean): string => (on ? '日本語入力がオン' : '日本語入力がオフ'),
  language: (tag: string, is: boolean) => (is ? `入力の言語が ${tag}` : `入力の言語が ${tag} 以外`),
  app: (names: string, is: boolean) => (is ? `前面のアプリが${names}` : `前面のアプリが${names}以外`),
  device: (name: string) => `キーボードが「${name}」以外`,

  set: (set: string) => `「${set}」`,
  /** In front of "there is no rule for this key". */
  here: (keyboard: string | null) => (keyboard === null ? 'この割り当て' : `「${keyboard}」の割り当て`),
  hereUnknown: 'このキーボード',
  /** A rule that is not known any more. */
  someRule: 'いまは無いルール',
  lateChord: (rule: string, late: string, first: string, gap: number, within: number) =>
    `「${rule}」は働きませんでした。${late} が ${first} の ${gap} ミリ秒後だったためです（${within} ミリ秒以内なら働きます）。`,
};
