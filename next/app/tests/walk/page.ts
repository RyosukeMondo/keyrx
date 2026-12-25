// A page of the demo with a counter: one action is a click or a key pressed by
// the user to steer the program, as counted in docs/rebuild/03-first-time-user.md.
import { test as base, expect, type Page } from '@playwright/test';

export interface User {
  page: Page;
  actions: () => number;
  click: (selector: string) => Promise<void>;
  press: (code: string) => Promise<void>;
  /** Typing to test the keyboard, not to steer the program. */
  type: (code: string, ms?: number) => Promise<void>;
  /** Space down, H down, Space up, H up. */
  roll: (heldMs: number) => Promise<void>;
  /** `[pressed, arrived]` for each row of the list. */
  rows: () => Promise<[string, string][]>;
}

const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

export const test = base.extend<{ user: User }>({
  user: async ({ page }, use) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
    await page.goto('./');
    await page.waitForSelector('body[data-ready="yes"]');
    await expect(page.locator('#ear')).toBeFocused();
    let count = 0;
    await use({
      page,
      actions: () => count,
      click: async (selector) => { count += 1; await page.click(selector); },
      press: async (code) => { count += 1; await page.keyboard.press(code); },
      type: async (code, ms = 20) => { await page.keyboard.down(code); await sleep(ms); await page.keyboard.up(code); },
      roll: (heldMs) => pace(page, [['+Space', 0], ['+H', 50], ['-Space', heldMs - 50], ['-H', 5]]),
      rows: () => page.locator('#rows > li').evaluateAll((all) => all.map((li) => [li.getAttribute('data-key') ?? '', li.getAttribute('data-sent') ?? ''] as [string, string])),
    });
    expect(errors).toEqual([]);
  },
});

/** Keys with the page's own timing, however busy the machine: `+J` is down,
 * `-J` is up, with the milliseconds before each. */
export const pace = async (page: Page, steps: [string, number][]) => {
  await page.evaluate((all) => {
    const store = window.keyrxDemo?.store;
    for (const [step, wait] of all) {
      // In one go: a timer would come late when the machine is busy.
      const until = performance.now() + wait;
      while (performance.now() < until);
      store?.tryKey(step.slice(1), step.startsWith('+'));
    }
  }, steps);
  await page.waitForTimeout(400);
};

export { expect };
