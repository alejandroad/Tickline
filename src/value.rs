//! The data marks accept.

use crate::Time;

/// A value Tickline can place on a scale: any primitive number, or a [`Time`].
///
/// Implement it for your own types, such as a unit newtype, to pass them to
/// marks as they are.
pub trait Value: Copy {
    /// Whether these values are times. An x scale you leave unset becomes a
    /// [time scale](crate::Scale::time) when a mark's x values are times.
    const TIME: bool = false;

    /// The value as an `f64`.
    fn to_f64(self) -> f64;
}

macro_rules! numbers {
    ($($t:ty)*) => {$(
        impl Value for $t {
            #[allow(clippy::cast_precision_loss, clippy::cast_lossless, clippy::unnecessary_cast)]
            fn to_f64(self) -> f64 {
                self as f64
            }
        }
    )*};
}

numbers!(f64 f32 i8 i16 i32 i64 isize u8 u16 u32 u64 usize);

impl Value for Time {
    const TIME: bool = true;

    fn to_f64(self) -> f64 {
        self.as_f64()
    }
}

/// One `(x, y)` data point.
///
/// Implemented for `(x, y)` tuples and `[x, y]` arrays of any [`Value`], and
/// for references to both, so `&[(f64, f64)]`, `&Vec<[u32; 2]>` and
/// `Vec<(Time, f32)>` all work as data. Two columns zip into points:
/// `xs.iter().copied().zip(ys.iter().copied())`.
pub trait IntoPoint {
    /// Whether x is a time. See [`Value::TIME`].
    const TIME: bool = false;

    /// The point as `[x, y]`.
    fn into_point(self) -> [f64; 2];
}

impl<X: Value, Y: Value> IntoPoint for (X, Y) {
    const TIME: bool = X::TIME;

    fn into_point(self) -> [f64; 2] {
        [self.0.to_f64(), self.1.to_f64()]
    }
}

impl<X: Value, Y: Value> IntoPoint for &(X, Y) {
    const TIME: bool = X::TIME;

    fn into_point(self) -> [f64; 2] {
        (*self).into_point()
    }
}

impl<T: Value> IntoPoint for [T; 2] {
    const TIME: bool = T::TIME;

    fn into_point(self) -> [f64; 2] {
        [self[0].to_f64(), self[1].to_f64()]
    }
}

impl<T: Value> IntoPoint for &[T; 2] {
    const TIME: bool = T::TIME;

    fn into_point(self) -> [f64; 2] {
        (*self).into_point()
    }
}

/// Collects data into points, and says whether x holds times.
pub(crate) fn points<I>(data: I) -> (Vec<[f64; 2]>, bool)
where
    I: IntoIterator,
    I::Item: IntoPoint,
{
    let points = data.into_iter().map(IntoPoint::into_point).collect();
    (points, <I::Item as IntoPoint>::TIME)
}
