//! The sign itself, drawn by hand: no file, and sharp at every size.

/// What the sign says without words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// The keys have the meanings of the settings file.
    On,
    /// They type as they are printed, because somebody wants it so.
    Off,
    /// They type as they are printed, and something is wrong.
    Trouble,
}

type Point = (f32, f32);
/// Lines with round ends, in a square from 0 to 1, and half their width.
type Lines = &'static [(Point, Point, f32)];

const LETTER_K: Lines = &[
    ((0.34, 0.25), (0.34, 0.75), 0.07),
    ((0.68, 0.25), (0.40, 0.53), 0.065),
    ((0.50, 0.46), (0.69, 0.75), 0.065),
];
const TWO_BARS: Lines = &[
    ((0.38, 0.30), (0.38, 0.70), 0.08),
    ((0.62, 0.30), (0.62, 0.70), 0.08),
];
const EXCLAMATION: Lines = &[
    ((0.50, 0.25), (0.50, 0.54), 0.08),
    ((0.50, 0.74), (0.50, 0.74), 0.085),
];

/// Red, green, blue.
const GREEN: [f32; 3] = [22.0, 128.0, 77.0];
const GREY: [f32; 3] = [107.0, 114.0, 128.0];
const ORANGE: [f32; 3] = [206.0, 74.0, 10.0];

/// Each point is looked at this often in both directions, for smooth edges.
const FINE: u16 = 6;

/// `size` rows of `size` points from the top left, each blue, green, red and
/// how much it covers, as Windows wants it.
#[must_use]
pub fn draw(look: Look, size: u16) -> Vec<[u8; 4]> {
    let (lines, colour) = match look {
        Look::On => (LETTER_K, GREEN),
        Look::Off => (TWO_BARS, GREY),
        Look::Trouble => (EXCLAMATION, ORANGE),
    };
    let points = (0..size).flat_map(|y| (0..size).map(move |x| (x, y)));
    points
        .map(|(x, y)| {
            let (mut inside, mut white) = (0u16, 0u16);
            for step in 0..FINE * FINE {
                let part = |whole: u16, part: u16| {
                    (f32::from(whole) + (f32::from(part) + 0.5) / f32::from(FINE)) / f32::from(size)
                };
                let point = (part(x, step % FINE), part(y, step / FINE));
                let is_white = lines.iter().any(|line| is_on(point, line));
                inside += u16::from(is_inside(point));
                white += u16::from(is_white);
            }
            let share = |count: u16| f32::from(count) / f32::from(FINE * FINE);
            let whiteness = if inside == 0 {
                0.0
            } else {
                share(white) / share(inside)
            };
            let [red, green, blue] =
                colour.map(|part| byte(part + (255.0 - part) * whiteness.min(1.0)));
            [blue, green, red, byte(255.0 * share(inside))]
        })
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// A square with round corners.
fn is_inside((x, y): Point) -> bool {
    const EDGE: f32 = 0.04;
    const CORNER: f32 = 0.22;
    let beyond = |at: f32| ((at - 0.5).abs() - (0.5 - EDGE - CORNER)).max(0.0);
    beyond(x).hypot(beyond(y)) <= CORNER
}

fn is_on((x, y): Point, &((ax, ay), (bx, by), half): &(Point, Point, f32)) -> bool {
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx * dx + dy * dy;
    let along = if length == 0.0 {
        0.0
    } else {
        ((x - ax) * dx + (y - ay) * dy) / length
    };
    let along = along.clamp(0.0, 1.0);
    (x - ax - along * dx).hypot(y - ay - along * dy) <= half
}

/// The pictures of one look as an icon file or a resource wants them: the header
/// of each picture and its rows from the bottom, then an empty mask.
#[must_use]
pub fn bitmap(look: Look, size: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(40u32.to_le_bytes());
    bytes.extend(u32::from(size).to_le_bytes());
    bytes.extend((u32::from(size) * 2).to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(32u16.to_le_bytes());
    bytes.extend([0; 24]);
    let points = draw(look, size);
    for row in points.chunks(usize::from(size.max(1))).rev() {
        bytes.extend(row.iter().flatten());
    }
    let mask = usize::from(size).div_ceil(32) * 4 * usize::from(size);
    bytes.resize(bytes.len() + mask, 0);
    bytes
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn the_looks_differ_and_have_clear_corners() {
        let all = [Look::On, Look::Off, Look::Trouble].map(|look| draw(look, 16));
        assert!(all.iter().all(|points| points.len() == 256));
        assert!(all
            .iter()
            .all(|p| p.first().is_some_and(|corner| corner[3] == 0)));
        assert!(all[0] != all[1] && all[1] != all[2]);
        // Whoever cannot see colours sees the shape.
        let white = |points: &Vec<[u8; 4]>| points.iter().map(|p| p[0] > 200).collect::<Vec<_>>();
        assert!(white(&all[0]) != white(&all[1]) && white(&all[1]) != white(&all[2]));
    }
}
