#![forbid(unsafe_code)]

use loom_model_payload::{Error, Limits, Summary, decode};

fn words(bytes: &mut Vec<u8>, values: &[u32]) {
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes())
    }
}

fn payload(meshes: &[&[[f32; 3]]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    words(&mut bytes, &[0x334d4754, 1, 0, 0, meshes.len() as u32]);
    for points in meshes {
        words(&mut bytes, &[points.len() as u32, 2, 0, u32::MAX]);
        words(
            &mut bytes,
            &points
                .as_flattened()
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
        );
        words(&mut bytes, &[0; 6]);
    }
    bytes
}

#[test]
fn a_summary_adds_the_meshes_and_spans_all_their_positions() {
    let first = [[-1.0, 2.0, 3.0], [4.0, -5.0, 6.0]];
    let second = [[0.5, 9.0, -7.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]];
    let bytes = payload(&[&first, &second]);
    let summary = decode(&bytes, Limits::UNTRUSTED).unwrap().summary();
    let expected = Summary {
        clips: 0,
        meshes: 2,
        vertices: 5,
        triangles: 4,
        lower: [-1.0, -5.0, -7.0],
        upper: [4.0, 9.0, 6.0],
    };
    assert_eq!(summary, expected);
}

#[test]
fn a_summary_of_one_point_has_equal_bounds() {
    let bytes = payload(&[&[[-3.0, 1e30, 0.25]]]);
    let summary = decode(&bytes, Limits::UNTRUSTED).unwrap().summary();
    assert_eq!((summary.vertices, summary.triangles), (1, 2));
    assert_eq!(summary.lower, [-3.0, 1e30, 0.25]);
    assert_eq!(summary.upper, summary.lower);
}

#[test]
fn a_summary_reads_a_slice_and_names_each_refusal() {
    let mut bytes = Vec::new();
    words(
        &mut bytes,
        &[
            0x334d4754,
            1,
            0,
            0,
            1,
            3,
            1,
            0,
            u32::MAX,
            0xc0000000,
            0,
            0,
            0x3f800000,
            0,
            0,
            0,
            0x3f800000,
            0,
            0,
            1,
            2,
        ],
    );
    let mut framed = vec![7, 8, 9];
    framed.extend_from_slice(&bytes);
    framed.push(10);
    let slice = &framed[3..framed.len() - 1];
    let summary = decode(slice, Limits::PLUGIN).unwrap().summary();
    assert_eq!(
        summary,
        Summary {
            clips: 0,
            meshes: 1,
            vertices: 3,
            triangles: 1,
            lower: [-2.0, 0.0, 0.0],
            upper: [1.0, 1.0, 0.0],
        }
    );
    for length in 0..bytes.len() {
        assert_eq!(decode(&bytes[..length], Limits::PLUGIN).unwrap_err(), Error::Malformed, "{length}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(decode(&longer, Limits::PLUGIN).unwrap_err(), Error::Malformed);
    let mut small = Limits::PLUGIN;
    small.vertices = 2;
    assert_eq!(decode(&bytes, small).unwrap_err(), Error::LimitExceeded);
    let mut tight = Limits::PLUGIN;
    tight.payload_bytes = bytes.len() - 1;
    assert_eq!(decode(&bytes, tight).unwrap_err(), Error::LimitExceeded);
    let mut empty = bytes[..20].to_vec();
    empty[16] = 0;
    assert_eq!(decode(&empty, Limits::PLUGIN).unwrap_err(), Error::Empty);
}

fn reference_summary(model: &loom_model_payload::Model<'_>) -> Summary {
    let mut lower = [f32::INFINITY; 3];
    let mut upper = [f32::NEG_INFINITY; 3];
    let mut vertices = 0;
    let mut triangles = 0;
    for mesh in model.meshes() {
        vertices += mesh.positions.len() / 3;
        triangles += mesh.indices.len() / 3;
        for row in mesh.positions.rows::<3>() {
            let point = row.map(f32::from_le_bytes);
            for (axis, value) in point.into_iter().enumerate() {
                lower[axis] = lower[axis].min(value);
                upper[axis] = upper[axis].max(value);
            }
        }
    }
    Summary {
        clips: model.clips().len(),
        meshes: model.meshes().len(),
        vertices,
        triangles,
        lower,
        upper,
    }
}

fn assert_bits_eq(got: Summary, want: Summary, label: &str) {
    assert_eq!(got.clips, want.clips, "{label}");
    assert_eq!(got.meshes, want.meshes, "{label}");
    assert_eq!(got.vertices, want.vertices, "{label}");
    assert_eq!(got.triangles, want.triangles, "{label}");
    assert_eq!(got.lower.map(f32::to_bits), want.lower.map(f32::to_bits), "{label} lower");
    assert_eq!(got.upper.map(f32::to_bits), want.upper.map(f32::to_bits), "{label} upper");
}

fn rigged_mesh<'a>(positions: &'a [[u8; 4]]) -> loom_model_payload::Mesh<'a> {
    use loom_model_payload::Words;
    loom_model_payload::Mesh {
        colors: &[],
        targets: Vec::new(),
        morph_weights: Words::from_little_endian_words(&[]),
        name: "",
        joint_indices: &[],
        joint_weights: Words::from_little_endian_words(&[]),
        cards: Words::from_little_endian_words(&[]),
        positions: Words::from_little_endian_words(positions),
        normals: Words::from_little_endian_words(&[]),
        texcoords: Words::from_little_endian_words(&[]),
        material: -1,
        indices: Words::from_little_endian_words(&[]),
    }
}

#[test]
fn summary_matches_reference_across_sizes_and_edge_bits() {
    use loom_model_payload::Model;
    let empty_model = Model::rigged(Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    assert_bits_eq(empty_model.summary(), reference_summary(&empty_model), "empty");

    let empty_mesh = Model::rigged(Vec::new(), Vec::new(), vec![rigged_mesh(&[])], Vec::new(), Vec::new());
    assert_bits_eq(empty_mesh.summary(), reference_summary(&empty_mesh), "empty_mesh");

    for count in [1usize, 2, 3, 4, 5, 7, 8, 9, 11, 15, 16, 17, 63, 64, 129, 513] {
        let mut s: u64 = 0x9e3779b97f4a7c15 ^ count as u64;
        let words_vec: Vec<[u8; 4]> = (0..count * 3)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (((s as u32) as f32 / u32::MAX as f32) * 200.0 - 100.0).to_le_bytes()
            })
            .collect();
        let model = Model::rigged(Vec::new(), Vec::new(), vec![rigged_mesh(&words_vec)], Vec::new(), Vec::new());
        assert_bits_eq(model.summary(), reference_summary(&model), &format!("n={count}"));
    }

    let zeros_a: Vec<[u8; 4]> = [0.0f32, -0.0, 0.0, -0.0, 0.0, -0.0, 0.0, 0.0, 0.0, -0.0, 0.0, 0.0, 0.0, 0.0, -0.0]
        .into_iter()
        .map(f32::to_le_bytes)
        .collect();
    let m_zeros = Model::rigged(Vec::new(), Vec::new(), vec![rigged_mesh(&zeros_a)], Vec::new(), Vec::new());
    let s_zeros = m_zeros.summary();
    assert_eq!(s_zeros.lower.map(f32::to_bits), [0x8000_0000; 3]);
    assert_eq!(s_zeros.upper.map(f32::to_bits), [0u32; 3]);

    let all_pos: Vec<[u8; 4]> = vec![0.0f32.to_le_bytes(); 27];
    let m_pos = Model::rigged(Vec::new(), Vec::new(), vec![rigged_mesh(&all_pos)], Vec::new(), Vec::new());
    assert_bits_eq(m_pos.summary(), reference_summary(&m_pos), "all_pos_zero");

    let all_neg: Vec<[u8; 4]> = vec![(-0.0f32).to_le_bytes(); 27];
    let m_neg = Model::rigged(Vec::new(), Vec::new(), vec![rigged_mesh(&all_neg)], Vec::new(), Vec::new());
    assert_bits_eq(m_neg.summary(), reference_summary(&m_neg), "all_neg_zero");

    let specials: Vec<[u8; 4]> = [
        f32::NAN, f32::INFINITY, f32::NEG_INFINITY,
        1e-40, -1e-40, f32::NAN,
        0.0, -0.0, 42.0,
        f32::from_bits(0x7fc0_0001), -1000.0, 1000.0,
        f32::from_bits(0xffc0_0001), f32::MIN, f32::MAX,
    ]
    .into_iter()
    .map(f32::to_le_bytes)
    .collect();
    let m_spec = Model::rigged(Vec::new(), Vec::new(), vec![rigged_mesh(&specials)], Vec::new(), Vec::new());
    assert_bits_eq(m_spec.summary(), reference_summary(&m_spec), "specials");

    let nans: Vec<[u8; 4]> = vec![f32::NAN.to_le_bytes(); 30];
    let m_nans = Model::rigged(Vec::new(), Vec::new(), vec![rigged_mesh(&nans)], Vec::new(), Vec::new());
    assert_bits_eq(m_nans.summary(), reference_summary(&m_nans), "all_nan");

    let extra: Vec<[u8; 4]> = vec![1.0f32.to_le_bytes(); 29];
    let m_extra = Model::rigged(Vec::new(), Vec::new(), vec![rigged_mesh(&extra)], Vec::new(), Vec::new());
    assert_bits_eq(m_extra.summary(), reference_summary(&m_extra), "trailing_partial_row");

    let a: Vec<[u8; 4]> = (0..3).map(|i| (i as f32).to_le_bytes()).collect();
    let b: Vec<[u8; 4]> = (0..27).map(|i| (-(i as f32)).to_le_bytes()).collect();
    let c: Vec<[u8; 4]> = (0..12).map(|i| (i as f32 * 0.5).to_le_bytes()).collect();
    let m_multi = Model::rigged(
        Vec::new(),
        Vec::new(),
        vec![rigged_mesh(&a), rigged_mesh(&[]), rigged_mesh(&b), rigged_mesh(&c)],
        Vec::new(),
        Vec::new(),
    );
    assert_bits_eq(m_multi.summary(), reference_summary(&m_multi), "multi_mesh");
}
