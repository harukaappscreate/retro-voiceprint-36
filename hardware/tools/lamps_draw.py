"""lamps_draw.py - draws the wires of the 144 lamps by rule (see lamps.py for the choice) and writes data/lamps.csv.
Front: from each pad straight up or down to its line, in one of seven lanes, a hole there. Back: the 18 lines. SEG: net, layer (0 front, 1 back), x0, z0, x1, z1, width. VIA: net, x, z."""
import json, os, csv, itertools
from lamps import LAMP, LZ, span, H
from shapely.geometry import LineString, Point, box
from shapely.ops import unary_union
S = [tuple(p) for p in json.load(open(H + '/lamps_choice.json'))]; W, CLR, VR, PX = .16, .155, .25, .7875; LANES = (0, .71, -.71, .87, -.87, 1.03, -1.03, 1.12, -1.12, 1.19, -1.19, 1.35, -1.35, 1.44, -1.44, 1.6, -1.6, 1.7, -1.7)
net = lambda m, k: 'LAMP_%s%d' % (m, k + 1); SEG = []; VIA = []; TURN = {}                                         # TURN: which pad is on top
def wires(l):
    z = LAMP[l][3]; m, c, a = S[l]; up_is_c = LZ[m, c] > LZ[m, a]; TURN[l] = up_is_c
    return [(l, net(m, c if up_is_c else a), z + PX, LZ[m, c if up_is_c else a]), (l, net(m, a if up_is_c else c), z - PX, LZ[m, a if up_is_c else c])]
pad = lambda z: box(-.475, z - .4375, .475, z + .4375)
def affinity_pad(x, z): return unary_union([box(x - .475, z + s * PX - .4375, x + .475, z + s * PX + .4375) for s in (-1, 1)])
def path(w, o): _, n, z0, zt = w; return ([(0, z0), (o, z0), (o, zt)] if o else [(0, z0), (0, zt)])
def shape(w, o): p = path(w, o); return unary_union([LineString(p).buffer(W / 2, 4) if len(set(p)) > 1 else Point(p[0]).buffer(W / 2), Point(p[-1]).buffer(VR, 12)])
def column(i):
    ls = [l for l, q in enumerate(LAMP) if q[0] == i]; ws = [w for l in ls for w in wires(l)]; pads = [(l, n, pad(z0)) for l, n, z0, _ in ws]; opt = []
    for w in ws:
        c = []
        for o in LANES:
            s = shape(w, o)
            if all(n == w[1] or s.distance(p) >= CLR for l, n, p in pads): c.append((o, s, abs(o) * 2 + (3 if o else 0) + (40 if o == 0 and abs(w[3] - w[2]) < .65 else 0)))       # a hole in the solder of its own pad is the last resort
        opt.append(c)
    N = len(ws); K = [(a, i) for a in range(N) for i in range(len(opt[a]))]; no = {}                             # which two ways cannot live together
    for a, i in K: no[a, i] = {(b, j) for b, j in K if b != a and ws[b][1] != ws[a][1] and opt[a][i][1].distance(opt[b][j][1]) < CLR}
    best = [1e9, None]; cnt = [0]
    def go(left, chosen, cost):                                                                                  # the wire with the fewest ways left first
        cnt[0] += 1
        if cost + sum(min((opt[a][i][2] for i in w), default=1e9) for a, w in left.items()) >= best[0] - 1e-9 or cnt[0] > 400000: return
        if not left: best[0], best[1] = cost, dict(chosen); return
        a = min(left, key=lambda k: len(left[k]))
        for i in sorted(left[a], key=lambda i: opt[a][i][2]):
            bad = no[a, i]; nl = {b: [j for j in w if (b, j) not in bad] for b, w in left.items() if b != a}
            if all(nl.values()): chosen[a] = opt[a][i][:2]; go(nl, chosen, cost + opt[a][i][2]); del chosen[a]
    go({a: list(range(len(opt[a]))) for a in range(N)}, {}, 0); return ws, best
KEY = [S, W, CLR, VR, PX, LANES, 'no hole in a pad']; KEEP = H + '/lamps_wires.json'; fail = []; old = json.load(open(KEEP)) if os.path.exists(KEEP) else {}
if old.get('key') == json.loads(json.dumps(KEY)): SEG = [tuple(a) for a in old['seg']]; VIA = [tuple(a) for a in old['via']]; TURN = {l: LZ[S[l][0], S[l][1]] > LZ[S[l][0], S[l][2]] for l in range(144)}
else:
    for i in range(36):
        ws, (c, ch) = column(i); x = -70 + 4.0 * i
        if ch is None: fail.append(i); continue
        inpad = globals().setdefault('INPAD', []); inpad += [(i, ws[k][1]) for k, w in enumerate(ws) if ch[k][0] == 0 and abs(w[3] - w[2]) < .65]
        for k, w in enumerate(ws):
            o = ch[k][0]; p = path(w, o)
            for a, b in zip(p, p[1:]):
                if a != b: SEG.append((w[1], 0, round(x + a[0], 3), round(a[1], 3), round(x + b[0], 3), round(b[1], 3), W))
            VIA.append((w[1], round(x + p[-1][0], 3), round(p[-1][1], 3)))
    json.dump(dict(key=KEY, seg=SEG, via=VIA), open(KEEP, 'w'))
XL, XR = -71.6, 71.6
VIA = sorted(set(VIA)); reach = {}
for n, x, z in VIA: reach.setdefault(n, []).append(x)
if __name__ == '__main__':
    print('columns without a way:', fail, 'holes in pads:', globals().get('INPAD', []), 'wires', len(SEG), 'holes', len(VIA), 'lines from', {n: (min(v), max(v)) for n, v in sorted(reach.items())})
    with open(H + '/../../data/lamps.csv', 'w', newline='') as f:
        w = csv.writer(f); w.writerow(['lamp', 'bar', 'from_below', 'x_mm', 'z_mm', 'pwm_register', 'matrix', 'cathode_line', 'anode_line', 'led_control_register', 'bit'])
        for l, (i, j, x, z) in enumerate(LAMP):
            m, c, a = S[l]; col = a - (a > c); reg = c * 16 + (8 if m == 'B' else 0) + col; w.writerow([l, i + 1, j + 1, x, round(z, 2), '0x%02X' % (0x24 + reg), m, 'C%s%d' % (m, c + 1), 'C%s%d' % (m, a + 1), '0x%02X' % (reg // 8), reg % 8])
