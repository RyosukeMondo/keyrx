"""Reviewed edits from the local K menu, bound to the running JIS profile."""
import json
import os
from pathlib import Path
import plistlib
import pwd
import re
import secrets
import socket
import stat
import tomllib
import sys
import tempfile

# -I -B. Both files are resources of the signed bundle.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bridge as b

STALE = "設定か控えが変わりました。保存せずに中止しました。ファイルを読み直してください。"
LINK = "所有者・権限・リンクを確認してください。通常のファイルだけ編集できます。"


def safe(path):
    b.require(path.resolve() == path and not path.is_symlink(), LINK)
    info = path.lstat()
    b.require(info.st_uid == os.getuid() and not info.st_mode & 0o022, LINK)
    if not stat.S_ISDIR(info.st_mode):
        b.require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, LINK)


def checked(path):
    safe(path)
    return b.read(path)


def available(raw):
    result = {}
    for layer, rows in b.groups(raw).items():
        result[layer] = {}
        for key, value in rows.items():
            if key in b.KEYS and key not in b.PROTECTED:
                try:
                    result[layer][key] = b.mapping(value)
                except b.Refused:
                    pass
    return result


class Editor(b.Layout):
    def __init__(self, home):
        self.parent = os.getppid()
        root = home / ".local/state/keyrx-layout"
        b.require(root.resolve() == root, LINK)
        super().__init__(home)
        safe(self.directory)
        safe(self.profiles)

    def current(self):
        safe(self.profiles)
        safe(self.directory)
        b.require(not os.path.lexists(self.file.with_suffix(".rhai")), "同名のスクリプトがあります。")
        return checked(self.file)

    def backup(self, raw):
        # Bind recovery to the exact resulting file. Preparing the next
        # generation never displaces recovery for the current file.
        return self.directory / ("web-" + b.digest(raw) + ".json")

    def state_of(self, raw):
        return dict(text=raw.decode(), revision=b.digest(raw), file=str(self.file),
                    keys=b.KEYS, editable=available(raw), restore=self.backup(raw).exists())

    def source(self, raw):
        self.undo = self.backup(raw)
        meta = b.decode(checked(self.undo))
        b.require(re.fullmatch("[a-f0-9]{32}", meta["id"]), STALE)
        data = checked(self.directory / (meta["id"] + ".toml"))
        b.require(meta["before"] == b.digest(data) and meta["after"] == b.digest(raw), STALE)
        return b.digest(checked(self.undo))

    def draft(self, request):
        b.require(type(request) is dict and set(request) == {"revision", "changes"})
        raw = self.current()
        b.require(request["revision"] == b.digest(raw), STALE)
        changes = request["changes"]
        backup = None
        if changes == "restore":
            backup = self.source(raw)
            spec = dict(kind="restore")
        else:
            spec = dict(kind="edit", changes=changes)
        # Same strict TOML comparison, protected inputs and offline checks
        # as Desktop Review. Never call active(), trial(), or review().
        new, diffs, stats = self.prepare(raw, spec)
        if changes != "restore":
            rows = b.groups(new)
            for d in diffs:
                if d["before"]["tap"] == d["after"]["tap"]:
                    continue
                def output(tap):
                    *mods, key = tap.split("+")
                    return sorted(mods), key
                for k, v in rows[d["layer"]].items():
                    tap = v if isinstance(v, str) else v.get("tap")
                    if k != d["key"] and tap:
                        b.require(output(tap) != output(d["after"]["tap"]), "修飾順が違う同じ出力があります。")
        plan = dict(request=request, result=b.digest(new), backup=backup)
        return dict(plan=plan, diffs=diffs, before=raw.decode(), after=new.decode(), **stats), new

    def replace(self, old, new, plan, record):
        # Stage beside the destination and compare immediately before rename.
        tmp = tempfile.NamedTemporaryFile(dir=self.profiles, delete=False)
        path = Path(tmp.name)
        try:
            with tmp:
                tmp.write(new)
                tmp.flush()
                os.fsync(tmp.fileno())
            b.require(checked(path) == new and self.current() == old, STALE)
            if plan["backup"]:
                b.require(self.source(old) == plan["backup"], STALE)
            else:
                self.source(new)
                b.require(b.decode(checked(self.undo)) == record, STALE)
            b.require(self.current() == old, STALE)
            b.require(os.getppid() == self.parent and self.parent != 1, "画面が閉じられました。")
            os.replace(path, self.file)
        finally:
            path.unlink(missing_ok=True)

    def ask(self, action, **fields):
        # Same private Unix socket and protocol as the bundled CLI. Neither
        # the endpoint nor the operation comes from the web request.
        path = self.state / "control.sock"
        info = path.lstat()
        b.require(stat.S_ISSOCK(info.st_mode) and info.st_uid == os.getuid()
                  and not info.st_mode & 0o077 and path.resolve() == path, LINK)
        with socket.socket(socket.AF_UNIX) as client:
            client.settimeout(3)
            client.connect(str(path))
            client.sendall(json.dumps(dict(v=1, id=1, ask=action, **fields)).encode() + b"\n")
            with client.makefile("rb") as reader:
                reply = b.decode(reader.readline(8 * 1024 * 1024))
        b.require(reply["v"] == 1 and reply["id"] == 1)
        if "error" in reply:
            error = reply["error"]
            if error.get("reason", {}).get("kind") == "cannot_keep":
                raise b.Refused("反映済みですが、次回起動用の控えを保存できませんでした。")
            raise b.Refused("反映できません。使用中の配列と変換状態を確認してください。")
        return reply["ok"]

    def running(self, raw, restoring=None):
        status = self.ask("status")
        live = self.ask("inspect")["live"]
        # If a previous write completed but its apply failed, undo may
        # restore exactly the rules that are still running.
        allowed = [tomllib.loads(raw.decode())]
        if restoring is not None:
            allowed.append(tomllib.loads(restoring.decode()))
        b.require(status["mode"] == "remapping" and not status["recording"]
                  and status["session"] == "present" and status["trial_seconds_left"] is None
                  and live and live["profile"] == b.NAME
                  and status["running"]["fingerprint"] == live["fingerprint"]
                  and (live["source_file"] == self.file.name if live["from_backup"]
                       else live["path"] == str(self.file))
                  and tomllib.loads(live["text"]) in allowed,
                  "使用中の配列か変換状態が変わりました。保存せずに中止しました。")
        return live["loaded_ms"]

    def commit(self, plan, confirm=None, *, apply=True):
        preview, new = self.draft(plan["request"])
        b.require(preview["plan"] == plan, STALE)
        # A disposable offline test bundle may supply a simulated prompt.
        if confirm is not None:
            b.require(confirm(f"{self.file}\n{b.summary(preview['diffs'])}", True),
                      "確認が取り消されました。保存していません。")
        lock = self.directory / "lock"
        if os.path.lexists(lock):
            safe(lock)
        with self.locked():
            b.require(not os.path.lexists(self.pending), "Desktop の確認待ちの案を先に解決してください。")
            raw = self.current()
            b.require(b.digest(raw) == plan["request"]["revision"], STALE)
            again, verified = self.draft(plan["request"])
            b.require(again["plan"] == plan and verified == new, STALE)
            if apply:
                try:
                    loaded = self.running(raw, new if plan["backup"] else None)
                except (OSError, ValueError, KeyError, TypeError) as exc:
                    raise b.Refused("変換サービスに接続できません。保存していません。") from exc
            record = None
            if not plan["backup"]:
                meta = self.backup(new)
                if os.path.lexists(meta):
                    safe(meta)
                ident = secrets.token_hex(16)
                copy = self.directory / (ident + ".toml")
                b.require(not os.path.lexists(copy))
                b.atomic(copy, raw)
                b.require(checked(copy) == raw, STALE)
                record = dict(id=ident, before=b.digest(raw), after=b.digest(new),
                              changes=plan["request"]["changes"])
                b.atomic(meta, json.dumps(record).encode())
                b.require(b.decode(checked(meta)) == record, STALE)
            self.replace(raw, new, plan, record)
            b.require(self.current() == new, "保存後に別の変更を検出しました。読み直してください。")
            result = self.state_of(new)
            if apply:
                try:
                    reply = self.ask("apply_edit", file=self.file.name, expected=b.NAME,
                                     loaded_ms=loaded, sha256=b.digest(new))
                    b.require(reply["is"] == "done", "反映結果を確認できません。")
                    result["applied"] = True
                except b.Refused as error:
                    result["warning"] = str(error)
                except (OSError, ValueError, KeyError, TypeError):
                    result["warning"] = "反映結果が不明です。「使用中の配列」を確認してください。"
            return result


