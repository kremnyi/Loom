use crate::number::{add, difference, product, subtract, sum};
use std::marker::PhantomData;
use std::ops::{Add, Mul, Sub};

pub trait Field<const N: usize>:
    Copy + PartialEq + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self>
{
    const PRIME: [u64; N];
    const ZERO: Self;
    const ONE: Self;

    fn new(words: [u64; N]) -> Self;
    fn squared(self) -> Self;

    fn doubled(self) -> Self {
        self + self
    }

    fn tripled(self) -> Self {
        self + self + self
    }

    fn inverse(self) -> Self {
        let mut result = Self::ONE;
        for bit in (0..N * 64).rev() {
            result = result.squared();
            let word = Self::PRIME[bit / 64] - if bit < 64 { 2 } else { 0 };
            if word >> (bit % 64) & 1 == 1 {
                result = result * self;
            }
        }
        result
    }
}

#[inline(always)]
fn sqn<F: Field<N>, const N: usize>(mut value: F, count: usize) -> F {
    for _ in 0..count {
        value = value.squared();
    }
    value
}

pub trait Prime<const N: usize>: Copy + PartialEq {
    const WORDS: [u64; N];
    const ONE: [u64; N];
    const SQUARED_RADIX: [u64; N];

    fn fold(words: &mut [u64; N], last: u64, over: u64) -> u64;

    fn multiply(left: [u64; N], right: [u64; N]) -> ([u64; N], u64) {
        let (mut words, mut top) = ([0; N], 0);
        for factor in right {
            let (mut high, mut over) = (0, 0);
            for (word, limb) in words.iter_mut().zip(left) {
                *word = product(limb, factor, *word, &mut high);
            }
            let last = sum(high, top, &mut over);
            top = Self::fold(&mut words, last, over);
        }
        (words, top)
    }

    fn square(value: [u64; N]) -> ([u64; N], u64) {
        let mut whole = [[0; N]; 2];
        let parts = whole.as_flattened_mut();
        for row in 0..N {
            let mut high = 0;
            for index in row + 1..N {
                let place = row + index;
                parts[place] = product(value[row], value[index], parts[place], &mut high);
            }
            parts[row + N] = high;
        }
        let (mut above, mut carry) = (0, 0);
        for (index, limb) in value.into_iter().enumerate() {
            let square = u128::from(limb) * u128::from(limb);
            for (place, part) in [
                (2 * index, square as u64),
                (2 * index + 1, (square >> 64) as u64),
            ] {
                let word = parts[place];
                parts[place] = sum(word << 1 | above, part, &mut carry);
                above = word >> 63;
            }
        }
        let [mut words, high] = whole;
        let mut top = 0;
        for _ in 0..N {
            top = Self::fold(&mut words, top, 0);
        }
        let carry = add(&mut words, &high);
        (words, top + u64::from(carry))
    }

