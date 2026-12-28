"""lamps.py - which of the 144 lamps gets which address, and every wire between them on the VOICE board.
The driver (IS31FL3731) has 18 lines, 9 of matrix A and 9 of matrix B. A lamp sits between two lines of the same matrix, and each ordered pair is used once: 2 x 9 x 8 = 144.
The 18 lines run from side to side on the back. Each lamp hangs between its two lines on a short vertical wire on the front. Which lamp takes which pair is free,
so this program looks for the choice with the shortest wires (simulated annealing), and then for a lane for every wire.
python3 lamps.py [seconds]   ->  ../../data/lamps.csv, lamps_wires.json"""
import sys, os, json, csv, random, math, itertools
H = os.path.dirname(os.path.abspath(__file__)); BARS = json.load(open(H + '/../../data/bars.json'))['bars']; ZC = 26.5; P = 4.0
LAMP = [(i, j, -70 + P * i, ZC + (j - (BARS[i] - 1) / 2) * P) for i in range(36) for j in range(BARS[i])]; assert len(LAMP) == 144
# heights of the 18 lines: A and B take turns, 1.6 mm apart, the middle of the field at 26.5
LZ = {(m, k): round(ZC + (2 * k + (m == 'B') - 8.5) * 1.6, 3) for m in 'AB' for k in range(9)}
PAIRS = [(m, c, a) for m in 'AB' for c in range(9) for a in range(9) if a != c]              # cathode line, anode line
LED = .8                                                                                      # middle of a pad from the middle of the lamp
def cost(l, p):
    z = LAMP[l][3]; m, c, a = p; lo, hi = sorted((LZ[m, c], LZ[m, a])); return max(0, lo - (z - LED)) * 3 + max(0, (z + LED) - hi) * 3 + (hi - lo)      # both lines on their own side of the lamp
def span(l, p): z = LAMP[l][3]; m, c, a = p; lo, hi = sorted((LZ[m, c], LZ[m, a])); return (min(lo, z - LED), max(lo, z - LED)), (min(hi, z + LED), max(hi, z + LED))
COL = [[l for l, q in enumerate(LAMP) if q[0] == i] for i in range(36)]
def crowd(i, S):                                                                              # how many wires pass at the same height in a column, beside the lamps
    iv = [(a, b, l) for l in COL[i] for a, b in span(l, S[l])]; e = 0
    for l in COL[i]:
        z = LAMP[l][3]; e += sum(1 for a, b, m in iv if m != l and a < z + 1.4 and b > z - 1.4)
    return e
def anneal(T, seed):
    r = random.Random(seed); S = PAIRS[:]; r.shuffle(S); w = 2.2; C = [cost(l, S[l]) for l in range(144)]; K = [crowd(i, S) ** 2 for i in range(36)]; E = sum(C) + w * sum(K); best = (E, S[:]); N = 0; import time; t0 = time.time()
    while True:
        N += 1
        if N & 255 == 0:
            f = (time.time() - t0) / T
            if f >= 1: break
            tem = 40 * (0.05 / 40) ** f
        elif N < 256: tem = 40
        a, b = r.randrange(144), r.randrange(144); 
        if a == b: continue
        ia, ib = LAMP[a][0], LAMP[b][0]; S[a], S[b] = S[b], S[a]; ca, cb = cost(a, S[a]), cost(b, S[b]); ka = crowd(ia, S) ** 2; kb = crowd(ib, S) ** 2 if ib != ia else 0
        d = ca + cb - C[a] - C[b] + w * (ka - K[ia] + (kb - K[ib] if ib != ia else 0))
        if d <= 0 or r.random() < math.exp(-d / tem):
            C[a], C[b] = ca, cb; K[ia] = ka; E += d
            if ib != ia: K[ib] = kb
            if E < best[0] - 1e-9: best = (E, S[:])
        else: S[a], S[b] = S[b], S[a]
    return best
if __name__ == '__main__':
    T = float(sys.argv[1]) if len(sys.argv) > 1 else 30; from multiprocessing import Pool
    with Pool(2) as p: R = p.starmap(anneal, [(T, s) for s in (1, 2)])
    E, S = min(R); print('cost', [round(e, 1) for e, _ in R], 'wire', round(sum(b - a for l in range(144) for a, b in span(l, S[l]))), 'mm, crowd per column', [crowd(i, S) for i in range(36)]); json.dump(S, open(H + '/lamps_choice.json', 'w'))
