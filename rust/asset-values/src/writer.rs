use crate::tag;
use crate::values::{Edge, Node};

pub const MAGIC: u32 = 0x3156_414c;
pub const HEADER_BYTES: usize = 16;

pub struct Writer {
    reply: Vec<u8>,
    edges: Vec<Edge>,
    pool: Vec<u8>,
    children: Vec<[u32; 3]>,
}

impl Writer {
    pub fn new(most_nodes: usize, most_text: usize) -> Self {
        let mut reply = Vec::with_capacity(HEADER_BYTES + most_nodes * size_of::<(Node, Edge)>() + most_text);
        reply.resize(HEADER_BYTES, 0);
        let edges = Vec::with_capacity(most_nodes);
        Self { reply, edges, pool: Vec::with_capacity(most_text), children: Vec::new() }
    }

    pub fn for_json(most_nodes: usize) -> Self {
        let mut reply = Vec::with_capacity(HEADER_BYTES + most_nodes * size_of::<(Node, Edge)>());
        reply.resize(HEADER_BYTES, 0);
        let edges = Vec::with_capacity(most_nodes);
        Self { reply, edges, pool: Vec::new(), children: Vec::new() }
    }

    pub fn node(&mut self, tag: u32, first: u32, size: u32, bits: u64) {
        let words = [tag, first, size, bits as u32, (bits >> 32) as u32];
        self.reply.extend_from_slice(words.map(u32::to_le_bytes).as_flattened());
    }

    pub fn string(&mut self, text: &[u8]) {
        self.node(tag::STRING, self.pool.len() as u32, text.len() as u32, 0);
        self.pool.extend_from_slice(text);
    }

    pub fn open(&self) -> usize {
        self.children.len()
    }

    pub fn child(&mut self, [start, size]: [u32; 2]) {
        self.children.push([self.count() - 1, start, size]);
    }

    pub fn close(&mut self, tag: u32, place: usize) {
        self.close_moving(tag, place, |_, start, _| start);
    }

    pub fn close_record<'a>(&mut self, place: usize, key: impl Fn(u32, u32) -> &'a [u8]) {
        self.close_moving(tag::RECORD, place, |pool, start, size| {
            let moved = pool.len() as u32;
            pool.extend_from_slice(key(start, size));
            moved
        });
    }

    fn close_moving(&mut self, tag: u32, place: usize, mut moved: impl FnMut(&mut Vec<u8>, u32, u32) -> u32) {
        let first = self.edges.len() as u32;
        let size = (self.children.len() - place) as u32;
        for [child, start, size] in self.children.drain(place..) {
            let start = moved(&mut self.pool, start, size);
            self.edges.push([child, start, size].map(u32::to_le_bytes));
        }
        self.node(tag, first, size, 0);
    }

    pub fn into_parts(self) -> (Vec<u8>, Vec<Edge>) {
        (self.reply, self.edges)
    }

    pub fn finish_sorted(mut self, text: &str, unescaped: &str) -> Vec<u8> {
        let end = text.len();
        let (text, unescaped) = (text.as_bytes(), unescaped.as_bytes());
        let nodes_bytes_len = self.reply.len() - HEADER_BYTES;
        let nodes_len = nodes_bytes_len / size_of::<Node>();
        let edges_len = self.edges.len();
        let edges_bytes_len = edges_len * size_of::<Edge>();
        let mut pool_len = 0usize;
        let mut next_edge = 0usize;
        for node in self.reply[HEADER_BYTES..].as_chunks::<{ size_of::<Node>() }>().0 {
            let tag = u32::from_le_bytes([node[0], node[1], node[2], node[3]]);
            if tag == tag::STRING {
                pool_len += u32::from_le_bytes([node[8], node[9], node[10], node[11]]) as usize;
            } else if tag == tag::RECORD {
                let count = u32::from_le_bytes([node[8], node[9], node[10], node[11]]) as usize;
                for edge in &self.edges[next_edge..next_edge + count] {
                    pool_len += u32::from_le_bytes(edge[2]) as usize;
                }
                next_edge += count;
            } else if tag == tag::LIST {
                next_edge += u32::from_le_bytes([node[8], node[9], node[10], node[11]]) as usize;
            }
        }
        let header = [MAGIC, nodes_len as u32, edges_len as u32, pool_len as u32];
        self.reply[..HEADER_BYTES].copy_from_slice(header.map(u32::to_le_bytes).as_flattened());
        self.reply.reserve(edges_bytes_len + pool_len);
        self.reply.extend_from_slice(self.edges.as_flattened().as_flattened());
        self.reply.resize(HEADER_BYTES + nodes_bytes_len + edges_bytes_len + pool_len, 0);
        let (nodes_part, rest) = self.reply[HEADER_BYTES..].split_at_mut(nodes_bytes_len);
        let (edges_part, pool_part) = rest.split_at_mut(edges_bytes_len);
        let nodes = nodes_part.as_chunks_mut::<{ size_of::<Node>() }>().0;
        let edges = edges_part.as_chunks_mut::<{ size_of::<Edge>() }>().0;
        let mut cursor = 0usize;
        let mut next_edge = 0usize;
        for node in nodes {
            let tag = u32::from_le_bytes([node[0], node[1], node[2], node[3]]);
            if tag == tag::STRING {
                let start = u32::from_le_bytes([node[4], node[5], node[6], node[7]]) as usize;
                let size = u32::from_le_bytes([node[8], node[9], node[10], node[11]]) as usize;
                node[4..8].copy_from_slice(&(cursor as u32).to_le_bytes());
                let src = start.checked_sub(end).map_or_else(|| &text[start..], |rest| &unescaped[rest..]);
                pool_part[cursor..cursor + size].copy_from_slice(&src[..size]);
                cursor += size;
            } else if tag == tag::RECORD {
                let count = u32::from_le_bytes([node[8], node[9], node[10], node[11]]) as usize;
                for edge in &mut edges[next_edge..next_edge + count] {
                    let start = u32::from_le_bytes([edge[4], edge[5], edge[6], edge[7]]) as usize;
                    let size = u32::from_le_bytes([edge[8], edge[9], edge[10], edge[11]]) as usize;
                    edge[4..8].copy_from_slice(&(cursor as u32).to_le_bytes());
                    let src = start.checked_sub(end).map_or_else(|| &text[start..], |rest| &unescaped[rest..]);
                    pool_part[cursor..cursor + size].copy_from_slice(&src[..size]);
                    cursor += size;
                }
                next_edge += count;
            } else if tag == tag::LIST {
                next_edge += u32::from_le_bytes([node[8], node[9], node[10], node[11]]) as usize;
            }
        }
        self.reply
    }

    pub fn has_valid_text(&self) -> bool {
        str::from_utf8(&self.pool).is_ok()
    }

    pub fn finish(mut self) -> Vec<u8> {
        let header = [MAGIC, self.count(), self.edges.len() as u32, self.pool.len() as u32];
        self.reply[..HEADER_BYTES].copy_from_slice(header.map(u32::to_le_bytes).as_flattened());
        self.reply.extend_from_slice(self.edges.as_flattened().as_flattened());
        self.reply.extend_from_slice(&self.pool);
        self.reply
    }

    fn count(&self) -> u32 {
        ((self.reply.len() - HEADER_BYTES) / size_of::<Node>()) as u32
    }
}
