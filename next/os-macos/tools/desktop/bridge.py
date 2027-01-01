"""One local JIS profile. The stdio tool surface can never approve a proposal."""
import contextlib
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile
import time
import tomllib

NAME = "dvorak_jis_layers"
LAYERS = ["base"] + ["mod" + str(i) for i in range(11)]
KEYS = list("ABCDEFGHIJKLMNOPQRSTUVWXYZ") + [
    "Num" + str(i) for i in range(10)] + ["F" + str(i) for i in range(1, 13)] + (
    "Space Tab Enter Backspace Delete Insert Home End Left Right Up Down PageUp PageDown "
    "Minus Equal Comma Period Slash Semicolon Quote Backslash LeftBracket RightBracket Ro Yen "
    "Escape LShift RShift LCtrl RCtrl LAlt RAlt LMeta RMeta").split()
PROTECTED = {"LMeta", "Escape", "LCtrl", "RCtrl", "LShift", "RShift", "LAlt", "RAlt", "RMeta",
             "Delete", "Num2", "F7", "F1", "F2", "F5", "B", "V"}
MODS = {"LCtrl", "LShift", "LAlt", "LMeta"}
MAX = 65536


class Refused(Exception):
    pass


def require(test, why="設定が対象外か、形式が正しくありません"):
    if not test:
        raise Refused(why)


def decode(raw):
    def unique(pairs):
        require(len(dict(pairs)) == len(pairs), "項目が重複しています")
        return dict(pairs)
    return json.loads(raw, object_pairs_hook=unique)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read(path):
    require(not path.is_symlink() and path.is_file() and path.stat().st_size <= MAX)
    return path.read_bytes()


def atomic(path, data):
    require(not path.is_symlink())
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(data)
        tmp.flush()
        os.fsync(tmp.fileno())
    try:
        os.replace(tmp.name, path)
    finally:
        Path(tmp.name).unlink(missing_ok=True)


def mapping(value):
    if isinstance(value, str):
        value = {"tap": value}
    require(isinstance(value, dict))
    if "hold_layer" in value:
        require(set(value) == {"tap", "hold_layer", "after", "typing"}
                and value["after"] == "never" and value["typing"] == "at_once"
                and value["hold_layer"] in LAYERS[1:])
    else:
        require(set(value) == {"tap"})
    tap = value["tap"]
    require(isinstance(tap, str))
    parts = tap.split("+")
    require(parts[-1] in KEYS and all(k in MODS for k in parts[:-1])
            and len(parts) == len(set(parts)) and len(parts) <= 4)
    return {"tap": tap, "hold": value.get("hold_layer", "none")}


def groups(raw):
    doc = tomllib.loads(raw.decode())
    require(doc["version"] == 1 and len(doc["keyboard"]) == 1)
    kb = doc["keyboard"][0]
    require(kb["match"] == "*" and kb["exact_modifiers"] is True)
    result = {"base": kb["keys"]}
    for row in kb["when"]:
        layer = row.get("layer")
        if layer in LAYERS[1:]:
            require(layer not in result and set(row) == {"layer", "keys"})
            result[layer] = row["keys"]
    require(set(result) == set(LAYERS))
    return result


def locate(text, layer, key):
    # Accept exactly one direct assignment in the selected plain section.
    blocks = re.split(r"(?m)(?=^\[\[keyboard\.when\]\]\s*$)", text)
    offset = 0
    matches = []
    for n, block in enumerate(blocks):
        targets = (layer == "base" and n == 0) or (
            layer != "base" and re.search(r'(?m)^layer = "' + layer + r'"$', block))
        if targets:
            for m in re.finditer(r"(?m)^" + key + r"[ \t]*=[ \t]*([^#\r\n]*?)[ \t]*(?:#.*)?$", block):
                matches.append((offset + m.start(1), offset + m.end(1)))
        offset += len(block)
    require(len(matches) == 1, "単純な既存の割り当てだけ編集できます")
    return matches[0]


