//! What the tests of the box classes of the app's Swift editor ask, asked of the layout and the editor.

mod layout_fake;

use layout_fake::{Fake, metrics, number};
use loom_editor_blocks::{
    button_row::ButtonRow,
    layout::{Content, Layout, Metrics},
    *,
};
use loom_runtime::{controls::Point, model::Frame};

const RECORDED: &str = include_str!("layout.txt");
const LINE: f64 = 19.5;
const OBJECT: &str = "\u{fffc}";

fn line(tag: &str) -> &'static str {
    RECORDED.lines().find_map(|line| line.strip_prefix(tag)?.strip_prefix(' ')).expect("a header")
}

fn setup() -> (Metrics, Fake) {
    let numbers = |tag| line(tag).split(' ').map(number).collect();
    let fake = Fake { chars: numbers("chars"), lines: numbers("lines"), ..Fake::default() };
    (metrics(line("metrics"), line("root"), line("nested")), fake)
}

fn block(id: &str, kind: Kind) -> Block {
    Block { id: BlockId(id.into()), kind }
}

fn styled(id: &str, text: &str, style: Style) -> Block {
    let runs = vec![Run { text: text.into(), number: 0 }];
    block(id, Kind::Paragraph(Paragraph { style, runs, ..Paragraph::default() }))
}

fn paragraph(id: &str, text: &str) -> Block {
    styled(id, text, Style::Body)
}

fn bullet(id: &str, text: &str) -> Block {
    let list = Some(List { marker: Marker::Bullet, level: 0, checked: None });
    let runs = vec![Run { text: text.into(), number: 0 }];
    block(id, Kind::Paragraph(Paragraph { list, runs, ..Paragraph::default() }))
}

fn row(id: &str, buttons: &[u32]) -> Block {
    block(id, Kind::Buttons { buttons: buttons.to_vec(), alignment: ButtonAlignment::Justify })
}

fn code(id: &str, language: Option<&str>, text: &str) -> Block {
    let runs = vec![Run { text: text.into(), number: 0 }];
    block(id, Kind::Code { language: language.map(String::from), runs })
}

fn quote(id: &str, children: Vec<Block>) -> Block {
    block(id, Kind::Quote { children, collapsed: false })
}

fn picture(id: &str) -> Block {
    let media = Media {
        kind: MediaKind::Image,
        media_id: "x".into(),
        display_width: None,
        height: None,
        caption: Vec::new(),
        spoiler: false,
    };
    block(id, Kind::Media(media))
}

fn table(widths: &[f64], rows: &[&[&str]], height: Option<f64>, vertical_alignment: VerticalAlignment) -> Block {
    let rows = rows.iter().enumerate().map(|(index, cells)| {
        let cells = cells.iter().enumerate().map(|(column, text)| {
            let id = format!("c{index}{column}");
            Cell {
                blocks: vec![paragraph(&format!("{id}p"), text)],
                id: BlockId(id),
                background: None,
                alignment: Alignment::Natural,
                vertical_alignment,
                header: false,
                column_span: 1,
                row_span: 1,
            }
        });
        Row { id: BlockId(format!("r{index}")), height, cells: cells.collect() }
    });
    let table = Table { column_widths: widths.to_vec(), rows: rows.collect(), compact: false, bordered: true };
    block("table", Kind::Table(table))
}

struct Page {
    document: Document,
    layout: Layout,
    fake: Fake,
}

/// A page whose blocks are `width` wide.
fn page(blocks: Vec<Block>, width: f64) -> Page {
    let (metrics, mut fake) = setup();
    fake.buttons = vec![(1, 0, false); 4];
    let document = Document { blocks, direction: Direction::Auto };
    let mut layout = Layout::default();
    layout.update(&document, &[], &metrics, width + metrics.page_margin * 2., false, &mut fake);
    Page { document, layout, fake }
}

impl Page {
    /// Frame, first position, size and the top of the text of every shown block.
    fn placed(&self) -> Vec<(Frame, usize, usize, f64)> {
        let mut all = Vec::new();
        self.layout.visit(&mut |block| {
            let text_y = match block.node.content {
                Content::Paragraph { text_y, .. } => text_y,
                _ => 0.,
            };
            all.push((block.frame, block.start, block.node.size, text_y));
        });
        all
    }

