#!/usr/bin/env python3
"""Supervise the opencode workers of one run. Restarts crashed or hung workers, and
exits on the first event the orchestrator must handle (so a background Bash wakes it).

    sup.py <run-dir>        # run as background Bash with timeout 7200000; restart after each event

Watches every slice in slices.tsv that was launched (mon/<s>.pid) and is not done (mon/<s>.done).
Prints one of these lines, then exits:
    FINISHED <slice>        worker's last step ended with reason "stop" (marked done)
    OUT_OF_CREDIT <slice>   402 / insufficient balance / bad credential -> ask the owner
    GAVE_UP <slice>         more than 4 restarts
    ALL_DONE                nothing left to watch
"""
import os, re, subprocess, sys, time

RUN = os.path.abspath(sys.argv[1])
HERE = os.path.dirname(os.path.abspath(__file__))
LAUNCH = os.path.join(HERE, "launch.sh")
CONTINUE = os.path.join(HERE, "..", "continue.md")
STALL_S, MAX_RESTARTS = 600, 4

def f(s, kind): return {"pid": f"{RUN}/mon/{s}.pid", "done": f"{RUN}/mon/{s}.done",
                        "n": f"{RUN}/mon/{s}.restarts", "log": f"{RUN}/logs/{s}.log"}[kind]
def log(m): print(time.strftime("%H:%M:%S"), m, flush=True)
def alive(p): return subprocess.run(["kill", "-0", str(p)], capture_output=True).returncode == 0
def has_children(p): return bool(subprocess.run(["pgrep", "-P", str(p)], capture_output=True, text=True).stdout.strip())
def read(path): return open(path, errors="ignore").read() if os.path.exists(path) else ""

def active():
    out = []
    for line in read(f"{RUN}/slices.tsv").splitlines():
        s = line.split("\t")[0].strip()
        if s and not s.startswith("#") and os.path.exists(f(s, "pid")) and not os.path.exists(f(s, "done")):
            out.append(s)
    return out

def worktree(s):
    for line in read(f"{RUN}/slices.tsv").splitlines():
        c = line.split("\t")
        if c[0].strip() == s and len(c) > 2:
            return os.path.realpath(c[2].strip())
    return None

def busy(s):
    """True while any process (cargo, rustc, pnpm, a shell) runs with its cwd in the slice's worktree.
    opencode runs tool shells under its background service, not as children of `opencode run`,
    so has_children() misses long builds that print nothing."""
    wt = worktree(s)
    if not wt:
        return False
    try:
        out = subprocess.run(["lsof", "-a", "-d", "cwd", "-Fcn", "-u", str(os.getuid())],
                             capture_output=True, text=True, timeout=60).stdout
    except Exception:
        return False
    # Work processes only: the opencode client, MCP servers (paper, caveman) and Vite (node) live all the time.
    work = ("cargo", "rustc", "sh", "bash", "zsh", "sleep", "caffeinat", "pnpm", "git", "python3", "timeout",
            "clang", "ld", "xcodebuild", "actool", "codesign", "hdiutil", "thesis-wri", "paper-writ")
    cmd = None
    for l in out.splitlines():
        if l.startswith("c"):
            cmd = l[1:]
        elif l.startswith("n") and cmd and cmd.startswith(work) and (l[1:] == wt or l[1:].startswith(wt + "/")):
            return True
    return False

def finished(s):
    last = None
    for line in read(f(s, "log")).splitlines():
        if '"type":"tw_launch"' in line:   # steps before the latest (re)launch don't count
            last = None
            continue
        # A "stop" followed by background_wait means the worker waits on its own
        # background shells (cargo bench, perf runs): not finished.
        if any(t in line for t in ('"type":"step_finish"', '"type":"error"', '"type":"background_wait"')):
            last = line
    return bool(last) and '"reason":"stop"' in last

def out_of_credit(s):
    t = read(f(s, "log"))[-3000:].lower()
    return any(k in t for k in ("insufficient balance", "invalid credential", '"statuscode":402', "payment required"))

def session(s):
    m = re.search(r'"sessionID":"([^"]+)"', read(f(s, "log"))[:4000])
    return m.group(1) if m else None

def done(s, event):
    open(f(s, "done"), "w").write(event)
    log(f"{event} {s}"); sys.exit(0)

empty_since = time.time()
while True:
    slices = active()
    if slices:
        empty_since = time.time()
    elif time.time() - empty_since > 60:   # grace: a just-launched worker writes its pid late
        log("ALL_DONE"); sys.exit(0)
    for s in slices:
        pid = int(read(f(s, "pid")).strip() or 0)
        dead = not alive(pid)
        idle = time.time() - os.stat(f(s, "log")).st_mtime if os.path.exists(f(s, "log")) else 0
        if dead and out_of_credit(s):
            log(f"OUT_OF_CREDIT {s}"); sys.exit(0)
        if finished(s) and (dead or idle > 120):   # opencode may linger after the final step
            if not dead: os.kill(pid, 15)
            done(s, "FINISHED")
        if dead or (idle > STALL_S and not has_children(pid) and not busy(s)):
            n = int(read(f(s, "n")) or 0) + 1
            open(f(s, "n"), "w").write(str(n))
            ses = session(s)
            if n > MAX_RESTARTS or not ses:
                done(s, "GAVE_UP")
            log(f"{'EXITED' if dead else 'STALLED'} after {int(idle)}s idle, restart {s} #{n}")
            if not dead: os.kill(pid, 15)
            time.sleep(15)   # resuming right after a kill fails
            # Double fork: the worker is re-parented to launchd, so it survives
            # when this supervisor is killed at the Bash tool's 2 h limit
            # (a new session alone did not survive that in Issue 5).
            subprocess.run(["/bin/sh", "-c", 'nohup "$0" "$@" >/dev/null 2>&1 &', LAUNCH, RUN, s, ses, CONTINUE],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True, cwd="/tmp")
            time.sleep(20)
    time.sleep(30)
