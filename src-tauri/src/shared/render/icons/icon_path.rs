use std::sync::Arc;

use lyon_tessellation::math::Point;
use lyon_tessellation::path::Path;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers,
};

use crate::shared::shared_math::Vec2;

pub(super) struct IconData {
    pub(super) points: Arc<[Vec2]>,
    pub(super) indices: Arc<[u32]>,
}

#[derive(Clone, Copy)]
enum Token {
    Command(char),
    Number(f32),
}

pub(super) fn load(source: &str) -> IconData {
    let mut geometry = VertexBuffers::<Vec2, u32>::new();
    let mut tessellator = FillTessellator::new();

    // these embedded centralicons use untransformed, filled paths in a 24px viewbox.
    for tag in source.split("<path").skip(1) {
        let tag = tag
            .split('>')
            .next()
            .expect("shared icon path is incomplete");
        let path = tag
            .split("d=\"")
            .nth(1)
            .and_then(|value| value.split('"').next())
            .expect("shared icon path is missing");
        let rule = if tag.contains("fill-rule=\"evenodd\"") {
            FillRule::EvenOdd
        } else {
            FillRule::NonZero
        };
        let options = FillOptions::default()
            .with_fill_rule(rule)
            .with_tolerance(0.02);

        tessellator
            .tessellate_path(
                &parse(path),
                &options,
                &mut BuffersBuilder::new(&mut geometry, |vertex: FillVertex<'_>| {
                    let position = vertex.position();
                    Vec2 {
                        x: position.x,
                        y: position.y,
                    }
                }),
            )
            .expect("shared icon fill could not be tessellated");
    }
    assert!(
        !geometry.indices.is_empty(),
        "shared icon has no filled paths"
    );

    IconData {
        points: geometry.vertices.into(),
        indices: geometry.indices.into(),
    }
}

fn parse(path: &str) -> Path {
    let tokens = tokenize(path);
    let mut builder = Path::builder();
    let mut index = 0;
    let mut command = ' ';
    let mut current = Point::zero();
    let mut start = Point::zero();
    let mut open = false;

    while index < tokens.len() {
        if let Token::Command(next) = tokens[index] {
            command = next;
            index += 1;
            if command == 'Z' || command == 'z' {
                builder.end(true);
                current = start;
                open = false;
                continue;
            }
        }
        match command {
            'M' => {
                if open {
                    builder.end(true);
                }
                current = point(&tokens, &mut index);
                start = current;
                builder.begin(current);
                open = true;
                command = 'L';
            }
            'L' => {
                current = point(&tokens, &mut index);
                builder.line_to(current);
            }
            'H' => {
                current.x = number(&tokens, &mut index);
                builder.line_to(current);
            }
            'V' => {
                current.y = number(&tokens, &mut index);
                builder.line_to(current);
            }
            'C' => {
                let first = point(&tokens, &mut index);
                let second = point(&tokens, &mut index);
                let end = point(&tokens, &mut index);
                builder.cubic_bezier_to(first, second, end);
                current = end;
            }
            _ => panic!("unsupported shared icon path command: {command}"),
        }
    }
    if open {
        builder.end(true);
    }
    builder.build()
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
        if byte.is_ascii_whitespace() || byte == b',' {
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
            .expect("shared icon contains an invalid number");
        tokens.push(Token::Number(value));
    }
    tokens
}

fn point(tokens: &[Token], index: &mut usize) -> Point {
    let x = number(tokens, index);
    let y = number(tokens, index);
    Point::new(x, y)
}

fn number(tokens: &[Token], index: &mut usize) -> f32 {
    let Token::Number(value) = tokens[*index] else {
        panic!("shared icon coordinate is missing");
    };
    *index += 1;
    value
}

#[cfg(test)]
#[path = "icon_path/__tests.rs"]
mod tests;
