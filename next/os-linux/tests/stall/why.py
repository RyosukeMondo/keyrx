"""Says for every tap that nobody got what the kernel and keyrx did with it, from
the output of why.sh. HANDOVER has the numbers of the test itself: a tap that is
called OTHER here and not lost there was only matched wrongly."""
import collections
import sys
R = collections.defaultdict(lambda: dict(tap=[], plain=[], out=[], kx=[], off=0))
for l in open(sys.argv[1], errors='replace'):
    if ' ... OFFSET ' in l: l = l[l.index('OFFSET '):]
    w = l.split()
    if not w: continue
    if w[0] == 'START': base = w[1]; continue
    if w[0] not in ('TAP','PLAIN','OUT','KX','OFFSET'): continue
    r = R[(base, w[1])]
    if w[0] == 'OFFSET': r['off'] = int(w[2])
    elif w[0] == 'TAP': r['tap'].append(tuple(map(int, w[2:])))
    elif w[0] == 'KX': r['kx'].append((w[2], tuple(map(int, w[3:]))))
    else: r[w[0].lower()].append(tuple(map(int, w[2:])))
gap = []; back = []; why = collections.Counter(); taps = 0; windows = []; drops = 0
for name, r in R.items():
    off = r['off']; taps += len(r['tap'])
    W = [tuple([k[0]] + [t + off for t in k[1:]]) for c, k in r['kx'] if c == 'W']
    drops += sum(c == 'D' for c, _ in r['kx'])
    windows += [w[2] - w[1] for w in W]
    back += [k[2] - k[1] for c, k in r['kx'] if c == 'U']
    gap += [k[2] - k[1] for c, k in r['kx'] if c == 'G']
    # The others saw it: a press in the device within the tap.
    P = [(c, t) for c, v, t in r['plain'] if v == 1]; O = [(c, t) for c, v, t in r['out'] if v == 1]
    # What keyrx typed for the others, by the time the key was pressed.
    N = [(k[0], k[1] + off) for c, k in r['kx'] if c == 'N']
    left = []
    for c, a, z in r['tap']:
        hit = next((p for p in P if p[0] == c and a - 30 <= p[1] <= z + 30), None)
        if hit:
            P.remove(hit)
            continue
        said = next((p for p in N if p[0] == c and a - 60 <= p[1] <= z + 60), None)
        if said:
            N.remove(said)
            o = next((o for o in O if o[0] == c and o[1] >= a), None)
            if o: O.remove(o)
        else: left.append((c, a, z))
    # The rest was typed by keyrx, in order, each after its tap began.
    for c, a, z in left:
        nxt = min([x[1] for x in left if x[0] == c and x[1] > a], default=1 << 62)
        hit = next((o for o in O if o[0] == c and a - 30 <= o[1]), None)
        # an output press that a later tap of the key explains better
        if hit and hit[1] - a < 400_000 and not (hit[1] >= nxt and sum(o[0] == c and o[1] >= nxt - 30 for o in O) <= sum(x[0] == c and x[1] >= nxt for x in left)):
            O.remove(hit); continue
        w = [(s, e, d) for k, s, e, d in W if k == c and s - 50 <= z and e + 50 >= a]
        if any(s - 50 <= a <= e and z >= e for s, e, d in w): kind = 'pressed while our press was on, held when ours ended'
        elif w: kind = 'touches our press in another way'
        else: kind = 'OTHER'
        why[kind] += 1
        print(name, 'code', c, 'held', z - a, 'us;', kind, [(s - a, e - a, d - a) for s, e, d in w], 'from the press on')
print('taps', taps, 'giving back, us:', 'n', len(back), *(f'p{q} {sorted(back)[len(back)*q//100]}' for q in (50, 90, 99) if back), 'max', max(back, default=0))
print('last look to grabbed and read, us:', 'n', len(gap), *(f'p{q} {sorted(gap)[len(gap)*q//100]}' for q in (50, 90, 99) if gap), 'max', max(gap, default=0))
print('taps', taps, 'lost', sum(why.values()), dict(why), 'SYN_DROPPED seen', drops)
if windows:
    windows.sort(); print('our press on, us: n', len(windows), 'p50', windows[len(windows)//2], 'p90', windows[len(windows)*9//10], 'max', windows[-1])