def propose(raw, changes):
    require(isinstance(changes, list) and 1 <= len(changes) <= 8)
    rows = groups(raw)
    expected = tomllib.loads(raw.decode())
    text = raw.decode()
    diffs, seen = [], set()
    for op in changes:
        require(type(op) is dict and set(op) <= {"layer", "key", "tap", "hold"})
        layer, key = op["layer"], op["key"]
        require(layer in LAYERS and key in KEYS and key not in PROTECTED,
                "保護キー、未知のキーまたは未対応のレイヤーです")
        require((layer, key) not in seen, "同じ位置の指定が複数あります")
        seen.add((layer, key))
        require(key in rows[layer], "この位置には直接の割り当てがありません")
        before = mapping(rows[layer][key])
        tap = op.get("tap", before["tap"])
        hold = op.get("hold", before["hold"])
        require(hold in ["none", *LAYERS[1:]])
        require(hold == "none" or hold != layer, "同じレイヤーへの循環です")
        new = tap if hold == "none" else dict(tap=tap, hold_layer=hold, after="never", typing="at_once")
        require(type(tap) is str)
        after = mapping(new)
        require(before != after, "変更がありません")
        require(tap.split("+")[-1] not in MODS | {"RCtrl", "RShift", "RMeta", "RAlt"} or tap == before["tap"],
                "修飾キーだけの新しい割り当てには対応していません")
        start, end = locate(text, layer, key)
        literal = json.dumps(tap) if hold == "none" else (
            f'{{ tap = "{tap}", hold_layer = "{hold}", after = "never", typing = "at_once" }}')
        text = text[:start] + literal + text[end:]
        kb = expected["keyboard"][0]
        target = kb if layer == "base" else next(w for w in kb["when"] if w.get("layer") == layer)
        target["keys"][key] = new
        diffs.append({"layer": layer, "key": key, "before": before, "after": after})
    require(tomllib.loads(text) == expected, "指定範囲外の差分です")
    candidate = text.encode()
    updated = groups(candidate)
    def reachable(base):
        return {v if isinstance(v, str) else v.get("tap") for v in base.values()}
    # Keep all base letters that were available, as well as editing, escape and modifiers.
    required = (set("ABCDEFGHIJKLMNOPQRSTUVWXYZ") & reachable(rows["base"])) | {
        "Enter", "Backspace", "Escape", "Space", "Tab", "LCtrl", "LMeta", "LShift"}
    require(required <= reachable(updated["base"]), "基本入力が失われます。入れ替えは同じ案にまとめてください")
    triggers = {v.get("hold_layer") for v in updated["base"].values() if isinstance(v, dict)}
    require(set(LAYERS[1:]) <= triggers, "入れなくなるレイヤーがあります")
    for d in diffs:
        layer, key = d["layer"], d["key"]
        if d["after"]["tap"] != d["before"]["tap"]:
            for other, v in updated[layer].items():
                output = v if isinstance(v, str) else v.get("tap")
                require(key == other or output != d["after"]["tap"], "同じ段階の別キーと出力が重複します")
    require(len(candidate) <= MAX)
    return candidate, diffs


def summary(diffs):
    def name(m):
        return m["tap"] + (" / 併用 " + m["hold"] if m["hold"] != "none" else "")
    return "\n".join(f'{d["layer"]}・{d["key"]}    {name(d["before"])} → {name(d["after"])}'
                     for d in diffs)


