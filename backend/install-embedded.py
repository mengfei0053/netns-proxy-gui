"""Install or update the GUI's bundled files from stdin, without executing them."""
import fcntl
import json
import os
import stat
import sys
import tempfile
from pathlib import Path

TARGET = Path('/usr/local/lib/netns-proxy-gui')
FILES = {'dns-relay.py': 0o644, 'probe-service.py': 0o644, 'capture.py': 0o644, 'netns-proxy': 0o755}
MAX_PAYLOAD = 64 * 1024


def protected(path, kind):
    info = path.lstat()
    if not kind(info.st_mode) or info.st_uid != 0 or info.st_mode & 0o022:
        raise RuntimeError(f'not a protected root-owned path: {path}')
    return info


def write_file(path, content, mode):
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix='.install-', delete=False) as tmp:
        pending = Path(tmp.name)
        try:
            tmp.write(content.encode('utf-8'))
            tmp.flush()
            os.fchmod(tmp.fileno(), mode)
            pending.replace(path)
        finally:
            pending.unlink(missing_ok=True)


def install(target, sources):
    if not isinstance(sources, dict) or sources.keys() != FILES.keys() or not all(
            isinstance(source, str) and source for source in sources.values()):
        raise ValueError('invalid installer payload')
    for parent in reversed(target.parents):
        protected(parent, stat.S_ISDIR)
    target.mkdir(mode=0o755, exist_ok=True)
    protected(target, stat.S_ISDIR)
    lock = os.open(target, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX)
        pending = []
        for name, mode in FILES.items():
            path = target / name
            try:
                info = protected(path, stat.S_ISREG)
            except FileNotFoundError:
                pass
            else:
                if stat.S_IMODE(info.st_mode) == mode and path.read_bytes() == sources[name].encode('utf-8'):
                    continue
            pending.append((path, sources[name], mode))
        # Validate both destinations before changing either; publish each file atomically.
        for path, source, mode in pending:
            write_file(path, source, mode)
    finally:
        os.close(lock)


def main():
    if os.geteuid() != 0:
        raise RuntimeError('administrator authorization is required')
    os.umask(0o022)
    raw = sys.stdin.buffer.read(MAX_PAYLOAD + 1)
    if len(raw) > MAX_PAYLOAD:
        raise ValueError('installer payload exceeds the limit')
    try:
        sources = json.loads(raw)
    except (ValueError, UnicodeError) as error:
        raise ValueError('could not decode the installer payload') from error
    install(TARGET, sources)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, RuntimeError) as error:
        print(f'install: {error}', file=sys.stderr)
        sys.exit(1)
