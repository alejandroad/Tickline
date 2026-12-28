//! The data marks accept.

use std::collections::BTreeMap;

use crate::Time;

/// One coordinate of a data point: a number, a [`Time`], a category's name, or
/// nothing.
///
/// You rarely write one. Every primitive number, `Time`, `&str`, `String` and
/// an `Option` of any of them converts into a `Value`, and so does a reference
/// to one. What your data holds decides the axis: numbers get a number line,
/// times a calendar, and names a slot each.
///
/// Implement `From<YourType> for Value` to pass your own types to marks:
///
/// ```
/// use tickline::{Bar, Chart, Value};
///
/// struct Kg(f64);
///
/// impl From<Kg> for Value {
///     fn from(kg: Kg) -> Value {
///         Value::Number(kg.0)
///     }
/// }
///
/// let chart = Chart::new().mark(Bar::new([("Squat", Kg(140.0)), ("Bench", Kg(95.0))]));
/// # let _ = chart.scene();
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// A number.
    Number(f64),
    /// A local date and time.
    Time(Time),
    /// A category's name, such as an exercise or a weekday.
    Category(String),
    /// No value here. A line breaks at it, rather than joining its
    /// neighbours. `None` converts to this.
    Missing,
}

macro_rules! numbers {
    ($($t:ty)*) => {$(
        impl From<$t> for Value {
            #[allow(clippy::cast_precision_loss, clippy::cast_lossless, clippy::unnecessary_cast)]
            fn from(v: $t) -> Self {
                Value::Number(v as f64)
            }
        }
    )*};
}

numbers!(f64 f32 i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

impl From<Time> for Value {
    fn from(v: Time) -> Self {
        Value::Time(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::Category(v.into())
    }
}

impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::Category(v)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(v: Option<T>) -> Self {
        v.map_or(Value::Missing, Into::into)
    }
}

impl<T: Clone + Into<Value>> From<&T> for Value {
    fn from(v: &T) -> Self {
        v.clone().into()
    }
}

/// One `(x, y)` data point.
///
/// Implemented for `(x, y)` tuples and `[x, y]` arrays of anything that
/// converts into a [`Value`], and for references to both. So
/// `[("Squat", 140)]`, `&[(f64, f64)]`, `Vec<(Time, Option<f32>)>`,
/// `values.iter().enumerate()` and `xs.iter().zip(&ys)` all work as data.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not an `(x, y)` point",
    note = "marks take `(x, y)` tuples or `[x, y]` arrays of numbers, `Time`s, names or `Option`s",
    note = "for plain values, number them with `.into_iter().enumerate()`"
)]
pub trait IntoPoint: sealed::Sealed {
    /// The point as `[x, y]`.
    #[doc(hidden)]
    fn into_point(self) -> [Value; 2];
}

mod sealed {
    pub trait Sealed {}
    impl<X, Y> Sealed for (X, Y) {}
    impl<X, Y> Sealed for &(X, Y) {}
    impl<T> Sealed for [T; 2] {}
    impl<T> Sealed for &[T; 2] {}
}

impl<X: Into<Value>, Y: Into<Value>> IntoPoint for (X, Y) {
    fn into_point(self) -> [Value; 2] {
        [self.0.into(), self.1.into()]
    }
}

impl<X: Into<Value> + Clone, Y: Into<Value> + Clone> IntoPoint for &(X, Y) {
    fn into_point(self) -> [Value; 2] {
        self.clone().into_point()
    }
}

impl<T: Into<Value>> IntoPoint for [T; 2] {
    fn into_point(self) -> [Value; 2] {
        self.map(Into::into)
    }
}

impl<T: Into<Value> + Clone> IntoPoint for &[T; 2] {
    fn into_point(self) -> [Value; 2] {
        self.clone().map(Into::into)
    }
}

/// A mark's data as numbers: times in local milliseconds, and categories as
/// places in the mark's own list of names. A missing or unusable coordinate
/// is NaN.
#[derive(Clone, Debug, Default)]
pub(crate) struct Data {
    pub(crate) points: Vec<[f64; 2]>,
    pub(crate) columns: [Column; 2],
    /// How many points hold a [`Value::Missing`], and so are not errors.
    pub(crate) missing: usize,
}

