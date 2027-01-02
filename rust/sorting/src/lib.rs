#![forbid(unsafe_code)]

const MAX_RUNS: usize = 96;
const SAMPLE_LEN: u32 = 16;
const FLIP_THRESHOLD: u32 = 4;

pub fn sort(order: &mut [usize], precedes: impl Fn(usize, usize) -> bool) {
    let len = order.len();
    if len < 2 {
        return;
    }
    if len < 64 {
        for end in 1..len {
            let key = order[end];
            let mut i = end;
            while i > 0 && precedes(key, order[i - 1]) {
                order[i] = order[i - 1];
                i -= 1;
            }
            order[i] = key;
        }
        return;
    }
    let mut minimum = len;
    let mut remainder = 0;
    while minimum >= 64 {
        remainder |= minimum & 1;
        minimum >>= 1;
    }
    minimum += remainder;
    let mut runs = [0usize; MAX_RUNS];
    let mut run_count = 0usize;
    let mut scratch = Vec::new();
    let mut start = 0;
    while start < len {
        let mut end = start + 1;
        if end < len {
            let mut prev = order[end];
            let descending = precedes(prev, order[start]);
            end += 1;
            if descending {
                while end < len {
                    let cur = order[end];
                    if !precedes(cur, prev) {
                        break;
                    }
                    prev = cur;
                    end += 1;
                }
                order[start..end].reverse();
            } else {
                while end < len {
                    let cur = order[end];
                    if precedes(cur, prev) {
                        break;
                    }
                    prev = cur;
                    end += 1;
                }
            }
        }
        let target = (start + minimum).min(len);
        while end < target {
            let key = order[end];
            let mut i = end;
            while i > start && precedes(key, order[i - 1]) {
                order[i] = order[i - 1];
                i -= 1;
            }
            order[i] = key;
            end += 1;
        }
        runs[run_count] = start;
        run_count += 1;
        start = end;
        while run_count > 1 {
            let n = run_count;
            let last = end - runs[n - 1];
            let middle = runs[n - 1] - runs[n - 2];
            let merge = if n >= 3 && runs[n - 2] - runs[n - 3] <= middle + last
                || n >= 4 && runs[n - 3] - runs[n - 4] <= runs[n - 1] - runs[n - 3]
            {
                if runs[n - 2] - runs[n - 3] < last {
                    n - 2
                } else {
                    n - 1
                }
            } else if middle <= last || end == len {
                n - 1
            } else {
                break;
            };
            let lo = runs[merge - 1];
            let mid = runs[merge];
            let hi = if merge + 1 < n { runs[merge + 1] } else { end };
            if merge + 1 < n {
                runs[merge] = runs[merge + 1];
            }
            run_count -= 1;
            let left_len = mid - lo;
            let right_len = hi - mid;
            if left_len < right_len {
                scratch.clear();
                scratch.extend_from_slice(&order[lo..mid]);
                merge_left(&mut order[..hi], &scratch[..left_len], lo, mid, hi, &precedes);
            } else {
                scratch.clear();
                scratch.extend_from_slice(&order[mid..hi]);
                merge_right(&mut order[..hi], &scratch[..right_len], lo, mid, hi, &precedes);
            }
        }
    }
}

#[inline(always)]
fn merge_left(
    dst_slice: &mut [usize],
    buf: &[usize],
    lo: usize,
    mid: usize,
    hi: usize,
    precedes: &impl Fn(usize, usize) -> bool,
) {
    let left_len = buf.len();
    let mut left = 0usize;
    let mut right = mid;
    let mut dst = lo;
    let mut flips = 0u32;
    let mut prev = 0u32;
    let mut sampled = 0u32;
    while sampled < SAMPLE_LEN && left < left_len && right < hi {
        let l = buf[left];
        let r = dst_slice[right];
        let take_right = precedes(r, l);
        let bit = u32::from(take_right);
        flips += u32::from(sampled > 0 && bit != prev);
        prev = bit;
        sampled += 1;
        dst_slice[dst] = if take_right { r } else { l };
        right += usize::from(take_right);
        left += usize::from(!take_right);
        dst += 1;
    }
    if left < left_len && right < hi {
        if flips >= FLIP_THRESHOLD {
            while left < left_len && right < hi {
                let l = buf[left];
                let r = dst_slice[right];
                let take_right = precedes(r, l);
                dst_slice[dst] = if take_right { r } else { l };
                right += usize::from(take_right);
                left += usize::from(!take_right);
                dst += 1;
            }
        } else {
            let mut l = buf[left];
            let mut r = dst_slice[right];
            loop {
                if precedes(r, l) {
                    dst_slice[dst] = r;
                    dst += 1;
                    right += 1;
                    if right == hi {
                        break;
                    }
                    r = dst_slice[right];
                } else {
                    dst_slice[dst] = l;
                    dst += 1;
                    left += 1;
                    if left == left_len {
                        break;
                    }
                    l = buf[left];
                }
            }
        }
    }
    if left < left_len {
        dst_slice[dst..hi].copy_from_slice(&buf[left..]);
    }
}

#[inline(always)]
fn merge_right(
    dst_slice: &mut [usize],
    buf: &[usize],
    lo: usize,
    mid: usize,
    hi: usize,
    precedes: &impl Fn(usize, usize) -> bool,
) {
    let mut left = mid;
    let mut right = buf.len();
    let mut dst = hi;
    let mut flips = 0u32;
    let mut prev = 0u32;
    let mut sampled = 0u32;
    while sampled < SAMPLE_LEN && left > lo && right > 0 {
        let l = dst_slice[left - 1];
        let r = buf[right - 1];
        let take_left = precedes(r, l);
        let bit = u32::from(take_left);
        flips += u32::from(sampled > 0 && bit != prev);
        prev = bit;
        sampled += 1;
        dst -= 1;
        dst_slice[dst] = if take_left { l } else { r };
        left -= usize::from(take_left);
        right -= usize::from(!take_left);
    }
    if left > lo && right > 0 {
        if flips >= FLIP_THRESHOLD {
            while left > lo && right > 0 {
                let l = dst_slice[left - 1];
                let r = buf[right - 1];
                let take_left = precedes(r, l);
                dst -= 1;
                dst_slice[dst] = if take_left { l } else { r };
                left -= usize::from(take_left);
                right -= usize::from(!take_left);
            }
        } else {
            let mut l = dst_slice[left - 1];
            let mut r = buf[right - 1];
            loop {
                dst -= 1;
                if precedes(r, l) {
                    left -= 1;
                    dst_slice[dst] = l;
                    if left == lo {
                        break;
                    }
                    l = dst_slice[left - 1];
                } else {
                    right -= 1;
                    dst_slice[dst] = r;
                    if right == 0 {
                        break;
                    }
                    r = buf[right - 1];
                }
            }
        }
    }
    if right > 0 {
        dst_slice[lo..dst].copy_from_slice(&buf[..right]);
    }
}