    fn closest(&mut self, x: f64, y: f64) -> usize {
        self.layout.closest_position(&self.document, Point { x, y }, &mut self.fake)
    }
}

fn near(left: f64, right: f64) -> bool {
    (left - right).abs() <= 0.5
}

#[test]
fn blocks_are_stacked_from_the_origin_and_count_from_their_base() {
    let (metrics, _) = setup();
    let blocks = [paragraph("a", "One"), paragraph("b", "Two")];
    assert_eq!(blocks.iter().map(Block::node_size).sum::<usize>(), 10);
    let stack = |base| {
        let origin = Point { x: 10., y: 20. };
        let heights = [LINE, LINE].into_iter();
        let placed = BlockPlacement::stack(&blocks, base, origin, 300., &metrics.spacing, heights);
        placed.expect("one height for each block").collect::<Vec<_>>()
    };
    let placed = stack(0);
    assert_eq!((placed[0].start, placed[1].start), (1, 6));
    assert!(near(placed[0].frame.x, 10.) && near(placed[0].frame.y, 20.));
    assert!(near(placed[1].frame.y, placed[0].frame.y + placed[0].frame.height));
    assert!(placed[1].frame.y + placed[1].frame.height - 20. > 0.);
    assert_eq!(stack(100)[0].start, 101);
}

#[test]
fn list_items_touch_and_paragraphs_keep_eight_between_their_texts() {
    let text_tops = |blocks: Vec<Block>| {
        let placed = page(blocks, 300.).placed();
        [placed[0].0.y + placed[0].3, placed[1].0.y + placed[1].3]
    };
    let [first, second] = text_tops(vec![bullet("a", "Item"), bullet("b", "Item")]);
    assert!((second - first - LINE).abs() <= 1.);
    let [first, second] = text_tops(vec![bullet("a", "Item"), paragraph("b", "Plain")]);
    assert!(second - first > LINE + 10.);
    let (_, fake) = setup();
    for (one, two) in [(Style::Body, Style::Body), (Style::Heading1, Style::Heading2)] {
        let [first, second] = text_tops(vec![styled("a", "One", one), styled("b", "Two", two)]);
        assert!(near(second - (first + fake.lines[one as usize]), 8.), "{one:?}");
    }
}

#[test]
fn a_paragraph_keeps_more_room_beside_a_quote_and_a_table() {
    let grid = table(&[100., 100.], &[&["", ""]], None, VerticalAlignment::Top);
    for middle in [quote("q", vec![paragraph("qc", "q")]), grid] {
        let page = page(vec![paragraph("above", "x"), middle, paragraph("below", "x")], 300.);
        let placed = page.placed();
        let (above, below) = (placed[0], *placed.last().expect("below"));
        assert!(above.0.height - above.3 - LINE > 8.);
        assert!(below.3 > 8.);
        assert!(near(above.3, 8.));
    }
}

#[test]
fn the_visible_blocks_are_the_ones_that_reach_into_the_viewport() {
    let blocks = (0..30).map(|i| match i {
        3 => quote("quote", vec![paragraph("q3", "Quoted 3")]),
        4 | 5 => bullet(&format!("l{i}"), &format!("Bullet {i}")),
        6 => code("c6", Some("swift"), "let x = 6"),
        _ => paragraph(&format!("p{i}"), &format!("Paragraph {i} quick brown fox jumps over the lazy dog.")),
    });
    let page = page(blocks.collect(), 288.);
    let visible = page.layout.visible(0., 240.);
    assert!(visible.len() > 0 && visible.len() < 30);
    let mut frames = Vec::new();
    page.layout.visit(&mut |block| {
        if block.node.id.0 != "q3" {
            frames.push(block.frame);
        }
    });
    assert_eq!(frames.len(), 30);
    for (index, frame) in frames.iter().enumerate() {
        let shown = frame.y + frame.height >= 0. && frame.y <= 240.;
        assert_eq!(visible.contains(&index), shown, "{index}");
    }
}

#[test]
fn an_empty_paragraph_and_bullet_reserve_the_line_of_a_typed_one() {
    for make in [paragraph as fn(&str, &str) -> Block, bullet] {
        let heights = ["", "x"].map(|text| page(vec![make("e", text)], 300.).placed()[0].0.height);
        assert!(near(heights[0], heights[1]), "{heights:?}");
    }
}

