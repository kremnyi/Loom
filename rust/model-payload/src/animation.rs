use std::borrow::Cow;
use std::collections::HashSet;

use super::{
    Error, Reader, Rule, SignedLimits, Words, consume, exceeds, rules::quaternion, valid_index,
};
use Error::{LimitExceeded, Malformed};

#[derive(Debug)]
pub struct Joint<'a> {
    pub name: &'a str,
    pub parent: i32,
    pub transform: Words<'a>,
}

#[derive(Debug)]
pub struct Track<'a> {
    pub joint: u32,
    pub times: Words<'a>,
    pub translations: Words<'a>,
    pub rotations: Words<'a>,
    pub scales: Words<'a>,
}

#[derive(Debug)]
pub struct Event<'a> {
    pub time: f32,
    pub name: &'a str,
}

#[derive(Debug)]
pub struct Clip<'a> {
    pub name: &'a str,
    pub duration: f32,
    pub tracks: Vec<Track<'a>>,
    pub events: Vec<Event<'a>>,
}

#[cfg(target_vendor = "apple")]
pub use loom_strings::canonical as clip_key;

#[cfg(not(target_vendor = "apple"))]
fn has_unicode_17_mark(bytes: &[u8]) -> bool {
    if !bytes.iter().any(|&b| b == 0xe1 || b == 0xf0) {
        return false;
    }
    let mut i = 0;
    while i + 2 < bytes.len() {
        let b0 = bytes[i];
        if b0 == 0xe1 {
            if bytes[i + 1] == 0xab && matches!(bytes[i + 2], 0x8f..=0x9d | 0xa0..=0xab) {
                return true;
            }
            i += 3;
            continue;
        }
        if b0 == 0xf0 && i + 3 < bytes.len() {
            let b1 = bytes[i + 1];
            let b2 = bytes[i + 2];
            let b3 = bytes[i + 3];
            if (b1 == 0x90 && b2 == 0xbb && matches!(b3, 0xba | 0xbb))
                || (b1 == 0x9e
                    && b2 == 0x9b
                    && matches!(b3, 0xa3 | 0xa6 | 0xae | 0xaf | 0xb5))
            {
                return true;
            }
            i += 4;
            continue;
        }
        i += 1;
    }
    false
}

#[cfg(not(target_vendor = "apple"))]
pub fn clip_key(name: &str) -> Cow<'_, str> {
    use loom_strings::canonical;

    if name.is_ascii() {
        return Cow::Borrowed(name);
    }
    if !has_unicode_17_mark(name.as_bytes()) {
        return canonical(name);
    }
    let added_in_unicode_17 = |c: char| {
        matches!(u32::from(c),
        0x1acf..=0x1add | 0x1ae0..=0x1aeb | 0x10efa..=0x10efb
        | 0x1e6e3 | 0x1e6e6 | 0x1e6ee..=0x1e6ef | 0x1e6f5)
    };
    let marks = name.match_indices(added_in_unicode_17);
    let mut key = String::with_capacity(name.len());
    let mut start = 0;
    for (offset, mark) in marks {
        key.push_str(&canonical(&name[start..offset]));
        key.push_str(mark);
        start = offset + mark.len();
    }
    key.push_str(&canonical(&name[start..]));
    Cow::Owned(key)
}

#[test]
fn clip_keys_follow_the_swift_unicode_version() {
    assert_eq!(clip_key("e\u{301}\u{1acf}A\u{30a}"), clip_key("é\u{1acf}Å"));
    assert_eq!(
        clip_key("z\u{1acf}\u{334}") == clip_key("z\u{334}\u{1acf}"),
        cfg!(target_vendor = "apple")
    );
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.bytes().any(|b| b < 32 || matches!(b, 47 | 92 | 127))
}

pub(super) fn valid_times(times: Words<'_>, duration: f32) -> bool {
    times.holds(Rule::Times(duration))
}

pub(super) fn joints<'a>(
    reader: &mut Reader<'a>,
    count: usize,
    limits: SignedLimits,
    valid: &mut bool,
) -> Result<Vec<Joint<'a>>, Error> {
    let mut joints = Vec::with_capacity(count);
    for _ in 0..count {
        let name = reader.name(limits)?;
        let parent = reader.word()? as i32;
        if !valid_index(parent, count) {
            return Err(Malformed);
        }
        let transform = reader.words(26, 4)?;
        *valid &= valid_name(name) && transform.finite() && quaternion(&transform.0[3..7]);
        joints.push(Joint {
            name,
            parent,
            transform,
        });
    }
    let mut visit = vec![0u8; count];
    for start in 0..count {
        if visit[start] != 0 {
            continue;
        }
        let mut node = start;
        while visit[node] == 0 {
            visit[node] = 1;
            let Ok(parent) = usize::try_from(joints[node].parent) else {
                break;
            };
            if visit[parent] == 1 {
                *valid = false;
                break;
            }
            node = parent;
        }
        node = start;
        while visit[node] == 1 {
            visit[node] = 2;
            let Ok(parent) = usize::try_from(joints[node].parent) else {
                break;
            };
            node = parent;
        }
    }
    Ok(joints)
}

