use std::collections::HashMap;

use crate::{hash::Span, reader::SmallList};

pub(crate) struct Replacement {
    pub(crate) from: Vec<u16>,
    pub(crate) to: Vec<u16>,
    pub(crate) at_start: bool,
    pub(crate) at_end: bool,
}

impl Replacement {
    #[inline(always)]
    fn matches(&self, word: &[u16], start: usize) -> bool {
        (!self.at_start || start == 0)
            && (!self.at_end || start + self.from.len() == word.len())
            && (self.from.len() == 1 || word[start + 1..].starts_with(&self.from[1..]))
    }
}

#[derive(Default)]
pub(crate) struct Replacements {
    entries: Vec<Replacement>,
    ascii_first: Vec<Span>,
    other_first: HashMap<u16, Span>,
    indices: Vec<u32>,
}

impl Replacements {
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn push(&mut self, entry: Replacement) {
        if !entry.from.is_empty() {
            self.entries.push(entry);
        }
    }

    pub(crate) fn index(&mut self) {
        self.ascii_first.clear();
        self.other_first.clear();
        self.indices.clear();
        if self.entries.is_empty() {
            return;
        }
        let mut ascii_counts = [0u32; 128];
        let mut other_lists: HashMap<u16, Vec<u32>> = HashMap::new();
        let mut ascii_total = 0usize;
        for (index, entry) in self.entries.iter().enumerate() {
            let first = entry.from[0];
            if first < 128 {
                ascii_counts[usize::from(first)] += 1;
                ascii_total += 1;
            } else {
                other_lists.entry(first).or_default().push(index as u32);
            }
        }
        if ascii_total > 0 {
            self.ascii_first.resize(128, Span::default());
            self.indices.resize(ascii_total, 0);
            let mut pos = 0usize;
            for ch in 0..128 {
                let count = ascii_counts[ch] as usize;
                self.ascii_first[ch] = Span::new(pos, pos + count);
                ascii_counts[ch] = pos as u32;
                pos += count;
            }
            for (index, entry) in self.entries.iter().enumerate() {
                let first = entry.from[0];
                if first < 128 {
                    let slot = &mut ascii_counts[usize::from(first)];
                    self.indices[*slot as usize] = index as u32;
                    *slot += 1;
                }
            }
        }
        for (first, list) in other_lists {
            let start = self.indices.len();
            self.indices.extend_from_slice(&list);
            self.other_first
                .insert(first, Span::new(start, self.indices.len()));
        }
    }

    #[inline(always)]
    pub(crate) fn entry(&self, index: u32) -> &Replacement {
        &self.entries[index as usize]
    }

    #[inline(always)]
    fn near(&self, letter: u16) -> &[u32] {
        let span = if letter < 128 {
            match self.ascii_first.get(usize::from(letter)) {
                Some(&span) => span,
                None => return &[],
            }
        } else {
            match self.other_first.get(&letter) {
                Some(&span) => span,
                None => return &[],
            }
        };
        &self.indices[span.range()]
    }

    pub(crate) fn matches_into(
        &self,
        word: &[u16],
        out: &mut SmallList<(u32, usize), 32>,
        mut spend: impl FnMut(i64) -> bool,
    ) {
        out.clear();
        for (start, &letter) in word.iter().enumerate() {
            let near = self.near(letter);
            if near.is_empty() {
                continue;
            }
            if !spend(near.len() as i64) {
                break;
            }
            for &index in near {
                if self.entries[index as usize].matches(word, start) {
                    out.push((index, start));
                }
            }
        }
        out.as_mut_slice().sort_unstable();
    }

    #[cfg(test)]
    pub(crate) fn matches(
        &self,
        word: &[u16],
        spend: impl FnMut(i64) -> bool,
    ) -> Vec<(&Replacement, usize)> {
        let mut found = SmallList::new();
        self.matches_into(word, &mut found, spend);
        found
            .as_slice()
            .iter()
            .map(|&(index, start)| (self.entry(index), start))
            .collect()
    }
}