#[test]
fn an_empty_cell_is_as_high_as_a_filled_one() {
    let grid = table(&[120., 120.], &[&["", "Beta"], &["", ""]], None, VerticalAlignment::Top);
    let placed = page(vec![grid], 288.).placed();
    let heights: Vec<f64> = placed[1..].iter().map(|cell| cell.0.height).collect();
    assert_eq!(heights.len(), 4);
    for empty in [heights[0], heights[2], heights[3]] {
        assert!((empty - heights[1]).abs() <= 1. && empty > 20., "{heights:?}");
    }
}

#[test]
fn a_taller_row_with_a_bottom_cell_moves_its_text_down_and_a_narrow_page_scrolls() {
    let top = |height, alignment| {
        let grid = table(&[100., 100.], &[&["H1", "H2"], &["a", "b2"]], height, alignment);
        page(vec![grid], 288.).placed()[4].0.y
    };
    assert!(top(Some(80.), VerticalAlignment::Bottom) > top(None, VerticalAlignment::Top));
    let grid = table(&[100., 100.], &[&["H1", "H2"]], None, VerticalAlignment::Top);
    let narrow = page(vec![grid], 148.);
    assert!(narrow.layout.tables()[0].1.columns().overflows());
}

#[test]
fn a_button_row_has_no_text_and_takes_points_to_its_buttons() {
    let empty = page(vec![row("r", &[])], 300.);
    assert_eq!((empty.placed()[0].2, empty.placed()[0].0.height), (3, 32.));
    for (before, start) in [(None, 1), (Some("abcdefg"), 10)] {
        let blocks = before.map(|text| paragraph("p", text)).into_iter().chain([row("r", &[0, 1])]);
        let mut page = page(blocks.collect(), 300.);
        let (frame, found, size, _) = *page.placed().last().expect("the row");
        assert_eq!((found, size), (start, 4));
        assert!(page.document.regions().iter().all(|region| region.id.0 != "r"));
        let mut second = Frame { x: 0., y: 0., width: 0., height: 0. };
        page.layout.visit(&mut |block| {
            if let Content::Buttons { pills, .. } = &block.node.content {
                second = pills[1];
            }
        });
        let (x, y) = (frame.x + second.x + second.width / 2., frame.y + second.y + second.height / 2.);
        assert_eq!(page.closest(x, y), start + 2);
        let above = if before.is_none() { -50. } else { frame.y };
        assert_eq!(page.closest(-50., above), start + 1);
    }
}

#[test]
fn button_rows_stack_eight_apart() {
    let blocks = vec![paragraph("p", "Hi"), row("r1", &[0, 1]), row("r2", &[2, 3])];
    let placed = page(blocks, 368.).placed();
    assert!(near(placed[2].0.y - (placed[1].0.y + placed[1].0.height), 8.));
}

fn editor(blocks: Vec<Block>, caret: usize) -> Editor {
    let mut numbers = Numbers::default();
    for number in [7, 8] {
        let atom = Attribute { indivisible: true, next: 0, without_link: number, ..Attribute::default() };
        numbers.register(number, atom);
    }
    let mut editor = Editor::new(numbers, Document { blocks, direction: Direction::Auto });
    select(&mut editor, caret, caret);
    editor
}

fn select(editor: &mut Editor, anchor: usize, head: usize) {
    editor.execute(Command::Select { anchor, head });
}

fn texts(editor: &Editor) -> Vec<String> {
    let words = editor.document().blocks.iter().map(|block| match &block.kind {
        Kind::Paragraph(paragraph) => paragraph.runs.iter().map(|run| run.text.as_str()).collect(),
        Kind::Code { runs, .. } => runs.iter().map(|run| run.text.as_str()).collect(),
        Kind::Buttons { buttons, .. } => format!("buttons{}", buttons.len()),
        Kind::Table(_) => "table".into(),
        _ => "other".into(),
    });
    words.collect()
}

fn buttons(editor: &Editor) -> (Vec<u32>, ButtonAlignment) {
    let found = editor.document().blocks.iter().find_map(|block| match &block.kind {
        Kind::Buttons { buttons, alignment } => Some((buttons.clone(), *alignment)),
        _ => None,
    });
    found.expect("a row")
}