def main():
    os.umask(0o077)
    # A test bundle always resolves its own adjacent fixture, even if the
    # helper is launched by hand. Refuse a moved bundle or unexpected HOME.
    resources = Path(__file__).resolve().parent
    ident = plistlib.loads((resources.parent / "Info.plist").read_bytes())["CFBundleIdentifier"]
    if ident == "local.keyrx.jis.menu":
        home = Path(pwd.getpwuid(os.getuid()).pw_dir)
    else:
        b.require(ident in {"local.keyrx.test.webeditor", "local.keyrx.jis.sandbox"})
        home = resources.parents[2] / "fixture"
    b.require(home == Path.home() and home.resolve() == home, LINK)
    editor = Editor(home)
    request = b.decode(sys.stdin.buffer.read(8192))
    route = sys.argv[1]
    if route == "/state":
        return editor.state_of(editor.current())
    if route == "/draft":
        return editor.draft(request)[0]
    b.require(route == "/save")
    if ident != "local.keyrx.jis.menu":
        return editor.commit(request, b.dialog, apply=False)
    return editor.commit(request)


if __name__ == "__main__":
    try:
        print(json.dumps(main()))
    except tomllib.TOMLDecodeError as error:
        print(json.dumps(dict(error=f"配列ファイルの書式を確認してください。{error}")))
    except b.Refused as error:
        print(json.dumps(dict(error=str(error))))
    except Exception:
        print(json.dumps(dict(error="処理に失敗しました。対象・検証結果・同時編集を確認し、保存ファイルを読み直してください。")))
