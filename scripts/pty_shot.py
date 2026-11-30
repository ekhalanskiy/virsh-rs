#!/usr/bin/env python3
"""Drive the TUI in a real pty (100x30) and dump the rendered screen as text."""
import fcntl
import os
import pty
import select
import struct
import sys
import termios
import time

import pyte

BIN = os.environ.get(
    "VIRSH_RS_BIN", "/mnt/SSD/Programming/Rust/Virsh-rs/target/debug/virsh-rs"
)
mode = sys.argv[1] if len(sys.argv) > 1 else "main"

screen = pyte.Screen(100, 30)
stream = pyte.ByteStream(screen)

pid, fd = pty.fork()
if pid == 0:
    os.environ["TERM"] = "xterm-256color"
    os.execv(BIN, [BIN, "--lang", "ru"])

fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))


def pump(seconds=0.7):
    end = time.time() + seconds
    while time.time() < end:
        ready, _, _ = select.select([fd], [], [], 0.1)
        if not ready:
            continue
        try:
            data = os.read(fd, 65536)
        except OSError:
            return
        if not data:
            return
        stream.feed(data)


pump(2.0)

if mode == "down":
    os.write(fd, b"\x1b[B")
    pump(0.8)
elif mode == "confirm":
    # index 0 is a running VM: 'f' opens the confirm popup, then we cancel it
    os.write(fd, b"f")
    pump(0.8)
elif mode == "help":
    os.write(fd, b"?")
    pump(0.8)
elif mode == "en":
    os.write(fd, b"l")
    pump(0.8)
elif mode == "notice":
    os.write(fd, b"\x1b[B")
    pump(0.3)
    os.write(fd, b"h")  # graceful stop on an already stopped VM -> warn notice
    pump(1.0)

print("\n".join(line.rstrip() for line in screen.display))

if mode == "confirm":
    os.write(fd, b"n")  # dismiss the modal, otherwise 'q' is swallowed by it
    pump(0.4)
os.write(fd, b"q")
pump(0.5)

for _ in range(30):
    try:
        done, _ = os.waitpid(pid, os.WNOHANG)
    except ChildProcessError:
        break
    if done:
        break
    time.sleep(0.1)
else:
    os.kill(pid, 9)  # never leave the TUI running behind us