/// What one coordinate of a mark's data holds: numbers, times or names,
/// whichever comes first. The others have no place among them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Column {
    pub(crate) number: bool,
    pub(crate) time: bool,
    /// The categories, in the order the data first names them.
    pub(crate) names: Vec<String>,
    index: BTreeMap<String, usize>,
}

impl Column {
    #[allow(clippy::cast_precision_loss)]
    fn place(&mut self, value: Value) -> f64 {
        let named = !self.names.is_empty();
        match value {
            Value::Number(v) if !self.time && !named => {
                self.number = true;
                v
            }
            Value::Time(t) if !self.number && !named => {
                self.time = true;
                t.as_f64()
            }
            Value::Category(name) if !self.number && !self.time => {
                let i = self.index.get(&name).copied().unwrap_or_else(|| {
                    self.names.push(name.clone());
                    self.index.insert(name, self.names.len() - 1);
                    self.names.len() - 1
                });
                i as f64
            }
            _ => f64::NAN,
        }
    }
}

impl Data {
    pub(crate) fn new<I>(data: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoPoint,
    {
        let mut out = Self::default();
        let data = data.into_iter();
        out.points.reserve(data.size_hint().0);
        for point in data {
            let [x, y] = point.into_point();
            out.missing += usize::from(x == Value::Missing || y == Value::Missing);
            let [xs, ys] = &mut out.columns;
            out.points.push([xs.place(x), ys.place(y)]);
        }
        out
    }
}

/// A value as a number: a time as local milliseconds. `None` for a category or
/// a gap.
pub(crate) fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(v) => Some(*v).filter(|v| v.is_finite()),
        Value::Time(t) => Some(t.as_f64()),
        Value::Category(_) | Value::Missing => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::needless_borrows_for_generic_args)]
    fn every_shape_of_data_converts() {
        let numbers = [[1.0, 2.0], [2.0, 3.0]];
        assert_eq!(Data::new([(1, 2), (2, 3)]).points, numbers);
        assert_eq!(Data::new(&[(1u8, 2f32), (2, 3.0)]).points, numbers);
        assert_eq!(Data::new(vec![[1i64, 2], [2, 3]]).points, numbers);
        assert_eq!(
            Data::new([2, 3].iter().enumerate()).points,
            [[0.0, 2.0], [1.0, 3.0]]
        );
        let (xs, ys) = (vec![1, 2], vec![Some(2.0), Some(3.0)]);
        assert_eq!(Data::new(xs.iter().zip(&ys)).points, numbers);
        let owned = [(String::from("a"), Time::ymd(2026, 1, 5))];
        let data = Data::new(owned.iter().map(|(name, time)| (name, time)));
        assert_eq!(data.columns[0].names, ["a"]);
        assert!(data.columns[1].time && !data.columns[0].time);
    }

    #[test]
    fn names_are_numbered_as_they_first_appear() {
        let data = Data::new([("b", 1), ("a", 2), ("b", 3)]);
        assert_eq!(data.columns[0].names, ["b", "a"]);
        assert_eq!(data.points, [[0.0, 1.0], [1.0, 2.0], [0.0, 3.0]]);
    }

    #[test]
    fn a_missing_value_is_counted_apart() {
        let data = Data::new([(1, Some(2.0)), (2, None), (3, Some(f64::NAN))]);
        assert_eq!(data.missing, 1);
        assert!(data.points[1][1].is_nan() && data.points[2][1].is_nan());
    }

    #[test]
    fn a_coordinate_is_of_one_kind() {
        let mixed: [(Value, i32); 3] = [("a".into(), 1), (1.into(), 2), ("b".into(), 3)];
        let data = Data::new(mixed);
        assert_eq!(data.columns[0].names, ["a", "b"]);
        assert!(
            data.points[1][0].is_nan(),
            "a number among names has no place"
        );
        assert_eq!(data.missing, 0, "and is an error, not a gap");
    }
}
