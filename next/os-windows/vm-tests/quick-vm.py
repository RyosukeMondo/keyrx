#!/usr/bin/env python3
"""windows-vm.sh, but `run` goes through one lasting connection: 0.1 s instead of 7 to 17 s.

  quick-vm.py ...        the words of windows-vm.sh, which KEYRX_VM_SCRIPT names
  quick-vm.py --serve    started by itself; ends after 15 minutes without a command
  quick-vm.py --end      ends that server now

Only `run` is different. When Windows restarts, the next command connects again.
"""
import base64
import fcntl
import os
import pathlib
import select
import socket
import subprocess
import sys
import time

SCRIPT = os.environ.get("KEYRX_VM_SCRIPT", "windows-vm.sh")
FOLDER = pathlib.Path(os.environ.get("WORK", "/tmp"))
SOCKET = FOLDER / "quick-vm.sock"
IDLE, LONGEST = 900, 900
# Starting a helper takes minutes in a Windows that runs its own hypervisor.
CONNECT = int(os.environ.get("KEYRX_VM_CONNECT", "60"))


class Session:
    def __init__(self, where):
        self.where = where
        self.process = None
        self.rest = b""
        self.number = 0

    def line(self, seconds):
        """The next line, or nothing when the connection ends or stays silent."""
        end = time.monotonic() + seconds
        while b"\n" not in self.rest:
            left = end - time.monotonic()
            if left <= 0 or not select.select([self.process.stdout], [], [], left)[0]:
                return None
            new = os.read(self.process.stdout.fileno(), 65536)
            if not new:
                return None
            self.rest += new
        line, self.rest = self.rest.split(b"\n", 1)
        return line.decode().rstrip("\r")

    def close(self):
        if self.process:
            self.process.kill()
            self.process.wait()
        self.process, self.rest = None, b""

    def connect(self):
        self.close()
        self.process = subprocess.Popen([SCRIPT, "session", self.where], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.DEVNULL)
        return self.ask("", CONNECT)[0] == 0

    def run(self, text):
        if not (self.process and self.process.poll() is None) and not self.connect():
            self.close()
            return 255, b"no connection to Windows\n"
        return self.ask(text, LONGEST)

    def ask(self, text, seconds):
        self.number += 1
        encoded = base64.b64encode(text.encode()).decode()
        try:
            self.process.stdin.write(f"{self.number} {encoded}\n".encode())
            self.process.stdin.flush()
            answer = (self.line(seconds) or "").split(" ")
        except OSError:
            answer = []
        # Never the answer to another question.
        if len(answer) != 3 or answer[0] != str(self.number):
            self.close()
            return 255, b"the connection to Windows ended\n"
        return int(answer[1]) & 255, base64.b64decode(answer[2])


def serve():
    SOCKET.unlink(missing_ok=True)
    sessions = {}
    with socket.socket(socket.AF_UNIX) as server:
        server.bind(str(SOCKET))
        SOCKET.chmod(0o600)
        server.listen()
        server.settimeout(IDLE)
        while True:
            try:
                client = server.accept()[0]
            except TimeoutError:
                break
            with client, client.makefile("rwb") as stream:
                line = stream.readline()
                if line == b"end\n":
                    break
                where, text = (base64.b64decode(word).decode() for word in line.split())
                code, said = sessions.setdefault(where, Session(where)).run(text)
                try:
                    stream.write(bytes([code]) + said)
                    stream.flush()
                except OSError:
                    pass
    SOCKET.unlink(missing_ok=True)
    for session in sessions.values():
        session.close()


def server_socket():
    client = socket.socket(socket.AF_UNIX)
    with open(FOLDER / "quick-vm.lock", "w", encoding="utf-8") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            client.connect(str(SOCKET))
            return client
        except OSError:
            subprocess.Popen([sys.executable, __file__, "--serve"], stdin=subprocess.DEVNULL, start_new_session=True,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            time.sleep(0.05)
            try:
                client.connect(str(SOCKET))
                return client
            except OSError:
                pass
    sys.exit("quick-vm: its server does not start")


def main(arguments):
    if arguments == ["--serve"]:
        serve()
        return
    if arguments == ["--end"]:
        if SOCKET.exists():
            with server_socket() as client:
                client.sendall(b"end\n")
        return
    if arguments[:1] != ["run"]:
        os.execv(SCRIPT, [SCRIPT, *arguments])
    rest, where = arguments[1:], "ssh"
    if rest and rest[0] in ("--desktop", "--admin-desktop"):
        where = rest.pop(0)[2:]
    words = [base64.b64encode(word.encode()) for word in (where, " ".join(rest))]
    with server_socket() as client, client.makefile("rwb") as stream:
        stream.write(b" ".join(words) + b"\n")
        stream.flush()
        answer = stream.read()
    sys.stdout.buffer.write(answer[1:])
    sys.stdout.flush()
    sys.exit(answer[0] if answer else 255)


main(sys.argv[1:])
