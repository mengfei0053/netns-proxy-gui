#!/usr/bin/python3
"""Forward loopback UDP DNS over TCP inside the tunnel (no upstream UDP)."""
import concurrent.futures
import ipaddress
import socket
import struct
import threading

UPSTREAM = str(ipaddress.IPv4Address('1.1.1.1'))
MAX_UDP_REPLY = 512


def short_response(query, flags):
    # Include the question, not extra sections (e.g. an EDNS OPT record).
    end = 12
    while end < len(query):
        length = query[end]
        end += 1
        if length == 0:
            break
        if length > 63 or end + length >= len(query):
            return None
        end += length
    if end + 4 > len(query) or query[4:6] != b'\0\x01':
        return None
    response_flags = flags | (int.from_bytes(query[2:4], 'big') & 0x0110)
    return query[:2] + struct.pack('!5H', response_flags, 1, 0, 0, 0) + query[12:end + 4]


def lookup(query):
    if not 12 <= len(query) <= 65535:
        return None
    try:
        with socket.create_connection((UPSTREAM, 53), timeout=3) as conn:
            conn.sendall(struct.pack('!H', len(query)) + query)
            with conn.makefile('rb') as wire:
                header = wire.read(2)
                if len(header) != 2:
                    raise OSError('missing DNS response size')
                size, = struct.unpack('!H', header)
                reply = wire.read(size)
                if len(reply) != size or len(reply) < 12 or reply[:2] != query[:2]:
                    raise OSError('invalid DNS response')
                return reply
    except OSError:
        return short_response(query, 0x8082)  # SERVFAIL


def serve_udp(udp, query, client, slots):
    try:
        reply = lookup(query)
        if reply and len(reply) > MAX_UDP_REPLY:
            reply = short_response(query, 0x8280)  # Fall back to TCP on loopback.
        if reply:
            udp.sendto(reply, client)
    except OSError:
        pass  # Client closed before the response arrived.
    finally:
        slots.release()


def serve_tcp(conn, slots):
    try:
        with conn:
            conn.settimeout(3)
            with conn.makefile('rb') as wire:
                header = wire.read(2)
                if len(header) != 2:
                    return
                length, = struct.unpack('!H', header)
                query = wire.read(length)
            reply = lookup(query) if len(query) == length else None
            if reply:
                conn.sendall(struct.pack('!H', len(reply)) + reply)
    except OSError:
        pass
    finally:
        slots.release()


def main():
    import selectors
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as udp, \
         socket.socket(socket.AF_INET, socket.SOCK_STREAM) as tcp, \
         selectors.DefaultSelector() as selector, \
         concurrent.futures.ThreadPoolExecutor(max_workers=16) as executor:
        udp.bind(('127.0.0.1', 53))
        tcp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        tcp.bind(('127.0.0.1', 53))
        tcp.listen(32)
        selector.register(udp, selectors.EVENT_READ)
        selector.register(tcp, selectors.EVENT_READ)
        slots = threading.BoundedSemaphore(32)
        while True:
            for key, _ in selector.select():
                if key.fileobj is udp:
                    query, client = udp.recvfrom(65535)
                    if slots.acquire(blocking=False):
                        executor.submit(serve_udp, udp, query, client, slots)
                else:
                    conn, _ = tcp.accept()
                    if slots.acquire(blocking=False):
                        executor.submit(serve_tcp, conn, slots)
                    else:
                        conn.close()


if __name__ == '__main__':
    main()
