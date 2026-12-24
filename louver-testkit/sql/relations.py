#!/usr/bin/env python3
"""Relations on SQLite against a separate evaluator. A link is a conjunction of pairs, my member and its member: a reference, its
reverse, a key of two parts, a relation by equal members. A stored list puts its child table between; its elements may be keys, or
composites that hold a reference (`lines`), and an element's own reference is asked in the element's scope (`of`).
    python3 relations.py
The rules under test:
  - to one, `is(p)`: unknown where a part of the key is null, or the target is missing or hidden; else p's own three values. So
    `not is(p)` is `is(not p)`, and a row whose target is hidden passes neither.
  - to many, `any` `all` `none` `count`: over the VISIBLE related rows; never null; an element collapses. A stored list gives a row for
    each of its elements, repeats too, as reading it does; the way back gives each row once.
  - two texts, EXISTS and a set of keys, and the rule that chooses between them (`choose`), printed here as louver prints it. What the
    mapping promises is drawn anew for each filter, so every row of the rule meets every shape of a relation. Nothing else may be a set.
    A set over several parts of which one is text is printed twice, bare for the index and collated beside it for the answer.
  - only what is sure of an index may choose one: beside it the target's guard stands as `(..) IS TRUE`. Where nothing is, it is in the open.
  - a member through references, `p.owner.n`: null where a step finds no visible row. An order or a selection by it joins each step, its
    guard inside the join.
  - every entity reached brings its own guard; a guard may use a relation, whose rows it takes as they are.
A flag puts an error back, to show that this test sees it:
  --no-guard, --not-exists (a negated `is` as NOT EXISTS), --not-in (a negated `any` as NOT IN), --bare (columns without an alias),
  --first-part (a key joined on one part), --count-entries (the way back counts a row for each time its list holds the key),
  --count-one-part (count(DISTINCT the key's first part)), --no-collation (a text pair compared as its column was made), --bare-set (a set over parts of which one is text, bare alone),
  --guard-outside (a join's guard in WHERE: the row itself disappears), --open-join (a join without its guard)."""
import functools, os, random, re, sqlite3, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import diff as d
from diff import A, N, NOT, Out, join, tests, folded, used, cmp
NO_GUARD, NOT_EXISTS, NOT_IN, BARE, FIRST_PART, COUNT_ENTRIES, COUNT_ONE_PART, NO_COLLATION, GUARD_OUTSIDE, OPEN_JOIN, BARE_SET = ("--" + f in sys.argv for f in
    ("no-guard", "not-exists", "not-in", "bare", "first-part", "count-entries", "count-one-part", "no-collation", "guard-outside", "open-join", "bare-set"))

# --------------------------------------------------------------- P, T and S are entities; S has a key of two parts; L is an element of T
def link(frm, to, arity, *pairs, by=None, back=False): return dict(frm=frm, to=to, arity=arity, pairs=pairs, by=by, back=back)
# a list's child table: its field, its columns for the parent's key and for the element's, and how an element of the field spells a key
LISTS = {"tags": ("t_p", [("t_id", "id")], [("p_id", "id")], lambda x: (x,)), "marks": ("s_p", [("s_a", "a"), ("s_b", "b")], [("p_id", "id")], lambda x: (x,)),
         "lines": ("t_line", [("t_id", "id")], [("s_a", "a"), ("s_b", "b")], lambda x: (x["s_a"], x["s_b"]))}
LINKS = {
    "p": link("T", "P", "one", ("p_id", "=", "id")), "ts": link("P", "T", "many", ("id", "=", "p_id")),
    "up": link("T", "T", "one", ("up_id", "=", "id")), "downs": link("T", "T", "many", ("id", "=", "up_id")),
    "own": link("T", "P", "one", ("own_id", "=", "id")), "owner": link("P", "T", "one", ("id", "=", "own_id")),                   # one to one: `own_id` is unique
    "s": link("T", "S", "one", ("s_a", "=", "a"), ("s_b", "=", "b")), "s_ts": link("S", "T", "many", ("a", "=", "s_a"), ("b", "=", "s_b")),   # a key of two parts
    "coded": link("T", "P", "one", ("p_code", "=", "code")), "codes": link("P", "T", "many", ("code", "=", "p_code")),           # a text key, over a NOCASE column
    "parts": link("T", "S", "many", ("s_a", "=", "a"), ("p_code", "=", "code")), "whole": link("S", "T", "many", ("a", "=", "s_a"), ("code", "=", "p_code")),   # two parts, one of them text
    "tags_": link("T", "P", "many", by="tags"), "tagged": link("P", "T", "many", by="tags", back=True),                          # a stored list of keys, both ways
    "marks_": link("S", "P", "many", by="marks"), "marked": link("P", "S", "many", by="marks", back=True),                       # the same, its parent's key of two parts
    "lines_": link("T", "S", "many", by="lines"), "lined": link("S", "T", "many", by="lines", back=True),                        # a reference in an element, seen from its parent
    "lines": link("T", "L", "many", ("id", "=", "t_id")), "of": link("L", "S", "one", ("s_a", "=", "a"), ("s_b", "=", "b")),     # the elements, and that reference in their scope
    "peers": link("T", "T", "many", ("n", "=", "n")), "same": link("T", "P", "many", ("s", "=", "s")),                           # equal members, null on either side
    "near": link("T", "T", "many", ("n", "=", "n"), (("lo", "hi"), "overlaps", ("lo", "hi"))), "holds": link("T", "T", "many", (("lo", "hi"), "encloses", ("lo", "hi"))),   # ranges that meet
}
seen = ("cmp", "vis", 1, "=")
GUARD = {"T": seen, "S": seen, "P": ("and", [seen, ("or", [("not", ("found", "owner")), ("not", ("is", "owner", ("cmp", "n", 2, "=")))])])}         # P's guard asks its owner, as it is
TABLE = {"P": "p", "T": "t", "S": "s", "L": "t_line"}; KEY = {"P": ["id"], "T": ["id"], "S": ["a", "b"]}
COLS = {"P": ["id", "n", "s", "vis", "code"], "S": ["a", "b", "n", "s", "vis", "code"], "T": ["id", "n", "s", "vis", "p_id", "up_id", "own_id", "s_a", "s_b", "lo", "hi", "p_code"]}
TEXT = {"s", "code", "p_code"}; CODES = ["a", "A", "b", "B", "ab", "AB", "c", "C", "d"]

