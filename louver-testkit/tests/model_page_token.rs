//! A model of the page token: the bytes under its fingerprint, the writer, the reader, and the largest size, known from the order alone. One value has one
//! spelling: whatever the reader accepts, the writer gives back byte by byte, base64's last bits too. An order whose largest token could pass the limit is
//! refused before anything runs, so no page ends on a row whose token does not fit. Text and bytes need a stated largest length for that. A key may pass
//! references: the fingerprint then holds each entity on the way, by name and revision, as it holds the first one.
//! `fault_zero_byte` writes a zero as one byte.
//!
//! fault_zero_byte: fails when run
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
  Int { signed: bool, bits: u32 },
  Decimal { bytes: usize, scale: u32 },
  Float,
  Bool,
  Time,
  Text { max: Option<usize> },
  Bytes { max: Option<usize> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Nulls {
  Never,
  First,
  Last,
}

/// A key of a resolved order. Its path: names, each a member's, or a relation's with the entity that it leads to and that entity's revision.
#[derive(Clone, Debug, PartialEq)]
struct Key {
  path: Vec<(&'static str, Option<(&'static str, u32)>)>,
  desc: bool,
  kind: Kind,
  nulls: Nulls,
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
  Null,
  Int(i128, u32),
  Float(f64),
  Bool(bool),
  Time(i128),
  Text(String),
  Bytes(Vec<u8>),
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Refused {
  NoLargest { key: usize },
  TooLong { largest: usize, limit: usize },
  Text,
  Version,
  OtherOrder,
  Cut,
  Kind { key: usize },
  Null { key: usize },
  Spelling { key: usize },
  Trailing,
}

// ------------------------------------------------------------------------------------------------ the bytes
/// A length, a count or a scale: LEB128, in its shortest form.
fn leb(mut n: usize, out: &mut Vec<u8>) {
  while n > 127 {
    out.push(n as u8 | 128);
    n >>= 7
  }
  out.push(n as u8)
}

fn leb_len(n: usize) -> usize {
  let mut v = vec![];
  leb(n, &mut v);
  v.len()
}

/// The shortest two's complement, big-endian. Zero has no byte.
fn shortest(v: i128) -> Vec<u8> {
  if v == 0 && cfg!(not(fault_zero_byte)) {
    return vec![];
  }
  let b = v.to_be_bytes();
  let mut i = 0;
  while i < 15 && (b[i] == 0 && b[i + 1] < 128 || b[i] == 255 && b[i + 1] > 127) {
    i += 1
  }
  b[i..].to_vec()
}

fn tag(k: Kind) -> u8 {
  match k {
    Kind::Bool => 1,
    Kind::Float => 2,
    Kind::Int { .. } | Kind::Decimal { .. } => 3,
    Kind::Time => 4,
    Kind::Text { .. } => 5,
    Kind::Bytes { .. } => 6,
  }
}

fn write(v: &Value, out: &mut Vec<u8>) {
  let mut long = |tag, scale: Option<u32>, b: &[u8]| {
    out.push(tag);
    if let Some(s) = scale {
      leb(s as usize, out)
    }
    leb(b.len(), out);
    out.extend(b)
  };
  match v {
    Value::Null => out.push(0),
    Value::Bool(b) => out.extend([1, *b as u8]),
    Value::Float(f) => {
      out.push(2);
      out.extend(
        (if f.is_nan() { f64::NAN } else { f + 0.0 })
          .to_bits()
          .to_be_bytes(),
      )
    } // one NaN, one zero
    Value::Int(v, scale) => {
      let (mut v, mut scale) = (*v, *scale);
      while scale > 0 && v % 10 == 0 {
        v /= 10;
        scale -= 1;
        if v == 0 {
          scale = 0
        }
      }
      long(3, Some(scale), &shortest(v))
    } // reduced
    Value::Time(v) => long(4, None, &shortest(*v)),
    Value::Text(s) => long(5, None, s.as_bytes()),
    Value::Bytes(b) => long(6, None, b),
  }
}

/// What the fingerprint is made of, in this order. Names go in with their length and paths with their count, so no two orders share these bytes.
fn under(entity: &str, revision: u32, keys: &[Key]) -> Vec<u8> {
  let mut b = vec![];
  let name = |n: &str, b: &mut Vec<u8>| {
    leb(n.len(), b);
    b.extend(n.as_bytes())
  };
  name(entity, &mut b);
  leb(revision as usize, &mut b);
  for k in keys {
    leb(k.path.len(), &mut b);
    for (n, to) in &k.path {
      b.push(to.is_some() as u8);
      name(n, &mut b);
      if let Some((entity, revision)) = to {
        name(entity, &mut b);
        leb(*revision as usize, &mut b)
      }
    }
    b.extend([k.desc as u8, tag(k.kind), k.nulls as u8])
  }
  b
}

fn fnv(b: &[u8]) -> u64 {
  b.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
    (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)
  })
} // FNV-1a, 64 bits

