use crate::*;

#[test]
fn an_operator_exists_or_not_for_the_program_as_for_the_compiler() {
  fn set<K: Kind, O: ops::OpsOn<K>>() -> [bool; 5] {
    let s = O::SET;
    [s.eq(), s.ord(), s.text(), s.bits(), s.regex()]
  }

  type Pattern = ops::Ops<true, true, true, false, true>;
  assert_eq!(
    [
      set::<kind::Text, ops::Opaque>(),
      set::<kind::Text, ops::Equal>(),
      set::<kind::Text, ops::Ordered>(),
      set::<kind::Text, ops::Textual>(),
      set::<kind::Text, Pattern>(),
      set::<kind::Number, ops::Flags>()
    ],
    [
      [false; 5],
      [true, false, false, false, false],
      [true, true, false, false, false],
      [true, true, true, false, false],
      [true, true, true, false, true],
      [true, false, false, true, false]
    ]
  );
  macro_rules! every {
    ($($k:ident)*) => { $(
      let sets = [
        set::<kind::$k, ops::Opaque>(),
        set::<kind::$k, ops::Equal>(),
        set::<kind::$k, ops::Ordered>(),
      ];
      assert_eq!(sets.map(|s| (s[0], s[1])), [(false, false), (true, false), (true, true)]);
    )* };
  }
  every!(Bool Number Octet Float Text Bytes Time);
  fn has<O: ops::HasEq + ops::HasOrd + ops::HasText + ops::HasRegex>() {}
  has::<Pattern>();
  fn bits<O: ops::HasEq + ops::HasBits>() {}
  bits::<ops::Flags>();
  assert_eq!(
    [
      <kind::Octet as Kind>::NAME,
      <kind::Number as Kind>::NAME,
      <u8 as Scalar>::Kind::NAME
    ],
    [KindName::Number; 3]
  );
}