def world(g, nt, np):
    key = lambda n: g.choice([None, 0] + list(range(1, n + 1)))                       # 0 dangles
    base = lambda: dict(n=g.choice([None, 0, 1, 2]), s=g.choice([None, "", "a", "A", "b", "ab"])); vis = lambda: int(g.random() < 0.7)
    own = g.sample(range(0, np + 1), min(nt, np)) + [None] * nt; g.shuffle(own); two = lambda: dict(s_a=g.choice([None, 0, 1]), s_b=g.choice([None, 0, 1, 2]))
    ps = [dict(id=i, **base(), vis=vis(), code=CODES[i - 1]) for i in range(1, np + 1)]
    ss = [dict(a=a, b=b, **base(), vis=vis(), code=g.choice([None] + CODES[:4]), marks=[g.randrange(0, np + 1) for _ in range(g.randrange(4))]) for a in range(2) for b in range(3) if g.random() < 0.8]
    ts = []
    for i in range(1, nt + 1):
        lo, hi = sorted((g.randrange(4), g.randrange(4)))
        ts.append(dict(id=i, **base(), vis=vis(), p_id=key(np), up_id=key(nt), own_id=own[i], **two(), lo=lo, hi=hi, p_code=g.choice([None, "zz"] + CODES[:np]),
                       tags=[g.randrange(0, np + 1) for _ in range(g.randrange(4))], lines=[dict(**base(), **two()) for _ in range(g.randrange(4))]))
    return {"P": ps, "T": ts, "S": ss}
cells = lambda a, b: {2 * a} if a == b else set(range(2 * a, 2 * b))                  # an instant is one cell
def meets(op, mine, its):
    if op == "=": return mine is not None and its is not None and mine == its
    x, y = cells(*mine), cells(*its); return bool(x & y) if op == "overlaps" else y <= x
def related(w, l, r):
    get = lambda row, m: row[m] if isinstance(m, str) else tuple(row[c] for c in m)
    if l["to"] == "L": return r["lines"]
    if l["by"]:
        _, _, item, key = LISTS[l["by"]]; whole = lambda row: tuple(row[k] for _, k in item)
        if l["back"]: return [x for x in w[l["to"]] if any(key(e) == whole(r) for e in x[l["by"]])]
        return [x for e in r[l["by"]] for x in w[l["to"]] if key(e) == whole(x)]
    return [x for x in w[l["to"]] if all(meets(op, get(r, m), get(x, t)) for m, op, t in l["pairs"])]
# ---------------------------------------- what the mappings promise, and the rule that chooses a relation's text, row by row
UNIQUE = {"P": [["code"]], "T": [["own_id"]], "S": [], "L": []}
PROMISES = {"P": [["s"], ["n"], ["vis", "s"]], "T": [["n"], ["vis", "n"], ["p_id"], ["vis", "s"]], "S": [["n"], ["vis", "n"]], "L": [["n"], ["s"]]}
class Mapping:
    """`large`: tables too large to be read whole for one question. `selective`: indexes, by the members they pin. `lists`: lists in which one value
    names few rows. `bare`: relations read from a view that promises no index for the pair. `by_key`: the question names its rows by their keys."""
    def __init__(self, g):
        some = lambda xs, share: [x for x in xs if g.random() < share]
        self.large = some("PTSL", .4); self.selective = {e: some(xs, .4) for e, xs in PROMISES.items()}; self.lists = some(LISTS, .5)
        self.bare = some([n for n, l in LINKS.items() if l["arity"] == "many" and not l["by"]], .3); self.by_key = g.random() < .15
