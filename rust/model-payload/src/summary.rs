use crate::{Mesh, Model};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub clips: usize,
    pub meshes: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub lower: [f32; 3],
    pub upper: [f32; 3],
}

#[inline]
fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn min4(v: [f32; 4]) -> f32 {
    min_f32(min_f32(v[0], v[1]), min_f32(v[2], v[3]))
}

#[inline]
fn max4(v: [f32; 4]) -> f32 {
    max_f32(max_f32(v[0], v[1]), max_f32(v[2], v[3]))
}

#[cold]
#[inline(never)]
fn fix_zero_signs(meshes: &[Mesh<'_>], lower: &mut [f32; 3], upper: &mut [f32; 3]) {
    for axis in 0..3 {
        if lower[axis].to_bits() == 0 {
            'lo: for mesh in meshes {
                for row in mesh.positions.rows::<3>() {
                    if u32::from_le_bytes(row[axis]) == 0x8000_0000 {
                        lower[axis] = -0.0;
                        break 'lo;
                    }
                }
            }
        }
        if upper[axis].to_bits() == 0x8000_0000 {
            'hi: for mesh in meshes {
                for row in mesh.positions.rows::<3>() {
                    if u32::from_le_bytes(row[axis]) == 0 {
                        upper[axis] = 0.0;
                        break 'hi;
                    }
                }
            }
        }
    }
}

#[inline(never)]
fn mesh_bounds(rows: &[[[u8; 4]; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::INFINITY; 12];
    let mut hi = [f32::NEG_INFINITY; 12];
    let (chunks, rest) = rows.as_flattened().as_chunks::<12>();
    for c in chunks {
        for i in 0..12 {
            let v = f32::from_le_bytes(c[i]);
            lo[i] = min_f32(v, lo[i]);
        }
        for i in 0..12 {
            let v = f32::from_le_bytes(c[i]);
            hi[i] = max_f32(v, hi[i]);
        }
    }
    let mut l = [
        min4([lo[0], lo[3], lo[6], lo[9]]),
        min4([lo[1], lo[4], lo[7], lo[10]]),
        min4([lo[2], lo[5], lo[8], lo[11]]),
    ];
    let mut h = [
        max4([hi[0], hi[3], hi[6], hi[9]]),
        max4([hi[1], hi[4], hi[7], hi[10]]),
        max4([hi[2], hi[5], hi[8], hi[11]]),
    ];
    for row in rest.as_chunks::<3>().0 {
        for a in 0..3 {
            let v = f32::from_le_bytes(row[a]);
            l[a] = min_f32(v, l[a]);
            h[a] = max_f32(v, h[a]);
        }
    }
    (l, h)
}

impl Model<'_> {
    pub fn summary(&self) -> Summary {
        let mut vertices = 0;
        let mut triangles = 0;
        let mut lower = [f32::INFINITY; 3];
        let mut upper = [f32::NEG_INFINITY; 3];
        for mesh in &self.meshes {
            vertices += mesh.positions.len() / 3;
            triangles += mesh.indices.len() / 3;
            let rows = mesh.positions.rows::<3>();
            if rows.len() < 8 {
                for row in rows {
                    for axis in 0..3 {
                        let value = f32::from_le_bytes(row[axis]);
                        lower[axis] = min_f32(value, lower[axis]);
                        upper[axis] = max_f32(value, upper[axis]);
                    }
                }
            } else {
                let (lo, hi) = mesh_bounds(rows);
                for axis in 0..3 {
                    lower[axis] = min_f32(lo[axis], lower[axis]);
                    upper[axis] = max_f32(hi[axis], upper[axis]);
                }
            }
        }
        if vertices != 0
            && ((lower[0].to_bits() == 0)
                | (lower[1].to_bits() == 0)
                | (lower[2].to_bits() == 0)
                | (upper[0].to_bits() == 0x8000_0000)
                | (upper[1].to_bits() == 0x8000_0000)
                | (upper[2].to_bits() == 0x8000_0000))
        {
            fix_zero_signs(&self.meshes, &mut lower, &mut upper);
        }
        Summary {
            clips: self.clips.len(),
            meshes: self.meshes.len(),
            vertices,
            triangles,
            lower,
            upper,
        }
    }
}
