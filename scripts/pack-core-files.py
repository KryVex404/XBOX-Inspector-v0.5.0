"""Packs the XBS core's support files for Inspector.exe to carry.

Usage: python pack-core-files.py <shader-replace folder> <out .pack.gz>

The pack is gzip of, per file: u32 name length, the name (UTF-8, with `/` between
folders), u64 byte length, the bytes. Inspector unpacks it beside the core
(`crates/xbs-app/src/engine.rs`, `unpack_files`). Only the replacement shaders
compiled from `engine-xbs/shaders/replace` go in: no NVIDIA or AMD files.
"""

import gzip
import os
import struct
import sys


def main() -> None:
    src, out = sys.argv[1], sys.argv[2]
    # Every file, sub-folders too (the NVIDIA `-Od` set and the wide-heap variants).
    names = sorted(
        os.path.relpath(os.path.join(root, n), src).replace(os.sep, "/")
        for root, _, files in os.walk(src)
        for n in files
    )
    with gzip.open(out, "wb", compresslevel=9) as f:
        for name in names:
            data = open(os.path.join(src, name), "rb").read()
            packed = ("shader-replace/" + name).encode("utf-8")
            f.write(struct.pack("<I", len(packed)))
            f.write(packed)
            f.write(struct.pack("<Q", len(data)))
            f.write(data)
    print(f"{len(names)} files, {os.path.getsize(out)} bytes packed")


if __name__ == "__main__":
    main()