def pins(f, neg=False):
    """The members that a condition fixes to values: a positive `=` or `in` at its top level, joined by `and`."""
    if f[0] == "not": return pins(f[1], not neg)
    if f[0] in ("and", "or") and ((f[0] == "and") != neg or len(f[1]) == 1): return set().union(*(pins(x, neg) for x in f[1]))
    return {f[1]} if not neg and (f[0] == "in" or f[0] == "cmp" and f[3] == "=") else set()
def choose(o, name, f, neg, raw):
    """`f` under `neg` is the condition inside. Which text, and whether the guard is hidden from the planner; with the row of the rule."""
    l = LINKS[name]; e = l["to"]; has = pins(f, neg); more = has | (pins(GUARD[e]) if e in GUARD and not raw else set()); far = not l["by"] or l["back"] or l["by"] in o.map.lists
    indexes = [KEY.get(e, [])] * (e in KEY) + UNIQUE[e] + o.map.selective[e]; served = lambda by: far and any(set(x) <= by for x in indexes)
    if served(has): return "set", True, "pinned"
    if served(more): return "set", False, "pinned with the guard"
    if l["arity"] == "one": return ("exists", True, "to one, in a guard" if raw else "to one, by key" if o.map.by_key else "to one, large") if raw or o.map.by_key or e in o.map.large else ("set", False, "to one")
    return ("set", False, "a pair without an index") if name in o.map.bare else ("exists", True, "to many")
def visible(w, e, r): return e not in GUARD or ev(w, GUARD[e], r, True) is True
def ev(w, f, r, raw=False):                                                           # `raw`: inside a guard
    k = f[0]
    if k == "not": x = ev(w, f[1], r, raw); return None if x is None else not x
    if k in ("and", "or"):
        xs = [ev(w, x, r, raw) for x in f[1]]; stop = k == "or"
        return stop if stop in xs else None if None in xs else not stop
    if k in ("is", "found", "any", "all", "count"):
        l = LINKS[f[1]]; rows = [x for x in related(w, l, r) if raw or visible(w, l["to"], x)]
        if k == "is": assert len(rows) < 2; return ev(w, f[2], rows[0], raw) if rows else None
        if k == "found": return bool(rows)
        if k == "count": return cmp(f[2], len(rows), f[3])
        return (any if k == "any" else all)(ev(w, f[2], x, raw) is True for x in rows)
    if k == "null": return r[f[1]] is None
    x = r[f[1]]
    if x is None: return None
    if k == "in": return x in f[2]
    return cmp(f[3], x, f[2]) if k == "cmp" else x.startswith(f[2])

# ------------------------------------------------------------------------------------------------ the printer
def col(a, m): return f'"{m}"' if BARE else f'{a}."{m}"'
def outer(a, m): return col(a, m) + (" COLLATE BINARY" if m in TEXT and not NO_COLLATION else "")   # a pair of text members carries its collation, on the side that is asked
def pair(q, mine, op, a, its):                                                        # two members meet: only a link prints this
    if op == "=": return f"{col(a, its)} = {outer(q, mine)}"
    (s, e), (t, u) = [col(q, m) for m in mine], [col(a, m) for m in its]                  # either may be an instant
    if op == "overlaps": return f"({s} < {u} OR {s} <= {t}) AND ({t} < {e} OR {t} <= {s})"
    return f"{s} <= {t} AND {u} <= {e} AND ({t} < {e} OR {t} <= {s})"
def rest(*xs, hide=True):                                                             # what stands beside the pair: true, and hidden from the choice of an index
    xs = [f"({x})" for x in xs if x != A]; return xs if not hide else [(xs[0] if len(xs) == 1 else f"({' AND '.join(xs)})") + " IS TRUE"] if xs else []
def side(xs): return xs[0] if len(xs) == 1 else f"({', '.join(xs)})"
def table(o, l, q):
    """What to read for a relation: FROM, the condition that ties it to the row asked, the target's alias, and for the set of keys my columns and theirs."""
    o.alias += 1; a = f'"lv{o.alias}"'; me = o.alias; frm = f'"{TABLE[l["to"]]}" AS {a}'; cut = 1 if FIRST_PART else None
    if not l["by"]:
        ps = l["pairs"][:cut]; return frm, [pair(q, m, op, a, i) for m, op, i in ps], me, ([outer(q, m) for m, _, _ in ps], [col(a, i) for _, _, i in ps])
    child, holder, item, _ = LISTS[l["by"]]; o.alias += 1; j = f'"lv{o.alias}"'; mine, its = (item, holder) if l["back"] else (holder, item)
    on = " AND ".join(f"{col(a, k)} = {col(j, c)}" for c, k in its[:cut])
    return f'"{child}" AS {j} JOIN {frm} ON {on}', [f"{col(j, c)} = {col(q, k)}" for c, k in mine[:cut]], me, ([col(q, k) for _, k in mine[:cut]], [col(j, c) for c, _ in mine[:cut]])
