# Run argv as a child subreaper's only child, reap every process orphaned
# under it as it ends, and once the child exits, end and reap what it left
# (da_iy6sxy2g). test.mjs runs itself under this on Linux.
#
# A test file's process orphans processes as it goes: the tmpdir reaper's
# `sh`, by design (support/tmpdir.mjs), Chromium's helpers that outlive the
# browser, a native peer its parent-death signal ends (support/sync.mjs). An
# orphan goes to the nearest subreaper, else PID 1, and a CI job container's
# PID 1 never waits: each stayed a zombie, counted in `pids.current` until the
# job ended, about three a file (227 per 70 files, da_ywyu5fpu). Node cannot
# be a subreaper, so this is.
import ctypes, os, signal, sys, time

ctypes.CDLL(None).prctl(36, 1, 0, 0, 0)  # PR_SET_CHILD_SUBREAPER
# Held from before the fork until they are forwarded, so none ends this
# process alone and orphans the run.
sigs = {signal.SIGINT, signal.SIGTERM, signal.SIGHUP}
signal.pthread_sigmask(signal.SIG_BLOCK, sigs)
child = os.fork()
if child == 0:
    signal.pthread_sigmask(signal.SIG_UNBLOCK, sigs)
    os.execvp(sys.argv[1], sys.argv[1:])


def forward(n, _):
    try:
        os.kill(child, n)
    except OSError:
        pass


for s in sigs:
    signal.signal(s, forward)
signal.pthread_sigmask(signal.SIG_UNBLOCK, sigs)
me = str(os.getpid())


def children():
    for p in os.listdir('/proc'):
        try:
            if p.isdigit() and open(f'/proc/{p}/stat').read().rsplit(')', 1)[1].split()[1] == me:
                yield int(p)
        except OSError:
            pass


while True:
    pid, status = os.wait()
    if pid == child:
        code = os.waitstatus_to_exitcode(status)
        break
# Four seconds for what is left to end on its own: the tmpdir reaper's
# `rm -rf` passes, a second apart (support/tmpdir.mjs).
grace = time.monotonic() + 4
while time.monotonic() < grace:
    try:
        if not os.waitpid(-1, os.WNOHANG)[0]:
            time.sleep(0.05)
    except ChildProcessError:
        break
while True:
    for p in children():
        try:
            os.kill(p, signal.SIGKILL)
        except OSError:
            pass
    try:
        os.wait()
    except ChildProcessError:
        break
sys.exit(code if code >= 0 else 128 - code)
