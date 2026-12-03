import os
import signal
import subprocess
import time

ROOT = os.environ.get('STUB_REPO_ROOT', '/Users/tonminh-mac/Documents/GitHub/nudge')
WT = os.environ.get('STUB_WORKTREE', ROOT + '/.worktrees/fe-stub-pages')
BIN = os.environ.get('STUB_SERVER_BIN', ROOT + '/rust/target/debug/nudge-server')
PORT = os.environ.get('STUB_PORT', '3077')
DATABASE = os.environ.get('STUB_DATABASE', 'nudge_stub_parity')
REDIS = os.environ.get('STUB_REDIS', 'redis://127.0.0.1:6380/7')
ENV_FILE = os.environ.get('STUB_ENV_FILE', '/tmp/nudge-server.env')
PID = '/tmp/nudge-stub-server.pid'
LOG = '/tmp/nudge-stub-server.log'

if os.path.exists(PID):
    try:
        os.kill(int(open(PID).read().strip()), signal.SIGTERM)
        time.sleep(3)
    except (ProcessLookupError, ValueError):
        pass

env = dict(os.environ)
for line in open(ENV_FILE):
    line = line.strip()
    if '=' in line and not line.startswith('#'):
        k, v = line.split('=', 1)
        env[k] = v
env['PG_DATABASE_URL'] = 'postgres://postgres:postgres@127.0.0.1:5444/' + DATABASE
env['NODE_PORT'] = PORT
env['SERVER_URL'] = 'http://127.0.0.1:' + PORT
env['REDIS_URL'] = REDIS
env['NUDGE_FRONTEND_DIST'] = WT + '/rust/crates/front-app/dist'
env['RUST_LOG'] = env.get('RUST_LOG', 'info')

out = open(LOG, 'ab', buffering=0)
proc = subprocess.Popen([BIN], cwd=WT + '/rust', env=env, stdout=out, stderr=out,
                        stdin=subprocess.DEVNULL, start_new_session=True)
open(PID, 'w').write(str(proc.pid))
for _ in range(30):
    time.sleep(2)
    if subprocess.run(['curl', '-s', '-o', '/dev/null', '-w', '%{http_code}',
                       'http://127.0.0.1:' + PORT + '/'],
                      capture_output=True, text=True).stdout == '200':
        break
tail = open(LOG, 'rb').read().decode('utf-8', 'replace')[-800:]
print('pid=%s alive=%s port=%s' % (proc.pid, proc.poll() is None, PORT))
print(tail)