#[test]
fn a_paragraph_has_two_places_more_than_its_text() {
    let document = Document { blocks: vec![paragraph("p", "Hello")], direction: Direction::Auto };
    let region = document.regions()[0];
    assert_eq!((region.start, region.length, document.blocks[0].node_size()), (1, 5, 7));
    assert_eq!(document.node_starts().next().map(|(start, _)| start), Some(1));
}

#[test]
fn deleting_the_only_button_leaves_a_paragraph_to_type_in() {
    let mut editor = editor(vec![row("r", &[0])], 2);
    editor.execute(Command::DeleteBackward);
    assert_eq!(texts(&editor), [""]);
    editor.execute(Command::InsertText("x".into()));
    assert_eq!(texts(&editor), ["x"]);
}

#[test]
fn left_and_right_step_through_the_buttons_of_two_rows() {
    let blocks = vec![paragraph("p1", "Hi"), row("r1", &[0, 1]), row("r2", &[2, 3]), paragraph("p2", "Yo")];
    let mut editor = editor(blocks, 0);
    let stops = [3, 6, 7, 10, 11, 13];
    for pair in stops.windows(2) {
        for (from, movement, to) in [(pair[0], Movement::Right, pair[1]), (pair[1], Movement::Left, pair[0])] {
            select(&mut editor, from, from);
            editor.execute(Command::Move { movement, extending: false });
            assert_eq!(editor.selection(), (to, to), "{movement:?} from {from}");
        }
    }
}

#[test]
fn right_goes_from_a_button_into_the_place_before_a_picture_and_left_returns() {
    let mut editor = editor(vec![paragraph("p", "Hi"), row("r", &[0]), picture("img")], 6);
    editor.execute(Command::Move { movement: Movement::Right, extending: false });
    assert_eq!(editor.selection(), (8, 8));
    editor.execute(Command::Move { movement: Movement::Left, extending: false });
    assert_eq!(editor.selection(), (6, 6));
    editor.execute(Command::DeleteBackward);
    assert_eq!(texts(&editor), ["Hi", "other"]);
}

#[test]
fn a_button_row_takes_the_place_of_an_empty_paragraph() {
    for number in [0, 7] {
        let mut editor = editor(vec![paragraph("p", "")], 1);
        editor.execute(Command::InsertButtonRow(number));
        assert_eq!(texts(&editor), ["buttons1"]);
        assert_eq!(buttons(&editor), (vec![number], ButtonAlignment::Justify));
        assert_eq!(editor.selection(), (2, 2));
    }
}

#[test]
fn code_takes_no_button_row_and_no_button() {
    let mut editor = editor(vec![code("c", None, "let x = 1")], 0);
    let start = editor.document().regions()[1].start;
    for (anchor, head) in [(start + 3, start + 3), (start + 4, start + 5)] {
        select(&mut editor, anchor, head);
        assert!(!editor.allows(Offer::ButtonRow));
        assert!(!editor.allows(Offer::InlineButton));
        editor.execute(Command::InsertInlineButton(7));
        assert_eq!(texts(&editor), ["let x = 1"]);
    }
}

#[test]
fn a_cell_takes_no_button_row() {
    let grid = table(&[120.], &[&["T"]], None, VerticalAlignment::Top);
    let mut editor = editor(vec![grid], 0);
    let start = editor.document().regions()[0].start;
    select(&mut editor, start, start);
    assert!(!editor.allows(Offer::ButtonRow));
    editor.execute(Command::InsertButtonRow(0));
    assert_eq!(texts(&editor), ["table"]);
}

#[test]
fn a_button_in_a_text_is_put_replaced_and_removed() {
    let mut editor = editor(vec![paragraph("p", "Click here please")], 0);
    let start = editor.document().regions()[0].start;
    select(&mut editor, start + 6, start + 10);
    editor.execute(Command::InsertInlineButton(7));
    assert_eq!(texts(&editor), [format!("Click {OBJECT} please")]);
    let at = editor.selection().1 - 1;
    assert_eq!(editor.number_at(at), Some(7));
    editor.execute(Command::ReplaceAtom { at, number: Some(8) });
    assert_eq!(editor.number_at(at), Some(8));
    editor.execute(Command::ReplaceAtom { at, number: None });
    assert_eq!(texts(&editor), ["Click  please"]);
    select(&mut editor, start + 5, start + 5);
    assert!(editor.allows(Offer::InlineButton));
    editor.execute(Command::InsertInlineButton(7));
    assert_eq!(editor.number_at(start + 5), Some(7));
}

