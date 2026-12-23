"""Tries the app in an emulator (GitHub runs it): starts it, gives it an empty
database through the file picker, types, turns it, and keeps screenshots.

    python3 tools/android/try.py app.apk empty.db shots
"""
import os
import re
import subprocess
import sys
import time

APP = "io.github.jwmasekre.fallout2d20"
apk, db, shots = sys.argv[1:4]
os.makedirs(shots, exist_ok=True)


def adb(*args, check=True, binary=False):
    done = subprocess.run(["adb", *args], capture_output=True, timeout=180)
    if check and done.returncode:
        raise SystemExit(f"adb {' '.join(args)}: {done.stderr.decode(errors='replace')}{done.stdout.decode(errors='replace')}")
    return done.stdout if binary else done.stdout.decode(errors="replace")


def shot(name):
    with open(f"{shots}/{name}.png", "wb") as f:
        f.write(adb("exec-out", "screencap", "-p", binary=True))
    print("shot", name, flush=True)


def splash(name):
    """An almost empty picture: Android's own start screen."""
    return os.path.getsize(f"{shots}/{name}.png") < 60000


def tap(x, y, wait=1.5):
    adb("shell", "input", "tap", str(int(x)), str(int(y)))
    time.sleep(wait)


def alive():
    if not adb("shell", "pidof", APP, check=False).strip():
        shot("gone")
        raise SystemExit("the app is not running")


def responding():
    """Where the app is stuck, when Android says it doesn't answer."""
    ui = adb("shell", "dumpsys", "window", check=False)
    focus = " ".join(re.findall(r"mCurrentFocus=.*", ui))
    if "Not Responding" not in focus and APP in focus:
        return
    stacks("the focus is on " + focus)


def stacks(why):
    print("STACKS:", why)
    adb("root", check=False)
    time.sleep(2)
    adb("wait-for-device")
    out = adb("shell", f"debuggerd -b $(pidof {APP})", check=False)
    for part in out.split("\n\n"):
        name = part.strip().splitlines()[0] if part.strip() else ""
        if re.search(r"allout2d20|android_main|Thread-|tokio|fallout", name):
            print("\n".join(l[:230] for l in part.strip().splitlines()[:45]), "\n")


def tap_text(pattern, tries=10):
    """A tap in somebody else's app (the file picker), by what it says."""
    for _ in range(tries):
        adb("shell", "uiautomator", "dump", "/sdcard/ui.xml", check=False)
        ui = adb("shell", "cat", "/sdcard/ui.xml", check=False)
        for node in re.findall(r"<node [^>]*>", ui):
            said = " ".join(re.findall(r'(?:text|content-desc)="([^"]*)"', node))
            box = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
            if re.search(pattern, said) and box:
                l, t, r, b = map(int, box.groups())
                tap((l + r) / 2, (t + b) / 2, 2)
                return True
        time.sleep(1)
    print("not found:", pattern)
    return False


try:
    width, height = map(int, re.findall(r"(\d+)x(\d+)", adb("shell", "wm", "size"))[-1])
    print("screen", width, height, adb("shell", "wm", "density"))
    adb("install", "-r", apk)
    adb("push", db, "/sdcard/Download/fallout_2d20.db")
    adb("logcat", "-c")
    adb("shell", "am", "start", "-W", "-n", f"{APP}/.MainActivity")
    time.sleep(8)
    shot("1-start")
    alive()
    if splash("1-start"):
        stacks("still the splash screen")
    # starting it is where Android and Rust have to wait for each other
    for n in range(int(os.environ.get("STARTS", "0"))):
        adb("shell", "am", "force-stop", APP)
        if n % 3:
            # as if it had just been installed
            adb("shell", "pm", "clear", APP)
        time.sleep(1)
        adb("shell", "am", "start", "-W", "-n", f"{APP}/.MainActivity")
        for _ in range(12):
            time.sleep(1.5)
            shot("0-again")
            if not splash("0-again"):
                break
        else:
            stacks(f"start {n + 2} hangs")
            raise SystemExit("it doesn't always start")
    # the only wide button: try down the middle until the picker is up
    for y in range(int(height * 0.25), int(height * 0.65), int(height * 0.03)):
        tap(width / 2, y, 0.7)
        if APP not in adb("shell", "dumpsys", "activity", "activities", check=False).split("ResumedActivity", 1)[-1][:200]:
            break
    time.sleep(2)
    shot("2-picker")
    if not tap_text(r"fallout_2d20\.db"):
        tap_text(r"Show roots")
        tap_text(r"^\s*Downloads")
        shot("2-picker-downloads")
        tap_text(r"fallout_2d20\.db")
    time.sleep(4)
    shot("3-with-data")
    alive()
    # the taps of this part are for the emulator's 1080x2400 at 420 dpi
    for line in open(os.path.join(os.path.dirname(__file__), "taps.txt")):
        parts = line.split("#")[0].split()
        if not parts:
            continue
        what, rest = parts[0], parts[1:]
        if what == "tap":
            tap(*rest[:2])
        elif what == "type":
            # through the emulator's keyboard, as a hardware one would
            adb("shell", "input", "text", rest[0])
            time.sleep(1)
        elif what == "drag":
            adb("shell", "input", "swipe", *rest, "400")
            time.sleep(1.5)
        elif what == "key":
            adb("shell", "input", "keyevent", rest[0])
            time.sleep(1.5)
        elif what == "turn":
            adb("shell", "settings", "put", "system", "accelerometer_rotation", "0")
            adb("shell", "settings", "put", "system", "user_rotation", rest[0])
            time.sleep(4)
        elif what == "home-and-back":
            adb("shell", "input", "keyevent", "3")
            time.sleep(2)
            adb("shell", "am", "start", "-n", f"{APP}/.MainActivity")
            time.sleep(3)
        elif what == "wait":
            time.sleep(float(rest[0]))
        elif what == "idle":
            adb("logcat", "-c")
            time.sleep(6)
            busy = adb("logcat", "-d", "-s", "EGL_emulation", check=False).count("app_time_stats")
            print(f"idle: drew in {busy} of 6 seconds", rest)
        elif what == "shot":
            shot(rest[0])
        else:
            raise SystemExit(f"taps.txt: {line}")
        alive()
finally:
    log = adb("logcat", "-d", "-v", "brief", check=False)
    mine = [l for l in log.splitlines() if re.search(r"fallout|FATAL|AndroidRuntime|DEBUG  |RustStdout|libEGL|InputMethod", l)]
    with open(f"{shots}/log.txt", "w") as f:
        f.write("\n".join(mine[-1500:]))
    pids = set(re.findall(r"Start proc (\d+):io.github.jwmasekre", log))
    print("\n".join(l[:220] for l in log.splitlines() if re.search(r"E/|F/", l) and "fallout" in l or any(re.search(rf"\(\s*{p}\)", l) for p in pids))[-15000:])