/// The body, which a seal may then hide.
fn body(entity: &str, revision: u32, keys: &[Key], vs: &[Value]) -> Vec<u8> {
  let mut b = vec![1];
  b.extend(fnv(&under(entity, revision, keys)).to_be_bytes());
  for v in vs {
    write(v, &mut b)
  }
  b
}

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn text(b: &[u8]) -> String {
  b.chunks(3)
    .flat_map(|c| {
      let n = (c[0] as u32) << 16
        | (*c.get(1).unwrap_or(&0) as u32) << 8
        | *c.get(2).unwrap_or(&0) as u32;
      (0..=c.len()).map(move |i| ABC[(n >> (18 - 6 * i)) as usize & 63] as char)
    })
    .collect()
}

/// No padding, no other letter, and the bits that say nothing are zero: else one body would have several texts.
fn untext(s: &str) -> Option<Vec<u8>> {
  let mut out = vec![];
  for c in s.as_bytes().chunks(4) {
    if c.len() == 1 {
      return None;
    }
    let mut n = 0u32;
    for x in c {
      n = n << 6 | ABC.iter().position(|a| a == x)? as u32
    }
    n <<= 6 * (4 - c.len());
    let b = n.to_be_bytes();
    if b[c.len()..].iter().any(|b| *b != 0) {
      return None;
    }
    out.extend(&b[1..c.len()])
  }
  Some(out)
}

fn unleb(b: &mut &[u8]) -> Option<usize> {
  let (mut n, mut at) = (0usize, 0);
  loop {
    let (h, t) = b.split_first()?;
    *b = t;
    if at > 28 {
      return None;
    }
    n |= ((h & 127) as usize) << at;
    if h >> 7 == 0 {
      return (*h != 0 || at == 0).then_some(n);
    }
    at += 7
  }
}

