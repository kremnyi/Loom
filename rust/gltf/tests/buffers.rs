#![forbid(unsafe_code)]

use loom_gltf::{Error, Options, read_buffers};
use loom_model_payload::Limits;
fn opts() -> Options {
    Limits::UNTRUSTED.into()
}

#[test]
fn container_boundaries() {
    let input = br#"{"asset":{"version":"2.0"}}"#;
    let mut glb = b"glTF".to_vec();
    for word in [2, 20 + input.len() as u32, input.len() as u32] {
        glb.extend(word.to_le_bytes())
    }
    glb.extend(b"JSON");
    glb.extend(input);
    for i in 0..glb.len() {
        assert!(read_buffers(&glb[..i], opts(), None).is_err())
    }
    assert!(read_buffers(&glb, opts(), None).is_ok());
    glb[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        read_buffers(&glb, opts(), None),
        Err(Error::Malformed(_))
    ));
    for options in [
        Options { depth: 1, ..opts() },
        Options {
            json_bytes: input.len() - 1,
            ..opts()
        },
    ] {
        assert!(matches!(
            read_buffers(input, options, None),
            Err(Error::LimitExceeded(_))
        ));
    }
}

#[test]
fn paths_and_expansion() {
    let data = |uri: &str| {
        format!(r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"uri":"{uri}","byteLength":1}}]}}"#)
    };
    for uri in [
        "../a", "a/../b", "/a", "%2e%2e/a", "a%5cb", "a%3Ab", "aa//b", "a%00b", "%fe", "%3",
        "a/./b",
    ] {
        assert!(matches!(
            read_buffers(data(uri).as_bytes(), opts(), Some(&|_| panic!())),
            Err(Error::Malformed(_))
        ));
    }
    let uri = data("a%20b");
    assert!(
        read_buffers(
            uri.as_bytes(),
            opts(),
            Some(&|s| (s == "a b").then(|| vec![17]))
        )
        .is_ok()
    );
    assert!(matches!(
        read_buffers(uri.as_bytes(), opts(), None),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        read_buffers(
            data("data:;base64,AAAA").as_bytes(),
            Options {
                buffer_bytes: 2,
                ..opts()
            },
            None
        ),
        Err(Error::LimitExceeded(_))
    ));
}

#[test]
fn normalized_strided_and_cached() {
    let bytes=br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"data:;base64,gH8AAAD/AAA=","byteLength":8}],"bufferViews":[{"buffer":0,"byteLength":8,"byteStride":4}],"accessors":[{"bufferView":0,"componentType":5120,"normalized":true,"count":2,"type":"VEC2"}]}"#;
    let mut s = read_buffers(
        bytes,
        Options {
            components: 4,
            ..opts()
        },
        None,
    )
    .unwrap();
    for _ in 0..2 {
        assert_eq!(
            &*s.floats(0, &["VEC2"], "p").unwrap(),
            &[-1.0, 1.0, 0.0, -1.0 / 127.0]
        );
    }
    let mut s = read_buffers(
        bytes,
        Options {
            components: 3,
            ..opts()
        },
        None,
    )
    .unwrap();
    assert!(matches!(
        s.floats(0, &["VEC2"], "p"),
        Err(Error::LimitExceeded(_))
    ));
    assert!(s.floats(usize::MAX, &["VEC2"], "p").is_err());
}

#[test]
fn sparse_ranges_and_budget() {
    let bytes=br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"b","byteLength":4}],"bufferViews":[{"buffer":0,"byteLength":4}],"accessors":[{"componentType":5121,"count":4,"type":"SCALAR","sparse":{"count":2,"indices":{"bufferView":0,"componentType":5121},"values":{"bufferView":0,"byteOffset":2}}}]}"#;
    for (indices, valid) in [
        ([0, 3], true),
        ([3, 0], false),
        ([1, 1], false),
        ([2, 4], false),
    ] {
        let mut s = read_buffers(
            bytes,
            Options {
                components: 6,
                ..opts()
            },
            Some(&|_| Some(vec![indices[0], indices[1], 7, 8])),
        )
        .unwrap();
        let result = s.uints(0, &["SCALAR"], "i");
        if valid {
            assert_eq!(result.unwrap(), [7, 0, 0, 8])
        } else {
            assert!(matches!(result, Err(Error::Malformed(_))))
        }
        assert!(matches!(
            s.uints(0, &["SCALAR"], "i"),
            Err(Error::LimitExceeded(_))
        ))
    }
}

