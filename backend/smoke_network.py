"""Run only inside unshare -Urnm; verify kernel setup without host changes."""
import fcntl
import os
import subprocess
from pathlib import Path
from unittest.mock import patch

from test_backend import helper


def main():
    if os.geteuid() != 0 or '0 0 4294967295' in ' '.join(Path('/proc/self/uid_map').read_text().split()):
        raise SystemExit('Run inside unshare -Urnm, not with sudo.')
    try:
        user_ns = os.stat('/proc/self/ns/user').st_ino
        for ns in ('mnt', 'net'):
            with Path(f'/proc/self/ns/{ns}').open('rb') as handle:
                owner_fd = fcntl.ioctl(handle, 0xb701)  # NS_GET_USERNS
            try:
                if os.fstat(owner_fd).st_ino != user_ns:
                    raise SystemExit('Missing an outer mount or network namespace.')
            finally:
                os.close(owner_fd)
    except OSError as error:
        raise SystemExit(f'Cannot verify isolated namespaces: {error}') from error
    subprocess.run(['/usr/bin/mount', '-t', 'tmpfs', 'tmpfs', '/run'], check=True)
    helper.STATE.mkdir()
    with patch.object(helper, 'NETNS_CONFIG', Path('/run/smoke-etc-netns')):
        smoke_test()


def smoke_test():
    nets = [helper.Network('smoke-a', 0), helper.Network('smoke-b', 1)]
    try:
        for net in nets:
            helper.prepare_network(net)
            output = net.inside(helper.IP, 'route', 'get', net.host).stdout
            assert 'dev uplink' in output, output
            output = net.inside(helper.IP, 'route', 'get', '93.184.216.34').stdout
            assert 'dev tun0' in output, output
            output = net.inside(helper.NFT, 'list', 'ruleset').stdout
            assert output.count('policy drop') == 3, output
            assert output.count('oifname "uplink"') == 1 and 'skuid 0' in output, output
        assert helper.run(helper.IP, 'link', 'show', 'tun0', check=False).returncode != 0
        assert nets[0].host != nets[1].host
        print('OK: separate tun0, veth routes and default-deny rules for two profiles.')
    finally:
        for net in nets:
            if helper.namespace_exists(net):
                helper.run(helper.IP, 'netns', 'delete', net.name)


if __name__ == '__main__':
    main()