def sql(o, f, neg, t, raw=False):
    k = f[0]; q = '"lv%d"' % t
    if k == "not": return sql(o, f[1], not neg, t, raw)
    if k in ("and", "or"): return join("AND" if (k == "and") != neg else "OR", [sql(o, x, neg, t, raw) for x in f[1]])
    if k in ("is", "found", "any", "all", "count"):
        l = LINKS[f[1]]; frm, on, me, (mine, its) = table(o, l, q); a = f'"lv{me}"'
        guard = A if raw or NO_GUARD or l["to"] not in GUARD else sql(o, GUARD[l["to"]], False, me, True)
        def rows(*xs, what="1", end=[]): return f"SELECT {what} FROM {frm} WHERE " + " AND ".join(on + rest(*xs, hide=f[1] not in o.map.bare) + end)
        def as_set(p, hide):
            of = f"IN (SELECT {', '.join(its)} FROM {frm} WHERE " + " AND ".join(rest(guard, hide=hide) + rest(p, hide=False) or ["1"]) + ")"; plain = [x.replace(" COLLATE BINARY", "") for x in mine]
            if len(mine) > 1 and plain != mine and not neg: return f"{side(plain)} {of}" + ("" if BARE_SET else f" AND {side(mine)} {of}")        # bare for the index, collated for the answer
            return f"{side(mine)} {'NOT ' if neg else ''}{of}"
        if k == "count":
            what = f'({rows(guard, what="count(*)")})'
            if l["by"] and l["back"] and COUNT_ONE_PART: what = f'({rows(guard, what="count(DISTINCT " + col(a, KEY[l["to"]][0]) + ")")})'
            elif l["by"] and l["back"] and not COUNT_ENTRIES:                         # each parent once, however often its list holds the key: its distinct entries first
                child, holder, item, _ = LISTS[l["by"]]; o.alias += 2; j, one = f'"lv{o.alias - 1}"', f'"lv{o.alias}"'
                once = f'SELECT DISTINCT {", ".join(col(j, c) for c, _ in holder)} FROM "{child}" AS {j} WHERE ' + " AND ".join(f"{col(j, c)} = {col(q, k)}" for c, k in item)
                what = f'(SELECT count(*) FROM ({once}) AS {one} JOIN "{TABLE[l["to"]]}" AS {a} ON ' + " AND ".join(f"{col(a, k)} = {col(one, c)}" for c, k in holder) + "".join(f" WHERE {x}" for x in rest(guard)) + ")"
            return f"{what} {NOT[f[2]] if neg else f[2]} {o.p(f[3])}"
        if k == "found": return ("NOT " if neg else "") + f"EXISTS ({rows(guard)})"
        if k == "is":
            p = sql(o, f[2], neg and not NOT_EXISTS, me, raw)
            if NOT_EXISTS and neg: return A if p == N else f"NOT EXISTS ({rows(guard, p)})"
            if p == N: return N
            text, hide, why = choose(o, f[1], f[2], neg, raw); o.rows[why] = o.rows.get(why, 0) + 1
            neg = False; return as_set(p, hide) if text == "set" else f"EXISTS ({rows(guard, p)})"
        p = sql(o, f[2], False, me, raw)
        if k == "any" and p != N and all(op == "=" for _, op, _ in l["pairs"]):
            text, hide, why = choose(o, f[1], f[2], False, raw); why = why if not neg else "a negated any"; o.rows[why] = o.rows.get(why, 0) + 1
            if NOT_IN if neg else text == "set": return as_set(p, hide)
        elif k != "any": o.rows["all"] = o.rows.get("all", 0) + 1
        if k == "any": got = N if p == N else f"EXISTS ({rows(guard, p)})"
        else: got = A if p == A else f"NOT EXISTS ({rows(guard)})" if p == N else f"NOT EXISTS ({rows(guard, end=[f'({p}) IS NOT TRUE'])})"
        if got in (A, N): return (N if got == A else A) if neg else got                # a relation to many is never null
        return got if not neg else got[4:] if got.startswith("NOT ") else "NOT " + got
    m = f[1]; x = col(q, m); there = f"{x} IS NOT NULL"
    if k == "null": return f"{x} IS {'NOT ' if neg else ''}NULL"
    if k == "cmp": return tests(o, x, "s" if isinstance(f[2], str) else "v", [(f[3], f[2])], neg, there)
    if k == "in": return f"{x} {'NOT ' if neg else ''}IN ({', '.join(o.p(v) for v in f[2])})"
    return tests(o, x, "s", [(">=", f[2]), ("<", d.after(f[2]))], neg, there) if f[2] else folded(True, neg, there)