/// Untrusted: every byte is accounted for, and a claimed length reserves nothing.
fn read(token: &str, entity: &str, revision: u32, keys: &[Key]) -> Result<Vec<Value>, Refused> {
  let whole = untext(token).ok_or(Refused::Text)?;
  let (v, rest) = whole.split_first().ok_or(Refused::Cut)?;
  if *v != 1 {
    return Err(Refused::Version);
  }
  let (print, mut b) = rest.split_at_checked(8).ok_or(Refused::Cut)?;
  if print != fnv(&under(entity, revision, keys)).to_be_bytes() {
    return Err(Refused::OtherOrder);
  }
  let mut out = vec![];
  for (key, k) in keys.iter().enumerate() {
    let (t, rest) = b.split_first().ok_or(Refused::Cut)?;
    let start = b;
    b = rest;
    if *t == 0 {
      if k.nulls == Nulls::Never {
        return Err(Refused::Null { key });
      }
      out.push(Value::Null);
      continue;
    }
    if *t != tag(k.kind) {
      return Err(Refused::Kind { key });
    }
    let mut take = |n: usize| {
      let (a, rest) = b.split_at_checked(n)?;
      b = rest;
      Some(a)
    };
    let v = match t {
      1 => match take(1).ok_or(Refused::Cut)?[0] {
        x @ (0 | 1) => Value::Bool(x == 1),
        _ => return Err(Refused::Spelling { key }),
      },
      2 => Value::Float(f64::from_be_bytes(
        take(8).ok_or(Refused::Cut)?.try_into().unwrap(),
      )),
      _ => {
        let scale = if *t == 3 {
          unleb(&mut b)
            .filter(|s| *s <= 65_535)
            .ok_or(Refused::Spelling { key })? as u32
        } else {
          0
        };
        let n = unleb(&mut b).ok_or(Refused::Spelling { key })?;
        let (v, rest) = b.split_at_checked(n).ok_or(Refused::Cut)?;
        b = rest;
        match t {
          5 => Value::Text(
            std::str::from_utf8(v)
              .map_err(|_| Refused::Spelling { key })?
              .into(),
          ),
          6 => Value::Bytes(v.into()),
          _ if n > 16 => return Err(Refused::Spelling { key }), // this model reads up to 128 bits
          _ => {
            let mut w = [if v.first().is_some_and(|b| b >> 7 == 1) {
              255
            } else {
              0
            }; 16];
            w[16 - n..].copy_from_slice(v);
            if *t == 3 {
              Value::Int(i128::from_be_bytes(w), scale)
            } else {
              Value::Time(i128::from_be_bytes(w))
            }
          }
        }
      }
    };
    let mut again = vec![];
    write(&v, &mut again);
    if start[..start.len() - b.len()] != again {
      return Err(Refused::Spelling { key });
    } // the one spelling, by the writer itself
    out.push(v)
  }
  if b.is_empty() {
    Ok(out)
  } else {
    Err(Refused::Trailing)
  }
}

// ------------------------------------------------------------------------------------------------ the largest size
fn largest(k: Kind) -> Option<usize> {
  let long = |n: usize| leb_len(n) + n;
  Some(
    1 + match k {
      Kind::Bool => 1,
      Kind::Float => 8,
      Kind::Time => long(16),
      Kind::Int { signed, bits } => {
        1 + long(if bits == 0 {
          0
        } else {
          (bits + !signed as u32).div_ceil(8) as usize
        })
      }
      Kind::Decimal { bytes, scale } => leb_len(scale as usize) + long(bytes),
      Kind::Text { max } | Kind::Bytes { max } => long(max?),
    },
  )
}

fn check(keys: &[Key], overhead: usize, limit: usize) -> Result<usize, Refused> {
  let mut n = 9;
  for (key, k) in keys.iter().enumerate() {
    n += largest(k.kind).ok_or(Refused::NoLargest { key })?
  }
  let largest = ((n + overhead) * 4).div_ceil(3);
  if largest > limit {
    Err(Refused::TooLong { largest, limit })
  } else {
    Ok(largest)
  }
}

struct Rng(u64);

impl Rng {
  fn below(&mut self, n: usize) -> usize {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    (self.0 % n as u64) as usize
  }
}

fn hex(b: &[u8]) -> String {
  b.iter()
    .map(|b| format!("{b:02X}"))
    .collect::<Vec<_>>()
    .join(" ")
}

