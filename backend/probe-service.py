"""Measure connectivity to fixed endpoints inside the profile's network namespace."""
import ipaddress
import json
import math
import os
import socket
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from contextlib import suppress
from pathlib import Path

GEO_URL = 'https://api.ip.sb/geoip'
IP_URL = 'https://api.ipify.org'
DOWNLOAD_BYTES = 2 * 1024 * 1024
DOWNLOAD_URL = f'https://speed.cloudflare.com/__down?bytes={DOWNLOAD_BYTES}'
DOWNLOAD_TIMEOUT = 10
NOBODY = 65534


def public_ipv4(value):
    address = ipaddress.IPv4Address(value.strip())
    if not address.is_global or address.is_multicast:
        raise ValueError('not a public IPv4 address')
    return str(address)


def curl(url, timeout, max_bytes, *options, check=True):
    return subprocess.run(
        ['/usr/bin/curl', '-q', '-fsS', '--noproxy', '*', '--ipv4', '--max-time', str(timeout),
         '--max-filesize', str(max_bytes), *options, url],
        env={'PATH': '/usr/bin:/bin', 'LC_ALL': 'C'}, cwd='/', encoding='utf-8',
        capture_output=True, check=check, timeout=timeout + 1)


def get(url, timeout):
    return curl(url, timeout, 4096).stdout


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


def measure_download():
    try:
        sample = curl(DOWNLOAD_URL, DOWNLOAD_TIMEOUT, DOWNLOAD_BYTES, '--output', '/dev/null',
                      '--write-out', '%{http_code} %{time_starttransfer} %{size_download} %{speed_download}',
                      check=False)
        code, first_byte, size, speed = sample.stdout.split()
        first_byte, size, speed = float(first_byte), int(size), float(speed)
    except (OSError, subprocess.SubprocessError, ValueError):
        return {}
    if code != '200' or not math.isfinite(first_byte) or not 0 < first_byte <= DOWNLOAD_TIMEOUT:
        return {}
    result = {'latency_ms': round(first_byte * 1000)}
    # A time-capped download can still yield a useful average if it transferred enough data.
    if ((sample.returncode == 0 and size == DOWNLOAD_BYTES)
            or (sample.returncode == 28 and 64 * 1024 <= size <= DOWNLOAD_BYTES)):
        if math.isfinite(speed) and 0 < speed <= (1 << 53):
            result['download_bytes_per_second'] = round(speed)
    return result


def probe_connection():
    with ThreadPoolExecutor(max_workers=1) as executor:
        download = executor.submit(measure_download)
        ip = lookup()
        metrics = download.result()
    if 'error' in ip:
        if metrics:
            return {'metrics': metrics}
        return {'error': 'Connection test failed. Check the proxy, DNS, and test endpoints.'}
    return {**ip, 'metrics': metrics}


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
                    conn.sendall(json.dumps(probe_connection()).encode('utf-8') + b'\n')


def main():
    serve(Path(sys.argv[1]), int(sys.argv[2]))


if __name__ == '__main__':
    main()