def formula(g, e, depth, hops):
    k = g.randrange(12) if depth else 0
    if k < 3: return g.choice([("cmp", "n", g.randrange(3), g.choice(d.OPS)), ("null", "n"), ("null", "s"), ("starts", "s", g.choice(["", "a", "ab"]))] + ([("null", "p_id"), ("cmp", "id", g.randrange(1, 9), g.choice(d.OPS))] if e == "T" else []))
    if k == 3: return ("not", formula(g, e, depth - 1, hops))
    if k in (4, 5) or not hops: return (g.choice(["and", "or"]), [formula(g, e, depth - 1, hops) for _ in range(g.randrange(4))])
    name = g.choice([n for n, l in LINKS.items() if l["frm"] == e]); l = LINKS[name]; sub = formula(g, l["to"], depth - 1, hops - 1)
    if g.random() < .3:                                                               # one that pins something, alone or beside more
        to = l["to"]; pin = g.choice([("cmp", "n", g.randrange(3), "="), ("in", "n", [g.randrange(3) for _ in range(g.randrange(1, 3))]), ("cmp", "s", g.choice(["a", "A", "ab"]), "=")] + [("cmp", k, g.randrange(1, 4), "=") for k in KEY.get(to, [])] + [("in", "own_id", [1, 2, 3])] * (to == "T") + [("cmp", "code", "a", "=")] * (to == "P"))
        pin = ("and", [pin, ("cmp", "b", g.randrange(3), "=")]) if to == "S" and pin[1] == "a" else pin; sub = pin if g.random() < .5 else ("and", [pin, sub])
        if g.random() < .2: sub = ("not", ("or", [("not", x) for x in (sub[1] if sub[0] == "and" else [sub])]))
    if l["arity"] == "one": f = ("found", name) if g.random() < 0.2 else ("any", name, ("not", ("null", "n"))) if g.random() < 0.2 else ("is", name, sub)
    else: f = ("count", name, g.choice(d.OPS), g.randrange(4)) if g.random() < 0.25 else (g.choice(["any", "any", "all"]), name, sub)
    return ("not", f) if g.random() < 0.4 else f

DDL = '''CREATE TABLE "p"("id" INTEGER PRIMARY KEY, "n" INTEGER, "s" TEXT COLLATE NOCASE, "vis" INTEGER NOT NULL, "code" TEXT NOT NULL COLLATE NOCASE) STRICT;
CREATE TABLE "s"("a" INTEGER NOT NULL, "b" INTEGER NOT NULL, "n" INTEGER, "s" TEXT, "vis" INTEGER NOT NULL, "code" TEXT COLLATE NOCASE, PRIMARY KEY ("a", "b")) STRICT, WITHOUT ROWID;
CREATE TABLE "t"("id" INTEGER PRIMARY KEY, "n" INTEGER, "s" TEXT COLLATE NOCASE, "vis" INTEGER NOT NULL, "p_id" INTEGER, "up_id" INTEGER, "own_id" INTEGER UNIQUE, "s_a" INTEGER, "s_b" INTEGER, "lo" INTEGER NOT NULL, "hi" INTEGER NOT NULL, "p_code" TEXT COLLATE NOCASE) STRICT;
CREATE TABLE "t_p"("t_id" INTEGER NOT NULL, "position" INTEGER NOT NULL, "p_id" INTEGER NOT NULL, PRIMARY KEY ("t_id", "position")) STRICT, WITHOUT ROWID;
CREATE TABLE "s_p"("s_a" INTEGER NOT NULL, "s_b" INTEGER NOT NULL, "position" INTEGER NOT NULL, "p_id" INTEGER NOT NULL, PRIMARY KEY ("s_a", "s_b", "position")) STRICT, WITHOUT ROWID;
CREATE TABLE "t_line"("t_id" INTEGER NOT NULL, "position" INTEGER NOT NULL, "n" INTEGER, "s" TEXT, "s_a" INTEGER, "s_b" INTEGER, PRIMARY KEY ("t_id", "position")) STRICT, WITHOUT ROWID;
CREATE INDEX t_by_p ON "t"("p_id", "n", "id"); CREATE INDEX t_by_up ON "t"("up_id"); CREATE INDEX t_p_back ON "t_p"("p_id", "t_id"); CREATE INDEX t_by_s ON "t"("s_a", "s_b"); CREATE INDEX t_line_back ON "t_line"("s_a", "s_b", "t_id");
CREATE INDEX p_code ON "p"("code"); CREATE INDEX t_vis ON "t"("vis", "n", "id"); CREATE INDEX p_vis ON "p"("vis", "n", "id");'''
def load(w):
    db = sqlite3.connect(":memory:"); db.executescript(DDL); put = lambda t, cs, vs: db.execute(f'INSERT INTO "{t}"({", ".join(chr(34) + c + chr(34) for c in cs)}) VALUES ({", ".join("?" * len(cs))})', vs)
    for e, rows in w.items():
        for r in rows:
            put(TABLE[e], COLS[e], [r[c] for c in COLS[e]])
            for i, k in enumerate(r.get("tags", [])): put("t_p", ["t_id", "position", "p_id"], [r["id"], i, k])
            for i, k in enumerate(r.get("marks", [])): put("s_p", ["s_a", "s_b", "position", "p_id"], [r["a"], r["b"], i, k])
            for i, x in enumerate(r.get("lines", [])): put("t_line", ["t_id", "position", "n", "s", "s_a", "s_b"], [r["id"], i, x["n"], x["s"], x["s_a"], x["s_b"]])
    return db

