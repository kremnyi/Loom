use super::{texts::opened, *};
use crate::desktop::text::tests as engine;
use loom_render::text::characters;

const UNREALIZED: u8 = 1;
const COVERED: &str = r##"Text(spans: [["text": "open "], ["text": "secret", "spoiler": true], ["text": " clear", "color": "#ff000000"], ["text": " end"]])"##;

struct Shown {
    page: Page,
    generation: i64,
    omitted: u8,
    pieces: Vec<(usize, String)>,
}

impl Shown {
    fn text(&self) -> String {
        self.pieces.iter().map(|piece| piece.1.as_str()).collect()
    }

    fn rects(&mut self, piece: usize, start: usize, length: usize) -> Vec<[f64; 4]> {
        let found = list(&[piece, start, length].map(|number| int(number as i64)));
        let reply = self.page.observe(&[text("findMarks"), int(self.generation), found, vec![0]]);
        let mut reader = Reader(&reply);
        if reader.count() == 0 {
            return Vec::new();
        }
        reader.count();
        (0..reader.count()).map(|_| std::array::from_fn(|_| reader.number())).collect()
    }
}

fn shown(content: &str, is_open: bool) -> Shown {
    engine::install_bundled();
    let mut page = opened(&format!("VStack(alignment: .leading) {{ {content} }}"), vec![0]);
    let texts = page.observe(&[text("findTexts"), list(&[]), flag(true)]).len() / 8;
    assert_eq!(texts, 1, "{content}");
    let reply = page.observe(&[text("findGlyphs"), vec![0], int(1 << 20), list(&[flag(is_open)])]);
    let mut reader = Reader(&reply);
    let (generation, omitted) = (reader.count() as i64, reader.byte());
    let pieces = (0..reader.count()).map(|_| (reader.count(), reader.text())).collect();
    Shown { page, generation, omitted, pieces }
}

#[test]
fn every_drawn_letter_has_its_place_in_a_text_that_the_page_reads() {
    let _guard = exclusive();
    for (line, drawn) in [
        ("plain text", "plain text"),
        ("Cafe\u{301} 👩‍👧 déjà", "Cafe\u{301} 👩‍👧 déjà"),
        ("שלום עולם", "םלוע םולש"),
        ("one שלום two", "one םולש two"),
        ("a  b ", "a  b"),
        ("office fix", "office fix"),
    ] {
        let mut shown = shown(&format!("Text(\"{line}\")"), false);
        assert_eq!((shown.omitted, shown.text().as_str()), (0, line));
        let [whole] = shown.rects(0, 0, line.encode_utf16().count())[..] else { panic!("{line}") };
        let mut unit = 0;
        let mut letters = Vec::new();
        for letter in characters(line) {
            let length = letter.encode_utf16().count();
            let places = shown.rects(0, unit, length);
            unit += length;
            let [rect] = places[..] else {
                assert!(places.is_empty() && letter == " " && unit == line.encode_utf16().count(), "{letter} of {line}");
                continue;
            };
            assert!(rect[2] > 0. && rect[1] == whole[1] && rect[3] == whole[3], "{letter} of {line}: {rect:?}");
            letters.push((rect, letter));
        }
        letters.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        assert_eq!(letters.iter().map(|letter| letter.1).collect::<String>(), drawn);
        letters.dedup_by(|next, letter| next.0 == letter.0);
        let mut edge = whole[0];
        for (rect, letter) in &letters {
            assert!((rect[0] - edge).abs() < 0.01, "{letter} of {line}: {rect:?} after {edge}");
            edge = rect[0] + rect[2];
        }
        assert!((edge - whole[0] - whole[2]).abs() < 0.01, "{line}: {edge} {whole:?}");
    }
}

#[test]
fn a_text_that_the_page_reads_keeps_its_lines_in_order_and_a_break_has_no_width() {
    let _guard = exclusive();
    let mut shown = shown("Text(\"one\\ntwo three four five\\nsix\").frame(width: 60)", false);
    assert_eq!(shown.text(), "one\ntwo three four five\nsix");
    let rows = shown.rects(0, 0, 27);
    assert!(rows.len() > 3 && rows.is_sorted_by(|a, b| a[1] < b[1]), "{rows:?}");
    assert_eq!(shown.rects(0, 0, 3), shown.rects(0, 0, 4));
    assert!(shown.rects(0, 3, 1).is_empty());
    assert_eq!(shown.rects(0, 0, 3)[0], rows[0]);
    assert_eq!(shown.rects(0, 24, 3)[0], rows[rows.len() - 1]);
}

#[test]
fn the_cut_part_of_a_text_is_not_found() {
    let _guard = exclusive();
    for (mode, has_start, has_end) in [("tail", true, false), ("head", false, true), ("middle", true, true)] {
        let found = shown(&format!("Text(\"start a very long hidden middle part end\").lineLimit(1).truncation(.{mode}).frame(width: 110)"), false).text();
        assert!(!found.contains("hidden middle"), "{mode}: {found}");
        assert_eq!((found.starts_with("start"), found.ends_with("end")), (has_start, has_end), "{mode}: {found}");
    }
    let found = shown("Text(\"first\\nsecond\\nthird\").lineLimit(2).frame(width: 300)", false).text();
    assert!(found.starts_with("first\nse"), "{found}");
}

#[test]
fn covered_and_clear_text_is_not_found_until_it_opens() {
    let _guard = exclusive();
    let covered = shown(COVERED, false);
    assert_eq!(covered.pieces, [(0, "open ".into()), (17, " end".into())]);
    assert_eq!(shown(COVERED, true).text(), "open secret end");
    for clear in ["Text(\"\").frame(width: 40, height: 40)", "Text(\"needle\").foreground(\"#00000000\")"] {
        let found = shown(clear, false);
        assert_eq!((found.omitted, found.pieces), (0, vec![]), "{clear}");
    }
    let needle = shown("Text(\"needle\").foreground(\"#000000ff\")", false);
    assert_ne!(needle.omitted, UNREALIZED);
    assert_eq!(needle.text(), "needle");
}

#[test]
fn letters_to_find_move_with_the_indent_of_the_first_line() {
    let _guard = exclusive();
    let letters = |indent: &str| {
        let words = "one two three four five six seven eight nine ten";
        let mut shown = shown(&format!("Text(\"{words}\"){indent}.frame(width: 220, alignment: .leading)"), false);
        let first = shown.rects(0, 0, 1)[0];
        (0..words.len()).filter_map(|unit| shown.rects(0, unit, 1).first().copied()).map(|rect| (rect, rect[1] == first[1])).collect::<Vec<_>>()
    };
    let (plain, indented) = (letters(""), letters(".firstLineIndent(39)"));
    assert!((indented[0].0[0] - plain[0].0[0] - 39.).abs() < 0.01);
    let second = |letters: &[([f64; 4], bool)]| letters.iter().find(|letter| !letter.1).unwrap().0;
    assert!((second(&indented)[0] - second(&plain)[0]).abs() < 0.01);
}
