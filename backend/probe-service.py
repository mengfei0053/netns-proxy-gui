"""Answer a fixed exit-IP query inside the profile's network namespace."""
import ipaddress
import json
import os
import socket
import subprocess
import sys
from contextlib import suppress
from pathlib import Path

GEO_URL = 'https://api.ip.sb/geoip'
IP_URL = 'https://api.ipify.org'
NOBODY = 65534


def public_ipv4(value):
    address = ipaddress.IPv4Address(value.strip())
    if not address.is_global or address.is_multicast:
        raise ValueError('not a public IPv4 address')
    return str(address)


def get(url, timeout):
    return subprocess.run(
        ['/usr/bin/curl', '-q', '-fsS', '--noproxy', '*', '--ipv4', '--max-time', str(timeout),
         '--max-filesize', '4096', url],
        env={'PATH': '/usr/bin:/bin', 'LC_ALL': 'C'}, cwd='/', encoding='utf-8',
        capture_output=True, check=True, timeout=timeout + 1).stdout


def lookup():
    try:
        info = json.loads(get(GEO_URL, 6))
        result = {'public_ip': public_ipv4(info['ip'])}
        for field in ('country', 'region', 'city'):
            value = info.get(field)
            if isinstance(value, str) and value.strip() and len(value) <= 120 and value.isprintable():
                result[field] = value.strip()
        return result
    except (OSError, subprocess.SubprocessError, ValueError, KeyError, AttributeError, TypeError):
        # Geolocation is optional; a failure there should not hide a working proxy.
        try:
            return {'public_ip': public_ipv4(get(IP_URL, 5))}
        except (OSError, subprocess.SubprocessError, ValueError):
            return {'error': 'Exit IP lookup failed. Check proxy, DNS, and reachability of the IP services.'}


def serve(address, owner):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
        os.umask(0o177)
        listener.bind(str(address))
        os.chown(address, owner, 0)
        os.chmod(address, 0o600)
        # No privileged code handles requests or contacts the public APIs.
        os.setgroups([])
        os.setgid(NOBODY)
        os.setuid(NOBODY)
        listener.listen(2)
        while True:
            conn, _ = listener.accept()
            with conn:
                conn.settimeout(1)
                with suppress(OSError):  # Client closed or timed out.
                    conn.sendall(json.dumps(lookup()).encode('utf-8') + b'\n')


def main():
    serve(Path(sys.argv[1]), int(sys.argv[2]))


if __name__ == '__main__':
    main()