    fn invert<F: Field<N>>(value: F) -> F {
        let mut result = F::ONE;
        for bit in (0..N * 64).rev() {
            result = result.squared();
            let word = Self::WORDS[bit / 64] - if bit < 64 { 2 } else { 0 };
            if word >> (bit % 64) & 1 == 1 {
                result = result * value;
            }
        }
        result
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Folded<P, const N: usize>([u64; N], PhantomData<P>);

impl<P: Prime<N>, const N: usize> Folded<P, N> {
    #[inline(always)]
    fn settled(words: [u64; N], carry: u64) -> Self {
        let mut value = words;
        if (carry != 0 || words[N - 1] >= P::WORDS[N - 1])
            && u64::from(subtract(&mut value, &P::WORDS)) > carry
        {
            value = words;
        }
        Self(value, PhantomData)
    }
}

impl<P: Prime<N>, const N: usize> Add for Folded<P, N> {
    type Output = Self;

    #[inline(always)]
    fn add(mut self, other: Self) -> Self {
        let carry = add(&mut self.0, &other.0);
        Self::settled(self.0, u64::from(carry))
    }
}

impl<P: Prime<N>, const N: usize> Sub for Folded<P, N> {
    type Output = Self;

    #[inline(always)]
    fn sub(mut self, other: Self) -> Self {
        if subtract(&mut self.0, &other.0) {
            add(&mut self.0, &P::WORDS);
        }
        self
    }
}

impl<P: Prime<N>, const N: usize> Mul for Folded<P, N> {
    type Output = Self;

    #[inline(always)]
    fn mul(self, other: Self) -> Self {
        let (words, top) = P::multiply(self.0, other.0);
        Self::settled(words, top)
    }
}

impl<P: Prime<N>, const N: usize> Field<N> for Folded<P, N> {
    const PRIME: [u64; N] = P::WORDS;
    const ZERO: Self = Self([0; N], PhantomData);
    const ONE: Self = Self(P::ONE, PhantomData);

    fn new(words: [u64; N]) -> Self {
        Self(words, PhantomData) * Self(P::SQUARED_RADIX, PhantomData)
    }

    #[inline(always)]
    fn squared(self) -> Self {
        let (words, top) = P::square(self.0);
        Self::settled(words, top)
    }

    fn inverse(self) -> Self {
        P::invert(self)
    }
}

#[inline(always)]
fn fold_p256_next(words: [u64; 4], last: u64, over: u64) -> ([u64; 4], u64) {
    let [low, second, third, fourth] = words;
    let part = u128::from(low) * 0xffff_ffff_0000_0001;
    let c0 = u128::from(second) + u128::from(low << 32);
    let c1 = u128::from(third) + u128::from(low >> 32) + (c0 >> 64);
    let c2 = u128::from(fourth) + u128::from(part as u64) + (c1 >> 64);
    let c3 = u128::from(last) + u128::from(over) + u128::from((part >> 64) as u64) + (c2 >> 64);
    (
        [c0 as u64, c1 as u64, c2 as u64, c3 as u64],
        (c3 >> 64) as u64,
    )
}

#[derive(Clone, Copy, PartialEq)]
pub struct Prime256;

impl Prime<4> for Prime256 {
    const WORDS: [u64; 4] = [u64::MAX, 0xffff_ffff, 0, 0xffff_ffff_0000_0001];
    const ONE: [u64; 4] = [1, 0xffff_ffff_0000_0000, u64::MAX, 0xffff_fffe];
    const SQUARED_RADIX: [u64; 4] = [
        3,
        0xffff_fffb_ffff_ffff,
        0xffff_ffff_ffff_fffe,
        0x4_ffff_fffd,
    ];

    fn fold(words: &mut [u64; 4], last: u64, over: u64) -> u64 {
        let [low, second, third, fourth] = *words;
        let part = u128::from(low) * 0xffff_ffff_0000_0001;
        let mut carry = 0;
        *words = [
            sum(second, low << 32, &mut carry),
            sum(third, low >> 32, &mut carry),
            sum(fourth, part as u64, &mut carry),
            sum(last, (part >> 64) as u64, &mut carry),
        ];
        over + carry
    }

    #[inline(always)]
    fn multiply(a: [u64; 4], b: [u64; 4]) -> ([u64; 4], u64) {
        let (mut w, mut top) = ([0u64; 4], 0u64);
        let a0 = u128::from(a[0]);
        let a1 = u128::from(a[1]);
        let a2 = u128::from(a[2]);
        let a3 = u128::from(a[3]);
        for factor in b {
            let f = u128::from(factor);
            let t0 = a0 * f + u128::from(w[0]);
            let t1 = a1 * f + u128::from(w[1]) + (t0 >> 64);
            let t2 = a2 * f + u128::from(w[2]) + (t1 >> 64);
            let t3 = a3 * f + u128::from(w[3]) + (t2 >> 64);
            let t4 = u128::from(top) + (t3 >> 64);
            let (next_w, carry) = fold_p256_next(
                [t0 as u64, t1 as u64, t2 as u64, t3 as u64],
                t4 as u64,
                0,
            );
            (w, top) = (next_w, carry + (t4 >> 64) as u64);
        }
        (w, top)
    }

    #[inline(always)]
    fn square(a: [u64; 4]) -> ([u64; 4], u64) {
        let a0 = u128::from(a[0]);
        let a1 = u128::from(a[1]);
        let a2 = u128::from(a[2]);
        let a3 = u128::from(a[3]);

        let t = a0 * a1;
        let r1 = t as u64;
        let t = a0 * a2 + (t >> 64);
        let r2 = t as u64;
        let t = a0 * a3 + (t >> 64);
        let r3 = t as u64;
        let r4 = (t >> 64) as u64;

        let t = a1 * a2 + u128::from(r3);
        let r3 = t as u64;
        let t = a1 * a3 + u128::from(r4) + (t >> 64);
        let r4 = t as u64;
        let r5 = (t >> 64) as u64;

        let t = a2 * a3 + u128::from(r5);
        let r5 = t as u64;
        let r6 = (t >> 64) as u64;

        let r7 = r6 >> 63;
        let r6 = (r6 << 1) | (r5 >> 63);
        let r5 = (r5 << 1) | (r4 >> 63);
        let r4 = (r4 << 1) | (r3 >> 63);
        let r3 = (r3 << 1) | (r2 >> 63);
        let r2 = (r2 << 1) | (r1 >> 63);
        let r1 = r1 << 1;

        let d0 = a0 * a0;
        let r0 = d0 as u64;
        let c = u128::from(r1) + (d0 >> 64);
        let r1 = c as u64;
        let d1 = a1 * a1;
        let c = u128::from(r2) + u128::from(d1 as u64) + (c >> 64);
        let r2 = c as u64;
        let c = u128::from(r3) + (d1 >> 64) + (c >> 64);
        let r3 = c as u64;
        let d2 = a2 * a2;
        let c = u128::from(r4) + u128::from(d2 as u64) + (c >> 64);
        let r4 = c as u64;
        let c = u128::from(r5) + (d2 >> 64) + (c >> 64);
        let r5 = c as u64;
        let d3 = a3 * a3;
        let c = u128::from(r6) + u128::from(d3 as u64) + (c >> 64);
        let r6 = c as u64;
        let r7 = (u128::from(r7) + (d3 >> 64) + (c >> 64)) as u64;

        let (w, top) = fold_p256_next([r0, r1, r2, r3], r4, 0);
        let (w, top) = fold_p256_next(w, r5, top);
        let (w, top) = fold_p256_next(w, r6, top);
        fold_p256_next(w, r7, top)
    }

    fn invert<F: Field<4>>(x: F) -> F {
        let x2 = x.squared() * x;
        let x3 = x2.squared() * x;
        let x6 = sqn(x3, 3) * x3;
        let x12 = sqn(x6, 6) * x6;
        let x15 = sqn(x12, 3) * x3;
        let x30 = sqn(x15, 15) * x15;
        let x32 = sqn(x30, 2) * x2;
        let mut t = sqn(x32, 32) * x;
        t = sqn(t, 96);
        t = sqn(t, 32) * x32;
        t = sqn(t, 32) * x32;
        t = sqn(t, 30) * x30;
        t.squared().squared() * x
    }
}

#[inline(always)]
fn fold_p384_step(words: [u64; 6], last: u64, over_lo: u64, over_hi: u64) -> ([u64; 6], u64) {
    let fold = words[0].wrapping_add(words[0] << 32);
    let f = u128::from(fold);
    let low_carry = (f * 0xffff_ffff_0000_0001) >> 64;
    let p1 = f * 0xffff_ffff + low_carry;
    let p2 = (p1 >> 64) + f;
    let p3 = p2 >> 64;
    let mut borrow = 0u64;
    let r0 = difference(words[1], p1 as u64, &mut borrow);
    let r1 = difference(words[2], p2 as u64, &mut borrow);
    let r2 = difference(words[3], p3 as u64, &mut borrow);
    let r3 = difference(words[4], 0, &mut borrow);
    let r4 = difference(words[5], 0, &mut borrow);
    let l = u128::from(last) + u128::from(over_lo) + f;
    let r5 = difference(l as u64, 0, &mut borrow);
    ([r0, r1, r2, r3, r4, r5], over_hi + (l >> 64) as u64 - borrow)
}

#[derive(Clone, Copy, PartialEq)]
pub struct Prime384;

impl Prime<6> for Prime384 {
    const WORDS: [u64; 6] = [
        0xffff_ffff,
        0xffff_ffff_0000_0000,
        0xffff_ffff_ffff_fffe,
        u64::MAX,
        u64::MAX,
        u64::MAX,
    ];
    const ONE: [u64; 6] = [0xffff_ffff_0000_0001, 0xffff_ffff, 1, 0, 0, 0];
    const SQUARED_RADIX: [u64; 6] = [
        0xffff_fffe_0000_0001,
        0x2_0000_0000,
        0xffff_fffe_0000_0000,
        0x2_0000_0000,
        1,
        0,
    ];

    fn fold(words: &mut [u64; 6], last: u64, over: u64) -> u64 {
        let fold = words[0].wrapping_add(words[0] << 32);
        let mut carry = ((u128::from(fold) * 0xffff_ffff_0000_0001) >> 64) as u64;
        let second = product(fold, 0xffff_ffff, 0, &mut carry);
        let (mut more, mut extra, mut borrow) = (0, 0, 0);
        let third = sum(carry, fold, &mut more);
        let last = sum(last, fold, &mut extra);
        *words = [
            difference(words[1], second, &mut borrow),
            difference(words[2], third, &mut borrow),
            difference(words[3], more, &mut borrow),
            difference(words[4], 0, &mut borrow),
            difference(words[5], 0, &mut borrow),
            difference(last, 0, &mut borrow),
        ];
        over + extra - borrow
    }

    #[inline(always)]
    fn multiply(a: [u64; 6], b: [u64; 6]) -> ([u64; 6], u64) {
        let (mut w, mut top) = ([0u64; 6], 0u64);
        for factor in b {
            let f = u128::from(factor);
            let t0 = u128::from(a[0]) * f + u128::from(w[0]);
            let t1 = u128::from(a[1]) * f + u128::from(w[1]) + (t0 >> 64);
            let t2 = u128::from(a[2]) * f + u128::from(w[2]) + (t1 >> 64);
            let t3 = u128::from(a[3]) * f + u128::from(w[3]) + (t2 >> 64);
            let t4 = u128::from(a[4]) * f + u128::from(w[4]) + (t3 >> 64);
            let t5 = u128::from(a[5]) * f + u128::from(w[5]) + (t4 >> 64);
            let t6 = u128::from(top) + (t5 >> 64);
            (w, top) = fold_p384_step(
                [
                    t0 as u64, t1 as u64, t2 as u64, t3 as u64, t4 as u64, t5 as u64,
                ],
                t6 as u64,
                0,
                (t6 >> 64) as u64,
            );
        }
        (w, top)
    }

    #[inline(always)]
    fn square(a: [u64; 6]) -> ([u64; 6], u64) {
        let a = a.map(u128::from);
        let mut r = [0u64; 12];

        let t = a[0] * a[1];
        r[1] = t as u64;
        let t = a[0] * a[2] + (t >> 64);
        r[2] = t as u64;
        let t = a[0] * a[3] + (t >> 64);
        r[3] = t as u64;
        let t = a[0] * a[4] + (t >> 64);
        r[4] = t as u64;
        let t = a[0] * a[5] + (t >> 64);
        r[5] = t as u64;
        r[6] = (t >> 64) as u64;

        let t = a[1] * a[2] + u128::from(r[3]);
        r[3] = t as u64;
        let t = a[1] * a[3] + u128::from(r[4]) + (t >> 64);
        r[4] = t as u64;
        let t = a[1] * a[4] + u128::from(r[5]) + (t >> 64);
        r[5] = t as u64;
        let t = a[1] * a[5] + u128::from(r[6]) + (t >> 64);
        r[6] = t as u64;
        r[7] = (t >> 64) as u64;

        let t = a[2] * a[3] + u128::from(r[5]);
        r[5] = t as u64;
        let t = a[2] * a[4] + u128::from(r[6]) + (t >> 64);
        r[6] = t as u64;
        let t = a[2] * a[5] + u128::from(r[7]) + (t >> 64);
        r[7] = t as u64;
        r[8] = (t >> 64) as u64;

        let t = a[3] * a[4] + u128::from(r[7]);
        r[7] = t as u64;
        let t = a[3] * a[5] + u128::from(r[8]) + (t >> 64);
        r[8] = t as u64;
        r[9] = (t >> 64) as u64;

        let t = a[4] * a[5] + u128::from(r[9]);
        r[9] = t as u64;
        r[10] = (t >> 64) as u64;

        let mut above = 0u64;
        let mut carry = 0u128;
        for i in 0..6 {
            let sq = a[i] * a[i];
            let w0 = r[2 * i];
            let c0 = u128::from((w0 << 1) | above) + u128::from(sq as u64) + carry;
            r[2 * i] = c0 as u64;
            above = w0 >> 63;
            let w1 = r[2 * i + 1];
            let c1 = u128::from((w1 << 1) | above) + (sq >> 64) + (c0 >> 64);
            r[2 * i + 1] = c1 as u64;
            above = w1 >> 63;
            carry = c1 >> 64;
        }

        let (w, top) = fold_p384_step([r[0], r[1], r[2], r[3], r[4], r[5]], r[6], 0, 0);
        let (w, top) = fold_p384_step(w, r[7], top, 0);
        let (w, top) = fold_p384_step(w, r[8], top, 0);
        let (w, top) = fold_p384_step(w, r[9], top, 0);
        let (w, top) = fold_p384_step(w, r[10], top, 0);
        fold_p384_step(w, r[11], top, 0)
    }

    fn invert<F: Field<6>>(x: F) -> F {
        let x2 = x.squared() * x;
        let x3 = x2.squared() * x;
        let x6 = sqn(x3, 3) * x3;
        let x12 = sqn(x6, 6) * x6;
        let x15 = sqn(x12, 3) * x3;
        let x30 = sqn(x15, 15) * x15;
        let x60 = sqn(x30, 30) * x30;
        let x120 = sqn(x60, 60) * x60;
        let x240 = sqn(x120, 120) * x120;
        let x255 = sqn(x240, 15) * x15;
        let mut t = x255.squared();
        t = sqn(t, 30) * x30;
        t = sqn(t, 2) * x2;
        t = sqn(t, 64);
        t = sqn(t, 30) * x30;
        t.squared().squared() * x
    }
}

pub type Field256 = Folded<Prime256, 4>;
pub type Field384 = Folded<Prime384, 6>;

const MASK: u64 = (1 << 58) - 1;

#[derive(Clone, Copy)]
pub struct Field521([u64; 9]);

impl Field521 {
    fn carrying(words: [u64; 9]) -> Self {
        Self(std::array::from_fn(|index| match index {
            0 => (words[0] & MASK) + (words[8] >> 58 << 1),
            _ => (words[index] & MASK) + (words[index - 1] >> 58),
        }))
    }

    fn carried(self, extra: u64) -> (Self, u64) {
        let mut carry = extra;
        let mut words = self.0.map(|word| {
            let total = word + carry;
            carry = total >> 58;
            total & MASK
        });
        let top = carry << 1 | words[8] >> 57;
        words[8] &= MASK >> 1;
        (Self(words), top)
    }

    fn is_zero(self) -> bool {
        let (part, top) = self.carried(0);
        let (Self(words), last) = part.carried(top);
        let any = words[1..]
            .iter()
            .fold(words[0].wrapping_add(last), |any, word| any | word);
        any == 0
            || last == 0 && words[..8].iter().all(|&word| word == MASK) && words[8] == MASK >> 1
    }

    fn folding(mut words: [u64; 9], carry: u64) -> Self {
        let first = words[0] + ((carry & (MASK >> 1)) << 1);
        words[0] = first & MASK;
        words[1] += (first >> 58) + (carry >> 57);
        Self(words)
    }
}

impl PartialEq for Field521 {
    fn eq(&self, other: &Self) -> bool {
        (*self - *other).is_zero()
    }
}

impl Add for Field521 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::carrying(std::array::from_fn(|index| self.0[index] + other.0[index]))
    }
}

