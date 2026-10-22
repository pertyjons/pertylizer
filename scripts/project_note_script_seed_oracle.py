#!/usr/bin/env python3
"""Independent fixed-width Note Grid Script seed reference; no Rust execution.

Reproduce the pre-existing domain-3 SHA256 vector before checking domain 6 and
its first VM draw. All integer byte widths are explicit serialization details.
Run: python3 -B scripts/project_note_script_seed_oracle.py
"""

import hashlib
import json
import struct


def u64(value):
    return struct.pack(">Q", value)


def u32(value):
    return struct.pack(">I", value)


def host(kind, ordinal):
    return bytes([{"pattern": 0, "note": 1}[kind]]) + u64(ordinal)


def preimage(domain, passes, local_seed):
    data = b"pertylizer.note-random.v1\0" + bytes([domain])
    data += u64(0x0102030405060708) + bytes(range(16))
    data += u64(5) + u64(6) + bytes([passes])
    if passes:
        data += u64(2) + u64(3)
    data += b"\0" + u64(7)  # Authored note origin.
    data += b"\1\0" + u32(0)  # Ornament path item.
    data += b"\1\1" + host("note", 7) + u64(8) + b"\0" + u32(2)
    data += b"\1\1" + host("pattern", 6) + u64(9) + b"\1"
    data += (-240).to_bytes(16, "big", signed=True) + u32(1)
    data += b"\0\1" + host("pattern", 6) + u64(10) + u64(local_seed)
    return data


def splitmix64(value):
    mask = (1 << 64) - 1
    value = (value + 0x9E3779B97F4A7C15) & mask
    value = ((value ^ (value >> 30)) * 0xBF58476D1CE4E5B9) & mask
    value = ((value ^ (value >> 27)) * 0x94D049BB133111EB) & mask
    return value ^ (value >> 31)


def main():
    old = hashlib.sha256(preimage(3, False, 0x1112131415161718)).hexdigest()
    assert old == "4abc1494c728d7fe4fea44874586e6733729756df3e8749bea0a4e8f5582d86c"
    digest = hashlib.sha256(preimage(6, True, 0)).digest()
    assert digest.hex() == "d8353e15afb7dd90efcdc00840eeaf9dc21c3c7744b7543227aaec4addac86b5"
    seed = int.from_bytes(digest[:8], "big")
    assert seed == 0xD8353E15AFB7DD90
    # RegisterFile::new(instance=0, seed), then its first rand(0,1).
    first = (splitmix64(splitmix64(seed)) >> 40) / 16777216
    bits = struct.unpack(">I", struct.pack(">f", first))[0]
    assert bits == 0x3D5E4B60
    print(json.dumps({"domain_3": old, "domain_6": digest.hex(),
                      "vm_seed": f"0x{seed:016x}", "first_draw_bits": f"0x{bits:08x}"},
                     indent=2))


if __name__ == "__main__":
    main()
