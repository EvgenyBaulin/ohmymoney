//! A figure of a formula kept as an exact fraction for as long as its terms fit 128 bits. A
//! decimal cuts a quotient that never ends, and a result exactly half way between two units —
//! «1/3×0.00015» is 0.00005 — then fell on the wrong side of the tie; a divisor worked out to
//! exactly zero — «1/(1/3×3−1)» — came out a hair above it. Carried as a fraction, such a figure
//! stays exact, and the one rounding of the result is made on the exact value.
//!
//! Every step gives `None` when its terms would not fit; the formula is then worked out in
//! decimals alone. No formula a person types comes near that.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactFraction {
    /// In lowest terms, neither of them `i128::MIN`, the denominator above zero.
    pub numerator: i128,
    pub denominator: i128,
}

impl ExactFraction {
    /// The fraction in lowest terms, or `None` for a zero denominator or terms at the very edge.
    pub fn new(numerator: i128, denominator: i128) -> Option<Self> {
        if denominator == 0 || numerator == i128::MIN || denominator == i128::MIN {
            return None;
        }
        let divisor = i128::try_from(gcd(numerator.unsigned_abs(), denominator.unsigned_abs())).ok()?;
        let sign: i128 = if denominator < 0 { -1 } else { 1 };
        Some(ExactFraction { numerator: numerator / divisor * sign, denominator: denominator / divisor * sign })
    }

    /// A number as typed: its digits before and after the point, both without a sign, times
    /// `multiplier` — a thousand for the `k` of thousands.
    pub fn from_digits(integer_digits: &str, fraction_digits: &str, multiplier: i128) -> Option<Self> {
        let digits: i128 = swift_int128(&format!("{integer_digits}{fraction_digits}"))?;
        let scale = power(10, fraction_digits.chars().count())?;
        let scaled = digits.checked_mul(multiplier)?;
        Self::new(scaled, scale)
    }

    pub fn is_zero(&self) -> bool {
        self.numerator == 0
    }

    pub fn negated(&self) -> Option<Self> {
        Self::new(-self.numerator, self.denominator)
    }

    pub fn adding(&self, other: &Self) -> Option<Self> {
        // Over the least common denominator, so the terms grow no more than they must.
        let common = i128::try_from(gcd(self.denominator.unsigned_abs(), other.denominator.unsigned_abs())).ok()?;
        let left = product(self.numerator, other.denominator / common)?;
        let right = product(other.numerator, self.denominator / common)?;
        let bottom = product(self.denominator, other.denominator / common)?;
        Self::new(left.checked_add(right)?, bottom)
    }

    pub fn subtracting(&self, other: &Self) -> Option<Self> {
        self.adding(&other.negated()?)
    }

    pub fn multiplied(&self, other: &Self) -> Option<Self> {
        // Crosswise first, so a product that cancels never passes through its larger terms.
        let first = i128::try_from(gcd(self.numerator.unsigned_abs(), other.denominator.unsigned_abs())).ok()?;
        let second = i128::try_from(gcd(other.numerator.unsigned_abs(), self.denominator.unsigned_abs())).ok()?;
        let top = product(self.numerator / first, other.numerator / second)?;
        let bottom = product(self.denominator / second, other.denominator / first)?;
        Self::new(top, bottom)
    }

    /// `None` for a zero divisor as for a quotient whose terms do not fit: a formula tells the
    /// two apart before it divides.
    pub fn divided(&self, other: &Self) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        self.multiplied(&Self::new(other.denominator, other.numerator)?)
    }

    /// Whether the magnitude is below `limit`, a whole number above zero.
    pub fn is_below(&self, limit: i128) -> bool {
        match limit.checked_mul(self.denominator) {
            // A bound past what 128 bits hold is above every numerator.
            None => true,
            Some(bound) => self.numerator.unsigned_abs() < bound.unsigned_abs(),
        }
    }

    /// The fraction in units of 10^−`scale`, rounded half away from zero: 0.00005 at a scale of
    /// four is one unit, −0.00005 is minus one. `None` when that many units do not fit `i64`.
    pub fn units(&self, scale: usize) -> Option<i64> {
        let power = power(10, scale)?;
        let whole = self.numerator / self.denominator;
        let rest = (self.numerator % self.denominator).unsigned_abs();
        let denominator = self.denominator.unsigned_abs();
        // What is left over, in units, is below `power`: its product with the rest is less than
        // the denominator times `power`, so the high half of it is below the denominator.
        let (high, low) = wide_product(rest, power.unsigned_abs());
        let (partial, remainder) = wide_divide(high, low, denominator);
        let tie = remainder.checked_mul(2).is_none_or(|twice| twice >= denominator);
        let fraction = i128::try_from(partial).ok()? + i128::from(tie);
        let scaled = product(whole, power)?;
        let total = scaled.checked_add(if self.numerator < 0 { -fraction } else { fraction })?;
        i64::try_from(total).ok()
    }
}

/// `Int128(text)`: an optional sign, then decimal digits, nothing else.
fn swift_int128(text: &str) -> Option<i128> {
    let body = text.strip_prefix(['+', '-']).unwrap_or(text);
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right).filter(|v| *v != i128::MIN)
}

fn power(base: i128, exponent: usize) -> Option<i128> {
    let mut result: i128 = 1;
    for _ in 0..exponent {
        result = product(result, base)?;
    }
    Some(result)
}

/// Binary GCD; the answer for two zeros is one, so a division by it is always safe.
fn gcd(first: u128, second: u128) -> u128 {
    let (mut a, mut b) = (first, second);
    if a == 0 {
        return if b == 0 { 1 } else { b };
    }
    if b == 0 {
        return a;
    }
    let shift = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    loop {
        b >>= b.trailing_zeros();
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        b -= a;
        if b == 0 {
            break;
        }
    }
    a << shift
}

/// The full 256-bit product of two 128-bit numbers, as (high, low).
pub(crate) fn wide_product(a: u128, b: u128) -> (u128, u128) {
    let mask = u128::from(u64::MAX);
    let (a_high, a_low) = (a >> 64, a & mask);
    let (b_high, b_low) = (b >> 64, b & mask);
    let low_low = a_low * b_low;
    let low_high = a_low * b_high;
    let high_low = a_high * b_low;
    let high_high = a_high * b_high;
    let middle = (low_low >> 64) + (low_high & mask) + (high_low & mask);
    let low = (low_low & mask) | (middle << 64);
    let high = high_high + (low_high >> 64) + (high_low >> 64) + (middle >> 64);
    (high, low)
}

/// (high, low) ÷ `divisor` for `high < divisor`: the quotient fits 128 bits.
pub(crate) fn wide_divide(high: u128, low: u128, divisor: u128) -> (u128, u128) {
    let mut remainder = high;
    let mut quotient: u128 = 0;
    for bit in (0..128).rev() {
        let carry = remainder >> 127;
        remainder = (remainder << 1) | ((low >> bit) & 1);
        quotient <<= 1;
        if carry == 1 || remainder >= divisor {
            remainder = remainder.wrapping_sub(divisor);
            quotient |= 1;
        }
    }
    (quotient, remainder)
}