impl Sub for Field521 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::carrying(std::array::from_fn(|index| {
            let four = if index == 8 {
                (MASK >> 1) * 4
            } else {
                MASK * 4
            };
            self.0[index] + four - other.0[index]
        }))
    }
}

impl Mul for Field521 {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        let twice = other.0.map(|word| word << 1);
        let mut carry = 0;
        let words = std::array::from_fn(|column| {
            let mut total = u128::from(carry);
            for index in 0..9 {
                let factor = if index <= column {
                    other.0[column - index]
                } else {
                    twice[column + 9 - index]
                };
                total += u128::from(self.0[index]) * u128::from(factor);
            }
            carry = (total >> 58) as u64;
            total as u64 & MASK
        });
        Self::folding(words, carry)
    }
}

impl Field<9> for Field521 {
    const PRIME: [u64; 9] = {
        let mut words = [u64::MAX; 9];
        words[8] = 0x1ff;
        words
    };
    const ZERO: Self = Self([0; 9]);
    const ONE: Self = Self([1, 0, 0, 0, 0, 0, 0, 0, 0]);

    fn new(words: [u64; 9]) -> Self {
        Self::carrying(std::array::from_fn(|index| {
            let (word, shift) = (index * 58 / 64, index * 58 % 64);
            let above = words.get(word + 1).copied().unwrap_or(0);
            ((u128::from(above) << 64 | u128::from(words[word])) >> shift) as u64 & MASK
        }))
    }

