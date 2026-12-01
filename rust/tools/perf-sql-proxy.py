#!/usr/bin/env python3
"""Logging TCP proxy for the PostgreSQL wire protocol, for measurement runs.

Usage: python3 rust/tools/perf-sql-proxy.py --listen 127.0.0.1:5445 \
    --upstream 127.0.0.1:5444 --out /tmp/perf-sql.jsonl

Point a server instance at the listen address (PG_DATABASE_URL host/port) and every
statement it sends is appended as one JSON line: {"t", "event", "sql", "params"}.
It captures Parse (extended protocol, what sqlx uses), Query (simple protocol) and
Bind parameter lists, so a single HTTP request can be counted in statements. The
proxy adds latency, so run timings against the direct port and statement counts
against the proxy port.
"""

import argparse
import json
import socket
import struct
import threading
import time

SSL_REQUEST_CODE = 80877103
GSSENC_REQUEST_CODE = 80877104


def read_exact(connection, size):
    chunks = []
    remaining = size
    while remaining:
        chunk = connection.recv(remaining)
        if not chunk:
            return None
        chunks.append(chunk)
        remaining -= len(chunk)
    return b"".join(chunks)


def cstring(payload, offset):
    end = payload.index(b"\x00", offset)
    return payload[offset:end].decode("utf8", "replace"), end + 1


def parse_bind(payload):
    offset = 0
    _portal, offset = cstring(payload, offset)
    _statement, offset = cstring(payload, offset)
    (code_count,) = struct.unpack_from("!h", payload, offset)
    offset += 2 + 2 * code_count
    (param_count,) = struct.unpack_from("!h", payload, offset)
    offset += 2
    values = []
    for _ in range(param_count):
        (length,) = struct.unpack_from("!i", payload, offset)
        offset += 4
        if length == -1:
            values.append(None)
            continue
        values.append(payload[offset : offset + length].decode("utf8", "replace"))
        offset += length
    return values


def emit(sink, lock, event, sql=None, params=None):
    line = json.dumps(
        {
            "t": round(time.perf_counter(), 6),
            "wall_ms": int(time.time() * 1000),
            "event": event,
            "sql": sql,
            "params": params,
        }
    )
    with lock:
        sink.write(line + "\n")
        sink.flush()


def sniff_client(source, target, sink, lock):
    """Forward client traffic upstream while logging statement-bearing messages."""
    while True:
        header = read_exact(source, 5)
        if not header:
            return
        kind = header[:1]
        (length,) = struct.unpack("!i", header[1:])
        body = read_exact(source, length - 4) if length > 4 else b""
        if body is None:
            return
        if kind == b"Q":
            emit(sink, lock, "query", body.split(b"\x00", 1)[0].decode("utf8", "replace"))
        elif kind == b"P":
            _name, after = cstring(body, 0)
            sql, _ = cstring(body, after)
            emit(sink, lock, "parse", sql)
        elif kind == b"B":
            try:
                emit(sink, lock, "bind", None, parse_bind(body))
            except Exception:  # noqa: BLE001 - parameter decode is best effort
                emit(sink, lock, "bind", None, None)
        target.sendall(header + body)


def pump(source, sink, name):
    try:
        while True:
            chunk = source.recv(65536)
            if not chunk:
                break
            sink.sendall(chunk)
    except OSError:
        pass
    finally:
        try:
            sink.shutdown(socket.SHUT_WR)
        except OSError:
            pass


def handle(client, upstream_address, sink, lock):
    try:
        server = socket.create_connection(upstream_address)
    except OSError as error:
        client.close()
        print("upstream connect failed:", error)
        return
    startup = read_exact(client, 4)
    if not startup:
        client.close()
        server.close()
        return
    (length,) = struct.unpack("!i", startup)
    body = read_exact(client, length - 4)
    if body is None:
        client.close()
        server.close()
        return
    (code,) = struct.unpack("!i", body[:4])
    if code in (SSL_REQUEST_CODE, GSSENC_REQUEST_CODE):
        client.sendall(b"N")
        startup, body = read_exact(client, 4), None
        if not startup:
            client.close()
            server.close()
            return
        (length,) = struct.unpack("!i", startup)
        body = read_exact(client, length - 4)
    server.sendall(struct.pack("!i", length) + body)

    def sniff():
        try:
            sniff_client(client, server, sink, lock)
        except OSError:
            pass
        finally:
            try:
                server.shutdown(socket.SHUT_WR)
            except OSError:
                pass

    threads = [
        threading.Thread(target=sniff, daemon=True),
        threading.Thread(target=pump, args=(server, client, "down"), daemon=True),
    ]
    for thread in threads:
        thread.start()
    threads[0].join()
    for thread in threads[1:]:
        thread.join(timeout=2)
    client.close()
    server.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--listen", default="127.0.0.1:5445")
    parser.add_argument("--upstream", default="127.0.0.1:5444")
    parser.add_argument("--out", default="/tmp/perf-sql.jsonl")
    args = parser.parse_args()

    listen_host, listen_port = args.listen.rsplit(":", 1)
    upstream_host, upstream_port = args.upstream.rsplit(":", 1)
    sink = open(args.out, "a")
    lock = threading.Lock()

    listener = socket.socket()
    listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    listener.bind((listen_host, int(listen_port)))
    listener.listen(64)
    print("proxying", args.listen, "->", args.upstream, "logging", args.out, flush=True)
    try:
        while True:
            client, _ = listener.accept()
            threading.Thread(
                target=handle,
                args=(client, (upstream_host, int(upstream_port)), sink, lock),
                daemon=True,
            ).start()
    except KeyboardInterrupt:
        return 0
    finally:
        sink.close()


if __name__ == "__main__":
    raise SystemExit(main())