fn name_hash(bytes: &[u8]) -> u64 {
    let mut h = 0x517c_c1b7_2722_0a95u64 ^ bytes.len() as u64;
    let (chunks, rest) = bytes.as_chunks::<8>();
    for chunk in chunks {
        h = (h.rotate_left(5) ^ u64::from_le_bytes(*chunk)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    for &b in rest {
        h = (h.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    h
}

pub(super) struct NameSet<'a> {
    entries: Vec<(u64, Cow<'a, str>)>,
    slots: Vec<u32>,
    overflow: Option<HashSet<Cow<'a, str>>>,
}

impl<'a> NameSet<'a> {
    pub(super) fn with_capacity(expected: usize) -> Self {
        if expected > 256 {
            Self {
                entries: Vec::new(),
                slots: Vec::new(),
                overflow: Some(HashSet::with_capacity(expected)),
            }
        } else if expected <= 1 {
            Self {
                entries: Vec::new(),
                slots: Vec::new(),
                overflow: None,
            }
        } else {
            let cap = (expected * 2).next_power_of_two().max(8);
            Self {
                entries: Vec::with_capacity(expected),
                slots: vec![0; cap],
                overflow: None,
            }
        }
    }

    pub(super) fn insert(&mut self, value: Cow<'a, str>) -> bool {
        if let Some(set) = self.overflow.as_mut() {
            return set.insert(value);
        }
        if self.entries.is_empty() && self.slots.is_empty() {
            let hash = name_hash(value.as_bytes());
            self.entries.push((hash, value));
            return true;
        }
        if self.entries.len() >= 256 {
            let mut set = HashSet::with_capacity(self.entries.len() + 1);
            for (_, entry) in self.entries.drain(..) {
                set.insert(entry);
            }
            self.slots = Vec::new();
            let inserted = set.insert(value);
            self.overflow = Some(set);
            return inserted;
        }
        if self.slots.is_empty() || self.entries.len() * 2 >= self.slots.len() {
            let new_cap = (self.entries.len().max(4) * 4).next_power_of_two();
            self.slots = vec![0; new_cap];
            let mask = new_cap - 1;
            for (idx, (hash, _)) in self.entries.iter().enumerate() {
                let mut pos = (*hash as usize) & mask;
                while self.slots[pos] != 0 {
                    pos = (pos + 1) & mask;
                }
                self.slots[pos] = (idx + 1) as u32;
            }
        }
        let hash = name_hash(value.as_bytes());
        let mask = self.slots.len() - 1;
        let mut pos = (hash as usize) & mask;
        loop {
            let slot = self.slots[pos];
            if slot == 0 {
                let idx = self.entries.len();
                self.entries.push((hash, value));
                self.slots[pos] = (idx + 1) as u32;
                return true;
            }
            let (entry_hash, entry_val) = &self.entries[(slot - 1) as usize];
            if *entry_hash == hash && entry_val.as_ref() == value.as_ref() {
                return false;
            }
            pos = (pos + 1) & mask;
        }
    }
}

pub(super) fn clips<'a>(
    reader: &mut Reader<'a>,
    count: usize,
    joints: usize,
    mut limits: SignedLimits,
    valid: &mut bool,
) -> Result<Vec<Clip<'a>>, Error> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let mut clips = Vec::with_capacity(count);
    let mut names = NameSet::with_capacity(count);
    let mut seen: Vec<u16> = Vec::new();
    let mut stamp = 0u16;
    for _ in 0..count {
        let name = reader.name(limits)?;
        let duration = f32::from_bits(reader.word()?);
        if !(0.0..=limits.duration).contains(&duration) {
            return Err(Malformed);
        }
        let track_count = reader.word()? as usize;
        let event_count = reader.word()? as usize;
        if track_count > joints || exceeds(event_count, limits.events) {
            return Err(LimitExceeded);
        }
        reader.check_size(&[(track_count, 16), (event_count, 9)])?;
        *valid &= valid_name(name) && names.insert(clip_key(name));
        let mut tracks = Vec::with_capacity(track_count);
        if track_count > 1 {
            if seen.is_empty() {
                seen.resize(joints, 0);
            }
            stamp = stamp.wrapping_add(1);
            if stamp == 0 {
                seen.fill(0);
                stamp = 1;
            }
        }
        for _ in 0..track_count {
            let joint = reader.word()?;
            let keys = reader.word()? as usize;
            let flags = reader.word()?;
            if joint as usize >= joints || flags == 0 || flags > 7 || keys == 0 {
                return Err(Malformed);
            }
            if exceeds(keys, limits.keys_per_track) {
                return Err(LimitExceeded);
            }
            consume(&mut limits.total_keys, keys)?;
            let stride = |flag, size| if flags & flag != 0 { size } else { 0 };
            let t = stride(1, 12);
            let r = stride(2, 16);
            let s = stride(4, 12);
            reader.check_size(&[(keys, 4 + t + r + s)])?;
            let times = reader.words(keys, 4)?;
            let translations = reader.words(keys, t)?;
            let rotations = reader.words(keys, r)?;
            let scales = reader.words(keys, s)?;
            let fresh = if track_count > 1 {
                let slot = &mut seen[joint as usize];
                let ok = *slot != stamp;
                *slot = stamp;
                ok
            } else {
                true
            };
            *valid &= fresh
                && valid_times(times, duration)
                && (t == 0 || translations.finite())
                && (s == 0 || scales.finite())
                && (r == 0 || rotations.holds(Rule::Rotations));
            tracks.push(Track {
                joint,
                times,
                translations,
                rotations,
                scales,
            });
        }
        let mut events = Vec::with_capacity(event_count);
        for _ in 0..event_count {
            let time = f32::from_bits(reader.word()?);
            let name = reader.name(limits)?;
            *valid &= valid_name(name) && (0.0..=duration + 0.01).contains(&time);
            events.push(Event { time, name });
        }
        clips.push(Clip {
            name,
            duration,
            tracks,
            events,
        });
    }
    Ok(clips)
}
