"""Isolated K -> private pipe -> fresh Google Chrome on a Mac, no UI automation privileges.
Run /usr/bin/python3 -B walk_editor.py in a disposable checkout after building.
Only the native dialog response is simulated, and only in the test bundle.
"""
from contextlib import contextmanager
import os
from pathlib import Path
import select
import shutil
import subprocess
import tempfile

from playwright.sync_api import expect, sync_playwright
import setup

ROOT = setup.HERE.parents[3]
FILE = ROOT / "examples" / setup.PROFILE
CLI = Path.home() / "Applications/keyrx service.app/Contents/MacOS/keyrx"


@contextmanager
def page_from_k(browser, app, action):
    with subprocess.Popen([app / "Contents/MacOS/KeyRxMenu", action],
                          stdout=subprocess.PIPE, start_new_session=True) as proc:
        page = browser.new_page(locale="ja-JP", viewport={"width": 1300, "height": 1000})
        page.set_default_timeout(6000)
        try:
            assert select.select([proc.stdout], [], [], 10)[0], "K did not respond"
            url = proc.stdout.readline().decode().strip()
            assert url.startswith("http://127.0.0.1:")
            page.goto(url)
            page.locator("#snapshot").wait_for()
            yield page
        except Exception:
            print("Screen:", page.locator("body").inner_text()[:280])
            raise
        finally:
            page.close()
            # Only this isolated new process group, including its short-lived helper.
            if proc.poll() is None:
                os.killpg(proc.pid, 15)


def button(page, name):
    return page.get_by_role("button", name=name, exact=True)


def mod10(page):
    def check(pair):
        for key, value in zip("WE", pair):
            expect(page.locator(f'[data-key="{key}"] .legend')).to_have_text(value)
    check("AO")
    conditions = page.locator(".layout-view select")
    assert conditions.locator("option").count() == 16
    target = conditions.locator("option").filter(has_text="左command")
    assert target.count() == 1
    conditions.select_option(value=target.get_attribute("value"))
    check("09")
    expect(page.locator("caption")).to_contain_text("36")


def walk(page, target, root, shots):
    expect(page.locator(".path")).to_have_text(str(target))
    original = FILE.read_bytes()
    assert target.read_bytes() == original
    button(page, "使用中の配列").click()
    mod10(page)
    assert button(page, "編集").count() == 0
    button(page, "使用中の配列を更新").click()
    page.locator("#snapshot").wait_for()
    mod10(page)
    button(page, "保存した配列").click()
    page.locator('[data-key="LMeta"]').click()
    assert not button(page, "編集").count()
    mod10(page)
    page.locator('[data-key="S"]').click()
    button(page, "編集").click()
    page.get_by_role("combobox", name="単押し").select_option("Num0")
    button(page, "変更案に追加").click()
    button(page, "差分を確認して保存へ").click()
    expect(page.get_by_role("alert")).to_contain_text("重複")
    assert target.read_bytes() == original
    button(page, "すべて破棄").click()
    print("PASS protected left Command and duplicate output rejection")
    button(page, "編集").click()
    page.get_by_role("combobox", name="単押し").select_option("Home")
    button(page, "⌘ Command").click()
    button(page, "⇧ Shift").click()
    page.screenshot(path=shots / "assignment.png")
    button(page, "変更案に追加").click()

    def preview():
        button(page, "差分を確認して保存へ").click()
        expect(page.locator("dialog")).to_contain_text("mod10・S")
        expect(page.locator("dialog")).to_contain_text("579")
        expect(page.locator("dialog")).to_contain_text("command")

    def save():
        button(page, "バックアップして保存").click()
        page.locator("dialog").wait_for(state="hidden")

    preview()
    page.screenshot(path=shots / "diff.png")
    assert target.read_bytes() == original
    button(page, "戻る").click()
    preview()
    save()  # Negative response from the native confirmation.
    expect(page.get_by_role("alert")).to_contain_text("取り消")
    assert target.read_bytes() == original
    (root / "approve").touch()
    preview()
    target.write_bytes(original + b"\n# concurrent\n")
    save()
    expect(page.get_by_role("alert")).to_contain_text("変わりました")
    assert target.read_bytes() == original + b"\n# concurrent\n"
    target.write_bytes(original)
    preview()
    save()
    expect(page.get_by_role("status")).to_contain_text("保存しました")
    saved = target.read_bytes()
    assert saved.count(b'LShift+LMeta+Home') == 1 and saved.replace(b'LShift+LMeta+Home', b'F10') == original
    assert target.stat().st_mode & 0o777 == 0o600
    button(page, "ファイルを読み直す").click()
    expect(page.get_by_role("status")).to_contain_text("読み直しました")
    expect(page.locator('[data-key="S"] .legend')).to_contain_text("command")
    page.screenshot(path=shots / "saved.png")
    print("PASS Chrome AO/09, 36, S, draft, cancel, conflict, explicit save, readback, 0600")


def restore(page, target):
    mod10(page)
    expect(page.locator('[data-key="S"] .legend')).to_contain_text("command")
    button(page, "↶ 直前の保存を元に戻す").click()
    expect(page.locator("dialog")).to_contain_text("復元前")
    button(page, "復元する").click()
    expect(page.get_by_role("status")).to_contain_text("復元しました")
    assert target.read_bytes() == FILE.read_bytes()
    expect(page.locator('[data-key="S"] .legend')).to_have_text("F10")
    expect(button(page, "↶ 直前の保存を元に戻す")).to_be_disabled()
    print("PASS independent K relaunch, restore, byte comparison")


def run():
    os.umask(0o077)
    shots = ROOT / "screens"
    shots.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT) as temp, sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="chrome", headless=True)
        print("Chrome", browser.version)
        root = Path(temp).resolve()
        home = root / "fixture"
        target = home / ".config/keyrx-next/profiles" / setup.PROFILE
        target.parent.mkdir(parents=True)
        target.write_bytes(FILE.read_bytes())
        cli = home / "Applications/keyrx service.app/Contents/MacOS/keyrx"
        cli.parent.mkdir(parents=True)
        shutil.copy2(CLI, cli)
        # No approval hook in the production package. Use a distinct bundle ID.
        setup.MENU_ID = "local.keyrx.test.webeditor"
        app = root / "KeyRx Test.app"
        stub = root / "bridge.py"
        stub.write_bytes(setup.RESOURCES[1].read_bytes() + (
            "\nassert Path.home() == Path(" + repr(str(home)) + ")\n"
            "def dialog(message, saving):\n"
            "    assert saving and str(Path.home()) in message and 'mod10' in message\n"
            "    return (Path.home().parent / 'approve').is_file()\n").encode())
        setup.RESOURCES[1] = stub
        setup.build_menu(app, setup.BUILT.read_bytes(), isolated=True, driver=True)
        with page_from_k(browser, app, "--edit-layout") as page:
            walk(page, target, root, shots)
        with page_from_k(browser, app, "--edit-layout") as page:
            restore(page, target)
        with page_from_k(browser, app, "--view-layout") as page:
            mod10(page)
            assert button(page, "編集").count() == 0
            button(page, "実効配列を更新").click()
            page.locator("#snapshot").wait_for()
            mod10(page)
            print("PASS isolated K read-only real service, refresh, AO/09")
        browser.close()


if __name__ == "__main__":
    run()