class Layout:
    def __init__(self, home):
        self.exe = home / "Applications/keyrx service.app/Contents/MacOS/keyrx"
        self.state = home / ".local/state/keyrx-next"
        self.profiles = home / ".config/keyrx-next/profiles"
        self.file = self.profiles / (NAME + ".toml")
        self.directory = home / ".local/state/keyrx-layout"
        self.directory.mkdir(parents=True, exist_ok=True, mode=0o700)
        require(not self.directory.is_symlink())
        self.pending = self.directory / "pending.json"
        self.undo = self.directory / "undo.json"

    @contextlib.contextmanager
    def locked(self):
        with (self.directory / "lock").open("a") as fd:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            yield

    def command(self, *args, folder=None):
        return [self.exe, "--json", "--profiles", folder or self.profiles, "--state", self.state,
                "--socket", (folder / "offline" if folder else self.state / "control.sock"), *args]

    def cli(self, *args, folder=None):
        result = subprocess.run(self.command(*args, folder=folder), stdin=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL, stdout=subprocess.PIPE, timeout=7)
        require(result.returncode == 0, "KeyRx の応答または配列検査を確認してください")
        return json.loads(result.stdout)["ok"]

    def check(self, data):
        with tempfile.TemporaryDirectory(dir=self.directory) as tmp:
            folder = Path(tmp)
            (folder / (NAME + ".toml")).write_bytes(data)
            checked = self.cli("profiles", "check", NAME, folder=folder)
            require(not checked["notes"], "KeyRx が警告を返したため中止しました")
            return {"rules": checked["rules"], "layers": len(checked["layers"])}

    def active(self, raw, trial=False):
        require(not (self.profiles / (NAME + ".rhai")).exists(), "同名スクリプトと競合しています")
        s = self.cli("status")
        running = s.get("running") or {}
        require(s["mode"] == "remapping" and s["profile"] == NAME and
                running.get("on_trial") is trial and s["keyboards_held"] > 0 and
                not s.get("stuck_keys") and not s.get("other_remappers") and not s["recording"]
                and not s.get("keys_hidden_by") and not s.get("crashes_in_a_row")
                and not s.get("record_seconds_left") and s["session"] == "present",
                "対象配列での稼働とキーボード取得を確認してください")
        rules = self.cli("rules")
        require(rules["fingerprint"] == running["fingerprint"] and
                tomllib.loads(rules["text"]) == tomllib.loads(raw.decode()),
                "ファイルと実効配列が一致しません")
        return running["fingerprint"]

    def prepare(self, raw, spec):
        if spec["kind"] == "edit":
            new, diff = propose(raw, spec["changes"])
        else:
            require(spec["kind"] == "restore")
            undo = decode(read(self.undo))
            require(digest(raw) == undo["after"], "バックアップ後に別の変更があります")
            require(re.fullmatch("[a-f0-9]{32}", undo["id"]))
            new = read(self.directory / (undo["id"] + ".toml"))
            require(digest(new) == undo["before"])
            rebuilt, changes = propose(new, undo["changes"])
            require(rebuilt == raw)
            diff = [dict(d, before=d["after"], after=d["before"]) for d in changes]
        return new, diff, self.check(new)

    def preview(self, spec):
        if self.pending.exists():
            require(time.time() > decode(read(self.pending))["expires"],
                    "未確認の案があります。先に確認または取消してください")
        raw = read(self.file)
        fingerprint = self.active(raw)
        new, diff, stats = self.prepare(raw, spec)
        ticket = secrets.token_hex(16)
        info = dict(ticket=ticket, spec=spec, before=digest(raw), after=digest(new),
                    active=fingerprint, expires=int(time.time()) + 900)
        atomic(self.pending, json.dumps(info).encode())
        return dict(ticket=ticket, changes=diff, preview=summary(diff), **stats,
                    next="未適用です。15分以内に本人が Review.command を開いてください")

    def review(self, confirm):
        with self.locked():
            plan = decode(read(self.pending))
            raw = read(self.file)
            require(plan["before"] == digest(raw) and time.time() < plan["expires"],
                    "変更または期限切れを検出しました。案を取り消して作り直してください")
            new, diff, stats = self.prepare(raw, plan["spec"])
            require(plan["after"] == digest(new) and self.active(raw) == plan["active"])
            question = (f'{NAME}   {stats["rules"]} ルール / {stats["layers"]} 層\n' +
                        summary(diff) + "\n\n全キーを離してください。緊急停止はEscを5秒です。")
            if not confirm(question, False):
                self.pending.unlink()
                return "取り消しました"
            require(self.active(raw) == plan["active"] and read(self.file) == raw
                    and time.time() < plan["expires"], "同時変更か期限切れです")
            backup = secrets.token_hex(16)
            atomic(self.directory / (backup + ".toml"), raw)
            require(read(self.file) == raw and decode(read(self.pending)) == plan)
            require(self.active(raw) == plan["active"] and read(self.file) == raw)
            atomic(self.file, new)
            # No rollback based solely on the CLI exit code. The service may
            # have accepted Keep before the reply or the trial process was lost.
            requested = False
            acknowledged = False

            def keep():
                nonlocal requested, acknowledged
                requested = True
                self.cli("profiles", "keep")
                acknowledged = True

            try:
                try:
                    self.trial(new, confirm, keep)
                except Exception:
                    if not requested:
                        raise
                if not requested:
                    return "保存せず元に戻しました"
                require(read(self.file) == new, "保存中に外部で変更されました。上書きしません")
                outcome = self.settled(raw, new, plan["active"])
                if outcome == "old" and not acknowledged:
                    require(read(self.file) == new, "保存中に外部で変更されました")
                    atomic(self.file, raw)
                    return "保存されず、元の実効配列とファイルの一致を確認しました"
                require(read(self.file) == new, "保存中に外部で変更されました")
                if plan["spec"]["kind"] == "edit":
                    undo = dict(id=backup, before=digest(raw), after=digest(new),
                                changes=plan["spec"]["changes"])
                    atomic(self.undo, json.dumps(undo).encode())
                else:
                    self.undo.unlink()
                require(outcome == "new",
                        "保持結果が未確認です。新しいファイルと控えを残しました。実効配列を確認してください")
                if not acknowledged:
                    require(self.persisted(new),
                            "実効配列は変更済みですが再起動後の保持は未確認です。控えを残しました")
                return "保存済み・実効配列と一致しました"
            finally:
                if not requested and read(self.file) == new:
                    atomic(self.file, raw)
                self.pending.unlink(missing_ok=True)

    def persisted(self, new):
        try:
            saved = decode(read(self.state / "kept.json"))
            return (saved["profile"] == NAME and
                    tomllib.loads(saved["plain"]) == tomllib.loads(new.decode()))
        except (OSError, KeyError, TypeError, ValueError, Refused):
            return False

    def settled(self, raw, new, previous):
        # The trial owner has exited. Require non-trial status and matching
        # rules, not just the same profile name. Never send a second Keep.
        for _ in range(3):
            try:
                self.active(new)
                return "new"
            except Refused:
                pass
            except (OSError, KeyError, ValueError, subprocess.SubprocessError):
                return "unknown"
            try:
                if self.active(raw) == previous:
                    return "old"
            except Refused:
                pass
            except (OSError, KeyError, ValueError, subprocess.SubprocessError):
                return "unknown"
            time.sleep(0.1)
        return "unknown"

    def trial(self, new, confirm, keep):
        proc = subprocess.Popen(self.command("profiles", "use", NAME), stdin=subprocess.DEVNULL,
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            for _ in range(40):
                time.sleep(0.05)
                if proc.poll() is not None:
                    return False
                if self.cli("status").get("trial_seconds_left") is not None:
                    break
            self.active(new, trial=True)
            if not confirm("この配列を保存しますか？ 取消・時間切れで元に戻ります。", True):
                return False
            self.active(new, trial=True)
            require(proc.poll() is None and read(self.file) == new)
            keep()
            return True
        finally:
            # Dropping this client's connection rolls back its own trial only.
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=5)