# ------------------------------------------------------------------------------------------------ orders and pages, over any column a statement has
# a sort key: (its column, whether it can be null, descending, nulls first, its text collation)
def order(keys): return ", ".join(x + (" COLLATE BINARY" if t else "") + (" DESC" if dd else "") + ("" if not null or first != dd else " NULLS FIRST" if first else " NULLS LAST") for x, null, dd, first, t in keys)
def seek(o, keys, at):
    if not any(k[1] for k in keys) and len({k[2] for k in keys}) == 1: return f"({', '.join(k[0] for k in keys)}) {'<' if keys[0][2] else '>'} ({', '.join(o.p(v) + d.BIN(v) for v in at)})"
    out = N
    for (x, null, desc, first, _), v in reversed(list(zip(keys, at))):
        if v is None: later, tie = (f"{x} IS NOT NULL" if first else N), f"{x} IS NULL"
        else: later, tie = join("OR", [f"{x} {'<' if desc else '>'} {o.p(v)}{d.BIN(v)}"] + ([f"{x} IS NULL"] if null and not first else [])), f"{x} = {o.p(v)}{d.BIN(v)}"
        out = join("OR", [later, join("AND", [tie, out])])
    return out
def bare(p): return "" if p == A else " AND 0" if p == N else f" AND ({p})"
def walk(db, make, keys, n, extra=0):
    """Pages of `n` until the list ends; the position is read from the last row, hidden key columns included."""
    got, at = [], None
    for _ in range(200):
        text, params = make(at, n + 1); page = db.execute(*used(text, params)).fetchall(); got += page[:n]
        if len(page) <= n: return got
        at = page[n - 1][:len(keys)]
    return got
def compared(ks): return functools.cmp_to_key(lambda a, b: d.ordered(dict(enumerate(a)), dict(enumerate(b)), [(i, k[2], k[3]) for i, k in enumerate(ks)]))

def children(g, w, db, name):
    """Each parent's children, page by page: the child's own list, the parent's key alone where an index is chosen."""
    l = LINKS[name]; e = l["to"]; q = '"lv0"'; ks = [("n", True, g.random() < 0.5, g.random() < 0.5, False)] * g.randrange(2)
    ks += [(k, False, ks[0][2] if ks else (g.random() < 0.5 if i == 0 else None), True, False) for i, k in enumerate(KEY[e])]; ks = [k if k[2] is not None else (k[0], False, ks[0][2], True, False) for k in ks]
    keys = [(f'{q}."{m}"', *k) for m, *k in ks]; f = formula(g, e, 2, 1); n = g.randrange(1, 5); bad = count = 0
    for r in w[l["frm"]]:
        o = Out(); o.alias = 0; o.map = Mapping(g); o.rows = {}
        if l["by"]:
            child, holder, item, _ = LISTS[l["by"]]; mine, its = (item, holder) if l["back"] else (holder, item); o.alias += 1
            on = f"({', '.join(col(q, k) for _, k in its)}) IN (SELECT {', '.join(col(chr(34) + 'lv1' + chr(34), c) for c, _ in its)} FROM \"{child}\" AS \"lv1\" WHERE " + " AND ".join(f'"lv1"."{c}" = {o.p(r[k])}' for c, k in mine) + ")"
        else: on = "0" if any(r[m] is None for m, _, _ in l["pairs"]) else " AND ".join(f'{q}."{i}" = {o.p(r[m])}' + d.BIN(r[m]) for m, _, i in l["pairs"])
        hidden = rest(sql(o, GUARD[e], False, 0, True), sql(o, f, False, 0)); base = list(o.params)
        def make(at, limit):
            o.params = list(base); after = "" if at is None else f" AND ({seek(o, keys, at)})"
            return ("SELECT " + ", ".join(k[0] for k in keys) + f' FROM "{TABLE[e]}" AS {q} WHERE ({on}) AND ' + " AND ".join(x.replace("(never)", "(0)") for x in hidden) + after + f" ORDER BY {order(keys)} LIMIT {o.p(limit)}"), o.params
        got = walk(db, make, keys, n); once = {tuple(x[k] for k in KEY[e]): x for x in related(w, l, r)}
        want = sorted((tuple(x[k[0]] for k in ks) for x in once.values() if visible(w, e, x) and ev(w, f, x) is True), key=compared(keys)); bad += got != want; count += 1
    return count, bad

