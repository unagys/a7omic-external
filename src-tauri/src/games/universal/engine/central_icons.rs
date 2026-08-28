use std::sync::LazyLock;

use crate::shared::math::Vec2;

pub(super) struct IconMesh {
    pub(super) points: Vec<Vec2>,
    pub(super) indices: Vec<u32>,
}

struct IconData {
    points: Vec<Vec2>,
    indices: Vec<u32>,
}

static __HEART: LazyLock<IconData> = LazyLock::new(|| {
    load(include_str!(
        "../../../../../v2_ui_beta/src/assets/icons/central-icons-fill/heart.svg"
    ))
});
static __COMPASS_POINTER: LazyLock<IconData> = LazyLock::new(|| {
    load(include_str!(
        "../../../../../v2_ui_beta/src/assets/icons/central-icons-fill/compass-pointer.svg"
    ))
});

pub(super) fn heart(center: Vec2, size: f32) -> IconMesh {
    place(&__HEART, center, size)
}

pub(super) fn compass_pointer(center: Vec2, size: f32) -> IconMesh {
    place(&__COMPASS_POINTER, center, size)
}

fn place(icon: &IconData, center: Vec2, size: f32) -> IconMesh {
    let scale = size / 24.0;
    IconMesh {
        points: icon
            .points
            .iter()
            .map(|point| Vec2 {
                x: center.x + (point.x - 12.0) * scale,
                y: center.y + (point.y - 12.0) * scale,
            })
            .collect(),
        indices: icon.indices.clone(),
    }
}

fn load(source: &str) -> IconData {
    let path = source
        .split("<path d=\"")
        .nth(1)
        .and_then(|value| value.split('"').next())
        .expect("central icon path is missing");
    let mut points = parse(path);
    if points.first() == points.last() {
        points.pop();
    }
    let indices = triangulate(&points);
    IconData { points, indices }
}

#[derive(Clone, Copy)]
enum Token {
    Command(char),
    Number(f32),
}

fn parse(path: &str) -> Vec<Vec2> {
    let tokens = tokenize(path);
    let mut points = Vec::new();
    let mut index = 0;
    let mut command = ' ';
    let mut current = Vec2::default();
    let mut start = Vec2::default();

    while index < tokens.len() {
        if let Token::Command(next) = tokens[index] {
            command = next;
            index += 1;
            if command == 'Z' || command == 'z' {
                points.push(start);
                current = start;
                continue;
            }
        }
        match command {
            'M' => {
                current = point(&tokens, &mut index);
                start = current;
                points.push(current);
                command = 'L';
            }
            'L' => {
                current = point(&tokens, &mut index);
                points.push(current);
            }
            'C' => {
                let first = point(&tokens, &mut index);
                let second = point(&tokens, &mut index);
                let end = point(&tokens, &mut index);
                for step in 1..=5 {
                    let t = step as f32 / 5.0;
                    points.push(cubic(current, first, second, end, t));
                }
                current = end;
            }
            _ => panic!("unsupported central icon path command: {command}"),
        }
    }
    points
}

fn tokenize(path: &str) -> Vec<Token> {
    let bytes = path.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphabetic() {
            tokens.push(Token::Command(byte as char));
            index += 1;
            continue;
        }
        if byte == b' ' || byte == b',' {
            index += 1;
            continue;
        }
        let start = index;
        index += 1;
        while index < bytes.len()
            && (bytes[index].is_ascii_digit()
                || matches!(bytes[index], b'.' | b'-' | b'+' | b'e' | b'E'))
        {
            if matches!(bytes[index], b'-' | b'+') && !matches!(bytes[index - 1], b'e' | b'E') {
                break;
            }
            index += 1;
        }
        let value = path[start..index]
            .parse::<f32>()
            .expect("central icon contains an invalid number");
        tokens.push(Token::Number(value));
    }
    tokens
}

fn point(tokens: &[Token], index: &mut usize) -> Vec2 {
    let x = number(tokens, index);
    let y = number(tokens, index);
    Vec2 { x, y }
}

fn number(tokens: &[Token], index: &mut usize) -> f32 {
    let Token::Number(value) = tokens[*index] else {
        panic!("central icon coordinate is missing");
    };
    *index += 1;
    value
}

fn cubic(start: Vec2, first: Vec2, second: Vec2, end: Vec2, t: f32) -> Vec2 {
    let inverse = 1.0 - t;
    Vec2 {
        x: inverse.powi(3) * start.x
            + 3.0 * inverse.powi(2) * t * first.x
            + 3.0 * inverse * t.powi(2) * second.x
            + t.powi(3) * end.x,
        y: inverse.powi(3) * start.y
            + 3.0 * inverse.powi(2) * t * first.y
            + 3.0 * inverse * t.powi(2) * second.y
            + t.powi(3) * end.y,
    }
}

fn triangulate(points: &[Vec2]) -> Vec<u32> {
    let clockwise = area(points) > 0.0;
    let mut remaining = (0..points.len()).collect::<Vec<_>>();
    let mut triangles = Vec::with_capacity(points.len().saturating_sub(2) * 3);
    let mut guard = 0;
    while remaining.len() > 2 && guard < points.len() * points.len() {
        let mut clipped = false;
        for position in 0..remaining.len() {
            let previous = remaining[(position + remaining.len() - 1) % remaining.len()];
            let current = remaining[position];
            let next = remaining[(position + 1) % remaining.len()];
            if !convex(points[previous], points[current], points[next], clockwise) {
                continue;
            }
            if remaining.iter().copied().any(|candidate| {
                candidate != previous
                    && candidate != current
                    && candidate != next
                    && inside(
                        points[candidate],
                        points[previous],
                        points[current],
                        points[next],
                    )
            }) {
                continue;
            }
            triangles.extend([previous as u32, current as u32, next as u32]);
            remaining.remove(position);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
        guard += 1;
    }
    if remaining.len() == 3 {
        triangles.extend(remaining.into_iter().map(|index| index as u32));
    }
    triangles
}

fn area(points: &[Vec2]) -> f32 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .map(|(left, right)| left.x * right.y - right.x * left.y)
        .sum::<f32>()
        * 0.5
}

fn convex(previous: Vec2, current: Vec2, next: Vec2, clockwise: bool) -> bool {
    let cross = (current.x - previous.x) * (next.y - current.y)
        - (current.y - previous.y) * (next.x - current.x);
    if clockwise {
        cross > 0.00001
    } else {
        cross < -0.00001
    }
}

fn inside(point: Vec2, first: Vec2, second: Vec2, third: Vec2) -> bool {
    let first_sign = sign(point, first, second);
    let second_sign = sign(point, second, third);
    let third_sign = sign(point, third, first);
    let epsilon = 0.00001;
    (first_sign > epsilon && second_sign > epsilon && third_sign > epsilon)
        || (first_sign < -epsilon && second_sign < -epsilon && third_sign < -epsilon)
}

fn sign(point: Vec2, first: Vec2, second: Vec2) -> f32 {
    (point.x - second.x) * (first.y - second.y) - (first.x - second.x) * (point.y - second.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn central_icons_keep_their_filled_svg_paths() {
        let heart = heart(Vec2::default(), 12.0);
        let compass = compass_pointer(Vec2::default(), 12.0);

        assert!(heart.points.len() > 40);
        assert!(compass.points.len() > 15);
        assert_eq!(heart.indices.len(), (heart.points.len() - 2) * 3);
        assert_eq!(compass.indices.len(), (compass.points.len() - 2) * 3);
    }
}
