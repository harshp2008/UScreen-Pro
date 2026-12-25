"""Record 134: damage chosen access units of a probe stream (positive controls for the probe).

  mutate_au.py IN.bin OUT.bin MODE FRAME:SLICE [FRAME:SLICE ...]

MODE drop  removes that slice NAL from the frame.
MODE trunc cuts that slice NAL to half its length.
MODE flip  flips bits in the middle of that slice NAL.
MODE dropframe removes the whole access unit FRAME (the SLICE number is ignored).
"""
import struct
import sys

sys.path.insert(0, __file__.rsplit('/', 1)[0])
from split_au import start_codes  # noqa: E402


def load(p):
    d = open(p, 'rb').read()
    n = struct.unpack('>I', d[:4])[0]
    o, out = 4, []
    for _ in range(n):
        ln = struct.unpack('>I', d[o:o + 4])[0]
        out.append(d[o + 4:o + 4 + ln])
        o += 4 + ln
    return out


def slices_of(au):
    sc = start_codes(au)
    nals = []
    for k, (pos, ln) in enumerate(sc):
        end = sc[k + 1][0] if k + 1 < len(sc) else len(au)
        nals.append([pos, end, au[pos + ln] & 0x1F])
    return nals


def main():
    src, dst, mode = sys.argv[1:4]
    targets = {}
    for t in sys.argv[4:]:
        f, s = t.split(':')
        targets.setdefault(int(f), []).append(int(s))
    aus = load(src)
    if mode == 'dropframe':
        # The whole access unit goes: the next frame refers to a picture the decoder never had.
        aus = [a for i, a in enumerate(aus) if i not in targets]
        targets = {}
    for f, ss in targets.items():
        au = aus[f]
        nals = slices_of(au)
        vcl = [x for x in nals if x[2] in (1, 5)]
        parts = []
        for x in nals:
            seg = au[x[0]:x[1]]
            if x in [vcl[s] for s in ss]:
                if mode == 'drop':
                    seg = b''
                elif mode == 'trunc':
                    seg = seg[:max(8, len(seg) // 2)]
                elif mode == 'flip':
                    b = bytearray(seg)
                    for i in range(len(b) // 2, min(len(b), len(b) // 2 + 6)):
                        b[i] ^= 0x5A
                    seg = bytes(b)
            parts.append(seg)
        aus[f] = b''.join(parts)
    with open(dst, 'wb') as fo:
        fo.write(struct.pack('>I', len(aus)))
        for au in aus:
            fo.write(struct.pack('>I', len(au)))
            fo.write(au)
    print(f'{dst}: {mode} {targets}')


if __name__ == '__main__':
    main()