#[derive(Default)]
pub(crate) struct Relations {
    groups: Vec<Vec<Vec<u16>>>,
    ascii_first: Vec<Span>,
    other_first: HashMap<u16, Span>,
    entries: Vec<(u32, u32)>,
}

impl Relations {
    pub(crate) fn len(&self) -> usize {
        self.groups.len()
    }

    pub(crate) fn push(&mut self, mut group: Vec<Vec<u16>>) {
        group.retain(|letters| !letters.is_empty());
        if group.is_empty() {
            return;
        }
        self.groups.push(group);
    }

    pub(crate) fn index(&mut self) {
        self.ascii_first.clear();
        self.other_first.clear();
        self.entries.clear();
        if self.groups.is_empty() {
            return;
        }
        let mut ascii_counts = [0u32; 128];
        let mut other_lists: HashMap<u16, Vec<(u32, u32)>> = HashMap::new();
        let mut ascii_total = 0usize;
        for (group_idx, group) in self.groups.iter().enumerate() {
            for (member_idx, letters) in group.iter().enumerate() {
                let first = letters[0];
                if first < 128 {
                    ascii_counts[usize::from(first)] += 1;
                    ascii_total += 1;
                } else {
                    other_lists
                        .entry(first)
                        .or_default()
                        .push((group_idx as u32, member_idx as u32));
                }
            }
        }
        if ascii_total > 0 {
            self.ascii_first.resize(128, Span::default());
            self.entries.resize(ascii_total, (0, 0));
            let mut pos = 0usize;
            for ch in 0..128 {
                let count = ascii_counts[ch] as usize;
                self.ascii_first[ch] = Span::new(pos, pos + count);
                ascii_counts[ch] = pos as u32;
                pos += count;
            }
            for (group_idx, group) in self.groups.iter().enumerate() {
                for (member_idx, letters) in group.iter().enumerate() {
                    let first = letters[0];
                    if first < 128 {
                        let slot = &mut ascii_counts[usize::from(first)];
                        self.entries[*slot as usize] = (group_idx as u32, member_idx as u32);
                        *slot += 1;
                    }
                }
            }
        }
        for (first, list) in other_lists {
            let start = self.entries.len();
            self.entries.extend_from_slice(&list);
            self.other_first
                .insert(first, Span::new(start, self.entries.len()));
        }
    }

    #[inline(always)]
    fn near(&self, letter: u16) -> &[(u32, u32)] {
        let span = if letter < 128 {
            match self.ascii_first.get(usize::from(letter)) {
                Some(&span) => span,
                None => return &[],
            }
        } else {
            match self.other_first.get(&letter) {
                Some(&span) => span,
                None => return &[],
            }
        };
        &self.entries[span.range()]
    }

    #[inline(always)]
    pub(crate) fn group(&self, index: u32) -> &[Vec<u16>] {
        &self.groups[index as usize]
    }

    #[inline(always)]
    pub(crate) fn push_matching(&self, word: &[u16], out: &mut Vec<(u32, u32)>) {
        let Some(&first) = word.first() else {
            return;
        };
        let near = self.near(first);
        if near.is_empty() {
            return;
        }
        for &(group_idx, member_idx) in near {
            let letters = &self.groups[group_idx as usize][member_idx as usize];
            if letters.len() == 1 || word[1..].starts_with(&letters[1..]) {
                out.push((group_idx, member_idx));
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn others<'a>(
        &'a self,
        word: &[u16],
    ) -> impl Iterator<Item = (usize, &'a [u16])> + use<'a> {
        let mut fitting = Vec::new();
        self.push_matching(word, &mut fitting);
        fitting.into_iter().flat_map(|(group_idx, member_idx)| {
            let group = &self.groups[group_idx as usize];
            let letters = &group[member_idx as usize];
            group
                .iter()
                .filter(move |other| *other != letters)
                .map(move |other| (letters.len(), other.as_slice()))
        })
    }
}
