//! Two-dimensional coordinate operations ported from the upstream `eCoord`.
//!
//! Source: Armagetron Advanced 0.2.9.3, `src/engine/eCoord.h` and helper functions
//! in `src/engine/eGrid.cpp`. Copyright (C) 2000 Manuel Moos and the
//! Armagetron Advanced contributors. Distributed under GPL-2.0-or-later.

use std::fmt;
use std::num::ParseFloatError;
use std::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};
use std::str::FromStr;

/// Equality and geometry tolerance used by the original engine.
pub const EPS: f32 = 1.0e-7;

/// A two-dimensional position or direction, matching upstream `eCoord`'s `f32` fields.
#[derive(Clone, Copy, Debug, Default)]
pub struct Coord {
    pub x: f32,
    pub y: f32,
}

impl Coord {
    pub const ZERO: Self = Self::new(0.0, 0.0);

    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn norm_squared(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    #[inline]
    pub fn norm(self) -> f32 {
        self.norm_squared().sqrt()
    }

    /// Matches upstream behavior, including the undefined direction of a zero vector.
    #[inline]
    pub fn normalize(&mut self) {
        *self *= 1.0 / self.norm();
    }

    #[inline]
    pub const fn dot(a: Self, b: Self) -> f32 {
        a.x * b.x + a.y * b.y
    }

    /// X-coordinate of `b` in the axis with origin `a` and unit point `c`.
    #[inline]
    pub fn v(a: Self, b: Self, c: Self) -> f32 {
        let ab = b - a;
        let ac = c - a;
        Self::dot(ab, ac) / Self::dot(ac, ac)
    }

    /// Complex multiplication: rotate this vector by the unit-complex value `by`.
    #[inline]
    pub fn turn(self, by: Self) -> Self {
        Self::new(self.x * by.x - self.y * by.y, self.y * by.x + self.x * by.y)
    }

    #[inline]
    pub fn conjugate(self) -> Self {
        Self::new(self.x, -self.y)
    }

    #[inline]
    pub fn estimated_range_of_mult(a: Self, b: Self) -> f32 {
        let quarter_turn = a.turn(Self::new(0.0, 1.0));
        (b * a).abs() + (b * quarter_turn).abs()
    }

    #[inline]
    pub fn difference(a: Self, b: Self) -> f32 {
        (a - b).norm_squared()
    }

    #[inline]
    pub fn approximately_equal(self, other: Self) -> bool {
        (self - other).norm_squared() <= (EPS * EPS) * Self::estimated_range_of_mult(self, other)
    }
}

impl PartialEq for Coord {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.approximately_equal(*other)
    }
}

impl Add for Coord {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl AddAssign for Coord {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}

impl Sub for Coord {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self::Output {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl SubAssign for Coord {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}

impl Neg for Coord {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self::Output {
        Self::new(-self.x, -self.y)
    }
}

impl Mul<f32> for Coord {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: f32) -> Self::Output {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

impl Mul<Coord> for Coord {
    type Output = f32;
    /// Upstream `eCoord::operator*`: the signed 2D cross product in engine order.
    #[inline]
    fn mul(self, rhs: Coord) -> Self::Output {
        -self.x * rhs.y + self.y * rhs.x
    }
}

impl MulAssign<f32> for Coord {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        self.x *= rhs;
        self.y *= rhs;
    }
}

impl MulAssign<Coord> for Coord {
    #[inline]
    fn mul_assign(&mut self, rhs: Coord) {
        self.x *= rhs.x;
        self.y *= rhs.y;
    }
}

impl Mul<Coord> for f32 {
    type Output = Coord;
    #[inline]
    fn mul(self, rhs: Coord) -> Self::Output {
        rhs * self
    }
}

impl fmt::Display for Coord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({},{})", self.x, self.y)
    }
}

#[derive(Debug)]
pub enum CoordParseError {
    InvalidFormat,
    InvalidNumber(ParseFloatError),
}

impl fmt::Display for CoordParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat => write!(f, "expected a coordinate in (x,y) form"),
            Self::InvalidNumber(error) => write!(f, "invalid coordinate value: {error}"),
        }
    }
}

impl std::error::Error for CoordParseError {}

impl From<ParseFloatError> for CoordParseError {
    fn from(error: ParseFloatError) -> Self {
        Self::InvalidNumber(error)
    }
}

impl FromStr for Coord {
    type Err = CoordParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let body = value
            .trim()
            .strip_prefix('(')
            .and_then(|value| value.strip_suffix(')'))
            .ok_or(CoordParseError::InvalidFormat)?;
        let (x, y) = body.split_once(',').ok_or(CoordParseError::InvalidFormat)?;
        if y.contains(',') {
            return Err(CoordParseError::InvalidFormat);
        }
        Ok(Self::new(x.trim().parse()?, y.trim().parse()?))
    }
}
