#!/usr/bin/env python3
"""Send a HELLO + TOUCH_DOWN + TOUCH_MOVE + TOUCH_UP sequence to an
airpad-host TCP listener. Used to smoke-test the host without a phone.

Wire format mirrors airpad/lib/core/protocol/{messages,codec}.dart:
    u32 length-prefix (LE) + u8 type + payload
"""

import argparse
import socket
import struct
import time


MSG_HELLO = 0x1
MSG_PING = 0x2
MSG_TOUCH_DOWN = 0x3
MSG_TOUCH_MOVE = 0x4
MSG_TOUCH_UP = 0x5


def frame(payload: bytes) -> bytes:
    return struct.pack("<I", len(payload)) + payload


def hello(name: str, w: int, h: int) -> bytes:
    body = bytearray()
    body.append(MSG_HELLO)
    body += struct.pack("<H", w)
    body += struct.pack("<H", h)
    # Flutter encodes the name as UTF-16 code units, low byte first,
    # one byte at a time (so non-ASCII would break — but ASCII is fine).
    units = name.encode("utf-16-le")
    body += struct.pack("<I", len(units))
    body += units
    return frame(bytes(body))


def touch(type_id: int, finger: int, x: float, y: float) -> bytes:
    body = bytearray()
    body.append(type_id)
    body += struct.pack("<H", finger)
    body += struct.pack("<f", x)
    body += struct.pack("<f", y)
    body += struct.pack("<f", 0.5)  # pressure
    body += struct.pack("<Q", int(time.time() * 1_000_000))
    return frame(bytes(body))


def touch_up(finger: int) -> bytes:
    body = bytearray()
    body.append(MSG_TOUCH_UP)
    body += struct.pack("<H", finger)
    return frame(bytes(body))


def send(sock: socket.socket, data: bytes) -> None:
    sock.sendall(data)


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--host", default="127.0.0.1")
    p.add_argument("--port", type=int, default=9876)
    p.add_argument("--name", default="smoketest")
    p.add_argument("--w", type=int, default=1080)
    p.add_argument("--h", type=int, default=2400)
    p.add_argument("--x0", type=float, default=0.5)
    p.add_argument("--y0", type=float, default=0.5)
    p.add_argument("--x1", type=float, default=0.6)
    p.add_argument("--y1", type=float, default=0.5)
    args = p.parse_args()

    with socket.create_connection((args.host, args.port), timeout=3) as s:
        s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        send(s, hello(args.name, args.w, args.h))
        print(f"-> HELLO {args.name} {args.w}x{args.h}")
        send(s, touch(MSG_TOUCH_DOWN, 1, args.x0, args.y0))
        print(f"-> TOUCH_DOWN ({args.x0}, {args.y0})")
        time.sleep(0.05)
        send(s, touch(MSG_TOUCH_MOVE, 1, args.x1, args.y1))
        print(f"-> TOUCH_MOVE ({args.x1}, {args.y1})")
        time.sleep(0.05)
        send(s, touch_up(1))
        print("-> TOUCH_UP")
        time.sleep(0.2)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
