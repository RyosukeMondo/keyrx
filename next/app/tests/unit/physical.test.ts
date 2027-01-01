import { expect, it } from 'vitest';
import { adjacent, layoutStatus, presets, recognized, restored, type Device } from '../../src/view/geometry.ts';

const example: Device = { label: 'SANWA SUPPLY SKB-KG3BKN2 VID_0123 PID_5678', handle: '1', id: 'physical1' };
const generic = { ...example, label: 'HID Keyboard Device VID_0123 PID_5678' };
it('does not infer a keyboard from IDs, partial names, ambiguous models or multiple devices', () => {
  expect(recognized([example])).toBe(true);
  for (const devices of [[], [generic], [example, generic], [example, example], [{ ...example, label: example.label + ' US' }]]) {
    expect(recognized(devices)).toBe(false);
    expect(restored({ devices, saved: null, native: true }).kind).toBe('jis');
  }
});
const saved = { kind: 'compact', rows: presets.compact!, id: example.id };
const other = { label: 'Other', id: 'other', handle: '2' };
const inventory = { native: true, saved, confirmed: true };
it('displays the saved diagram without binding input, regardless of enumeration order', () => {
  for (const devices of [[example],[example,other],[other,example]]) {
    const data = { ...inventory, devices };
    expect(restored(data)).toEqual({ ...saved, id: '' });
    expect(layoutStatus(data)).toContain('と一致');
  }
});
it('reports duplicate IDs, same model, missing devices or lost continuity and never selects a replacement', () => {
  const same = { ...other, label: example.label };
  for (const devices of [[example,same],[example,{...other,label:generic.label}],
    [example,{...other,id:example.id}],[example,{...other,handle:example.handle}],[other],[]]) {
    const data = { ...inventory, devices };
    expect(restored(data)).toEqual({ ...saved, id: '' });
    expect(layoutStatus(data)).toContain('選び直し');
  }
  expect(layoutStatus({...inventory,devices:[example],confirmed:false})).toContain('再接続');
  expect(layoutStatus({...inventory,devices:[],saved:{...saved,id:''}})).toContain('共通');
  expect(restored({...inventory,devices:[example],corrupt:true}).kind).toBe('jis');
});
it('keeps the 86 positions of the photograph independently of the selected layer', () => {
  const rows = presets.compact!;
  expect(rows.flat().length).toBe(86);
  expect(rows[2]?.at(-1)).toEqual(['Enter', 2, 0, true]);
  expect(rows[4]?.slice(-3).map(c => c[0])).toEqual(['Ro', 'Up', 'RShift']);
  expect(rows[5]?.map(c => c[0])).toEqual(['LCtrl','Fn','LMeta','LAlt','Muhenkan','Space','Henkan','KatakanaHiragana','RAlt','Menu','Left','Down','Right']);
  expect(adjacent(rows, 'Down', 'Up')).toBe('Up');
  expect(adjacent(rows, 'LCtrl', 'Right')).toBe('LMeta');
  for (const row of rows.filter((_, i) => i !== 3)) expect(row.reduce((n, c) => n + c[1], 0)).toBeCloseTo(15.5);
});
