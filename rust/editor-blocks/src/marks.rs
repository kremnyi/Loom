//! The table behind `Run::number`: what a person chose, and the number that stands for it in one open editor.
//! Equal marks have one number, and 0 is plain text. The rules of the editor are derived here, so whoever
//! adds a mark gives its meaning only.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use loom_runtime::controls::numbers::{Attribute, Look};

use crate::wire::{Writer, write_mark};
use crate::{Block, Color, Kind, Numbers, Run};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub inline_code: bool,
    pub spoiler: bool,
    pub font_family: Option<String>,
    pub font_size: Option<f64>,
    pub foreground: Option<Color>,
    pub highlight: Option<Color>,
    pub link: Option<String>,
    pub baseline_offset: Option<f64>,
    /// The run with this mark is one object.
    pub atom: Option<Atom>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Atom {
    Emoji {
        id: String,
        instance: String,
        alternative: Option<String>,
    },
    /// The LaTeX source.
    Formula(String),
    Button(Box<Button>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    /// Their numbers are of the same table.
    pub label: Vec<Run>,
    pub action: ButtonAction,
    pub color: Option<ButtonColor>,
    pub is_link: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ButtonAction {
    Url(String),
    CopyText(String),
    UserProfile(i64),
    Disabled,
    Unsupported { kind: String, payload: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonColor {
    Primary,
    Danger,
    Success,
}

pub trait NumberOf {
    fn number_of(&mut self, mark: &Mark) -> u32;
}

pub trait MeaningOf {
    fn meaning_of(&self, number: u32) -> Option<&Mark>;
}

struct Entry {
    mark: Arc<Mark>,
    key: Vec<u8>,
    attribute: Attribute,
}

#[derive(Default)]
pub struct Marks {
    entries: HashMap<u32, Entry>,
    numbers: HashMap<Vec<u8>, u32>,
    links: HashMap<String, u32>,
    last: u32,
    last_link: u32,
    last_instance: u64,
    /// Added since the editor's rules were last told of them, each after the numbers it points to.
    new: Vec<u32>,
    /// What the app was given the meaning of.
    told: HashSet<u32>,
}

/// What an answer says about the table.
pub(crate) struct Told {
    pub defined: Vec<u32>,
    pub freed: Vec<u32>,
}

impl NumberOf for Marks {
    fn number_of(&mut self, mark: &Mark) -> u32 {
        if *mark == Mark::default() {
            return 0;
        }
        let mut key = Writer::default();
        write_mark(&mut key, mark);
        let key = key.0;
        if let Some(&number) = self.numbers.get(&key) {
            return number;
        }
        let next = mark.atom.is_some().then(|| self.number_of(&Mark { atom: None, ..mark.clone() }));
        let without_link = mark.link.is_some().then(|| self.number_of(&Mark { link: None, ..mark.clone() }));
        let link = mark.link.as_ref().map_or(0, |link| {
            let last = &mut self.last_link;
            *self.links.entry(link.clone()).or_insert_with(|| {
                *last += 1;
                *last
            })
        });
        self.last += 1;
        let number = self.last;
        let attribute = Attribute {
            indivisible: mark.atom.is_some(),
            code: mark.inline_code,
            link,
            next: next.unwrap_or(number),
            without_link: without_link.unwrap_or(number),
        };
        self.numbers.insert(key.clone(), number);
        self.entries.insert(number, Entry { mark: Arc::new(mark.clone()), key, attribute });
        self.new.push(number);
        number
    }
}

impl MeaningOf for Marks {
    fn meaning_of(&self, number: u32) -> Option<&Mark> {
        self.entries.get(&number).map(|entry| entry.mark.as_ref())
    }
}

fn for_each_number(blocks: &mut [Block], change: &mut impl FnMut(&mut u32)) {
    let of = |runs: &mut Vec<Run>, change: &mut dyn FnMut(&mut u32)| {
        runs.iter_mut().for_each(|run| change(&mut run.number));
    };
    for block in blocks {
        match &mut block.kind {
            Kind::Paragraph(paragraph) => of(&mut paragraph.runs, change),
            Kind::Code { runs, .. } => of(runs, change),
            Kind::PullQuote { runs, author } => {
                of(runs, change);
                of(author, change);
            }
            Kind::Media(media) => of(&mut media.caption, change),
            Kind::Group(group) => of(&mut group.caption, change),
            Kind::Buttons { buttons, .. } => buttons.iter_mut().for_each(&mut *change),
            Kind::Quote { children, .. } | Kind::Details { children, .. } => for_each_number(children, change),
            Kind::Table(table) => {
                let cells = table.rows.iter_mut().flat_map(|row| &mut row.cells);
                cells.for_each(|cell| for_each_number(&mut cell.blocks, change));
            }
        }
    }
}

impl Marks {
    /// Each emoji of pasted blocks is an object of its own, also in a button's label: it gets an instance that
    /// no mark of the table has.
    pub(crate) fn renew_emoji(&mut self, blocks: &mut [Block]) {
        let instance = |entry: &Entry| match &entry.mark.atom {
            Some(Atom::Emoji { instance, .. }) => Some(instance.clone()),
            _ => None,
        };
        let mut taken: HashSet<String> = self.entries.values().filter_map(instance).collect();
        for_each_number(blocks, &mut |number| {
            let Some(mark) = self.meaning_of(*number) else { return };
            let mut mark = mark.clone();
            match &mut mark.atom {
                Some(Atom::Emoji { instance, .. }) => *instance = self.fresh_instance(&mut taken),
                Some(Atom::Button(button)) => {
                    for run in &mut button.label {
                        let Some(mut inner) = self.meaning_of(run.number).cloned() else { continue };
                        if let Some(Atom::Emoji { instance, .. }) = &mut inner.atom {
                            *instance = self.fresh_instance(&mut taken);
                            run.number = self.number_of(&inner);
                        }
                    }
                }
                _ => return,
            }
            *number = self.number_of(&mark);
        });
    }

    /// For each of these numbers with a font family or size of its own, the number of the mark without them.
    pub(crate) fn without_fonts(&mut self, numbers: impl Iterator<Item = u32>) -> HashMap<u32, u32> {
        let mut plain = HashMap::new();
        for number in numbers {
            let Some(mark) = self.meaning_of(number) else { continue };
            if mark.font_family.is_some() || mark.font_size.is_some() {
                let mark = Mark { font_family: None, font_size: None, ..mark.clone() };
                plain.insert(number, self.number_of(&mark));
            }
        }
        plain
    }

    fn fresh_instance(&mut self, taken: &mut HashSet<String>) -> String {
        loop {
            self.last_instance += 1;
            let instance = format!("pasted{}", self.last_instance);
            if taken.insert(instance.clone()) {
                return instance;
            }
        }
    }

    /// Gives the editor's rules the marks added since the last call.
    pub(crate) fn publish(&mut self, numbers: &mut Numbers) {
        for number in std::mem::take(&mut self.new) {
            if let Some(entry) = self.entries.get(&number) {
                numbers.register_look(number, entry.attribute, Look::default());
            }
        }
    }

    /// Drops every mark that none of `held` is, points to or has in a button's label.
    pub(crate) fn keep(&mut self, mut held: HashSet<u32>, numbers: &mut Numbers) -> Told {
        let mut pointed: Vec<u32> = held.iter().copied().collect();
        while let Some(number) = pointed.pop() {
            let Some(entry) = self.entries.get(&number) else { continue };
            let label = match &entry.mark.atom {
                Some(Atom::Button(button)) => button.label.as_slice(),
                _ => &[],
            };
            let targets = [entry.attribute.next, entry.attribute.without_link];
            for number in label.iter().map(|run| run.number).chain(targets) {
                if held.insert(number) {
                    pointed.push(number);
                }
            }
        }
        held.retain(|number| self.entries.contains_key(number));
        let gone: Vec<u32> = self.entries.keys().copied().filter(|number| !held.contains(number)).collect();
        for &number in &gone {
            if let Some(entry) = self.entries.remove(&number) {
                self.numbers.remove(&entry.key);
            }
            numbers.remove(number);
        }
        let used: HashSet<u32> = self.entries.values().map(|entry| entry.attribute.link).collect();
        self.links.retain(|_, link| used.contains(link));
        let mut defined: Vec<u32> = held.difference(&self.told).copied().collect();
        let mut freed: Vec<u32> = self.told.difference(&held).copied().collect();
        defined.sort_unstable();
        freed.sort_unstable();
        self.told = held;
        Told { defined, freed }
    }
}
