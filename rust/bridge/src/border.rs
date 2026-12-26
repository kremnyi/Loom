#![allow(unsafe_code)]

use crate::{
    DONE, FAILED, FAILED_ANSWER, LoomBridgeAnswer, REFUSED, find, free, read, spelling, wire_bytes,
};
use std::{
    mem::forget,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::NonNull,
    slice,
};

trait Number: Copy {}

macro_rules! numbers {
    ($($number:ty)*) => { $(impl Number for $number {})* };
}

numbers!(u8 u16 u32 u64 i8 i16 i32 i64 f32 f64);

fn guard<R>(failed: R, work: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|payload| {
        forget(payload);
        failed
    })
}

fn is_whole<T>(data: *const T, length: usize) -> bool {
    !data.is_null() && data.is_aligned() && length <= isize::MAX as usize / size_of::<T>()
}

fn lend<T: Number, R>(data: *const T, length: usize, work: impl FnOnce(Option<&[T]>) -> R) -> R {
    if length == 0 {
        work((!data.is_null()).then_some(&[]))
    } else {
        work(is_whole(data, length).then(|| unsafe { slice::from_raw_parts(data, length) }))
    }
}

fn lend_mut<T: Number, R>(
    data: *mut T,
    length: usize,
    work: impl FnOnce(Option<&mut [T]>) -> R,
) -> R {
    if length == 0 {
        work((!data.is_null()).then_some(&mut []))
    } else {
        work(is_whole(data, length).then(|| unsafe {
            data.write_bytes(0, length);
            slice::from_raw_parts_mut(data, length)
        }))
    }
}

fn overlaps<I, O>(input: *const I, count: usize, output: *mut O, length: usize) -> bool {
    let end = |start: usize, count: usize, size| start.saturating_add(count.saturating_mul(size));
    let ends =
        end(input.addr(), count, size_of::<I>()).min(end(output.addr(), length, size_of::<O>()));
    input.addr().max(output.addr()) < ends
}

fn fill<I: Number, O: Number>(
    input: *const I,
    count: usize,
    output: *mut O,
    length: usize,
    work: impl FnOnce(&[I], &mut [O]) -> bool,
) -> u32 {
    let none = NonNull::<u8>::dangling().as_ptr();
    fill_from_two(
        (input, count),
        (none, 0),
        (output, length),
        |input, _, output| work(input, output),
    )
}