#[test]
fn laws() {
  let mut g = Rng(0x9E37_79B9_7F4A_7C15);
  let (mut n, mut reached, mut damaged, mut accepted) = (0, 0, 0, 0);
  let mut prints: HashMap<u64, (Vec<u8>, &str, u32, Vec<Key>)> = HashMap::new();
  for _ in 0..200_000 {
    let keys: Vec<Key> = (0..1 + g.below(3))
      .map(|_| Key {
        path: (0..1 + g.below(2))
          .map(|_| {
            (
              ["a", "ab", "b", "bc", "c", "é"][g.below(6)],
              (g.below(3) == 0).then(|| (["a", "b", "ab"][g.below(3)], g.below(300) as u32)),
            )
          })
          .collect(),
        desc: g.below(2) == 0,
        nulls: [Nulls::Never, Nulls::First, Nulls::Last][g.below(3)],
        kind: match g.below(7) {
          0 => Kind::Bool,
          1 => Kind::Float,
          2 => Kind::Time,
          3 => Kind::Text {
            max: Some(g.below(300)),
          },
          4 => Kind::Bytes {
            max: Some(g.below(40)),
          },
          5 => Kind::Decimal {
            bytes: 1 + g.below(16),
            scale: g.below(4) as u32 * 100,
          },
          _ => Kind::Int {
            signed: g.below(2) == 0,
            bits: g.below(127) as u32,
          },
        },
      })
      .collect();
    let seal = [0, 16, 28][g.below(3)];
    let bound = check(&keys, seal, usize::MAX).unwrap();
    let (entity, revision) = (["Issue", "Issu"][g.below(2)], g.below(300) as u32);
    let ends = g.below(2) == 0; // half of the time every value is the largest of its key
    let vs: Vec<Value> = keys
      .iter()
      .map(|k| {
        if k.nulls != Nulls::Never && g.below(4) == 0 {
          Value::Null
        } else {
          match k.kind {
            Kind::Bool => Value::Bool(g.below(2) == 0),
            Kind::Float => {
              Value::Float([f64::NAN, -f64::NAN, -0.0, 1.5, g.below(1000) as f64 / 7.0][g.below(5)])
            }
            Kind::Time => Value::Time(if ends {
              i128::MIN
            } else {
              g.below(usize::MAX) as i128 >> g.below(64)
            }),
            Kind::Int { signed, bits } => {
              let top = (1i128 << bits.saturating_sub(signed as u32)) - 1;
              Value::Int(
                if bits == 0 {
                  0
                } else if ends {
                  if signed { -top - 1 } else { top }
                } else {
                  top / (1 + g.below(1000) as i128)
                },
                0,
              )
            }
            Kind::Decimal { bytes, scale } => {
              let top = i128::MAX >> (128 - 8 * bytes);
              Value::Int(
                if ends {
                  -top - 1
                } else {
                  (top / (1 + g.below(1000) as i128)) / 1000 * 1000
                },
                scale,
              )
            }
            Kind::Text { max } => Value::Text("x".repeat(if ends {
              max.unwrap()
            } else {
              g.below(max.unwrap() + 1)
            })),
            Kind::Bytes { max } => Value::Bytes(vec![
              7;
              if ends {
                max.unwrap()
              } else {
                g.below(max.unwrap() + 1)
              }
            ]),
          }
        }
      })
      .collect();
    let b = body(entity, revision, &keys, &vs);
    let t = text(&b);
    let len = ((b.len() + seal) * 4).div_ceil(3);
    assert!(len <= bound, "{keys:?} {vs:?}: {len} > {bound}");
    n += 1;
    reached += (len == bound) as u32;
    // it reads back; equal values give one text; two orders never share the bytes under the fingerprint
    let back = read(&t, entity, revision, &keys).unwrap();
    assert_eq!(text(&body(entity, revision, &keys, &back)), t);
    for (a, b) in back.iter().zip(&vs) {
      match (a, b) {
        (Value::Int(a, s), Value::Int(b, r)) => {
          assert!(r >= s && a.checked_mul(10i128.pow((r - s).min(38))).unwrap_or(0) == *b)
        }
        (Value::Float(a), Value::Float(b)) => assert!(a == b || a.is_nan() && b.is_nan()),
        _ => assert_eq!(a, b),
      }
    }
    let u = under(entity, revision, &keys);
    let whole = (
      u.clone(),
      entity,
      revision,
      keys
        .iter()
        .map(|k| Key {
          kind: match tag(k.kind) {
            3 => Kind::Time,
            _ => k.kind,
          },
          ..k.clone()
        })
        .collect::<Vec<_>>(),
    );
    if let Some(o) = prints.insert(fnv(&u), whole.clone()) {
      assert!(
        o.0 == u
          && o.1 == whole.1
          && o.2 == whole.2
          && o.3.len() == keys.len()
          && o
            .3
            .iter()
            .zip(&keys)
            .all(|(a, b)| a.path == b.path && a.desc == b.desc && a.nulls == b.nulls)
      )
    }
    // a damaged one is refused, or it is another value in its own one spelling; never a panic
    for _ in 0..5 {
      let mut d = b.clone();
      if g.below(3) == 0 {
        let mut c: Vec<char> = t.chars().collect();
        let i = g.below(c.len());
        c[i] = ['A', '_', '=', 'z', 'é'][g.below(5)];
        let c: String = c.into_iter().collect();
        damaged += 1;
        if let Ok(v) = read(&c, entity, revision, &keys) {
          accepted += 1;
          assert_eq!(text(&body(entity, revision, &keys, &v)), c)
        }
        continue;
      }
      for _ in 0..1 + g.below(3) {
        if d.len() < 10 {
          break;
        }
        let i = 9 + g.below(d.len() - 9);
        match g.below(4) {
          0 => {
            d.remove(i);
          }
          1 => d.insert(i, [0, 1, 128, 255][g.below(4)]),
          2 => d.truncate(i),
          _ => d[i] = g.below(256) as u8,
        }
      }
      damaged += 1;
      let c = text(&d);
      if let Ok(v) = read(&c, entity, revision, &keys) {
        accepted += 1;
        assert_eq!(text(&body(entity, revision, &keys, &v)), c)
      }
    }
  }
  println!(
    "{n} orders: no token longer than the order said, {reached} exactly as long; each read back; {} fingerprints, no two orders alike; {damaged} damaged ones: {accepted} are another token in its own one spelling, the others refused",
    prints.len()
  );
  let key = |name, desc, kind| Key {
    path: vec![(name, None)],
    desc,
    kind,
    nulls: Nulls::Never,
  };
  let id = || key("id", false, Kind::Bytes { max: Some(16) });
  let name = |max| key("title", false, Kind::Text { max });
  assert_eq!(
    check(&[name(None), id()], 0, 1024),
    Err(Refused::NoLargest { key: 0 })
  );
  assert_eq!(
    check(&[name(Some(1100)), id()], 0, 1024),
    Err(Refused::TooLong {
      largest: 1507,
      limit: 1024
    })
  );
  println!(
    "under 1 KiB: a name of up to 255 bytes and a 16-byte key take {}, sealed with 28 bytes more {}; a u256 and that key {}; the longest name that still fits is {}",
    check(&[name(Some(255)), id()], 0, 1024).unwrap(),
    check(&[name(Some(255)), id()], 28, 1024).unwrap(),
    check(
      &[
        key(
          "amount",
          false,
          Kind::Int {
            signed: false,
            bits: 256
          }
        ),
        id()
      ],
      0,
      1024
    )
    .unwrap(),
    (0..2000)
      .rev()
      .find(|n| check(&[name(Some(*n)), id()], 0, 1024).is_ok())
      .unwrap()
  );
  // fixed values, byte by byte
  for (what, v, want) in [
    ("0", Value::Int(0, 0), "03 00 00"),
    ("0.00 at scale 2", Value::Int(0, 2), "03 00 00"),
    (
      "64250.5 at scale 8",
      Value::Int(6_425_050_000_000, 8),
      "03 01 03 09 CD C9",
    ),
    ("-1", Value::Int(-1, 0), "03 00 01 FF"),
    ("128", Value::Int(128, 0), "03 00 02 00 80"),
    ("1970-01-01", Value::Time(0), "04 00"),
    ("true", Value::Bool(true), "01 01"),
    (
      "1.5, a float",
      Value::Float(1.5),
      "02 3F F8 00 00 00 00 00 00",
    ),
    (
      "not a number",
      Value::Float(-f64::NAN),
      "02 7F F8 00 00 00 00 00 00",
    ),
    ("the empty text", Value::Text("".into()), "05 00"),
    ("null", Value::Null, "00"),
  ] {
    let mut b = vec![];
    write(&v, &mut b);
    if cfg!(not(fault_zero_byte)) {
      assert_eq!(hex(&b), want, "{what}")
    }
    print!("  {what}: {};", hex(&b))
  }
  println!();
  assert_eq!(text(&[0; 12]).len(), 16);
  let keys = [
    key("opened", true, Kind::Time),
    key("id", true, Kind::Bytes { max: Some(16) }),
  ];
  let u = under("Issue", 2, &keys);
  let vs = [
    Value::Time(1_766_448_000_000_000_000),
    Value::Bytes((0..16).collect()),
  ];
  let b = body("Issue", 2, &keys, &vs);
  println!(
    "  `Issue`, revision 2, by `opened` and `id`, both descending\n  under the fingerprint: {}\n  the fingerprint:       {:016X}\n  the body:              {}\n  the token:             {}",
    hex(&u),
    fnv(&u),
    hex(&b),
    text(&b)
  );
  // beyond a reference: the project's name, null where there is no visible project. Whoever raises the project's revision has changed what its name means
  let far = |revision| {
    [
      Key {
        path: vec![("project", Some(("Project", revision))), ("name", None)],
        desc: false,
        kind: Kind::Text { max: Some(80) },
        nulls: Nulls::First,
      },
      key("id", false, Kind::Bytes { max: Some(16) }),
    ]
  };
  let u = under("Issue", 2, &far(1));
  let vs = [Value::Text("web".into()), Value::Bytes((0..16).collect())];
  let b = body("Issue", 2, &far(1), &vs);
  println!(
    "  the same by `project.name` and `id`, ascending; `Project` has revision 1\n  under the fingerprint: {}\n  the fingerprint:       {:016X}\n  the body:              {}\n  the token:             {}",
    hex(&u),
    fnv(&u),
    hex(&b),
    text(&b)
  );
  assert_eq!(
    (
      read(&text(&b), "Issue", 2, &far(1)),
      read(&text(&b), "Issue", 2, &far(2)),
      read(
        &text(&body("Issue", 2, &far(1), &[Value::Null, vs[1].clone()])),
        "Issue",
        2,
        &far(1)
      )
      .unwrap()[0]
        .clone()
    ),
    (Ok(vs.to_vec()), Err(Refused::OtherOrder), Value::Null)
  );
  // each second spelling and each lie is refused, by name
  let one = [key(
    "n",
    false,
    Kind::Int {
      signed: true,
      bits: 64,
    },
  )];
  let ask = |v: &[u8]| {
    let mut b = body("Issue", 2, &one, &[]);
    b.extend(v);
    read(&text(&b), "Issue", 2, &one)
  };
  let odd = Err(Refused::Spelling { key: 0 });
  assert_eq!(
    [
      ask(&[3, 0, 0]),
      ask(&[3, 0, 1, 0]),
      ask(&[3, 0, 2, 0, 5]),
      ask(&[3, 1, 1, 10]),
      ask(&[3, 5, 0]),
      ask(&[3, 0, 0x81, 0, 5]),
      ask(&[0]),
      ask(&[5, 1, 65]),
      ask(&[3, 0, 9, 1]),
      ask(&[3, 0, 1, 5, 0]),
      ask(&[])
    ],
    [
      Ok(vec![Value::Int(0, 0)]),
      odd.clone(),
      odd.clone(),
      odd.clone(),
      odd.clone(),
      odd,
      Err(Refused::Null { key: 0 }),
      Err(Refused::Kind { key: 0 }),
      Err(Refused::Cut),
      Err(Refused::Trailing),
      Err(Refused::Cut)
    ]
  );
  assert_eq!(
    (
      read(&text(&b), "Issue", 3, &keys),
      read("AQ==", "Issue", 2, &keys),
      read("AR", "Issue", 2, &keys),
      read("Ag", "Issue", 2, &keys)
    ),
    (
      Err(Refused::OtherOrder),
      Err(Refused::Text),
      Err(Refused::Text),
      Err(Refused::Version)
    )
  );
  println!(
    "a zero with a byte, a needless byte, a trailing zero digit, a long length, set bits at the end of the text: each refused"
  );
}