#[test]
fn compressed_indices_and_exact_tail() {
    let input=br#"{"asset":{"version":"2.0"},"extensionsRequired":["EXT_meshopt_compression"],"buffers":[{"byteLength":6},{"byteLength":18,"uri":"triangle"}],"bufferViews":[{"buffer":0,"byteLength":6,"extensions":{"EXT_meshopt_compression":{"buffer":1,"count":3,"byteLength":18,"byteStride":2,"mode":"TRIANGLES"}}}]}"#;
    let triangle = |_: &str| {
        let mut v = vec![0; 18];
        v[0] = 0xe1;
        v[1] = 0xf0;
        Some(v)
    };
    let s = read_buffers(input, opts(), Some(&triangle)).unwrap();
    assert_eq!(s.view(0), Some(&[0, 0, 1, 0, 2, 0][..]));
    assert!(matches!(
        read_buffers(
            input,
            Options {
                buffer_bytes: 23,
                ..opts()
            },
            Some(&triangle)
        ),
        Err(Error::LimitExceeded(_))
    ));
    assert!(matches!(
        read_buffers(input, opts(), Some(&|_| Some(vec![255; 18]))),
        Err(Error::Malformed(_))
    ));
}

#[test]
fn foundation_padding_and_ignored_tail_bits() {
    for (body, expected) in [
        ("AB==", &[0][..]),
        ("/w===", &[255]),
        ("AA=/", &[0, 63]),
        ("====", &[0]),
        ("AAZ=", &[0, 6]),
    ] {
        let n = expected.len();
        let text = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{n},"uri":"data:;base64,{body}"}}],"bufferViews":[{{"buffer":0,"byteLength":{n}}}]}}"#
        );
        let store = read_buffers(text.as_bytes(), opts(), None).unwrap();
        assert_eq!(store.view(0), Some(expected));
    }
}

#[test]
fn repeated_length_follows_foundation_fallback() {
    let input=br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA=="}],"bufferViews":[{"buffer":0,"byteLength":4,"byteLength":2}],"accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"SCALAR"}]}"#;
    let result = read_buffers(input, opts(), None);
    if cfg!(target_vendor = "apple") {
        assert!(result.is_ok())
    } else {
        assert!(
            matches!(result,Err(Error::Malformed(s)) if s=="accessor 0 runs past its bufferView")
        )
    }
}

#[test]
fn foundation_string_fallback() {
    let mut input = br#"{"asset":{"version":"2.0"},"x":0}"#.to_vec();
    let i = input.iter().position(|&b| b == b'x').unwrap();
    for byte in 128..=255 {
        input[i] = byte;
        assert_eq!(
            read_buffers(&input, opts(), None).is_ok(),
            cfg!(target_vendor = "apple") && byte == 0xa9
        );
    }
}

#[test]
fn sparse_buffer_views_reject_byte_stride() {
    let strided_indices = br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"data:;base64,AAAAAA==","byteLength":4}],"bufferViews":[{"buffer":0,"byteLength":2,"byteStride":4},{"buffer":0,"byteOffset":2,"byteLength":2}],"accessors":[{"componentType":5121,"count":4,"type":"SCALAR","sparse":{"count":1,"indices":{"bufferView":0,"componentType":5121},"values":{"bufferView":1}}}]}"#;
    let strided_values = br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"data:;base64,AAAAAA==","byteLength":4}],"bufferViews":[{"buffer":0,"byteLength":2},{"buffer":0,"byteOffset":2,"byteLength":2,"byteStride":4}],"accessors":[{"componentType":5121,"count":4,"type":"SCALAR","sparse":{"count":1,"indices":{"bufferView":0,"componentType":5121},"values":{"bufferView":1}}}]}"#;
    for bytes in [strided_indices.as_slice(), strided_values.as_slice()] {
        assert!(matches!(read_buffers(bytes, opts(), None), Err(Error::Malformed(_))));
    }
}