ONES = {e: [n for n, l in LINKS.items() if l["frm"] == e and l["arity"] == "one"] for e in "PTSL"}
def through(g, w, db, tally):
    """A list ordered by members reached through references, several hops and several keys; members beyond them selected as well."""
    root = g.choice("TTP"); q = '"lv0"'
    def way(e):
        hops = []
        while ONES[e] and len(hops) < 3 and g.random() < (0.9 if not hops else 0.5): hops.append(g.choice(ONES[e])); e = LINKS[hops[-1]]["to"]
        return tuple(hops), g.choice(["n", "s"] + KEY[e])
    ways = list(dict.fromkeys(way(root) for _ in range(g.randrange(1, 4)))); extra = [way(root) for _ in range(g.randrange(3))]; f = formula(g, root, 2, 1); n = g.randrange(1, 5)
    o = Out(); o.alias = 0; o.map = Mapping(g); o.rows = {}; at_ = {(): q}; joins, outside = [], []
    for hops, _ in ways + extra:
        for i in range(1, len(hops) + 1):
            if hops[:i] in at_: continue                                              # one join for each step, however many keys pass through it
            l = LINKS[hops[i - 1]]; frm, on, me, _ = table(o, l, at_[hops[:i - 1]]); at_[hops[:i]] = f'"lv{me}"'; g_ = sql(o, GUARD[l["to"]], False, me, True)
            joins.append(f" LEFT JOIN {frm} ON " + " AND ".join(on + ([] if GUARD_OUTSIDE or OPEN_JOIN else rest(g_)))); outside += rest(g_) if GUARD_OUTSIDE else []
    name = lambda x: f'{at_[x[0]]}."{x[1]}"'; keys = []
    for x in ways:
        if x == ((), "id"): break                                                     # a complete key: what follows decides nothing
        keys.append((name(x), x[0] != () or x[1] != "id", g.random() < 0.5, g.random() < 0.5, x[1] in TEXT))
    ways = ways[:len(keys)] + [((), "id")]; keys.append((f'{q}."id"', False, keys[-1][2] if keys else g.random() < 0.5, True, False)); tally[0] += sum(len(x[0]) for x in ways); tally[1] = max(tally[1], len(joins))
    guard, p = sql(o, GUARD[root], False, 0, True), sql(o, f, False, 0); base = list(o.params)
    def make(at, limit):
        o.params = list(base); after = "" if at is None else f" AND ({seek(o, keys, at)})"
        return (f'SELECT {", ".join([k[0] for k in keys] + [name(x) for x in extra])} FROM "{TABLE[root]}" AS {q}{"".join(joins)} WHERE ({guard}){"".join(" AND " + x for x in outside)}{bare(p)}{after} ORDER BY {order(keys)} LIMIT {o.p(limit)}'), o.params
    def value(r, x):
        e = root
        for h in x[0]:
            r = next((t for t in related(w, LINKS[h], r) if visible(w, LINKS[h]["to"], t)), None)
            if r is None: return None
        return r[x[1]]
    want = [tuple(value(r, x) for x in ways + extra) for r in w[root] if visible(w, root, r) and ev(w, f, r) is True]; want.sort(key=compared(keys))
    good = walk(db, make, keys, n) == want
    at = tuple(value(g.choice(w[root]), x) for x in ways)                             # a position that no row need have: a token is untrusted
    return good and db.execute(*used(*make(at, 1000))).fetchall() == [r for r in want if compared(keys)(r[:len(keys)]) > compared(keys)(at)]

