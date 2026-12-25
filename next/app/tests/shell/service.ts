// A pretend service on a real Unix socket, for looking at the real window:
// `node tests/shell/service.ts FOLDER [SECONDS]`. It makes FOLDER/control.sock
// and FOLDER/profiles, and touches no keyboard.
import { createServer } from 'node:net';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, parse } from 'node:path';
import { createInterface } from 'node:readline';
import type { Ask } from '../../src/backend/wire.ts';
import { engineFromDisk } from '../unit/engine.ts';
import { fakeHost } from '../unit/fake-host.ts';

const folder = process.argv[2] ?? '';
if (!folder) throw new Error('say the folder for the socket and the profiles');
engineFromDisk();
const profiles = join(folder, 'profiles');
const socket = join(folder, 'control.sock');
const host = fakeHost('はじめて', Number(process.argv[3] ?? 15));
if (!existsSync(profiles)) {
  mkdirSync(profiles, { recursive: true });
  for (const { file, text } of host.files.values()) writeFileSync(join(profiles, file), text);
}

function readFolder() {
  host.files.clear();
  for (const file of readdirSync(profiles)) {
    const { name, ext } = parse(file);
    if (!name.startsWith('.')) host.files.set(name, { form: ext.slice(1), file, text: readFileSync(join(profiles, file), 'utf8') });
  }
}

rmSync(socket, { force: true });
createServer((stream) => {
  /** Later answers have the number of the question that they belong to. */
  const asked = { trial: 0, record: 0, news: 0 };
  const say = (id: number, body: object) => stream.write(`${JSON.stringify({ v: 1, id, ...body })}\n`);
  const stop = host.onHeard((ok) => {
    if (ok.is !== 'gone') say(ok.is === 'news' ? asked.news : ok.is === 'trial_ended' ? asked.trial : asked.record, { ok });
  });
  const leave = () => {
    stop();
    void host.ask({ ask: 'back' }).catch(() => undefined);
  };
  stream.on('error', leave).on('close', leave);
  createInterface({ input: stream }).on('line', (line) => {
    const { id, ...request } = JSON.parse(line) as (Ask | { ask: 'plain_keys'; on: boolean }) & { id: number; v: number };
    if (request.ask !== 'news' && request.ask !== 'devices' && request.ask !== 'why') console.log(line);
    if (request.ask === 'news' || request.ask === 'record') asked[request.ask] = id;
    readFolder();
    (request.ask === 'plain_keys' ? host.plainKeys(request.on) : host.ask(request)).then(
      (ok) => {
        if (ok.is === 'trial') asked.trial = id;
        say(id, { ok });
      },
      (error: unknown) => say(id, { error }),
    );
  });
}).listen(socket, () => console.log('ready'));
