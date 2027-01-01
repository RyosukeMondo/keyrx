"""Build a disposable K with a fixed private profile. No install or login item."""
import os
from pathlib import Path
import shutil
import sys

import setup


def build(root):
    os.umask(0o077)
    root.mkdir(mode=0o700, exist_ok=False)
    home = root / "fixture"
    profile = home / ".config/keyrx-next/profiles" / setup.PROFILE
    profile.parent.mkdir(parents=True)
    profile.write_bytes((setup.HERE.parents[3] / "examples" / setup.PROFILE).read_bytes())
    cli = home / "Applications/keyrx service.app/Contents/MacOS/keyrx"
    cli.parent.mkdir(parents=True)
    shutil.copy2(Path.home() / "Applications/keyrx service.app/Contents/MacOS/keyrx", cli)
    setup.MENU_ID = "local.keyrx.jis.sandbox"
    app = root / "KeyRx Sandbox.app"
    setup.checked("/usr/bin/codesign", "--verify", "--strict", setup.BUILT)
    setup.build_menu(app, setup.BUILT.read_bytes(), isolated=True)
    setup.checked("/usr/bin/codesign", "--verify", "--deep", "--strict", app)
    print(app)


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve())
