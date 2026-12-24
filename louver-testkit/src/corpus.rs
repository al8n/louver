//! The values that every law is tried on.
//!
//! Plain data, so that no test depends on the types it checks: a number is a text, an instant is
//! its nanoseconds since 1970. A test turns them into its own, and leaves out what its type cannot
//! hold.

#[cfg(test)]
mod tests;

/// The widths whose ends stand in [`NUMBERS`], in bits.
pub const WIDTHS: [u32; 7] = [8, 16, 32, 64, 65, 128, 256];

/// Numbers, as plain decimal text. The same value may stand there in two spellings.
pub const NUMBERS: &[&str] = &[
  "0",
  "1",
  "-1",
  // For each width: the largest without a sign, one more; the smallest with one, one less; the
  // largest with one, one more.
  "255",
  "256",
  "-128",
  "-129",
  "127",
  "128",
  "65535",
  "65536",
  "-32768",
  "-32769",
  "32767",
  "32768",
  "4294967295",
  "4294967296",
  "-2147483648",
  "-2147483649",
  "2147483647",
  "2147483648",
  "18446744073709551615",
  "18446744073709551616",
  "-9223372036854775808",
  "-9223372036854775809",
  "9223372036854775807",
  "9223372036854775808",
  "36893488147419103231",
  "36893488147419103232",
  "-18446744073709551616",
  "-18446744073709551617",
  "18446744073709551615",
  "18446744073709551616",
  "340282366920938463463374607431768211455",
  "340282366920938463463374607431768211456",
  "-170141183460469231731687303715884105728",
  "-170141183460469231731687303715884105729",
  "170141183460469231731687303715884105727",
  "170141183460469231731687303715884105728",
  "115792089237316195423570985008687907853269984665640564039457584007913129639935",
  "115792089237316195423570985008687907853269984665640564039457584007913129639936",
  "-57896044618658097711785492504343953926634992332820282019728792003956564819968",
  "-57896044618658097711785492504343953926634992332820282019728792003956564819969",
  "57896044618658097711785492504343953926634992332820282019728792003956564819967",
  "57896044618658097711785492504343953926634992332820282019728792003956564819968",
  // Decimals: one value in two spellings, one that no binary fraction holds, both ends of 18
  // digits at scale 8 and one step beyond them, and two that are finer than that scale.
  "1.0",
  "1.00",
  "0.33",
  "64250.5",
  "9999999999.99999999",
  "-9999999999.99999999",
  "10000000000.00000000",
  "-10000000000.00000000",
  "0.000000005",
  "-0.000000005",
];

/// Floats: both zeros, both infinities, two NaNs of other bits, the smallest above 0, and one.
pub const FLOATS: [f64; 8] = [
  0.0,
  -0.0,
  f64::INFINITY,
  f64::NEG_INFINITY,
  f64::from_bits(0x7FF8_0000_0000_0000),
  f64::from_bits(0xFFF0_0000_0000_0001),
  5e-324,
  1.0,
];

/// Texts: case with and without an accent, NUL, what a pattern or a quote would trip over, a
/// suffix, a repeat, and the last code point.
pub const TEXTS: &[&str] = &[
  "",
  "a",
  "A",
  "é",
  "É",
  "\0",
  "a\0b",
  "%",
  "_",
  "'",
  "\"",
  "\\",
  ".txt",
  "a.txt",
  "x.TXT",
  "abab",
  "\u{10FFFF}",
  "a\u{10FFFF}",
];

/// Bytes.
pub const BYTES: &[&[u8]] = &[b"", b"\x00", b"\xFF", b"\xFF\xFF"];

/// The units in which a column of 64 bits may count an instant, in nanoseconds.
pub const UNITS: [i128; 4] = [1_000_000_000, 1_000_000, 1_000, 1];

/// Instants: 1970, a nanosecond before it, one between two microseconds, both ends of each unit,
/// and both ends of the years 0000 to 9999.
pub const INSTANTS: &[i128] = &[
  0,
  -1,
  1_500,
  i64::MIN as i128 * UNITS[0],
  i64::MAX as i128 * UNITS[0],
  i64::MIN as i128 * UNITS[1],
  i64::MAX as i128 * UNITS[1],
  i64::MIN as i128 * UNITS[2],
  i64::MAX as i128 * UNITS[2],
  i64::MIN as i128 * UNITS[3],
  i64::MAX as i128 * UNITS[3],
  -62_167_219_200_000_000_000,
  253_402_300_799_999_999_999,
];

/// Lists: none, one item, a repeat, a null among the items, and one item more than SQL gets as
/// parameters of their own.
pub fn lists() -> Vec<Vec<Option<i64>>> {
  vec![
    vec![],
    vec![Some(1)],
    vec![Some(1), Some(1)],
    vec![Some(1), None],
    (0..129).map(Some).collect(),
  ]
}

/// A name that no enum has.
pub const UNKNOWN_NAME: &str = "no_such_value";

/// A number that no enum has.
pub const UNKNOWN_NUMBER: u32 = 4_000_000_000;

/// The values with a null in front.
pub fn or_null<T: Clone>(values: &[T]) -> Vec<Option<T>> {
  std::iter::once(None)
    .chain(values.iter().cloned().map(Some))
    .collect()
}

/// Rows of an id and a member that is `unique` and may be null: three nulls stand under it.
pub const UNIQUE_WITH_NULLS: [(i64, Option<&str>); 5] = [
  (1, None),
  (2, Some("a")),
  (3, None),
  (4, Some("b")),
  (5, None),
];
