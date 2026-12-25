"""test_notices.py FOLDER: a crate without any licence text must stop the list."""
import sys
import tempfile
from pathlib import Path

sys.argv, folder = sys.argv[:1], sys.argv[1]
source = (Path(folder) / "notices.py").read_text()
namespace = {"__name__": "notices", "__file__": str(Path(folder) / "notices.py")}
exec(compile(source.removesuffix("main()\n"), "notices.py", "exec"), namespace)

with tempfile.TemporaryDirectory() as tmp:
    crate = Path(tmp) / "crate"
    crate.mkdir()
    meta = {"name": "bare", "version": "1", "license": "Nope-1.0",
            "manifest_path": str(crate / "Cargo.toml")}
    try:
        namespace["texts_of"](meta, Path(tmp))
    except SystemExit as stop:
        assert "no licence text for bare" in str(stop)
    else:
        sys.exit("NOT CAUGHT: a crate without a licence text")
print("caught: a crate without a licence text")
