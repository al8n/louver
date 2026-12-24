#!/usr/bin/env python3
"""The SQL for SQLite against a separate three-valued evaluator, on random filters, pages and sets of keys.

    python3 -I diff.py                 runs 60,000 filters and 6,000 walks in process
    python3 -I diff.py emit out.sql    writes a file for the sqlite3 command line; it prints only what is wrong, and a count

The evaluator knows three values, and nothing of the plan. The printer follows the library's rules: `not` is pushed first, operands
are fitted to their column, a test folds only then, every column carries its alias, a repeated operand has one number. A flag puts
an error back, to show that this test sees it:  --old-ends-with, --fold-first, --row-value-always,
--hex-without-cast (a set of text keys compared as blobs), --bare-key (a set of keys without its collation). Three more, for the seek:
--one-way (one key's comparison ignores its direction), --no-nulls-after (nulls that follow the values are not said to), --engine-nulls
(ORDER BY leaves the nulls where the engine puts them). Each is plain SQL that runs and loses rows; the second loses none on an order whose
nulls come first, and all of them on that order's mirror: so every order is walked both ways."""
import functools, json, random, re, sqlite3, sys

OLD_ENDS, FOLD_FIRST, ROW_ALWAYS, NO_CAST, BARE_KEY, ONE_WAY, NO_NULLS_AFTER, ENGINE_NULLS = ("--" + f in sys.argv for f in ("old-ends-with", "fold-first", "row-value-always", "hex-without-cast", "bare-key", "one-way", "no-nulls-after", "engine-nulls"))
MARKERS = 128                                                          # above it a list is one parameter
TEXTS = ["", "a", "A", "b", "ab", "aB", "Ab", "\u00e9", "\u00c9", "a.txt", ".txt", "txt", "x.TXT", "a\0b", "\0", "\U0010ffff", "a\U0010ffff", "%", "_", "'", '"', "\\", "abab", "xt"]
low = lambda s: "".join(chr(ord(c) + 32) if "A" <= c <= "Z" else c for c in s)
# a value as louver sees it, against what the column stores: an instant counts nanoseconds, its column milliseconds;
# a decimal is a coefficient at scale 4 here, its column a cell of 4 digits and scale 2
def cell(c): return bytes([0, 2]) + ((c & 0xffff) ^ 0x8000).to_bytes(2, "big")
STORED = {"s": lambda v: v, "n": lambda v: v, "t": lambda v: v // 1_000_000, "d": lambda v: cell(v // 100), "f": lambda v: v, "id": lambda v: v, "v": lambda v: v, "u": lambda v: v}
STEP = {"t": 1_000_000, "d": 100}
ENDS = {"n": (-2**63, 2**63 - 1), "v": (-2**63, 2**63 - 1), "id": (-2**63, 2**63 - 1), "t": (-2**63 * 10**6, (2**63 - 1) * 10**6), "d": (-9999 * 100, 9999 * 100)}

def rows(g, n):
    out = []
    for i in range(1, n + 1):
        m = lambda f, p=0.2: None if g.random() < p else f()
        lst = m(lambda: [dict(v=m(lambda: g.randrange(3)), u=m(lambda: g.choice(TEXTS))) for _ in range(g.randrange(4))])
        a, b = g.randrange(4), g.randrange(4)
        out.append(dict(id=i, s=m(lambda: g.choice(TEXTS)), n=m(lambda: g.choice([-2**63, -1, 0, 1, 2, 3, 2**63 - 1])), f=m(lambda: g.randrange(8)),
            t=m(lambda: g.randrange(-3, 4) * 1_000_000), d=m(lambda: g.choice([-9999, -150, -1, 0, 1, 100, 150, 9999]) * 100),
            c=m(lambda: (g.randrange(2), m(lambda: g.randrange(2), 0.3))), r=(min(a, b), max(a, b)), l=lst))
    return out

# ------------------------------------------------------------------------------------------------ the reference: three values
def cmp(op, a, b): return {"<": a < b, "<=": a <= b, ">": a > b, ">=": a >= b, "=": a == b}[op]
def ev(f, r):
    k = f[0]
    if k == "not": x = ev(f[1], r); return None if x is None else not x
    if k in ("and", "or"):
        xs = [ev(x, r) for x in f[1]]; stop = k == "or"
        return stop if stop in xs else None if None in xs else not stop
    if k in ("any", "all"):
        if r["l"] is None: return None
        return (any if k == "any" else all)(ev(f[1], e) is True for e in r["l"])
    if k == "count": return None if r["l"] is None else cmp(f[1], len(r["l"]), f[2])
    if k == "null": return r[f[1]] is None
    if k in ("in", "cin") and not f[2 if k == "in" else 1]: return False
    if k in ("ceq", "cin"): return None if r["c"] is None else r["c"] == f[1] if k == "ceq" else r["c"] in f[1]
    if k in ("overlaps", "encloses", "inside"):                      # by cells: an instant, or an empty range, is the one cell at its start
        cells = lambda a, b: {2 * a} if a == b else set(range(2 * a, 2 * b))
        x, y = cells(*r["r"]), cells(*f[1]); return bool(x & y) if k == "overlaps" else y <= x if k == "encloses" else x <= y
    x, y = r[f[1]], f[2]
    if x is None: return None
    if k == "cmp": return cmp(f[3], x, y)
    if len(f) > 3 and f[3]: x, y = low(x), [low(i) for i in y] if k == "in" else low(y)
    return {"in": lambda: x in y, "starts": lambda: x.startswith(y), "ends": lambda: x.endswith(y), "has": lambda: y in x, "bits_all": lambda: x & y == y, "bits_any": lambda: x & y != 0}[k]()

# ------------------------------------------------------------------------------------------------ the printer
A, N = "always", "never"
class Out:
    def __init__(self): self.params = []
    def p(self, v):                                                    # a repeated operand reuses its number
        for i, w in enumerate(self.params):
            if type(w) is type(v) and w == v: return f"?{i + 1}"
        self.params.append(v); return f"?{len(self.params)}"
def fit(m, v):
    if m not in ENDS: return "exact", v
    (lo, hi), step = ENDS[m], STEP.get(m, 1)
    if v > hi: return "above", None
    if v < lo: return "below", None
    return ("exact", v) if v % step == 0 else ("between", v // step * step)
def join(op, xs):
    stop, skip = (N, A) if op == "AND" else (A, N)
    if stop in xs: return stop
    xs = [x for x in xs if x != skip]
    return skip if not xs else xs[0] if len(xs) == 1 else "(" + f" {op} ".join(xs) + ")"
NOT = {"<": ">=", "<=": ">", ">": "<=", ">=": "<", "=": "<>"}
BIN = lambda v: " COLLATE BINARY" if isinstance(v, str) else ""
def spelled(v): return v if isinstance(v, int) else (v if isinstance(v, bytes) else v.encode()).hex()       # in a JSON list: an integer as it is, text and bytes as hex
def unspelled(v, at="value"): return at if isinstance(v, int) else f"unhex({at})" if isinstance(v, bytes) or NO_CAST else f"CAST(unhex({at}) AS TEXT)"
def folded(always, neg, there):                                        # a test that no value decides: present, or never
    if not FOLD_FIRST: return there if always != neg else N
    return (there.replace("IS NOT NULL", "IS NULL") if neg else there) if always else (A if neg else N)
def bound(m, op, v):
    how, w = fit(m, v)
    if how == "between": return ("<=" if op[0] == "<" else ">") if op != "=" else N, w
    return (op, w) if how == "exact" else (N if op == "=" or (how == "above") != (op[0] == "<") else A, None)
def tests(o, x, m, bounds, neg, there):                                # one or two bounds, as one test
    got = [bound(m, *b) for b in bounds]
    if any(b[0] == N for b in got): return folded(False, neg, there)
    got = [b for b in got if b[0] != A]
    if not got: return folded(True, neg, there)
    return join("OR" if neg else "AND", [f"{x} {NOT[op] if neg else op} {o.p(STORED[m](v))}{BIN(v)}" for op, v in got])
def after(p):                                                          # the least text above every text that starts with `p`
    while p:
        c = ord(p[-1]); p = p[:-1]
        if c < 0x10ffff: return p + chr(0xe000 if c == 0xd7ff else c + 1)
    return None
def sql(o, f, neg=False, t='"lv0"', depth=0):
    k = f[0]
    if k == "not": return sql(o, f[1], not neg, t, depth)
    if k in ("and", "or"): return join("AND" if (k == "and") != neg else "OR", [sql(o, x, neg, t, depth) for x in f[1]])
    if k in ("any", "all", "count"):
        lv = f'"lv{depth + 1}"'; there = f'{t}."has_l" IS NOT NULL'; of = f'FROM "c" AS {lv} WHERE {lv}."fk" = {t}."id"'
        if k == "count": return join("AND", [there, f"(SELECT count(*) {of}) {NOT[f[1]] if neg else f[1]} {o.p(f[2])}"])
        p = sql(o, f[1], False, lv, depth + 1)
        if k == "any": q = N if p == N else f"EXISTS (SELECT 1 {of}" + ("" if p == A else f" AND ({p})") + ")"
        else: q = A if p == A else f"NOT EXISTS (SELECT 1 {of}" + ("" if p == N else f" AND ({p}) IS NOT TRUE") + ")"
        if q in (A, N): return there if (q == A) != neg else N
        if neg: q = q[4:] if q.startswith("NOT ") else "NOT " + q
        return join("AND", [there, q])
    if k == "null": return f'{t}."{"c_a" if f[1] == "c" else f[1]}" IS {"NOT " if neg else ""}NULL'
    if k in ("ceq", "cin"):
        a, b = f'{t}."c_a"', f'{t}."c_b"'
        if k == "cin" and not f[1]: return A if neg else N
        def one(v):
            if not neg: return join("AND", [f"{a} = {o.p(v[0])}", f"{b} IS NULL" if v[1] is None else f"{b} = {o.p(v[1])}"])
            return join("OR", [f"{a} <> {o.p(v[0])}", f"{b} IS NOT NULL" if v[1] is None else f"({b} <> {o.p(v[1])} OR {b} IS NULL)"])
        xs = [one(v) for v in ([f[1]] if k == "ceq" else f[1])]
        return join("AND", [f"{a} IS NOT NULL"] + xs) if neg else join("OR", xs)
    if k in ("overlaps", "encloses", "inside"):
        s, e = f'{t}."r_s"', f'{t}."r_e"'; a, b = f[1]; q = lambda c, op, v: f"{c} {NOT[op] if neg else op} {o.p(v)}"
        both, either = ("OR", "AND") if neg else ("AND", "OR")
        if k == "inside": xs = [q(s, ">=", a), q(e, "<=", a)] if a == b else [q(s, ">=", a), q(s, "<", b), q(e, "<=", b)]
        elif k == "encloses" and a != b: xs = [q(s, "<=", a), q(e, ">=", b)]
        else: xs = [q(s, "<=", a) if a == b else q(s, "<", b), join(either, [q(e, ">", a), q(s, ">=", a)])]
        return join(both, xs)
    m, y = f[1], f[2]; x = f'{t}."{m}"'; there = f"{x} IS NOT NULL"
    if k == "cmp": return tests(o, x, m, [(f[3], y)], neg, there)
    if len(f) > 3 and f[3]: x, y = f"lower({x})", [low(i) for i in y] if k == "in" else low(y)
    if k == "in":
        if not y: return A if neg else N
        got = [w for h, w in (fit(m, v) for v in y) if h == "exact"]
        if not got: return folded(False, neg, there)
        if len(set(got)) > MARKERS: return f"{x}{BIN(got[0])} {'NOT ' if neg else ''}IN (SELECT {unspelled(STORED[m](got[0]))} FROM json_each({o.p(json.dumps([spelled(STORED[m](w)) for w in got]))}))"
        ps = [o.p(STORED[m](w)) for w in got]
        while len(ps) & (len(ps) - 1): ps.append(ps[-1])               # padded to a power of two; no new number
        if len(ps) == 1: return f"{x} {'<>' if neg else '='} {ps[0]}{BIN(got[0])}"
        return f"{x}{BIN(got[0])} {'NOT ' if neg else ''}IN ({', '.join(ps)})"
    if k == "starts":
        if not y: return folded(True, neg, there)
        end = after(y); return tests(o, x, m, [(">=", y)] + ([("<", end)] if end else []), neg, there)
    if k == "ends":
        if not y: return folded(True, neg, there)
        p, x = o.p(y.encode()), f"CAST({x} AS BLOB)"
        if OLD_ENDS: return f"substr({x}, -{len(y.encode())}) {'<>' if neg else '='} {p}"
        return f"(length({x}) < length({p}) OR substr({x}, -length({p})) <> {p})" if neg else f"substr({x}, -length({p})) = {p}"
    if k == "has": return folded(True, neg, there) if not y else f"instr({x}, {o.p(y)}) {'=' if neg else '>'} 0"
    if not y: return folded(k == "bits_all", neg, there)
    return f"({x} & {o.p(y)}) {'<>' if neg else '='} {o.p(y)}" if k == "bits_all" else f"({x} & {o.p(y)}) {'=' if neg else '<>'} 0"

# ------------------------------------------------------------------------------------------------ random filters
OPS = ["<", "<=", ">", ">=", "="]
NEAR = {"n": [-2**63 - 1, -2**63, -1, 0, 1, 2, 3, 2**63 - 1, 2**63, 2**80], "v": [-1, 0, 1, 2, 3, 2**70], "t": [v * 500_000 for v in range(-8, 9)] + [2**100, -2**100],
    "d": [v for c in (-9999, -150, -1, 0, 1, 100, 9999) for v in (c * 100, c * 100 + 1, c * 100 - 1)] + [10**9, -10**9]}
def leaf(g, inner):
    text, num = ("u", "v") if inner else ("s", "n"); word = lambda: g.choice(TEXTS); ci = lambda: g.random() < 0.4
    if g.random() < 0.02:                                              # a long list: one parameter
        m = g.choice([text, num] if inner else [text, num, "t", "d"]); near = lambda: [g.choice(TEXTS if m in "su" else NEAR[m]) for _ in range(g.randrange(1, 6))]
        return ("in", m, near() + [chr(0x4e00 + i) for i in range(140)], ci()) if m in "su" else ("in", m, near() + [(1000 + i) * STEP.get(m, 1) for i in range(140)])
    k = g.randrange(12 if inner else 24)
    if k == 0: return ("in", text, [word() for _ in range(g.randrange(4))], ci())
    if k in (1, 2): return (g.choice(["starts", "has"]), text, word(), ci())
    if k in (3, 4): return ("ends", text, word(), ci())
    if k == 5: return ("cmp", text, word(), g.choice(OPS))
    if k == 6: return ("in", num, [g.choice(NEAR[num]) for _ in range(g.randrange(4))])
    if k in (7, 8): return ("cmp", num, g.choice(NEAR[num]), g.choice(OPS))
    if k == 9: return ("null", num)
    if k in (10, 11): return ("null", text)
    if k == 12: return ("null", "c")
    if k in (13, 14): return (g.choice(["bits_all", "bits_any"]), "f", g.randrange(8))
    if k in (15, 16): m = g.choice("td"); return ("cmp", m, g.choice(NEAR[m]), g.choice(OPS))
    if k == 17: m = g.choice("td"); return ("in", m, [g.choice(NEAR[m]) for _ in range(g.randrange(1, 4))])
    c = lambda: (g.randrange(2), g.choice([None, 0, 1]))
    if k in (18, 19): return ("ceq", c())
    if k == 20: return ("cin", [c() for _ in range(g.randrange(4))])
    if k in (21, 22): a, b = sorted((g.randrange(-1, 5), g.randrange(-1, 5))); return (g.choice(["overlaps", "encloses", "inside"]), (a, b))
    return ("count", g.choice(OPS), g.randrange(4))
def formula(g, depth, inner=False):
    k = g.randrange(10) if depth else 0
    if k < 4: return leaf(g, inner)
    if k == 4: return ("not", formula(g, depth - 1, inner))
    if k in (5, 6): return ("and", [formula(g, depth - 1, inner) for _ in range(g.randrange(4))])
    if k in (7, 8) or inner: return ("or", [formula(g, depth - 1, inner) for _ in range(g.randrange(4))])
    q = (g.choice(["any", "all"]), formula(g, depth - 1, True)); return ("not", q) if g.random() < 0.4 else q

# ------------------------------------------------------------------------------------------------ order, seek, pages
def ordered(a, b, keys):                                               # -1, 0, 1 over rows or positions
    for m, desc, first in keys:
        x, y = a[m], b[m]
        if x == y: continue
        if x is None or y is None: return -1 if (x is None) == first else 1
        return -1 if (x < y) != desc else 1
    return 0
def seek(o, keys, at, never):
    x = lambda m: f'"lv0"."{m}"'; there = lambda m: A if m in never else f"{x(m)} IS NOT NULL"
    fits = [None if at[m] is None else fit(m, at[m]) for m, _, _ in keys]
    if all(m in never for m, _, _ in keys) and len({d for _, d, _ in keys}) == 1 and (ROW_ALWAYS and all(f[1] is not None for f in fits) or all(f[0] == "exact" for f in fits)):
        vs = [STORED[m](w) for (m, _, _), (_, w) in zip(keys, fits)]
        return f"({', '.join(x(m) for m, _, _ in keys)}) {'<' if keys[0][1] else '>'} ({', '.join(o.p(v) + BIN(v) for v in vs)})"
    out = N
    for m, desc, first in reversed(keys):
        v = at[m]
        if v is None: later, tie = (there(m) if first else N), f"{x(m)} IS NULL"
        else:
            later = tests(o, x(m), m, [("<" if desc and not (ONE_WAY and m == keys[0][0]) else ">", v)], False, there(m))
            if m not in never and not first and not NO_NULLS_AFTER: later = join("OR", [later, f"{x(m)} IS NULL"])
            tie = tests(o, x(m), m, [("=", v)], False, there(m))
        out = join("OR", [later, join("AND", [tie, out])])
    m, desc, first = keys[0]                                           # the leading bound, where nulls do not follow the values
    if at[m] is not None and (first or m in never): out = join("AND", [tests(o, x(m), m, [("<=" if desc else ">=", at[m])], False, there(m)), out])
    return out
def order_by(keys, never):
    part = lambda m, d, first: f'"lv0"."{m}"' + (" COLLATE BINARY" if m == "s" else "") + (" DESC" if d else "") + ("" if m in never or first != d or ENGINE_NULLS else " NULLS FIRST" if first else " NULLS LAST")
    return ", ".join(part(*k) for k in keys)

def load(db, data):
    db.executescript('CREATE TABLE "t"("id" INTEGER PRIMARY KEY, "s" TEXT, "n" INTEGER, "f" INTEGER, "t" INTEGER, "d" BLOB, "c_a" INTEGER, "c_b" INTEGER, "r_s" INTEGER NOT NULL, "r_e" INTEGER NOT NULL, "has_l" INTEGER) STRICT;'
        'CREATE TABLE "c"("fk" INTEGER NOT NULL, "v" INTEGER, "u" TEXT) STRICT; CREATE INDEX c_fk ON "c"("fk");')
    put = lambda m, v: None if v is None else STORED[m](v)
    for r in data:
        db.execute('INSERT INTO "t" VALUES (?,?,?,?,?,?,?,?,?,?,?)', (r["id"], r["s"], r["n"], r["f"], put("t", r["t"]), put("d", r["d"]), *(r["c"] or (None, None)), *r["r"], None if r["l"] is None else 1))
        for e in r["l"] or []: db.execute('INSERT INTO "c" VALUES (?,?,?)', (r["id"], e["v"], e["u"]))
def used(text, params):                                               # a test that folded away leaves no parameter behind
    new, out = {}, []
    def one(m):
        n = int(m.group(1))
        if n not in new: out.append(params[n - 1]); new[n] = len(out)
        return f"?{new[n]}"
    return re.sub(r"\?(\d+)", one, text), out
def statement(f):
    o = Out(); w = sql(o, f); return used( 'SELECT "lv0"."id" FROM "t" AS "lv0"' + ("" if w == A else " WHERE " + ("0" if w == N else w)), o.params)

def main():
    g = random.Random(20261223); data = rows(g, 90); db = sqlite3.connect(":memory:"); load(db, data)
    wrong, unknown, kept, whole = {}, 0, 0, 0
    for i in range(60_000):
        f = formula(g, 3); text, params = statement(f); got = {r[0] for r in db.execute(text, params)}
        says = {r["id"]: ev(f, r) for r in data}; want = {i for i, x in says.items() if x is True}
        kept += len(want); unknown += sum(x is None for x in says.values()); whole += text.endswith(" 0") or "WHERE" not in text
        if got != want: wrong.setdefault("filter", []).append((f, text, params, "lost", sorted(want - got)[:4], "added", sorted(got - want)[:4]))
    print(f"filters: 60000 on {len(data)} rows, {kept} kept, {unknown} unknown, {whole} folded whole; wrong: {len(wrong.get('filter', []))}")
    steps, by_row = 0, 0; solid = [r for r in data if r["n"] is not None and r["t"] is not None]
    db.execute('CREATE TABLE "k" AS SELECT * FROM "t" WHERE "n" IS NOT NULL AND "t" IS NOT NULL')
    for i in range(6_000):
        tight = g.random() < 0.5; table, some, never = ("k", solid, {"id", "n", "t"}) if tight else ("t", data, {"id"})
        ms = g.sample(["n", "t"] if tight else ["s", "n", "t", "d"], g.randrange(0, 3)); one = g.random() < 0.5; d0 = g.random() < 0.5
        keys = [(m, d0 if one else g.random() < 0.5, g.random() < 0.5) for m in ms]; keys.append(("id", keys[-1][1] if keys else d0, True))
        for ks in (keys, [(m, not d, not n) for m, d, n in keys]):
            at = {m: g.choice(some)[m] for m, _, _ in ks}              # a position that no row need have: a token is untrusted
            if at.get("t") is not None and g.random() < 0.5: at["t"] += g.choice([1, 500_000, -1])
            if "n" in at and g.random() < 0.3: at["n"] = g.choice([2**70, -2**70])
            o = Out(); w = seek(o, ks, at, never); by_row += w.startswith("(") and ") < (" in w or ") > (" in w
            text = f'SELECT "lv0"."id" FROM "{table}" AS "lv0"' + ("" if w == A else " WHERE " + ("0" if w == N else w)) + " ORDER BY " + order_by(ks, never)
            text, params = used(text, o.params)
            want = [r["id"] for r in sorted(some, key=functools.cmp_to_key(lambda a, b: ordered(a, b, ks))) if ordered(r, at, ks) > 0]
            got = [r[0] for r in db.execute(text, params)]; steps += 1
            if got != want: wrong.setdefault("seek", []).append((ks, at, text, params, "want", want[:6], "got", got[:6]))
    print(f"seeks: {steps} positions, honest or not, both ways, {by_row} by a row value; wrong: {len(wrong.get('seek', []))}")
    # reads by a set of keys: a text key, and a key with a text part, over columns that were made NOCASE
    db.executescript('CREATE TABLE "one"("code" TEXT PRIMARY KEY COLLATE NOCASE) STRICT, WITHOUT ROWID; CREATE TABLE "two"("a" INTEGER NOT NULL, "code" TEXT NOT NULL COLLATE NOCASE, PRIMARY KEY ("a", "code")) STRICT, WITHOUT ROWID;')
    words = [w for i, w in enumerate(TEXTS) if low(w) not in map(low, TEXTS[:i])]; sets = 0
    db.executemany('INSERT INTO "one" VALUES (?)', [(w,) for w in words]); db.executemany('INSERT INTO "two" VALUES (?,?)', [(a, w) for a in range(3) for w in words[a:]])
    for i in range(4_000):
        asked = [g.choice(TEXTS) for _ in range(g.randrange(1, 8))]; arg = json.dumps([spelled(v) for v in asked]); text = f'SELECT "lv0"."code" FROM "one" AS "lv0" WHERE "lv0"."code"{"" if BARE_KEY else " COLLATE BINARY"} IN (SELECT {unspelled("")} FROM json_each(?1))'
        got, want = {r[0] for r in db.execute(text, [arg])}, set(asked) & set(words); pairs = [(g.randrange(4), v) for v in asked]; arg2 = json.dumps([[a, spelled(v)] for a, v in pairs])
        part = f"""SELECT json_extract(value, '$[0]'), {unspelled("", "json_extract(value, '$[1]')")} FROM json_each(?1)"""       # twice: the bare form chooses the index, the collated one decides
        two = f'SELECT "lv0"."a", "lv0"."code" FROM "two" AS "lv0" WHERE ("lv0"."a", "lv0"."code") IN ({part})' + ("" if BARE_KEY else f' AND ("lv0"."a", "lv0"."code" COLLATE BINARY) IN ({part})')
        got2, want2 = set(db.execute(two, [arg2])), {(a, v) for a, v in pairs if a < 3 and v in words[a:]}; sets += 2
        if got != want: wrong.setdefault("keys", []).append((text, arg, sorted(want), sorted(got)))
        if got2 != want2: wrong.setdefault("keys", []).append((two, arg2, sorted(want2), sorted(got2)))
    print(f"sets of keys: {sets}, of a text key and of a key with a text part, over NOCASE columns; wrong: {len(wrong.get('keys', []))}")
    for k, v in wrong.items():
        for w in sorted(v, key=lambda w: len(str(w)))[:3]: print(k, *w, sep="\n    ")
    return bool(wrong)

def emit(path):
    g = random.Random(7); data = rows(g, 40)
    q = lambda v: "NULL" if v is None else str(v) if isinstance(v, int) else f"x'{v.hex()}'" if isinstance(v, bytes) else f"CAST(x'{v.encode().hex()}' AS TEXT)"
    out = [".headers off", ".mode list", "-- written by diff.py: random filters; only wrong ones are shown"]
    class Tape:
        def executescript(self, s): out.append(s)
        def execute(self, s, v): out.append(s[:s.index("(?")] + "(" + ", ".join(q(x) for x in v) + ");")
    load(Tape(), data); out.append("CREATE TABLE verdict(n INTEGER, ok INTEGER);")
    for i in range(3000):
        f = formula(g, 3); text, params = statement(f)
        for n in range(len(params), 0, -1): text = text.replace(f"?{n}", q(params[n - 1]))
        want = ",".join(str(r["id"]) for r in data if ev(f, r) is True)
        out.append(f"INSERT INTO verdict SELECT {i}, coalesce((SELECT group_concat(id, ',') FROM (SELECT id FROM ({text}) ORDER BY id)), '') = '{want}';")
    out.append("SELECT 'wrong: ' || n FROM verdict WHERE ok IS NOT 1; SELECT count(*) || ' statements, ' || sum(ok IS NOT 1) || ' wrong, on SQLite ' || sqlite_version() FROM verdict;")
    open(path, "w").write("\n".join(out) + "\n")

if __name__ == "__main__":
    if "emit" in sys.argv: emit(sys.argv[sys.argv.index("emit") + 1])
    else: sys.exit(main())
