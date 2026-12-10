"""Bounded output collection for the one-shot command runner."""
import os
import selectors
import subprocess
import time
from contextlib import suppress

OUTPUT_LIMIT = 16 * 1024


def capture(argv, env):
    chunks = {'stdout': bytearray(), 'stderr': bytearray()}
    truncated = False
    deadline = time.monotonic() + 28
    with subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, env=env, cwd='/') as child:
        try:
            assert child.stdout is not None and child.stderr is not None
            with selectors.DefaultSelector() as selector:
                selector.register(child.stdout, selectors.EVENT_READ, 'stdout')
                selector.register(child.stderr, selectors.EVENT_READ, 'stderr')
                while selector.get_map():
                    remaining = deadline - time.monotonic()
                    if remaining <= 0:
                        raise subprocess.TimeoutExpired(argv[0], 28)
                    for key, _ in selector.select(remaining):
                        block = os.read(key.fd, 8192)
                        if not block:
                            selector.unregister(key.fileobj)
                            continue
                        output = chunks[key.data]
                        room = OUTPUT_LIMIT - len(output)
                        truncated |= len(block) > room
                        output.extend(block[:room])
            code = child.wait(timeout=max(0, deadline - time.monotonic()))
        except BaseException:
            with suppress(ProcessLookupError):
                child.kill()
            raise
    return {'exit_code': code, 'stdout': chunks['stdout'].decode('utf-8', 'replace'),
            'stderr': chunks['stderr'].decode('utf-8', 'replace'), 'truncated': truncated}
