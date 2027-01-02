use loom_strings::{canonical, less, order};
use std::borrow::Cow;

#[derive(Clone, Copy)]
pub struct Member {
    prefix: u64,
    pub key: u32,
    pub child: u32,
}

pub fn rises(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() { a < b } else { order(a, b).is_lt() && less(a, b) }
}

pub fn sorted_into<'a>(
    count: usize,
    key: impl Fn(u32) -> &'a str,
    is_plain: bool,
    last_wins: bool,
    members: &mut Vec<Member>,
) -> usize {
    let start = members.len();
    if is_plain && count <= 16 {
        let mut texts = [""; 16];
        let mut order = [0u8; 16];
        let mut prefixes = [0u64; 16];
        for place in 0..count {
            let text = key(place as u32);
            texts[place] = text;
            order[place] = place as u8;
            prefixes[place] = prefix(text);
        }
        for i in 1..count {
            let mut j = i;
            let cur = order[j] as usize;
            let cur_prefix = prefixes[cur];
            let cur_text = texts[cur];
            while j > 0 {
                let prev = order[j - 1] as usize;
                let back = prefixes[prev] > cur_prefix
                    || (prefixes[prev] == cur_prefix && (texts[prev] > cur_text || (texts[prev] == cur_text && prev > cur)));
                if !back {
                    break;
                }
                order[j] = order[j - 1];
                j -= 1;
            }
            order[j] = cur as u8;
        }
        for i in 0..count {
            let place = order[i] as usize;
            let member = Member { prefix: prefixes[place], key: place as u32, child: place as u32 };
            if members.len() > start {
                let last = members.len() - 1;
                let prev = &mut members[last];
                if prev.prefix == member.prefix && texts[prev.key as usize] == texts[place] {
                    if last_wins {
                        prev.child = member.child;
                    }
                    continue;
                }
            }
            members.push(member);
        }
        return start;
    }
    let mut local = Vec::new();
    let forms = distinct_into(count, &key, last_wins, &mut local);
    if !forms.is_empty() {
        for i in 1..local.len() {
            let mut place = i;
            while place > 0 && goes_back(local[place].key, local[place - 1].key, &key, &forms) {
                local.swap(place, place - 1);
                place -= 1;
            }
        }
    }
    members.extend(local);
    start
}

pub fn sorted<'a>(count: usize, key: impl Fn(u32) -> &'a str, last_wins: bool) -> Vec<Member> {
    let mut members = Vec::with_capacity(count);
    let is_plain = (0..count as u32).all(|place| key(place).is_ascii());
    sorted_into(count, key, is_plain, last_wins, &mut members);
    members
}

pub fn distinct<'a>(count: usize, key: impl Fn(u32) -> &'a str, last_wins: bool) -> (Vec<Member>, Vec<Cow<'a, str>>) {
    let mut members = Vec::with_capacity(count);
    let forms = distinct_into(count, key, last_wins, &mut members);
    (members, forms)
}

fn distinct_into<'a>(
    count: usize,
    key: impl Fn(u32) -> &'a str,
    last_wins: bool,
    members: &mut Vec<Member>,
) -> Vec<Cow<'a, str>> {
    let places = 0..count as u32;
    let is_plain = places.clone().all(|place| key(place).is_ascii());
    let forms: Vec<_> = if is_plain { Vec::new() } else { places.clone().map(|place| canonical(key(place))).collect() };
    let form = |place: u32| forms.get(place as usize).map_or_else(|| key(place), |form| form);
    members.clear();
    members.extend(places.map(|place| Member { prefix: prefix(form(place)), key: place, child: place }));
    members.sort_unstable_by(|a, b| {
        let by_form = || form(a.key).cmp(form(b.key)).then(a.key.cmp(&b.key));
        a.prefix.cmp(&b.prefix).then_with(by_form)
    });
    members.dedup_by(|later, first| {
        let is_repeated = later.prefix == first.prefix && form(later.key) == form(first.key);
        if is_repeated && last_wins {
            first.child = later.child;
        }
        is_repeated
    });
    forms
}

fn goes_back<'a>(member: u32, before: u32, key: impl Fn(u32) -> &'a str, forms: &[Cow<str>]) -> bool {
    let (text, text_before) = (key(member), key(before));
    text.len() < text_before.len()
        && (text_before.starts_with(text) || forms[member as usize].starts_with(&*forms[before as usize]))
}

fn prefix(text: &str) -> u64 {
    let mut bytes = [0; 8];
    let size = text.len().min(8);
    bytes[..size].copy_from_slice(&text.as_bytes()[..size]);
    u64::from_be_bytes(bytes)
}