def obj(properties, needed=()):
    return {"type": "object", "properties": properties, "required": list(needed),
            "additionalProperties": False}


def choice(values):
    return {"type": "string", "enum": values}


EDIT = obj({"layer": choice(LAYERS), "key": choice(sorted(set(KEYS) - PROTECTED)),
            "tap": {"type": "string", "description": "単押し出力。Home、LCtrl+W、Num0 など"},
            "hold": choice(["none", *LAYERS[1:]])}, ["layer", "key"])
TOOLS = {
    "layout_info": ("実効配列と保存内容を照合し、指定位置を調べます。base は通常、mod10 は左Command併用。",
                    obj({"layer": choice(LAYERS), "key": choice(KEYS)})),
    "layout_preview": ("既存位置の単押し・併用レイヤー変更を検査し、本人確認待ちにします。適用はできません。",
                       obj({"changes": {"type": "array", "items": EDIT, "minItems": 1, "maxItems": 8}},
                           ["changes"])),
    "layout_pending": ("未適用の案を再確認します。", obj({})),
    "layout_cancel": ("未適用の案を取り消します。", obj({"ticket": {"type": "string"}}, ["ticket"])),
    "layout_restore_preview": ("直前の変更を戻す案を作ります。復元にも本人確認が必要です。", obj({}))
}


def tool(layout, name, args):
    require(name in TOOLS and type(args) is dict)
    schema = TOOLS[name][1]
    require(set(schema["required"]) <= set(args) <= set(schema["properties"]))
    with layout.locked():
        if name == "layout_info":
            raw = read(layout.file)
            layout.active(raw)
            layer = args.get("layer", "base")
            key = args.get("key")
            require(layer in LAYERS and ("key" not in args or key in KEYS))
            table = groups(raw)[layer]
            result = dict(profile=NAME, layer=layer, available=LAYERS, **layout.check(raw))
            if key:
                result["key"] = key
                result["direct"] = mapping(table[key]) if key in table else None
            else:
                result["keys"] = sorted(k for k in table if k in KEYS)
            return result
        if name == "layout_preview":
            return layout.preview(dict(kind="edit", changes=args["changes"]))
        if name == "layout_restore_preview":
            return layout.preview(dict(kind="restore"))
        if not layout.pending.exists():
            return {"pending": False}
        plan = decode(read(layout.pending))
        if name == "layout_cancel":
            require(plan["ticket"] == args["ticket"], "取り消す案の番号が違います")
            layout.pending.unlink()
            return {"cancelled": True}
        status = dict(ticket=plan["ticket"], pending=True)
        raw = read(layout.file)
        if time.time() > plan["expires"] or digest(raw) != plan["before"]:
            return dict(status, expired=True)
        _, diff, _ = layout.prepare(raw, plan["spec"])
        return dict(status, preview=summary(diff))