#[test]
fn return_and_typing_on_a_button_row_open_a_paragraph_under_it() {
    let mut editor = editor(vec![paragraph("p", "Hi"), row("row", &[0])], 1);
    let id = BlockId("row".into());
    editor.execute(Command::AppendButton { row: id.clone(), button: 1 });
    assert_eq!(buttons(&editor).0, [0, 1]);
    editor.execute(Command::AlignButtons { row: id.clone(), alignment: ButtonAlignment::Center });
    assert_eq!(buttons(&editor).1, ButtonAlignment::Center);
    let on_row = 6;
    select(&mut editor, on_row, on_row);
    editor.execute(Command::InsertNewline);
    assert_eq!(texts(&editor), ["Hi", "buttons2", ""]);
    select(&mut editor, on_row, on_row);
    editor.execute(Command::InsertText("x".into()));
    assert_eq!(texts(&editor)[..3], ["Hi", "buttons2", "x"]);
    editor.execute(Command::DeleteButtonRow(id));
    assert!(!editor.document().blocks.iter().any(|block| matches!(block.kind, Kind::Buttons { .. })));
}

fn pack(
    widths: usize,
    label: usize,
    alignment: ButtonAlignment,
    width: f64,
    is_rtl: bool,
) -> loom_editor_blocks::button_row::Packed<(f64, f64)> {
    use loom_editor_blocks::button_row::{Fit, Style};
    let row = ButtonRow { height: 32., spacing: 6., limit: 8, padding: 7., minimum_padding: 6. };
    row.pack(
        widths,
        alignment,
        width,
        is_rtl,
        |_| Style { is_link: false, badge_reserve: 28. },
        |_, available, padding| {
            let wanted = label as f64 * 7.25 + 2. * padding;
            let fitted = wanted.min(available);
            Fit { attachment: (fitted, padding), width: fitted, truncated: wanted > available }
        },
    )
}

#[test]
fn justified_buttons_share_the_width_and_wrap_after_eight() {
    use ButtonAlignment::Justify;
    assert!(pack(0, 1, Justify, 300., false).frames.is_empty());
    assert!(pack(1, 1, Justify, 0., false).frames.is_empty());
    let three = pack(3, 1, Justify, 306., false);
    let expected = (306. - 6. * 2.) / 3.;
    assert_eq!((three.frames.len(), three.total_height), (3, 32.));
    assert!(near(three.frames[1].x, expected + 6.));
    assert!(three.frames.iter().all(|frame| near(frame.width, expected) && frame.height == 32.));
    let nine = pack(9, 2, Justify, 400., false);
    assert_eq!((nine.frames[8].y, nine.total_height), (32. + 6., 32. * 2. + 6.));
    assert!(near(nine.frames[8].width, 400.));
    assert!(pack(8, 2, Justify, 24., false).frames.iter().all(|frame| frame.x + frame.width <= 24.5));
}

#[test]
fn aligned_buttons_are_as_wide_as_their_labels_and_badges() {
    use ButtonAlignment::{Center, Left};
    let two = pack(2, 1, Center, 400., false);
    let row = two.frames[0].width + 6. + two.frames[1].width;
    assert!(near(two.frames[0].x, (400. - row) / 2.));
    let (label, padding) = two.attachments[0];
    assert!(near(two.frames[0].width, label + (28. - padding).max(0.) * 2.));
    let (left, mirrored) = (pack(2, 6, Left, 400., false), pack(2, 6, Left, 400., true));
    assert!(left.frames[0].x < left.frames[1].x);
    assert!(mirrored.frames[0].x > mirrored.frames[1].x);
    assert!(near(mirrored.frames[0].x + mirrored.frames[0].width, 400.));
}

#[test]
fn a_label_too_long_for_its_button_gets_the_smallest_padding() {
    let long = pack(1, 40, ButtonAlignment::Justify, 120., false);
    assert_eq!(long.attachments[0].1, 6.);
}
