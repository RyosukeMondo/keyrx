// What the keys do while keyrx does nothing: another program can change them.
export const withoutJa = (others: string[]): string => (others.length ? `keyrx は何も変えません（${others.join('、')} は動いています）` : 'どのキーも刻印どおり');

export const withoutEn = (others: string[]): string => (others.length ? `keyrx changes nothing (${others.join(', ')} still runs)` : 'every key is as printed');
