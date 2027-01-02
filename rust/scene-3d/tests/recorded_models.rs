#![forbid(unsafe_code)]

#[path = "../../ascii-3d/tests/swift/mod.rs"]
mod swift;

use loom_scene_3d::{Submesh, Trust};
use swift::Swift;

const TOLERANCE: f32 = 1e-5;

fn vectors(swift: &mut Swift, count: usize) -> Vec<[f32; 3]> {
    (0..count)
        .map(|_| std::array::from_fn(|_| f32::from_bits(swift.word())))
        .collect()
}

#[test]
fn models_keep_the_bounds_and_normals_of_swift() {
    let mut swift = Swift::new(include_bytes!("recorded/models.zlib"), "924e8e0dc");
    let (mut vertices, mut without_area) = (0, 0);
    for model in 0..504 {
        let count = swift.word() as usize;
        let supplied = swift.word() == 1;
        let corners = swift.word() as usize;
        let positions = vectors(&mut swift, count);
        let normals = if supplied {
            vectors(&mut swift, count)
        } else {
            vec![]
        };
        let indices: Vec<u32> = swift
            .take(corners * 2)
            .as_chunks()
            .0
            .iter()
            .map(|&index| u16::from_le_bytes(index).into())
            .collect();
        let mut touched = vec![false; count];
        let mut has_area = vec![supplied; count];
        for face in indices.as_chunks().0 {
            let [a, b, c] = face.map(|index| positions[index as usize]);
            for index in face.map(|index| index as usize) {
                touched[index] = true;
                has_area[index] |= a != b && b != c && c != a;
            }
        }
        let mesh = Submesh::new(positions, normals, indices, Trust::App)
            .unwrap_or_else(|error| panic!("model {model}: {error:?}"));
        let bounds: Vec<u8> = [mesh.bounds.lo, mesh.bounds.hi]
            .as_flattened()
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        swift.check(format!("model {model}, bounds"), &bounds);
        assert_eq!(mesh.normals.len(), count, "model {model}");
        for (vertex, expected) in vectors(&mut swift, count).into_iter().enumerate() {
            let found = mesh.normals[vertex];
            if touched[vertex] && !has_area[vertex] {
                without_area += 1;
                let length = found.iter().map(|value| value * value).sum::<f32>().sqrt();
                assert!(
                    (length - 1.).abs() <= TOLERANCE,
                    "model {model}, vertex {vertex}: {found:?}"
                );
                continue;
            }
            let near = |(a, b): (&f32, &f32)| (a - b).abs() <= TOLERANCE;
            assert!(
                found.iter().zip(&expected).all(near),
                "model {model}, vertex {vertex}: Rust {found:?}, Swift {expected:?}"
            );
        }
        vertices += count;
    }
    swift.finish();
    assert_eq!((vertices, without_area), (11_194, 101));
}
