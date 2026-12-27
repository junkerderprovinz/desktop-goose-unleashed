#!/usr/bin/env python3
"""Opens the settings on an X screen, clicks until something changes in them and fails unless the app hears of it.

  settings-reach-the-app.py <command>...
"""

import json
import subprocess
import sys
import threading
import time

app = subprocess.Popen(sys.argv[1:] + ["--window", "settings"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
changed = threading.Event()


def order(what):
    app.stdin.write(json.dumps(what).encode() + b"\n")
    app.stdin.flush()


def listen():
    for line in app.stdout:
        ask = json.loads(line)
        if ask["name"] == "changed":
            changed.set()
        elif ask["name"] != "poke":
            order({"reply": {"id": ask["id"], "answer": {"Ok": None}}})


def window():
    search = ["xdotool", "search", "--onlyvisible", "--name", "^Settings$"]
    for _ in range(60):
        found = subprocess.run(search, capture_output=True, text=True).stdout.split()
        if found:
            return found[-1]
        time.sleep(1)
    sys.exit("::error::the settings never opened")


threading.Thread(target=listen, daemon=True).start()
order({"open": {"title": "Settings", "settings": {"helper": "goose", "language": "en", "sound": False}}})
settings = window()
time.sleep(8)
# The choices and switches stand on the right half of the page.
for y in range(120, 700, 40):
    for x in (560, 720, 880):
        subprocess.run(["xdotool", "mousemove", "--window", settings, str(x), str(y), "click", "1"], check=True)
        if changed.wait(0.4):
            print(f"the app heard of a change after a click at {x}, {y}")
            app.kill()
            sys.exit()
app.kill()
sys.exit("::error::no change in the settings reached the app")
