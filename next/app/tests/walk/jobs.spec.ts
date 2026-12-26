// The five jobs of a first-time user. The numbers of actions are compared with
// the tables of docs/rebuild/03-first-time-user.md in docs/rebuild/26-app.md.
import { expect, test, type User } from './page.ts';

async function capsIsEscape(user: User) {
  await user.press('CapsLock');
  await user.press('Escape');
}

/** Tap = space, hold + H = left. */
async function spaceAndH(user: User) {
  await user.press('Space');
  await user.click('[data-kind="tap_hold"]');
  await user.click('[data-set="own"]');
  // The focus follows with the next picture, which a robot can outrun.
  await expect(user.page.locator('#ear')).toBeFocused();
  await user.press('KeyH');
  await user.press('ArrowLeft');
}

async function applyAndKeep(user: User) {
  await user.click('#apply');
  await user.click('#keep');
  await expect(user.page.locator('.trial')).toHaveCount(0);
  await expect(user.page.locator('#list')).toHaveText('変更はありません');
}

const file = (user: User) => user.page.evaluate(() => window.keyrxDemo?.lab.files.get('はじめて')?.text ?? '');

test('1. is it working?', async ({ user }) => {
  await expect(user.page.locator('[data-mode="remapping"]')).toContainText('はたらいています');
  await user.click('#pad');
  await user.type('KeyA');
  expect(await user.rows()).toEqual([['A', 'A']]);
  await expect(user.page.locator('#rows .why')).toContainText('このキーのルールはないので、そのまま送りました');
  expect(user.actions()).toBe(1);
});

test('2. CapsLock becomes Esc', async ({ user }) => {
  await capsIsEscape(user);
  await expect(user.page.locator('#panel h2')).toHaveText(/Caps を押すと .*Esc になる/);
  await expect(user.page.locator('#pad')).toBeFocused();
  await user.type('CapsLock');
  expect(await user.rows()).toEqual([['CapsLock', 'Escape']]);
  await applyAndKeep(user);
  expect(await file(user)).toContain('CapsLock = "Escape"');
  expect(user.actions()).toBe(4);
});

test('3. Space: tap = space, hold + H = left', async ({ user }) => {
  await spaceAndH(user);
  await expect(user.page.locator('.cap[data-key="H"]')).toContainText('←');
  // The next key of the same set can be chosen at once.
  await expect(user.page.locator('#ear')).toContainText('Space を押している間に変えたいキー');
  await user.click('#pad');
  await user.type('Space', 30);
  await user.roll(400);
  expect(await user.rows()).toEqual([['Space', 'Space'], ['Space', ''], ['H', 'Left']]);
  await applyAndKeep(user);
  expect(user.actions()).toBe(8);
});

test('4. why was that a tap, and how to mend it', async ({ user }) => {
  const { page } = user;
  await spaceAndH(user);
  await page.click('#pad');
  const steps = user.actions();
  // A slow machine makes the hold too long; then the same is typed again.
  await expect(async () => {
    if (await page.locator('#forget').count()) await page.click('#forget');
    await page.click('#pad');
    await user.roll(160);
    expect(await user.rows()).toEqual([['Space', 'Space'], ['H', 'H']]);
  }).toPass();
  const h = page.locator('#rows > li[data-key="H"]');
  await expect(h).toContainText('に切り替わっていなかったため');
  await expect(h).toContainText('Space も押されていましたが、早く離された');
  await expect(page.locator('#rows > li[data-key="Space"]')).toContainText('ミリ秒長ければ「押し続けた」扱い');
  await user.click('#rows > li[data-key="H"] [aria-expanded]');
  await expect(h.locator('.steps li')).not.toHaveCount(0);
  await user.click('#rows > li[data-key="H"] .why [data-to-rule="H"]');
  await expect(page.locator('#panel h2')).toHaveText(/H を押すと .*になる/);
  await expect(page.locator('.cap[data-key="H"]')).toHaveAttribute('aria-pressed', 'true');
  // What it gives and what it costs is said before the button.
  await expect(page.locator('.offer')).toContainText('（Space は打たれません）');
  await user.click('.offer li:first-child [data-offer]');
  await expect(h).toContainText('絵の「はじめて」のルールなら ←');
  expect(user.actions() - steps).toBe(3);
});

test('5. put everything back', async ({ user }) => {
  await capsIsEscape(user);
  await applyAndKeep(user);
  const before = user.actions();
  await user.click('#start');
  await expect(user.page.locator('dialog')).toContainText('Caps を押すと Esc になる');
  await user.click('#start-apply');
  await expect.poll(() => file(user)).not.toContain('Escape');
  await expect(user.page.locator('.cap.changed')).toHaveCount(0);
  expect(user.actions() - before).toBe(2);
  await expect(user.page.locator('.trial')).toHaveCount(0);
  await expect(user.page.locator('#running')).toHaveAttribute('data-running', 'same');
});

test('nobody keeps it: the old settings are back and the change is still there', async ({ page }) => {
  await page.goto('./?trial=0.6');
  await page.waitForSelector('body[data-ready="yes"]');
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.click('#apply');
  await expect(page.locator('.trial')).toContainText('いま試しているルールを使い続けますか');
  await expect(page.locator('#running')).toHaveAttribute('data-running', 'trial');
  await expect(page.locator('.note')).toContainText('前の設定に戻しました');
  await expect(page.locator('#list')).toHaveText('未反映の変更 1件');
  // The picture says what works, in words and on the key.
  await expect(page.locator('#running')).toContainText('まだ前のルールで動いています');
  await expect(page.locator('.cap.pending')).toHaveCount(1);
  await expect(page.locator('.cap[data-key="CapsLock"]')).toContainText('今 Caps');
});
