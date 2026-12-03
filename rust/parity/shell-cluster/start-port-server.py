#!/usr/bin/env python3
"""Serve this worktree's freshly built trunk bundle on :3023 against a private DB.

Reads the shared base env (signing key) from /tmp/nudge-server.env and overrides
only the lane-specific keys: PG_DATABASE_URL, NODE_PORT, SERVER_URL, REDIS_URL,
NUDGE_FRONTEND_DIST. Uses main's already-built nudge-server binary (no lane
compilation). Writes its own pid/log so it never clobbers another lane's server.
"""

import os
import signal
import subprocess
import sys
import time

ROOT = "/Users/tonminh-mac/Documents/GitHub/nudge"
WT = ROOT + "/.worktrees/shell-cluster"
BIN = os.environ.get("SHELL_SERVER_BIN", ROOT + "/rust/target/debug/nudge-server")
PORT = os.environ.get("SHELL_PORT", "3023")
DATABASE = os.environ.get("SHELL_DATABASE", "nudge_shell_parity")
REDIS = os.environ.get("SHELL_REDIS", "redis://127.0.0.1:6380/9")
ENV_FILE = os.environ.get("SHELL_ENV_FILE", "/tmp/nudge-server.env")
PID = "/tmp/nudge-shell-server.pid"
LOG = "/tmp/nudge-shell-server.log"

if os.path.exists(PID):
    try:
        os.kill(int(open(PID).read().strip()), signal.SIGTERM)
        time.sleep(3)
    except (ProcessLookupError, ValueError):
        pass

env = dict(os.environ)
for line in open(ENV_FILE):
    line = line.strip()
    if "=" in line and not line.startswith("#"):
        k, v = line.split("=", 1)
        env[k] = v
env["PG_DATABASE_URL"] = "postgres://postgres:postgres@127.0.0.1:5444/" + DATABASE
env["NODE_PORT"] = PORT
env["SERVER_URL"] = "http://127.0.0.1:" + PORT
env["REDIS_URL"] = REDIS
env["NUDGE_FRONTEND_DIST"] = WT + "/rust/crates/front-app/dist"
env["RUST_LOG"] = env.get("RUST_LOG", "info")

out = open(LOG, "ab", buffering=0)
proc = subprocess.Popen([BIN], cwd=WT + "/rust", env=env, stdout=out, stderr=out,
                        stdin=subprocess.DEVNULL, start_new_session=True)
open(PID, "w").write(str(proc.pid))
for _ in range(30):
    time.sleep(2)
    if subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}",
                       "http://127.0.0.1:" + PORT + "/"],
                      capture_output=True, text=True).stdout == "200":
        break
tail = open(LOG, "rb").read().decode("utf-8", "replace")[-600:]
print("pid=%s alive=%s port=%s db=%s" % (proc.pid, proc.poll() is None, PORT, DATABASE))
print(tail)
sys.exit(0 if proc.poll() is None else 1)
