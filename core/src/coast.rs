//! Land and water, and the borders between countries, from Natural Earth (public domain), baked into `data/land.bin` by `examples/coast.rs`: points in hundredths of a degree,
//! each the difference to the one before as a variable-length number.
//!
//! ```text
//! "BOR1", then the outlines and after them the borders: their count, then each: count of points, the points (east, north as zigzag
//! differences)
//! ```

use std::sync::OnceLock;

const MAGIC: &[u8; 4] = b"BOR1";
/// Squares per degree of the picture of land and sea.
const FINE: usize = 4;
const WIDE: usize = 360 * FINE;
const HIGH: usize = 180 * FINE;

/// Degrees east and north.
pub type Line = Vec<[f32; 2]>;

pub struct Land {
    /// Closed ones: of the land, and of the lakes in it.
    pub outlines: Vec<Line>,
    pub borders: Vec<Line>,
    /// Row by row from the south pole on, each from 180 degrees west: land or sea.
    squares: Vec<bool>,
}

impl Land {
    pub fn get() -> &'static Land {
        static LAND: OnceLock<Land> = OnceLock::new();
        LAND.get_or_init(|| {
            let [outlines, borders] = decode(include_bytes!("../data/land.bin")).unwrap_or_default();
            Land::new(outlines, borders)
        })
    }

    fn new(outlines: Vec<Line>, borders: Vec<Line>) -> Land {
        let mut squares = vec![false; WIDE * HIGH];
        for (row, line) in squares.chunks_mut(WIDE).enumerate() {
            // where the outlines cross the middle of this row; between the first and the second crossing is land, and so on (a lake crosses
            // twice inside the land)
            let y = (row as f32 + 0.5) / FINE as f32 - 90.0;
            let mut at: Vec<f32> = vec![];
            for o in &outlines {
                for (i, b) in o.iter().enumerate() {
                    let a = o[(i + o.len() - 1) % o.len()];
                    if (a[1] > y) != (b[1] > y) {
                        at.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
            }
            at.sort_by(f32::total_cmp);
            for w in at.as_chunks::<2>().0 {
                let x = |lon: f32| (((lon + 180.0) * FINE as f32 - 0.5).ceil().max(0.0) as usize).min(WIDE);
                line[x(w[0])..x(w[1])].fill(true);
            }
        }
        Land { outlines, borders, squares }
    }

    /// How much of this spot is land, 0 to 1 (between the two at a coast).
    pub fn at(&self, lat: f64, lon: f64) -> f32 {
        let x = (lon + 180.0).rem_euclid(360.0) * FINE as f64 - 0.5;
        let y = ((lat + 90.0) * FINE as f64 - 0.5).clamp(0.0, HIGH as f64 - 1.001);
        let (left, low) = (x.floor(), y.floor());
        let (right, up) = ((x - left) as f32, (y - low) as f32);
        let one = |dx: i64, dy: usize| {
            let column = (left as i64 + dx).rem_euclid(WIDE as i64) as usize;
            f32::from(u8::from(self.squares[(low as usize + dy) * WIDE + column]))
        };
        let row = |dy| one(0, dy) * (1.0 - right) + one(1, dy) * right;
        row(0) * (1.0 - up) + row(1) * up
    }
}

/// Whether the line between these two points is a coast, and not the edge of the flat map that the outlines were cut at.
pub fn is_coast(a: [f32; 2], b: [f32; 2]) -> bool {
    !(a[0].abs() > 179.9 && b[0].abs() > 179.9 || a[1] < -89.9 && b[1] < -89.9)
}

pub fn encode(lists: [&[Vec<[i32; 2]>]; 2]) -> Vec<u8> {
    fn number(out: &mut Vec<u8>, mut v: u32) {
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }
    let mut out = MAGIC.to_vec();
    for list in lists {
        number(&mut out, list.len() as u32);
        for o in list {
            number(&mut out, o.len() as u32);
            let mut last = [0, 0];
            for p in o {
                for k in 0..2 {
                    let d: i32 = p[k] - last[k];
                    number(&mut out, ((d << 1) ^ (d >> 31)) as u32);
                }
                last = *p;
            }
        }
    }
    out
}

fn decode(data: &[u8]) -> Option<[Vec<Line>; 2]> {
    let mut rest = data.strip_prefix(MAGIC)?;
    let mut number = || {
        let mut v = 0u32;
        for shift in (0..32).step_by(7) {
            let (b, more) = rest.split_first()?;
            rest = more;
            v |= u32::from(b & 0x7f) << shift;
            if *b < 0x80 {
                return Some(v);
            }
        }
        None
    };
    let mut lists = [vec![], vec![]];
    for list in &mut lists {
        for _ in 0..number()? {
            let (mut o, mut last) = (vec![], [0i32, 0i32]);
            for _ in 0..number()? {
                for l in &mut last {
                    let d = number()?;
                    *l += (d >> 1) as i32 ^ -((d & 1) as i32);
                }
                o.push(last.map(|x| x as f32 / 100.0));
            }
            list.push(o);
        }
    }
    Some(lists)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_reads_back_as_written() {
        let o = vec![vec![[-18000, 9000], [12, -34], [0, 0]], vec![[1, 1], [2, 2], [3, -3]]];
        let data = encode([&o, &o[1..]]);
        let [outlines, borders] = decode(&data).unwrap();
        assert_eq!(outlines[0], [[-180.0, 90.0], [0.12, -0.34], [0.0, 0.0]]);
        assert_eq!((outlines.len(), &borders[0]), (2, &outlines[1]));
        assert!(decode(&data[..data.len() - 1]).is_none() && decode(b"PNG").is_none());
    }

    #[test]
    fn land_and_sea() {
        let land = Land::get();
        assert!(land.outlines.len() > 300 && land.borders.len() > 200);
        for (what, lat, lon) in [("Winnipeg", 49.9, -97.1), ("Siberia", 65.0, 110.0), ("Antarctica", -85.0, 10.0), ("Alaska", 65.0, -153.0)]
        {
            assert_eq!(land.at(lat, lon), 1.0, "{what}");
        }
        for (what, lat, lon) in
            [("the North Sea", 56.0, 3.0), ("Lake Superior", 47.7, -87.5), ("the north pole", 90.0, 0.0), ("the Pacific", 0.0, -179.99)]
        {
            assert_eq!(land.at(lat, lon), 0.0, "{what}");
        }
    }
}