    #[inline(always)]
    fn squared(self) -> Self {
        let w = self.0.map(u128::from);
        let mut t = [0u128; 17];
        for i in 0..9 {
            let wi = w[i];
            t[2 * i] += wi * wi;
            let wi2 = wi << 1;
            for j in (i + 1)..9 {
                t[i + j] += wi2 * w[j];
            }
        }
        for k in 0..8 {
            t[k] += t[k + 9] << 1;
        }
        let mut carry = 0u128;
        let mut words = [0u64; 9];
        for k in 0..9 {
            let total = t[k] + carry;
            words[k] = total as u64 & MASK;
            carry = total >> 58;
        }
        Self::folding(words, carry as u64)
    }

    fn inverse(self) -> Self {
        let x = self;
        let x2 = x.squared() * x;
        let x4 = sqn(x2, 2) * x2;
        let x8 = sqn(x4, 4) * x4;
        let x16 = sqn(x8, 8) * x8;
        let x32 = sqn(x16, 16) * x16;
        let x64 = sqn(x32, 32) * x32;
        let x128 = sqn(x64, 64) * x64;
        let x256 = sqn(x128, 128) * x128;
        let x512 = sqn(x256, 256) * x256;
        let x516 = sqn(x512, 4) * x4;
        let x518 = sqn(x516, 2) * x2;
        let x519 = x518.squared() * x;
        x519.squared().squared() * x
    }
}