fn fill_from_two<I: Number, J: Number, O: Number>(
    (first, count): (*const I, usize),
    (second, second_count): (*const J, usize),
    (output, length): (*mut O, usize),
    work: impl FnOnce(&[I], &[J], &mut [O]) -> bool,
) -> u32 {
    guard(FAILED, || {
        if overlaps(first, count, output, length) || overlaps(second, second_count, output, length)
        {
            return REFUSED;
        }
        lend(first, count, |first| {
            lend(second, second_count, |second| {
                let Some((first, second)) = first.zip(second) else {
                    return REFUSED;
                };
                lend_mut(output, length, |output| {
                    let is_done = output.is_some_and(|output| work(first, second, output));
                    if is_done { DONE } else { REFUSED }
                })
            })
        })
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_bridge_read(id: u64, buffer: *mut u8, length: usize) -> bool {
    guard(false, || {
        let Some(bytes) = find::<Vec<u8>>(id).filter(|bytes| bytes.len() == length) else {
            return false;
        };
        fill(bytes.as_ptr(), bytes.len(), buffer, length, read) == DONE
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_bridge_free(id: u64) -> bool {
    guard(false, || free(id))
}

#[unsafe(no_mangle)]
extern "C" fn loom_wire_bytes_unpack(
    kind: u32,
    input: *const u8,
    count: usize,
    expected: usize,
) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || {
        lend(input, count, |input| {
            wire_bytes::unpack(kind, input, expected)
        })
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_wire_bytes_unpack_into(
    kind: u32,
    input: *const u8,
    count: usize,
    output: *mut u8,
    length: usize,
) -> u32 {
    fill(input, count, output, length, |input, output| {
        wire_bytes::unpack_into(kind, input, output)
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_wire_bytes_checksum(
    kind: u32,
    bytes: *const u8,
    count: usize,
    start: usize,
    end: usize,
    sum: *mut u64,
) -> u32 {
    fill(bytes, count, sum, 1, |bytes, sum| {
        wire_bytes::checksum(kind, &bytes[start..end], sum)
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_spelling_words(text: *const u16, length: usize) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || lend(text, length, spelling::words))
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_schema(document: *const u8, length: usize, trust: u32) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || {
        lend(document, length, |bytes| crate::page::schema(bytes, trust))
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_translations(data: *const u8, length: usize) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || {
        lend(data, length, crate::page::translations)
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_open(
    document: *const u8,
    length: usize,
    trust: u32,
    config: *const u8,
    config_length: usize,
) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || {
        lend(document, length, |doc| {
            lend(config, config_length, |settings| {
                crate::page::open(doc, trust, settings)
            })
        })
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_requirements(
    document: *const u8,
    length: usize,
    trust: u32,
    config: *const u8,
    config_length: usize,
) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || {
        lend(document, length, |doc| {
            lend(config, config_length, |settings| {
                crate::page::requirements(doc, trust, settings)
            })
        })
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_vectors(id: u64) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || crate::page::vectors(id))
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_frame(id: u64) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || crate::page::frame(id))
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_refresh_environment(
    id: u64,
    config: *const u8,
    length: usize,
) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || {
        lend(config, length, |data| {
            crate::page::refresh_environment(id, data)
        })
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_step(id: u64, commands: *const u8, length: usize) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || {
        lend(commands, length, |data| crate::page::step(id, data, true))
    })
}

#[unsafe(no_mangle)]
extern "C" fn loom_page_advance(id: u64, commands: *const u8, length: usize) -> LoomBridgeAnswer {
    guard(FAILED_ANSWER, || {
        lend(commands, length, |data| crate::page::step(id, data, false))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bytes, keep};
    use std::{
        panic::panic_any,
        ptr::{null, null_mut, without_provenance},
    };

    fn state(text: *const u16, length: usize) -> u32 {
        let answer = loom_spelling_words(text, length);
        assert_eq!(loom_bridge_free(answer.id), answer.state == DONE);
        answer.state
    }

    #[test]
    fn a_null_pointer_and_a_length_that_is_too_large_are_refused() {
        let text = [0x61, 0x62];
        for length in [0, 1, usize::MAX] {
            assert_eq!(state(null(), length), REFUSED);
        }
        for length in [isize::MAX as usize / 2 + 1, isize::MAX as usize, usize::MAX] {
            assert_eq!(state(text.as_ptr(), length), REFUSED);
        }
        assert_eq!(state(text.as_ptr(), 2), DONE);
    }

    #[test]
    fn a_pointer_between_two_elements_is_refused() {
        let (text, numbers) = ([0x61, 0x62], [1.0, 2.0]);
        assert_eq!(state(text.as_ptr().wrapping_byte_add(1), 1), REFUSED);
        for shift in 0..=8 {
            let number = numbers.as_ptr().wrapping_byte_add(shift);
            let first = lend::<f64, _>(number, 1, |numbers| numbers.map(|numbers| numbers[0]));
            assert_eq!(first.is_some(), shift % 8 == 0);
        }
    }

    #[test]
    fn a_call_writes_straight_into_a_buffer() {
        let double = |input: &[u16], output: &mut [f32]| {
            assert!(input != [0], "a panic on purpose");
            let is_whole = input.len() == output.len();
            for (place, &number) in output.iter_mut().zip(input).filter(|_| is_whole) {
                *place = f32::from(number) * 2.0;
            }
            is_whole
        };
        let (input, mut output) = ([1, 2, 3], [7.0; 3]);
        let place = output.as_mut_ptr();
        assert_eq!(fill(input.as_ptr(), 3, place, usize::MAX, double), REFUSED);
        assert_eq!(fill(null(), 3, place, 3, double), REFUSED);
        assert_eq!(fill(input.as_ptr(), 3, null_mut(), 3, double), REFUSED);
        assert_eq!(output, [7.0; 3]);
        let place = output.as_mut_ptr();
        assert_eq!(fill([0].as_ptr(), 1, place, 1, double), FAILED);
        assert_eq!(output, [0.0, 7.0, 7.0]);
        assert_eq!(
            fill(input.as_ptr(), 2, output.as_mut_ptr(), 3, double),
            REFUSED
        );
        assert_eq!(output, [0.0; 3]);
        assert_eq!(
            fill(input.as_ptr(), 3, output.as_mut_ptr(), 3, double),
            DONE
        );
        assert_eq!(output, [2.0, 4.0, 6.0]);
    }

    #[test]
    fn an_input_and_an_output_that_overlap_are_refused() {
        let mut shared = [1u32, 2, 3, 4];
        let start = shared.as_mut_ptr();
        for (shift, count, expected) in
            [(0, 2, REFUSED), (2, 1, REFUSED), (4, 2, DONE), (0, 0, DONE)]
        {
            let input = start.cast::<u16>().wrapping_add(shift);
            assert_eq!(fill(input, count, start, 2, |_, _| true), expected);
        }
        let input = start.cast::<u16>().wrapping_add(3);
        assert_eq!(
            fill(input, 2, start.wrapping_add(2), 2, |_, _| true),
            REFUSED
        );
        assert_eq!(fill(input, 1, start.wrapping_add(2), 2, |_, _| true), DONE);
        assert_eq!(shared, [0; 4]);
    }

    #[test]
    fn a_buffer_that_was_never_written_is_filled_before_the_call() {
        let mut buffer = Box::<[u32; 4]>::new_uninit();
        let sum = |_: &[u8], output: &mut [u32]| {
            output[0] = output.iter().sum::<u32>() + 1;
            true
        };
        assert_eq!(
            fill([1].as_ptr(), 1, buffer.as_mut_ptr().cast(), 4, sum),
            DONE
        );
        assert_eq!(*unsafe { buffer.assume_init() }, [1, 0, 0, 0]);
    }

    #[test]
    fn each_of_two_inputs_is_checked() {
        let (words, mut shared) = ([1u16, 2], [3u32, 4, 5, 6]);
        let (start, free) = (shared.as_mut_ptr(), (words.as_ptr(), 2));
        let add = |words: &[u16], numbers: &[u32], output: &mut [u32]| {
            output[0] = u32::from(words[1]) + numbers[1];
            true
        };
        let ask = |first, second| fill_from_two(first, second, (start, 2), add);
        assert_eq!(ask(free, (start.wrapping_add(1).cast_const(), 2)), REFUSED);
        assert_eq!(
            ask((start.cast_const().cast(), 2), (start.wrapping_add(2), 2)),
            REFUSED
        );
        assert_eq!(ask(free, (null(), 2)), REFUSED);
        assert_eq!(
            ask(free, (start.wrapping_add(2).wrapping_byte_add(1), 1)),
            REFUSED
        );
        assert_eq!(ask(free, (start.wrapping_add(2), usize::MAX)), REFUSED);
        assert_eq!(shared, [3, 4, 5, 6]);
        let start = shared.as_mut_ptr();
        let second = (start.wrapping_add(2).cast_const(), 2);
        assert_eq!(fill_from_two(free, second, (start, 2), add), DONE);
        assert_eq!(shared, [8, 0, 5, 6]);
    }

    #[test]
    fn a_length_of_0_never_reads_the_pointer() {
        assert_eq!(state(without_provenance(1), 0), DONE);
        let empty = loom_spelling_words(without_provenance(2), 0);
        assert_eq!((empty.length, empty.state), (0, DONE));
        assert!(!loom_bridge_read(empty.id, null_mut(), 0));
        assert!(loom_bridge_read(empty.id, 1 as *mut u8, 0));
        assert!(loom_bridge_free(empty.id));
    }

    #[test]
    fn an_answer_goes_only_into_a_whole_buffer_until_it_is_freed() {
        let answer = loom_spelling_words([0x61, 0x62].as_ptr(), 2);
        let mut buffer = [7; 9];
        assert_eq!(answer.length, 8);
        assert!(!loom_bridge_read(answer.id, null_mut(), 8));
        for length in [0, 7, 9, isize::MAX as usize + 1, usize::MAX] {
            assert!(!loom_bridge_read(answer.id, buffer.as_mut_ptr(), length));
        }
        assert_eq!(buffer, [7; 9]);
        assert!(loom_bridge_read(answer.id, buffer.as_mut_ptr(), 8));
        assert_eq!(buffer, [0, 0, 0, 0, 2, 0, 0, 0, 7]);
        assert!(loom_bridge_free(answer.id));
        assert!(!loom_bridge_free(answer.id));
        assert!(!loom_bridge_read(answer.id, buffer.as_mut_ptr(), 8));
    }

    #[test]
    fn a_buffer_that_overlaps_the_answer_is_refused() {
        let answer = bytes(|| Some(vec![1, 2, 3, 4]));
        let kept = find::<Vec<u8>>(answer.id).unwrap();
        let start = kept.as_ptr().cast_mut();
        assert!(!loom_bridge_read(answer.id, start, 4));
        assert!(loom_bridge_free(answer.id));
    }

    #[test]
    fn a_panic_becomes_an_error() {
        struct Fragile;
        impl Drop for Fragile {
            fn drop(&mut self) {
                panic!("a panic on purpose");
            }
        }
        let failed = guard(FAILED_ANSWER, || bytes(|| panic!("a panic on purpose")));
        assert_eq!(failed, FAILED_ANSWER);
        assert_eq!(guard(FAILED, || panic_any(Fragile)), FAILED);
        let fragile = keep(|_| 0, || Some(Fragile));
        assert!(!loom_bridge_free(fragile.id));
        assert!(find::<Fragile>(fragile.id).is_none());
        assert_eq!(state([0x61, 0x62].as_ptr(), 2), DONE);
    }
}

#[cfg(test)]
mod page_tests {
    use super::*;

    fn document() -> Vec<u8> {
        let hex = "4c4f4f4d040004000473697a6507236666303030300467726f770001010328000201010003010000030a06000101000001011100030a01000b00031411000502000001030000000700";
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    fn list(items: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = vec![6];
        bytes.extend_from_slice(&(items.len() as u32).to_le_bytes());
        for item in items {
            bytes.extend_from_slice(item);
        }
        bytes
    }

    fn int(n: i64) -> Vec<u8> {
        let mut b = vec![3];
        b.extend_from_slice(&n.to_le_bytes());
        b
    }
    fn packet(events: Vec<u8>, slots: Vec<u8>) -> Vec<u8> {
        let surface = list(&[
            int(100),
            int(80),
            int(0),
            int(1),
            int(1),
            int(0),
            vec![0],
            int(0),
        ]);
        let mut bytes = b"LPI1".to_vec();
        bytes.extend(list(&[surface, list(&[]), events, slots]));
        bytes
    }
    fn frame(answer: LoomBridgeAnswer) -> Vec<u8> {
        assert_eq!(answer.state, DONE);
        let mut bytes = vec![0; answer.length];
        assert!(loom_bridge_read(answer.id, bytes.as_mut_ptr(), bytes.len()));
        assert!(loom_bridge_free(answer.id));
        assert!(bytes.starts_with(b"LPF1"));
        bytes
    }
    #[test]
    fn pages_share_a_language_table_and_can_switch_independently() {
        let doc = [
            76, 79, 79, 77, 4, 0, 3, 0, 4, 110, 97, 109, 101, 5, 84, 105, 116, 108, 101, 0, 1, 1,
            5, 2, 0, 1, 2, 1, 0, 9, 13, 1, 0, 1, 17, 0, 1, 48, 1, 0, 0, 0, 0, 0, 7, 0,
        ];
        let table = |translation: &str| {
            let mut bytes = b"LPI1".to_vec();
            bytes.extend_from_slice(&[7, 1, 0, 0, 0, 5, 0, 0, 0]);
            bytes.extend_from_slice(b"Title");
            bytes.push(5);
            bytes.extend_from_slice(&(translation.len() as u32).to_le_bytes());
            bytes.extend_from_slice(translation.as_bytes());
            let answer = loom_page_translations(bytes.as_ptr(), bytes.len());
            assert_eq!(answer.state, DONE);
            answer.id
        };
        let table_id = table("Chats");
        let mut cfg = packet(list(&[]), list(&[]));
        cfg[5..9].copy_from_slice(&7u32.to_le_bytes());
        cfg.extend(list(&[]));
        cfg.extend(list(&[]));
        cfg.extend(int(table_id as i64));
        let open = || loom_page_open(doc.as_ptr(), doc.len(), 2, cfg.as_ptr(), cfg.len());
        let first = open();
        let second = open();
        assert_eq!((first.state, second.state), (DONE, DONE));
        assert!(loom_bridge_free(table_id));
        assert_eq!(open().state, REFUSED);
        let in_language = |id, expected: &[u8]| {
            frame(loom_page_frame(id))
                .windows(expected.len())
                .any(|w| w == expected)
        };
        assert!(in_language(first.id, b"Chats"));
        let other = table("Discussions");
        let mut refresh = packet(list(&[]), list(&[]));
        refresh[5..9].copy_from_slice(&5u32.to_le_bytes());
        refresh.extend(int(other as i64));
        let updated = frame(loom_page_refresh_environment(
            first.id,
            refresh.as_ptr(),
            refresh.len(),
        ));
        assert!(updated.windows(11).any(|w| w == b"Discussions"));
        assert!(loom_bridge_free(other));
        assert!(in_language(second.id, b"Chats"));
        assert!(loom_bridge_free(first.id) && loom_bridge_free(second.id));
    }

    #[test]
    fn native_number_fields_survive_open_and_can_be_supplied_with_a_state_change() {
        let doc = [
            0x4c, 0x4f, 0x4f, 0x4d, 7, 0, 2, 0, 1, 0x6e, 0, 0, 1, 1, 3, 0x8e, 0xda, 0x96, 1, 0, 1,
            2, 1, 0, 9, 55, 1, 0, 1, 17, 0, 1, 48, 1, 0, 0, 0, 0, 0, 7, 0, 0,
        ];
        let format_row = |n, value: &str| {
            let mut text = vec![5];
            text.extend_from_slice(&(value.len() as u32).to_le_bytes());
            text.extend_from_slice(value.as_bytes());
            list(&[int(55), list(&[int(n)]), list(&[text])])
        };
        let extended = |events, formats| {
            let mut bytes = packet(events, list(&[]));
            bytes[5..9].copy_from_slice(&6u32.to_le_bytes());
            bytes.extend(list(&[]));
            bytes.extend(formats);
            bytes
        };
        let cfg = extended(list(&[]), list(&[]));
        let req = loom_page_requirements(doc.as_ptr(), doc.len(), 2, cfg.as_ptr(), cfg.len());
        assert_eq!(req.state, DONE);
        let mut query = vec![0; req.length];
        assert!(loom_bridge_read(req.id, query.as_mut_ptr(), query.len()));
        assert!(loom_bridge_free(req.id));
        let mut expected = b"LPB1\x01\0\0\0\x37\x01\0\0\0".to_vec();
        expected.extend(int(1234567));
        assert_eq!(query, expected);
        let cfg = extended(list(&[]), list(&[format_row(1234567, "1,234,567")]));
        let page = loom_page_open(doc.as_ptr(), doc.len(), 2, cfg.as_ptr(), cfg.len());
        assert_eq!(page.state, DONE);
        drop(cfg);
        let initial = frame(loom_page_frame(page.id));
        assert!(initial.windows(9).any(|v| v == b"1,234,567"));
        let set = list(&[list(&[int(0), int(0), int(7654321)])]);
        let row = format_row(7654321, "7,654,321");
        let invalid = extended(set.clone(), list(&[row.clone(), row.clone()]));
        let rejected = loom_page_step(page.id, invalid.as_ptr(), invalid.len());
        assert_eq!(rejected.state, REFUSED);
        assert_eq!(initial, frame(loom_page_frame(page.id)));
        let update = extended(set, list(&[row]));
        let changed = frame(loom_page_step(page.id, update.as_ptr(), update.len()));
        assert!(changed.windows(9).any(|v| v == b"7,654,321"));
        let refreshed = packet(list(&[]), list(&[format_row(7654321, "7.654.321")]));
        let refreshed = frame(loom_page_refresh_environment(
            page.id,
            refreshed.as_ptr(),
            refreshed.len(),
        ));
        assert!(refreshed.windows(9).any(|v| v == b"7.654.321"));
        assert!(!refreshed.windows(9).any(|v| v == b"7,654,321"));
        assert!(loom_bridge_free(page.id));
    }

    #[test]
    fn a_preparation_batch_can_supply_a_native_library_reply() {
        let hex = "4c4f4f4d09000600086d656173757265640c746578742e6d65617375726501330473697a6507236666303030300000010100010202080005030003160c01040d000200030004000302060d040005030003160c01040d00020101000001011100040a01000b000318110005050b070000000000070000";
        let doc: Vec<_> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let surface = list(&[
            int(90),
            int(60),
            int(0),
            int(1),
            int(1),
            int(0),
            vec![0],
            int(0),
        ]);
        let base = [surface, list(&[]), list(&[]), list(&[])];
        let packed = |fields: &[Vec<u8>]| {
            let mut data = b"LPI1".to_vec();
            data.extend(list(fields));
            data
        };
        let answer = |cfg: &[u8]| {
            let answer =
                loom_page_requirements(doc.as_ptr(), doc.len(), 2, cfg.as_ptr(), cfg.len());
            assert_eq!(answer.state, DONE);
            let mut bytes = vec![0; answer.length];
            assert!(loom_bridge_read(answer.id, bytes.as_mut_ptr(), bytes.len()));
            assert!(loom_bridge_free(answer.id));
            bytes
        };
        let request = answer(&packed(&base));
        assert_eq!(&request[..8], b"LPQ1\x01\x00\x00\x00");
        let mut fields = base.to_vec();
        let mut name = vec![5];
        name.extend(&request[8..24]);
        let mut args = vec![6];
        args.extend(&request[24..]);
        fields.push(list(&[list(&[
            name,
            args,
            list(&[int(12), int(15), int(1)]),
        ])]));
        let cfg = packed(&fields);
        assert_eq!(answer(&cfg), b"LPM1\0\0\0\0");
        let page = loom_page_open(doc.as_ptr(), doc.len(), 2, cfg.as_ptr(), cfg.len());
        assert_eq!(page.state, DONE);
        drop(cfg);
        assert!(
            crate::with_page_snapshot(page.id, |s| {
                assert!(matches!(
                    s.session.state()[0],
                    loom_runtime::model::Value::List(_)
                ));
                assert_eq!(loom_page_frame(page.id).state, REFUSED);
                assert!(crate::with_page_snapshot(page.id, |_| ()).is_none());
            })
            .is_some()
        );
        assert!(loom_bridge_free(page.id));
        assert!(crate::with_page_snapshot(page.id, |_| ()).is_none());
    }

    #[test]
    fn a_c_page_keeps_its_state_across_events_and_rejects_bad_packets() {
        for access in [0, 2] {
            let config = packet(list(&[]), list(&[]));
            let doc = document();
            let page = loom_page_open(
                doc.as_ptr(),
                doc.len(),
                access,
                config.as_ptr(),
                config.len(),
            );
            assert_eq!(page.state, DONE);
            let vectors = loom_page_vectors(page.id);
            assert_eq!(vectors.state, DONE);
            let mut table = vec![0; vectors.length];
            assert!(loom_bridge_read(
                vectors.id,
                table.as_mut_ptr(),
                table.len()
            ));
            assert_eq!(table, b"LPV1\0\0\0\0");
            assert!(loom_bridge_free(vectors.id));
            drop(doc);
            let first = frame(loom_page_frame(page.id));
            let mut idle = b"LPI0".to_vec();
            idle.extend_from_slice(&0f64.to_le_bytes());
            let same = loom_page_step(page.id, idle.as_ptr(), idle.len());
            assert_eq!((same.id, same.length, same.state), (0, 0, DONE));
            let change = packet(list(&[list(&[int(0), int(0), int(36)])]), list(&[]));
            assert_eq!(
                loom_page_step(page.id, change.as_ptr(), change.len() - 1).state,
                REFUSED
            );
            let next = frame(loom_page_step(page.id, change.as_ptr(), change.len()));
            assert_eq!(first[4..12], next[4..12]);
            assert_ne!(first[12..20], next[12..20]);
            assert_ne!(first[30..], next[30..]);
            assert_eq!(next, frame(loom_page_frame(page.id)));
            let change = packet(list(&[list(&[int(0), int(0), int(47)])]), list(&[]));
            let advanced = loom_page_advance(page.id, change.as_ptr(), change.len());
            assert_eq!((advanced.id, advanced.length, advanced.state), (0, 0, DONE));
            assert_eq!(
                crate::with_page_snapshot(page.id, |s| s.session.state()[0]),
                Some(loom_runtime::model::Value::Int(47))
            );
            assert!(loom_bridge_free(page.id));
            assert_eq!(loom_page_frame(page.id).state, REFUSED);
        }
    }
}
