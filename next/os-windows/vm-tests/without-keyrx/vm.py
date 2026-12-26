#!/usr/bin/env python3
"""Pretends to be windows-vm.sh with a Windows in which keyrx does nothing, for
run.sh in this folder. A test that passes here proves nothing.

KIND  gone   keyrx never runs and says nothing
      says   it never runs, but whoever asks is told that all is well
      idle   it runs and says that all is well, but no rule works
"""
import json
import os
import re
import sys
import time
from pathlib import Path

HERE = Path(os.environ["STUB"])
KIND = os.environ["KIND"]
# Set 1 codes of the keys that the tests look at.
CODES = {"a": "1e", "b": "30", "c": "2e", "q": "10", "x": "2d", "shift": "2a", "ctrl": "1d",
         "spc": "39", "grave_accent": "29", "caps_lock": "3a", "henkan": "79", "muhenkan": "7b",
         "yen": "7d", "ro": "73", "hiragana": "70", "katakanahiragana": "70", "kp_4": "4b",
         "kp_7": "47", "kp_1": "4f", "num_lock": "e045", "esc": "01", "ret": "1c", "alt": "38"}
MODIFIERS = {"shift": "LShift", "ctrl": "LCtrl", "ctrl_r": "RCtrl", "alt": "LAlt", "meta_l": "LMeta"}
STATE = HERE / "state.json"
state = {"locked": False, "active": True, "desktop": True, "trust": "2000", "numlock": 0, "held": [],
         "explorer": 1, "typed": "", "raw": ""}
if STATE.exists():
    state.update(json.loads(STATE.read_text()))


def event(key, down):
    if key in MODIFIERS:
        name = MODIFIERS[key]
        state["held"] = [h for h in state["held"] if h != name] + [name] * down
    if key == "num_lock" and down:
        state["numlock"] ^= 1
    if key == "alt_r":  # a German layout
        event("ctrl", down)
    code = "e038" if key == "alt_r" else CODES.get(key, "7e")
    sign = "+" if down else "-"
    state["typed"] += f"{sign}{code} vk{ord(key[0]) - 32:x} {int(time.time() * 1000)}\n"
    state["raw"] += f"{sign} scan{code} vk00 flags00\n"


def keys(command, _keyboard, *rest):
    if command == "type":
        text = sys.stdin.read() if rest == ("-",) else rest[0]
        if state["locked"] or not state["active"] or not state["explorer"]:
            state.update(locked=False, active=True, explorer=1)
            return
        rest = list(text)
    if command in ("press", "type"):
        for chord in rest:
            together = chord.split("+")
            if chord == "meta_l+l":
                state["locked"] = True
            elif chord == "ctrl+alt+delete":
                state["desktop"] = False
            elif chord == "esc":
                state["desktop"] = True
            for key in together:
                event(key, True)
            for key in reversed(together):
                event(key, False)
    else:
        for key in rest:
            event(key, command == "down")


def state_line():
    word = {True: "yes", False: "no"}[state["locked"]]
    held = "+".join(sorted(state["held"]))
    return (f"at={int(time.time() * 1000)} locked={word} desktop={str(state['desktop']).lower()} "
            f"active={str(state['active']).lower()} trust={state['trust']} numlock={state['numlock']} "
            f"held={held} front=keyrx-desk")


def of_keyrx(text):
    """What only keyrx could answer."""
    if KIND == "gone":
        return ""
    if " worker" in text:
        return "4711" if KIND == "idle" else ""
    if "--json status" in text:
        return json.dumps({"mode": "remapping", "profile": state.get("profile")}, separators=(",", ":"))
    if "crashes" in text:
        return "0"
    if "autostart" in text and " on" not in text and " off" not in text:
        return "The service does not start when you sign in."
    if "status" in text:
        return "remapping\nprofile    vm"
    return ""


def powershell(where, text):
    if used := re.search(r"profiles use (\w+)", text):
        state["profile"] = used.group(1)
    if "Test-Path" in text and "test-vm" in text:
        return "True"
    if "echo up" in text:
        return "up"
    if "--front" in text:
        return "keyrx-desk"
    if "Clear-Content" in text:
        state["typed"] = state["raw"] = ""
        return ""
    if "Get-Content" in text:
        for name, answer in (("state.txt", state_line()), ("got.txt", state["typed"]), ("high.txt", state["typed"]),
                             ("raw.txt", state["raw"]), ("slow.txt", "ready\nslow\nslow"), ("low.txt", "ready, trust 0x1000")):
            if name in text:
                return answer
        return of_keyrx(text) if "crashes" in text or "status.txt" in text else ""
    if "LockWorkStation" in text:
        state["locked"] = True
    elif "tsdiscon" in text:
        state["active"] = False
    elif "logoff" in text and where == "--desktop":
        state["explorer"] = 0
    elif "Restart-Computer" in text:
        state.update(explorer=1, locked=False, active=True, held=[])
    elif "RunAs" in text:
        state["desktop"] = False
    elif "desk.exe -ArgumentList" in text:
        state["trust"] = "3000" if where == "--admin-desktop" else "2000"
    elif "--sign-in-screen" in text:
        away = state["locked"] or not state["active"] or not state["explorer"]
        return "yes" if away else "no"
    elif "--access" in text:
        what = re.search(r"--access (\w+)", text).group(1)
        return f"sticky={int(what == 'sticky')} filter={int(what == 'filter')}"
    elif "--held" in text:
        return "\n".join(state["held"])
    elif "desk.exe --end" in text:
        return "12"
    elif "Win32_Processor" in text:
        return "99"
    elif "Win32_Process" in text and "--raw" in text:
        return "0"
    elif "Get-Process explorer" in text and "Count" in text:
        return str(state["explorer"])
    elif "Get-WinEvent" in text:
        # It sleeps whenever it is asked to.
        state["slept"] = state.get("slept", 0) + 1
        return str(state["slept"])
    elif "GetFiles" in text:
        return r"\\.\pipe\keyrx-next-1-S-1-5" if KIND == "idle" else ""
    elif "keyrx" in text and "Start-Process" not in text:
        return of_keyrx(text)
    return ""


def main(arguments):
    command, *rest = arguments
    if command == "keys" and rest[0] != "click":
        keys(*rest)
    elif command == "run":
        where = rest.pop(0) if rest[0].startswith("--") else ""
        print(powershell(where, " ".join(rest)))
    STATE.write_text(json.dumps(state))


main(sys.argv[1:])
