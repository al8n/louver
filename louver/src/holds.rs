use vitrina::View;

#[cfg(test)]
mod tests;

/// What the numbers of a type can be, apart from how they are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
pub struct Holds(
  /// What it says.
  #[view(rename = form, get(by = copy, const))]
  HoldsForm,
);

/// The inside of a [`Holds`], for whoever chooses a column.
#[vitrina::variants(suffix = Form, view(view = copy, new(const, vis = pub(crate)), get(const, attrs(inline))))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum HoldsForm {
  /// The type does not say.
  Unstated,
  /// An integer.
  Integer {
    /// Whether it can be below zero.
    signed: bool,
    /// Its bits, the sign's counted.
    bits: u32,
  },
  /// A decimal, always signed.
  Decimal {
    /// Its digits in all. `None`: a coefficient of 128 bits.
    digits: Option<u32>,
    /// The digits after the point.
    scale: u16,
  },
  /// A set of flags.
  Flags {
    /// The declared bits.
    mask: u64,
  },
}

/// log2 10 * 2^64, rounded down.
const LOG2_10: u128 = 61_278_757_397_652_712_441;

/// The largest n with 2^n <= 10^k: exact as far as a coefficient goes, 1,292,913,983 digits, and
/// never too large above that.
pub(crate) const fn log2_of_power(k: u32) -> u64 {
  ((k as u128 * LOG2_10) >> 64) as u64
}

impl Holds {
  /// The type does not say: a mapping names the storage, or refuses the member.
  pub const UNSTATED: Self = Self(HoldsForm::Unstated);

  /// An integer of that many bits, zero or above.
  pub const fn unsigned(bits: u32) -> Self {
    Self(HoldsForm::Integer(IntegerForm::new(false, bits)))
  }

  /// An integer of that many bits, the sign's counted.
  pub const fn signed(bits: u32) -> Self {
    Self(HoldsForm::Integer(IntegerForm::new(true, bits)))
  }

  /// A decimal of `digits` in all, `scale` of them after the point. It never equals an integer's,
  /// at scale 0 neither.
  pub const fn decimal(digits: u32, scale: u32) -> Self {
    assert!(
      log2_of_power(digits) + 2 <= u32::MAX as u64 - 7,
      "a decimal's coefficient has at most 2^32 - 8 bits"
    );
    Self::of_scale(Some(digits), scale)
  }

  /// A decimal that states no digits: its coefficient has 128 bits.
  pub const fn decimal_i128(scale: u32) -> Self {
    Self::of_scale(None, scale)
  }

  const fn of_scale(digits: Option<u32>, scale: u32) -> Self {
    assert!(scale <= 65_535, "a decimal's scale has at most 16 bits");
    Self(HoldsForm::Decimal(DecimalForm::new(digits, scale as u16)))
  }

  /// A set of flags, by its declared bits.
  pub const fn flags(mask: u64) -> Self {
    assert!(
      mask >> 63 == 0,
      "a set of flags has at most 63 bits: SQLite keeps a sign in the 64th"
    );
    Self(HoldsForm::Flags(FlagsForm::new(mask)))
  }

  /// Whether two say the same, for a constant.
  pub const fn same(self, other: Self) -> bool {
    match (self.0, other.0) {
      (HoldsForm::Unstated, HoldsForm::Unstated) => true,
      (
        HoldsForm::Integer(IntegerForm { signed: a, bits: b }),
        HoldsForm::Integer(IntegerForm { signed: c, bits: d }),
      ) => a == c && b == d,
      (
        HoldsForm::Decimal(DecimalForm {
          digits: a,
          scale: b,
        }),
        HoldsForm::Decimal(DecimalForm {
          digits: c,
          scale: d,
        }),
      ) => {
        b == d
          && match (a, c) {
            (Some(a), Some(c)) => a == c,
            (None, None) => true,
            _ => false,
          }
      }
      (HoldsForm::Flags(FlagsForm { mask: a }), HoldsForm::Flags(FlagsForm { mask: b })) => a == b,
      _ => false,
    }
  }

  /// The digits after the point.
  pub const fn scale(self) -> u32 {
    match self.0 {
      HoldsForm::Decimal(DecimalForm { scale, .. }) => scale as u32,
      _ => 0,
    }
  }

  /// Whether it can be below zero.
  pub const fn is_signed(self) -> bool {
    matches!(
      self.0,
      HoldsForm::Integer(IntegerForm { signed: true, .. }) | HoldsForm::Decimal(_)
    )
  }

  /// The bits of the integer, or of a decimal's coefficient in whole bytes; the sign's is counted.
  pub const fn bits(self) -> Option<u32> {
    match self.0 {
      HoldsForm::Unstated => None,
      HoldsForm::Integer(IntegerForm { bits, .. }) => Some(bits),
      HoldsForm::Decimal(DecimalForm { digits: None, .. }) => Some(128),
      // floor(p * log2 10) + 1 bits hold 10^p - 1, and one more its sign
      HoldsForm::Decimal(DecimalForm {
        digits: Some(p), ..
      }) => Some((log2_of_power(p) as u32 + 2).div_ceil(8) * 8),
      HoldsForm::Flags(_) => Some(63),
    }
  }
}

/// How long a type's text or bytes can be, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const))]
pub struct Length {
  /// The longest one.
  most: Option<u32>,
  /// Whether every value is as long as the longest.
  #[view(get(rename = is_exact))]
  exact: bool,
}

impl Length {
  /// The type does not say.
  pub const UNSTATED: Self = Self {
    most: None,
    exact: false,
  };

  /// Always `n`.
  pub const fn exactly(n: u32) -> Self {
    Self {
      most: Some(n),
      exact: true,
    }
  }

  /// `n` or less.
  pub const fn at_most(n: u32) -> Self {
    Self {
      most: Some(n),
      exact: false,
    }
  }

  /// What a member says beside its type, `max = n`. It may say less than the type, and never more.
  pub const fn with_max(self, max: u32) -> Self {
    match self.most {
      Some(most) if self.exact => {
        assert!(
          max >= most,
          "`max` is under the one length that the member's type has"
        );
        assert!(max == most, "`max` is above what the member's type allows");
        self
      }
      Some(most) => {
        assert!(max <= most, "`max` is above what the member's type allows");
        Self::at_most(max)
      }
      None => Self::at_most(max),
    }
  }
}
