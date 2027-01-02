use super::*;

fn word(out: &mut Vec<u8>, word: u32) {
    out.extend(word.to_le_bytes());
}

fn text(out: &mut Vec<u8>, text: &str) {
    word(out, text.len() as u32);
    out.extend(text.as_bytes());
}

/// A list of one paragraph of plain text.
fn paragraphs(out: &mut Vec<u8>, id: &str, letters: &str) {
    word(out, 1);
    text(out, id);
    out.extend([0, 6, 0]);
    [0f64, 0., 0., 0., 1.].iter().for_each(|number| out.extend(number.to_le_bytes()));
    out.push(0);
    word(out, 1);
    text(out, letters);
    word(out, 0);
}

fn command(tag: u8, fields: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut packet = vec![0];
    word(&mut packet, 0);
    word(&mut packet, 0);
    packet.push(tag);
    fields(&mut packet);
    packet
}

fn taken(answer: LoomBridgeAnswer) -> Vec<u8> {
    assert_eq!(answer.state, DONE);
    let mut bytes = vec![0; answer.length];
    assert!(loom_bridge_read(answer.id, bytes.as_mut_ptr(), bytes.len()));
    assert!(loom_bridge_free(answer.id));
    bytes
}

fn lay(editor: u64, packet: &[u8]) -> Vec<u8> {
    taken(loom_editor_lay(editor, packet.as_ptr(), packet.len()))
}

fn holds(answer: &[u8], part: &[u8]) -> bool {
    answer.windows(part.len()).any(|window| window == part)
}

#[test]
fn a_block_editor_opens_types_undoes_pastes_and_is_freed() {
    let mut opening = vec![2];
    word(&mut opening, 0);
    opening.push(0);
    paragraphs(&mut opening, "p", "ab");
    let opened = loom_editor_open(0, opening.as_ptr(), opening.len());
    assert_eq!((opened.state, opened.length), (DONE, 0));
    let editor = opened.id;
    let whole = lay(editor, &[3, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert!(holds(&whole, b"ab"));
    let select = command(0, |out| {
        word(out, 2);
        word(out, 2);
    });
    lay(editor, &select);
    let typed = lay(editor, &command(1, |out| text(out, "xy")));
    assert!(holds(&typed, b"\x02\0\0\0xy\0\0\0\0") && !holds(&typed, b"ab"));
    let undone = lay(editor, &command(63, |_| {}));
    assert!(!holds(&undone, b"xy"));
    let pasted = lay(editor, &command(60, |out| {
        paragraphs(out, "q", "new words");
        word(out, 0);
    }));
    assert!(holds(&pasted, b"new words"));
    let refused = loom_editor_lay(editor, [0, 9].as_ptr(), 2);
    assert_eq!((refused.state, refused.id), (REFUSED, 0));
    assert!(loom_bridge_free(editor));
    assert!(!loom_bridge_free(editor));
    assert_ne!(loom_editor_lay(editor, select.as_ptr(), select.len()).state, DONE);
    for broken in 1..opening.len() {
        assert_eq!(loom_editor_open(0, opening.as_ptr(), broken).id, 0, "cut at {broken}");
    }
}
