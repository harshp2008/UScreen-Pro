"""Record 134: cut an H.264 Annex B file into access units for the tablet decoder probe.

Output: a 4-byte big-endian count of access units, then for each one a 4-byte big-endian length
and the bytes (start codes kept). A new access unit starts at a slice with first_mb_in_slice = 0,
or at a parameter set or SEI that follows picture data. Prints the frame count, the slice count
per frame and the largest frame.
"""
import struct
import sys
from collections import Counter


def start_codes(data):
    i, n, out = 0, len(data), []
    while i < n - 3:
        if data[i] == 0 and data[i + 1] == 0:
            if data[i + 2] == 1:
                out.append((i, 3))
                i += 3
                continue
            if data[i + 2] == 0 and data[i + 3] == 1:
                out.append((i, 4))
                i += 4
                continue
        i += 1
    return out


def read_ue(buf):
    bits = ''.join(f'{b:08b}' for b in buf[:8])
    zeros = len(bits) - len(bits.lstrip('0'))
    return int(bits[zeros:2 * zeros + 1], 2) - 1


def main(src, dst):
    data = open(src, 'rb').read()
    sc = start_codes(data)
    nals = []
    for k, (pos, ln) in enumerate(sc):
        end = sc[k + 1][0] if k + 1 < len(sc) else len(data)
        nals.append((data[pos:end], pos + ln))
    aus, cur, cur_vcl, slices, per_au = [], bytearray(), False, 0, []
    for nal, hdr in nals:
        t = data[hdr] & 0x1F
        vcl = t in (1, 5)
        starts_new = False
        if vcl:
            if cur_vcl and read_ue(data[hdr + 1:hdr + 9]) == 0:
                starts_new = True
        elif cur_vcl:
            starts_new = True
        if starts_new:
            aus.append(bytes(cur))
            per_au.append(slices)
            cur, cur_vcl, slices = bytearray(), False, 0
        cur += nal
        if vcl:
            cur_vcl = True
            slices += 1
    if cur_vcl:
        aus.append(bytes(cur))
        per_au.append(slices)
    with open(dst, 'wb') as f:
        f.write(struct.pack('>I', len(aus)))
        for au in aus:
            f.write(struct.pack('>I', len(au)))
            f.write(au)
    print(f'{src}: {len(aus)} frames, slices per frame {dict(Counter(per_au))}, '
          f'largest {max(len(a) for a in aus)} B, total {sum(len(a) for a in aus)} B')


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
