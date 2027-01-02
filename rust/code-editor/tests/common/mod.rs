#![allow(dead_code)]

/// SplitMix64, so a seed names one script of edits.
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from `low` to `high`, both included.
    pub fn range(&mut self, low: usize, high: usize) -> usize {
        low + (self.next() % (high - low + 1) as u64) as usize
    }

    pub fn flip(&mut self) -> bool {
        self.next() & 1 == 1
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.range(0, items.len() - 1)]
    }
}

pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub const LOOM: &str = "import ui\nstate total = 1\nstate name = \"a\"\n\ncomponent Card(title, note) {\n    VStack(spacing: 5%) {\n        Text(\"\\(title) of \\(total + 1)\").color(\"#FF8800\").padding(4.5)\n        ui.card(total, $name).padding(true) // total and name\n        /* note\n           over lines */\n        Text(\"漢字 \\\"quoted\\\" 👩‍👩‍👧 e\u{301}\").font(.body)\n    }\n}\nlet שלום = [total, 1_000, .left]\n";
pub const LOOM_PARTS: [&str; 39] = [
    "a", "total", "name", " ", "\t", "\"", "\"\"\"", "/*", "*/", "//", "\\", "\\(", "(", ")", "{", "}", ".", "$", "5%", "#", "\n", "\r\n", "\r",
    "state ", "state\n", "state a", "ui.", ";", "漢", "👩‍👩‍👧", "\u{301}", "e\u{301}", "שלום", "السلام", "1.5", "\u{2028}",
    "\n\nstate total\n\n", "Text(\"x\")\nstate b = 2\n// c\n", "x",
];

pub fn swift_loom_parts() -> &'static [&'static str] {
    LOOM_PARTS.strip_suffix(&["x"]).unwrap()
}