def respond(layout, msg):
    require(type(msg) is dict and msg["jsonrpc"] == "2.0")
    method = msg["method"]
    params = msg.get("params", {})
    out = {"jsonrpc": "2.0", "id": msg["id"]}
    if method == "initialize":
        versions = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"]
        version = params.get("protocolVersion")
        result = dict(protocolVersion=version if version in versions else versions[-1],
                      capabilities={"tools": {"listChanged": False}},
                      serverInfo={"name": "keyrx-layout", "version": "0.1.0"},
                      instructions="日本語で差分を説明し、適用は必ず本人の Review.command に任せてください。")
    elif method == "ping":
        result = {}
    elif method == "tools/list":
        result = {"tools": [dict(name=k, description=desc, inputSchema=schema)
                            for k, (desc, schema) in TOOLS.items()]}
    elif method == "tools/call":
        error = True
        try:
            value = tool(layout, params["name"], params.get("arguments", {}))
            text = json.dumps(value, ensure_ascii=False)
            error = False
        except Refused as e:
            text = str(e)
        except Exception:
            text = "処理できません。指定内容、確認待ちの案、KeyRx の状態を確認してください"
        result = dict(isError=error, content=[dict(type="text", text=text)])
    else:
        return dict(out, error={"code": -32601, "message": "Method not found"})
    return dict(out, result=result)


def serve(layout):
    while line := sys.stdin.buffer.readline(MAX + 1):
        if len(line) > MAX:
            return
        try:
            msg = decode(line)
            if isinstance(msg, dict) and "id" not in msg:
                continue
            response = respond(layout, msg)
        except Exception:
            response = dict(jsonrpc="2.0", id=None, error={"code": -32600, "message": "Invalid request"})
        print(json.dumps(response, ensure_ascii=False), flush=True)


def dialog(message, saving):
    # Static script; the validated description is data, never source code.
    script = '''on run argv
        set r to display dialog (item 1 of argv) with title "KeyRx 配列の確認" buttons {"取消", item 2 of argv} default button 1 cancel button 1 giving up after (item 3 of argv as integer)
        if gave up of r then return "cancel"
        return "approved"
    end run'''
    result = subprocess.run(["/usr/bin/osascript", "-e", script, message,
                             "保存" if saving else "試す", "10" if saving else "90"],
                            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=100)
    return result.returncode == 0 and result.stdout.strip() == b"approved"


def main():
    os.umask(0o077)
    layout = Layout(Path.home())
    if sys.argv[1:] == ["stdio"]:
        serve(layout)
        return
    require(sys.stdin.isatty() and sys.stdout.isatty())
    if sys.argv[1:] == ["import"]:
        script = ('text returned of (display dialog "変更案JSONのみを貼り付けてください" '
                  'with title "KeyRx 配列案の取込" default answer "" '
                  'buttons {"取消", "検査"} default button 2 cancel button 1)')
        entry = subprocess.run(["/usr/bin/osascript", "-e", script], capture_output=True)
        if entry.returncode:
            return
        require(0 < len(entry.stdout) <= MAX)
        print(tool(layout, "layout_preview", decode(entry.stdout))["preview"])
    elif sys.argv[1:] == ["restore"]:
        print(tool(layout, "layout_restore_preview", {})["preview"])
    elif sys.argv[1:] == ["cancel"]:
        p = tool(layout, "layout_pending", {})
        if p.get("pending"):
            tool(layout, "layout_cancel", {"ticket": p["ticket"]})
        print("確認待ちの案はありません")
        return
    else:
        require(sys.argv[1:] == ["review"])
    print(layout.review(dialog))


if __name__ == "__main__":
    try:
        main()
    except Refused as exc:
        sys.exit(str(exc))
    except Exception:
        sys.exit("処理を中止しました。確認待ちの案、保存ファイル、KeyRx の状態を確認してください。")
