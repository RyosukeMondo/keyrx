// What keys are called on a keyboard of Apple.
import type { Texts } from './ja.ts';
import type { Language } from './words.ts';

const SHORT = { LShift: 'shift', LCtrl: 'control', LAlt: 'option', LMeta: 'command' };

const NAMES: Record<Language, Pick<Texts, 'key' | 'spoken'> & { askModifier: string }> = {
  ja: {
    key: {
      LShift: '左shift', RShift: '右shift', LCtrl: '左control', RCtrl: '右control', LAlt: '左option', RAlt: '右option', LMeta: '左command', RMeta: '右command',
      Escape: 'esc', Backspace: 'delete', Delete: '⌦', Hanja: '英数', Hangeul: 'かな',
    },
    spoken: { LMeta: '左コマンド', RMeta: '右コマンド', LAlt: '左オプション', RAlt: '右オプション', Backspace: 'デリート', Delete: '前方デリート', Hanja: 'えいすう', Hangeul: 'かな' },
    askModifier: 'shift・control・option・command のどれかを押してください',
  },
  en: {
    key: {
      LShift: 'left Shift', RShift: 'right Shift', LCtrl: 'left Control', RCtrl: 'right Control', LAlt: 'left Option', RAlt: 'right Option', LMeta: 'left Command', RMeta: 'right Command',
      Escape: 'esc', Backspace: 'delete', Delete: '⌦', Hanja: '英数', Hangeul: 'かな',
    },
    spoken: { LMeta: 'left Command', RMeta: 'right Command', Delete: 'forward delete', Backspace: 'delete', Hanja: 'Eisu', Hangeul: 'Kana' },
    askModifier: 'Press Shift, Control, Option or Command',
  },
};

export function onApple(t: Texts, language: Language): Texts {
  const { key, spoken, askModifier } = NAMES[language];
  return { ...t, key: { ...t.key, ...key }, spoken: { ...t.spoken, ...spoken }, shortModifier: SHORT, ear: { ...t.ear, askModifier } };
}
