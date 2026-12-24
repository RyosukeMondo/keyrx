"""zipdir.py FOLDER OUTPUT TOPNAME EPOCH: the same folder gives the same zip."""
import sys
import time
import zipfile
from pathlib import Path

folder, output, top, epoch = sys.argv[1:]
stamp = time.gmtime(int(epoch))[:6]
with zipfile.ZipFile(output, "w") as archive:
    for path in sorted(p for p in Path(folder).rglob("*") if p.is_file()):
        info = zipfile.ZipInfo(f"{top}/{path.relative_to(folder).as_posix()}", stamp)
        info.compress_type = zipfile.ZIP_DEFLATED
        info.external_attr = 0o100644 << 16
        archive.writestr(info, path.read_bytes(), compresslevel=9)
