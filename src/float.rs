#[cfg(feature = "typed-floats")]
use typed_floats::StrictlyPositiveFinite;

use crate::num_traits::{float::FloatCore, NumCast};
use crate::typenum::{Integer, U10};
use crate::Fix;

/// `f64` represents every integer up to 2^53 exactly.
const F64_INTEGER_LIMIT: f64 = 9_007_199_254_740_992.0;

macro_rules! impl_to_f64 {
    ($bits:ident) => {
        impl<Exp: Integer> Fix<$bits, U10, Exp> {
            /// Approximate `f64` value of this fixed-point number.
            ///
            /// Precision loss above 2^53 bits; intended for offchain
            /// analytics, never for onchain math.
            ///
            /// ```
            /// use fix::prelude::*;
            /// let x = UFix64::<N6>::new(1_500_000u64);
            /// assert!((x.to_f64() - 1.5).abs() < f64::EPSILON);
            /// ```
            #[must_use]
            #[allow(clippy::cast_precision_loss)]
            pub fn to_f64(self) -> f64 {
                let exp = Exp::to_i32();
                let scale = FloatCore::powi(10f64, exp.saturating_abs());
                if exp.is_negative() {
                    self.bits as f64 / scale
                } else {
                    self.bits as f64 * scale
                }
            }
        }
    };
}

impl_to_f64!(u64);
impl_to_f64!(i64);

impl<Bits: NumCast, Exp: Integer> Fix<Bits, U10, Exp> {
    /// Rounds an `f64` to the nearest fixed point with ties away from zero.
    ///
    /// Returns `None` when `value` is NaN or infinite, when the scaled
    /// value reaches 2^53, or when it exceeds the range of _Bits_. A
    /// negative `value` that rounds to zero bits converts to zero.
    ///
    /// ```
    /// use fix::prelude::*;
    /// let x = UFix64::<N6>::from_f64(1.5);
    /// assert_eq!(x, Some(UFix64::<N6>::new(1_500_000u64)));
    /// ```
    #[must_use]
    pub fn from_f64(value: f64) -> Option<Self> {
        let exp = Exp::to_i32();
        let scale = FloatCore::powi(10f64, exp.saturating_abs());
        let scaled = if exp.is_negative() {
            value * scale
        } else {
            value / scale
        };
        let rounded = (FloatCore::abs(scaled) < F64_INTEGER_LIMIT)
            .then(|| FloatCore::round(scaled))?;
        let bits = Bits::from(rounded)?;
        Some(Fix::new(bits))
    }
}

#[cfg(feature = "typed-floats")]
impl<Exp: Integer> Fix<u64, U10, Exp> {
    /// Strictly positive finite `f64` view; `None` when zero.
    #[must_use]
    pub fn to_positive_f64(self) -> Option<StrictlyPositiveFinite> {
        StrictlyPositiveFinite::try_from(self.to_f64()).ok()
    }
}

#[cfg(test)]
mod tests {
    use proptest::num::f64;
    use proptest::prelude::*;

    use crate::aliases::decimal::{IFix64, UFix64};
    #[cfg(feature = "typed-floats")]
    use crate::typenum::N6;
    use crate::typenum::{N3, N9};

    #[test]
    fn to_f64_small_bits_exact() {
        let x = UFix64::<N3>::new(1_500u64);
        assert!((x.to_f64() - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn to_f64_negative_bits_and_exp() {
        let x = IFix64::<N9>::new(-975i64);
        assert!((x.to_f64() - -9.75e-7).abs() < 1e-21);
    }

    #[test]
    #[allow(clippy::excessive_precision)]
    fn to_f64_max_bits_relative_error() {
        let got = UFix64::<N9>::new(u64::MAX).to_f64();
        let expected = 18_446_744_073.709_551_615_f64;
        assert!(((got - expected) / expected).abs() < 1e-15);
    }

    #[cfg(feature = "typed-floats")]
    #[test]
    fn to_positive_f64_zero_is_none() {
        assert!(UFix64::<N6>::zero().to_positive_f64().is_none());
    }

    #[cfg(feature = "typed-floats")]
    #[test]
    fn to_positive_f64_nonzero_is_some() {
        let x = UFix64::<N6>::new(2_500_000u64);
        let positive = x.to_positive_f64().map(f64::from);
        assert_eq!(positive, Some(x.to_f64()));
    }

    proptest! {
        #[test]
        fn round_trip_bits_exact(bits in 0..(1u64 << 51)) {
            let x = UFix64::<N9>::new(bits);
            prop_assert_eq!(UFix64::from_f64(x.to_f64()), Some(x));
        }

        #[test]
        fn round_trip_f64_within_one_bit(value in 0.0..9_007_199.0f64) {
            let back = UFix64::<N9>::from_f64(value).map(UFix64::to_f64);
            let tolerance = 1e-9 + value * f64::EPSILON;
            prop_assert!(
                back.is_some_and(|back| (back - value).abs() <= tolerance)
            );
        }

        #[test]
        fn from_f64_never_reaches_limit(value in f64::ANY) {
            let x = UFix64::<N9>::from_f64(value);
            let limit = UFix64::<N9>::new(1 << 53);
            prop_assert!(x.is_none_or(|x| x < limit));
            prop_assert!(value.is_finite() || x.is_none());
        }
    }
}
