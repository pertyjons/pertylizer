#!/usr/bin/env python3
"""Independent Control/Audio Script seed and first-VM-draw reference.

No Rust code is imported or executed. Fixed-width namespace words are big-endian;
Script program, voice and RegisterFile folds are separate. This is a seed hash,
not a canonical identity encoding or a collision-free identity claim.
Run: python3 -B scripts/project_script_seed_oracle.py
"""

import json
import struct


def splitmix64(value):
    mask = (1 << 64) - 1
    value = (value + 0x9E3779B97F4A7C15) & mask
    value = ((value ^ (value >> 30)) * 0xBF58476D1CE4E5B9) & mask
    value = ((value ^ (value >> 27)) * 0x94D049BB133111EB) & mask
    return value ^ (value >> 31)


def main():
    project = 0x0102030405060708
    namespace = bytes(range(16))
    node = 0xFEDCBA9876543210
    state = 0x8877665544332211
    seed = splitmix64(project ^ 0x5049445343520001)
    for word in (*struct.unpack(">QQ", namespace), node, state):
        seed = splitmix64(seed ^ word)
    assert seed == 0x0ED34931F292B17E
    voices = [splitmix64(seed ^ voice ^ 0x564F494345000001) for voice in [0, 7]]
    assert voices == [0x089F8C43DE1B2601, 0xB975B5C6BF3FD818]
    # RegisterFile::reset(voice_index=0, voice-derived seed), first rand(0, 1).
    draw = (splitmix64(splitmix64(voices[0])) >> 40) / 16777216
    bits = struct.unpack(">I", struct.pack(">f", draw))[0]
    assert bits == 0x3F63173E
    # Pin the pre-canonical experimental law, with compact IR NodeId 10.
    legacy = splitmix64(project ^ 0x50524F4A45435401)
    legacy = splitmix64(legacy ^ 10 ^ 0x4E4F444500000001)
    legacy = splitmix64(legacy ^ state ^ 0x5354415445000001)
    assert legacy == 0x9F294D18645A2571
    print(json.dumps({"canonical_program": f"0x{seed:016x}",
                      "voice_0": f"0x{voices[0]:016x}",
                      "voice_7": f"0x{voices[1]:016x}",
                      "first_draw_bits": f"0x{bits:08x}",
                      "experimental_program": f"0x{legacy:016x}"}, indent=2))


if __name__ == "__main__":
    main()
