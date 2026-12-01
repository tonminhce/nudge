#!/usr/bin/env python3
"""Pixel-diff two PNG captures without third-party dependencies."""

import argparse
import json
import struct
import zlib


def read_png(path: str) -> tuple[int, int, bytes]:
    with open(path, "rb") as handle:
        data = handle.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path} is not a PNG")
    offset = 8
    width = height = 0
    bit_depth = color_type = 0
    idat = bytearray()
    while offset < len(data):
        (length,) = struct.unpack(">I", data[offset : offset + 4])
        kind = data[offset + 4 : offset + 8]
        body = data[offset + 8 : offset + 8 + length]
        if kind == b"IHDR":
            width, height, bit_depth, color_type = struct.unpack(">IIBB", body[:10])
        elif kind == b"IDAT":
            idat.extend(body)
        elif kind == b"IEND":
            break
        offset += 12 + length
    if bit_depth != 8 or color_type not in (2, 6):
        raise ValueError(f"{path}: unsupported PNG (depth {bit_depth}, color type {color_type})")
    channels = 3 if color_type == 2 else 4
    raw = zlib.decompress(bytes(idat))
    stride = width * channels
    rows = bytearray()
    previous = bytearray(stride)
    position = 0
    for _ in range(height):
        filter_type = raw[position]
        position += 1
        line = bytearray(raw[position : position + stride])
        position += stride
        for index in range(stride):
            left = line[index - channels] if index >= channels else 0
            up = previous[index]
            up_left = previous[index - channels] if index >= channels else 0
            if filter_type == 1:
                line[index] = (line[index] + left) & 0xFF
            elif filter_type == 2:
                line[index] = (line[index] + up) & 0xFF
            elif filter_type == 3:
                line[index] = (line[index] + ((left + up) >> 1)) & 0xFF
            elif filter_type == 4:
                estimate = left + up - up_left
                distance_left = abs(estimate - left)
                distance_up = abs(estimate - up)
                distance_up_left = abs(estimate - up_left)
                if distance_left <= distance_up and distance_left <= distance_up_left:
                    predictor = left
                elif distance_up <= distance_up_left:
                    predictor = up
                else:
                    predictor = up_left
                line[index] = (line[index] + predictor) & 0xFF
        rows.extend(line)
        previous = line
    return width, height, bytes(rows)


def write_png(path: str, width: int, height: int, pixels: bytes) -> None:
    def chunk(kind: bytes, body: bytes) -> bytes:
        return (
            struct.pack(">I", len(body))
            + kind
            + body
            + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
        )

    raw = bytearray()
    for row in range(height):
        raw.append(0)
        raw.extend(pixels[row * width * 3 : (row + 1) * width * 3])
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    with open(path, "wb") as handle:
        handle.write(b"\x89PNG\r\n\x1a\n")
        handle.write(chunk(b"IHDR", header))
        handle.write(chunk(b"IDAT", zlib.compress(bytes(raw), 6)))
        handle.write(chunk(b"IEND", b""))


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("reference")
    parser.add_argument("nudge")
    parser.add_argument("--diff")
    parser.add_argument("--tolerance", type=int, default=8)
    args = parser.parse_args()

    ref_width, ref_height, ref_pixels = read_png(args.reference)
    nudge_width, nudge_height, nudge_pixels = read_png(args.nudge)

    report = {
        "referenceSize": [ref_width, ref_height],
        "nudgeSize": [nudge_width, nudge_height],
        "sameSize": (ref_width, ref_height) == (nudge_width, nudge_height),
    }

    if not report["sameSize"]:
        report["differentPixels"] = None
        print(json.dumps(report, indent=2))
        return 0

    channels = 4 if len(ref_pixels) == ref_width * ref_height * 4 else 3
    diff = bytearray(ref_width * ref_height * 3)
    different = 0
    for pixel in range(ref_width * ref_height):
        base = pixel * channels
        red = ref_pixels[base]
        green = ref_pixels[base + 1]
        blue = ref_pixels[base + 2]
        nudge_base = pixel * channels
        nudge_red = nudge_pixels[nudge_base]
        nudge_green = nudge_pixels[nudge_base + 1]
        nudge_blue = nudge_pixels[nudge_base + 2]
        if (
            abs(red - nudge_red) > args.tolerance
            or abs(green - nudge_green) > args.tolerance
            or abs(blue - nudge_blue) > args.tolerance
        ):
            different += 1
            diff[pixel * 3] = 255
            diff[pixel * 3 + 1] = 0
            diff[pixel * 3 + 2] = 0
        else:
            grey = (red + green + blue) // 3
            diff[pixel * 3] = grey
            diff[pixel * 3 + 1] = grey
            diff[pixel * 3 + 2] = grey

    total = ref_width * ref_height
    report["differentPixels"] = different
    report["totalPixels"] = total
    report["differentRatio"] = round(different / total, 6) if total else None
    report["tolerance"] = args.tolerance

    if args.diff:
        write_png(args.diff, ref_width, ref_height, bytes(diff))
        report["diffImage"] = args.diff

    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
