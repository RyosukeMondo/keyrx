"""After build:viewer and cargo build, exercise only the disposable CLI and offline viewer."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from playwright.sync_api import expect, sync_playwright

APP = Path(__file__).resolve().parent.parent
PROFILE = APP.parents[1] / "examples/dvorak_jis_layers.toml"
FIXTURE = """
using System;
using System.IO;
class Fixture {
    static void Main(string[] args) {
        if (args.Length != 2 || args[0] != "--json" || args[1] != "rules") Environment.Exit(2);
        var data = File.ReadAllBytes(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "fixture.json"));
        Console.OpenStandardOutput().Write(data, 0, data.Length);
    }
}
"""


def check(page):
    page.locator("#snapshot").wait_for()
    page.locator("header select").first.select_option("mac")
    conditions = page.locator(".layout-view select")
    assert conditions.locator("option").count() == 16
    for key, output in zip("WE", "AO"):
        expect(page.locator(f'[data-key="{key}"] .legend')).to_have_text(output)
    mod = conditions.locator("option").filter(has_text="左command")
    conditions.select_option(value=mod.get_attribute("value"))
    expect(page.locator("caption")).to_contain_text("36")
    for key, output in zip("WE", "09"):
        expect(page.locator(f'[data-key="{key}"] .legend')).to_have_text(output)
    assert not page.get_by_role("button", name="編集", exact=True).count()


def run():
    with tempfile.TemporaryDirectory() as folder, sync_playwright() as p:
        root = Path(folder)
        compiler = Path(os.environ["WINDIR"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
        (root / "fixture.cs").write_text(FIXTURE, encoding="ascii")
        subprocess.run([compiler, "/nologo", "fixture.cs"], cwd=root, check=True)

        def state(text):
            (root / "fixture.json").write_text(json.dumps({"ok": {"text": text}}), encoding="ascii")

        browser = p.chromium.launch()
        print("Windows Chromium", browser.version)
        page = browser.new_page(locale="ja-JP")
        page.set_default_timeout(5000)
        text = PROFILE.read_text(encoding="utf8")
        state(text)
        server = APP / "view-server/target/debug/keyrx-view.exe"
        with subprocess.Popen([server, root / "fixture.exe", "--edit"], stdout=subprocess.PIPE) as proc:
            try:
                address = proc.stdout.readline().decode().strip()
                page.goto(address)
                assert not page.evaluate("location.hash")
                check(page)
                for path in ["/draft", "/save", "/apply"]:
                    assert page.evaluate("""async ([path, capability]) => (await fetch(path, {method: 'POST',
                        headers: {'X-Keyrx': capability, 'X-Keyrx-Edit': '{}'}})).status""", [path, address.split("#")[1]]) == 404
                state(text.replace('W = "A"', 'W = "C"', 1))
                refresh = page.get_by_role("button", name="実効配列を更新")
                refresh.click()
                expect(page.locator('[data-key="W"] .legend')).to_have_text("C")
                state("bad")
                refresh.click()
                expect(page.get_by_role("alert")).to_be_visible()
                assert not page.locator("#snapshot").count()
                print("PASS AO/09 36, invalid input clears diagram, refresh, write routes absent")
            finally:
                proc.terminate()
        page.goto((APP / "dist-viewer/KeyRx.html").as_uri())
        page.locator('input[type=file]').set_input_files(PROFILE)
        check(page)
        print("PASS file viewer, 16 conditions, 36 rules, AO/09, read-only")
        browser.close()


if __name__ == "__main__":
    run()