def plans():
    """Without statistics, does SQLite take the index that the rule means? The pair's in EXISTS, and in a set the one that is pinned."""
    db = sqlite3.connect(":memory:"); db.executescript(DDL.replace(" COLLATE NOCASE", "")); g = random.Random(1); asked = wrong = 0
    first = {("T", ("n",)): "t_n", ("P", ("n",)): "p_n", ("S", ("n",)): "s_n", ("L", ("n",)): "l_n"}                       # made before the guard's own, which SQLite then prefers where two look alike
    for (e, cs), name in first.items(): db.execute(f'CREATE INDEX {name} ON "{TABLE[e]}"({", ".join(cs)})')
    db.executescript('CREATE INDEX t_code ON "t"("p_code", "id"); CREATE INDEX t_whole ON "t"("s_a", "p_code", "id"); CREATE INDEX s_parts ON "s"("a", "code"); CREATE INDEX p_same ON "p"("s", "id"); CREATE INDEX s_p_back ON "s_p"("p_id", "s_a", "s_b"); DROP INDEX t_vis; DROP INDEX p_vis;')
    db.executescript('CREATE INDEX t_vis ON "t"("vis", "n", "id"); CREATE INDEX p_vis ON "p"("vis", "n", "id"); CREATE INDEX s_vis ON "s"("vis", "n");')
    for name, l in LINKS.items():
        if name in ("near", "holds"): continue
        e = l["to"]; word = "is" if l["arity"] == "one" else "any"
        for kind, f, selective in (("pair", ("cmp", "n", 1, ">="), []), ("n", ("cmp", "n", 1, "="), [["n"]]), ("vis", ("cmp", "n", 1, "="), [["vis", "n"]])):
            if kind == "vis" and e == "L": continue
            o = Out(); o.alias = 0; o.rows = {}; o.map = Mapping(g); o.map.large, o.map.bare, o.map.by_key, o.map.lists = list("PTSL"), [], False, list(LISTS); o.map.selective = {x: selective if x == e else [] for x in "PTSL"}
            text = sql(o, (word, name, f), False, 0); plan = [r[3] for r in db.execute(f'EXPLAIN QUERY PLAN SELECT 1 FROM "{TABLE[l["frm"]]}" AS "lv0" WHERE {text}', [1] * len(o.params))]
            tied = [c for c, _ in (LISTS[l["by"]][2] if l["back"] else LISTS[l["by"]][1])] if l["by"] else [i for _, _, i in l["pairs"]]; at = "lv2" if l["by"] and kind == "pair" else "lv1"
            want = {"pair": tied, "n": ["n"], "vis": ["vis", "n"]}[kind]; line = next((x for x in plan if re.match(rf"(SEARCH|SCAN) {at}\b", x)), ""); got = re.findall(r"(\w+)=", line.rpartition("(")[2].replace("rowid", "id"))
            asked += 1
            if not (got and set(got) <= set(want) and (kind == "pair" or set(got) == set(want))): wrong += 1; print("   ", name, kind, "|", text, "|", plan)
    print(f"plans without statistics: {asked} texts, each a relation's; in EXISTS the index is the pair's, in a set what pins; wrong: {wrong}"); return wrong

def main():
    g = random.Random(4); wrong, total, kept, hits, forms = [], 0, 0, {}, {}
    def count(f):
        if f[0] in ("is", "found", "any", "all", "count"): hits[f[1]] = hits.get(f[1], 0) + 1
        for x in f[1:]:
            for y in x if isinstance(x, list) else [x]:
                if isinstance(y, tuple) and y and isinstance(y[0], str): count(y)
    for _ in range(100):
        w = world(g, 14, 8); db = load(w)
        for _ in range(600):
            e = g.choice("TTPPSS"); f = formula(g, e, 4, 3); count(f); o = Out(); o.alias = 0; o.map = Mapping(g); o.rows = {}; ks = KEY[e]
            guard, p = sql(o, GUARD[e], False, 0, True), sql(o, f, False, 0); asked = g.sample(w[e], min(3, len(w[e]))) if o.map.by_key else w[e]
            keys = f""" AND (({", ".join(f'"lv0"."{c}"' for c in ks)}) IN (VALUES {", ".join("(" + ", ".join(o.p(r[c]) for c in ks) + ")" for r in asked)}))""" if o.map.by_key else ""
            text, params = used(f"""SELECT {", ".join(f'"lv0"."{c}"' for c in ks)} FROM "{TABLE[e]}" AS "lv0" WHERE ({guard})""" + keys + bare(p), o.params)
            for why, n in o.rows.items(): forms[why] = forms.get(why, 0) + n
            try: got = set(db.execute(text, params))
            except sqlite3.OperationalError as x: got = {(str(x),)}
            want = {tuple(r[c] for c in ks) for r in asked if visible(w, e, r) and ev(w, f, r) is True}
            total += 1; kept += len(want)
            if got != want: wrong.append((e, f, text, params, sorted(want), sorted(got, key=str)))
    print(f"relations: {total} filters over 100 small worlds, up to 3 hops, {kept} rows kept; wrong: {len(wrong)}")
    print("  each row of the rule was printed:", ", ".join(f"{k} {v}" for k, v in sorted(forms.items())))
    print("  tests of each link:", ", ".join(f"{k} {v}" for k, v in sorted(hits.items())))
    for one in sorted(wrong, key=lambda x: len(str(x[1])))[:2]: print(*one, sep="\n    ")
    lists = bad = 0
    for _ in range(60):
        w = world(g, 40, 8); db = load(w)
        for name in ("ts", "downs", "s_ts", "codes", "parts", "whole", "peers", "same", "tags_", "tagged", "marks_", "marked", "lines_", "lined"): a, b = children(g, w, db, name); lists += a; bad += b
    print(f"children: {lists} lists of a parent's children, each read to its end page by page; wrong: {bad}")
    walks = lost = 0; tally = [0, 0]
    for _ in range(200):
        w = world(g, 25, 8); db = load(w)
        for _ in range(25): walks += 1; lost += not through(g, w, db, tally)
    print(f"order and selection through references: {walks} lists read to their end, and from a position nobody issued; {tally[0]} steps in sort keys, at most {tally[1]} joins; wrong: {lost}")
    return bool(wrong or bad or lost or plans())
if __name__ == "__main__": sys.exit(main())
