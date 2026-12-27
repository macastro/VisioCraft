//! Handwritten capitals and digits to text. Each letter is a cloud of points compared with
//! outlines written here (nearest-cloud matching); pen strokes that overlap from left to right
//! make one letter, wide gaps make spaces and lower strokes make new lines.

use std::sync::OnceLock;

use visiocraft_doc::kurbo::{Point, Rect};

const N: usize = 32;
type Cloud = Vec<Point>;

/// Letters as strokes (`;` between them) of `x,y` points, y up, in a box one unit tall.
const LETTERS: &[(char, &str)] = &[
    ('A', "0,0 .35,1 .7,0; .13,.38 .57,.38"),
    ('B', "0,0 0,1; 0,1 .4,.97 .52,.77 .4,.55 0,.52; 0,.52 .45,.48 .6,.26 .45,.04 0,0"),
    ('C', ".65,.83 .45,.99 .2,.93 .03,.7 0,.5 .03,.3 .2,.07 .45,.01 .65,.17"),
    ('D', "0,0 0,1; 0,1 .35,.95 .6,.75 .67,.5 .6,.25 .35,.05 0,0"),
    ('E', ".6,1 0,1 0,0 .6,0; 0,.52 .5,.52"),
    ('F', ".6,1 0,1 0,0; 0,.52 .5,.52"),
    ('G', ".65,.83 .45,.99 .2,.93 .03,.7 0,.5 .03,.3 .2,.07 .45,.01 .67,.15 .67,.45 .4,.45"),
    ('H', "0,0 0,1; .65,0 .65,1; 0,.5 .65,.5"),
    ('I', "0,0 0,1"),
    ('J', ".5,1 .5,.25 .4,.05 .2,0 .03,.1 0,.28"),
    ('K', "0,0 0,1; .62,1 0,.42; .2,.6 .65,0"),
    ('L', "0,1 0,0 .58,0"),
    ('M', "0,0 .05,1 .42,.3 .8,1 .85,0"),
    ('N', "0,0 0,1 .65,0 .65,1"),
    ('O', ".36,1 .12,.88 0,.5 .12,.12 .36,0 .6,.12 .72,.5 .6,.88 .36,1"),
    ('P', "0,0 0,1; 0,1 .42,.97 .58,.74 .42,.5 0,.47"),
    ('Q', ".36,1 .12,.88 0,.5 .12,.12 .36,0 .6,.12 .72,.5 .6,.88 .36,1; .42,.28 .78,-.06"),
    ('R', "0,0 0,1; 0,1 .42,.97 .57,.75 .42,.52 0,.5; .25,.5 .62,0"),
    ('S', ".58,.86 .38,1 .13,.95 .02,.76 .13,.58 .42,.45 .58,.27 .47,.06 .23,0 0,.14"),
    ('T', "0,1 .72,1; .36,1 .36,0"),
    ('U', "0,1 0,.3 .1,.07 .33,0 .55,.07 .65,.3 .65,1"),
    ('V', "0,1 .35,0 .7,1"),
    ('W', "0,1 .22,0 .47,.75 .72,0 .95,1"),
    ('X', "0,1 .65,0; .65,1 0,0"),
    ('Y', "0,1 .35,.5 .7,1; .35,.5 .35,0"),
    ('Z', "0,1 .65,1 0,0 .65,0"),
    ('1', "0,.72 .28,1 .28,0"),
    ('2', "0,.78 .12,.96 .34,1 .53,.88 .55,.68 .38,.42 0,0 .6,0"),
    ('3', ".02,.88 .25,1 .5,.9 .52,.7 .38,.55 .2,.52 .42,.48 .57,.28 .45,.06 .22,0 0,.12"),
    ('4', ".45,0 .45,1 0,.32 .65,.32"),
    ('5', ".55,1 .08,1 .04,.56 .3,.62 .54,.48 .57,.24 .42,.04 .2,0 0,.1"),
    ('6', ".5,.98 .22,.78 .05,.45 .04,.2 .2,.01 .44,.03 .56,.22 .46,.44 .24,.48 .06,.3"),
    ('7', "0,1 .6,1 .22,0"),
    ('8', ".3,.53 .08,.66 .06,.87 .28,1 .5,.88 .48,.66 .3,.53 .06,.36 .04,.12 .3,0 .56,.12 .54,.36 .3,.53"),
    ('9', ".54,.72 .42,.54 .18,.52 .03,.7 .1,.93 .32,1 .52,.88 .55,.65 .5,.3 .36,0"),
];

/// Evenly spaced points along the strokes, centred and scaled to one unit.
fn cloud(strokes: &[Vec<Point>]) -> Option<Cloud> {
    let length: f64 = strokes.iter().flat_map(|s| s.windows(2)).map(|w| (w[1] - w[0]).hypot()).sum();
    if !(length.is_finite() && length > 1e-9) {
        return None;
    }
    let step = length / (N - 1) as f64;
    let mut out: Cloud = Vec::with_capacity(N);
    let mut ahead = 0.0;
    for w in strokes.iter().flat_map(|s| s.windows(2)) {
        let len = (w[1] - w[0]).hypot();
        while ahead <= len && len > 0.0 && out.len() < N {
            out.push(w[0].lerp(w[1], ahead / len));
            ahead += step;
        }
        ahead -= len;
    }
    let last = strokes.last().and_then(|s| s.last()).copied()?;
    out.resize(N, last);
    let b = out.iter().skip(1).fold(Rect::from_points(out[0], out[0]), |r, p| r.union_pt(*p));
    let k = 1.0 / b.width().max(b.height()).max(1e-9);
    let (sx, sy) = out.iter().fold((0.0, 0.0), |a, p| (a.0 + p.x, a.1 + p.y));
    let c = Point::new(sx / N as f64, sy / N as f64);
    Some(out.iter().map(|p| ((*p - c) * k).to_point()).collect())
}

/// How far two clouds are, pairing each point with the nearest free one.
fn distance(a: &Cloud, b: &Cloud, start: usize) -> f64 {
    let mut free = [true; N];
    let mut sum = 0.0;
    for i in 0..N {
        let Some(p) = a.get((start + i) % N) else { continue };
        let near =
            b.iter().enumerate().filter(|(j, _)| free.get(*j) == Some(&true)).map(|(j, q)| (j, (*q - *p).hypot())).min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((j, d)) = near {
            if let Some(f) = free.get_mut(j) {
                *f = false;
            }
            sum += d * (1.0 - i as f64 / N as f64);
        }
    }
    sum
}

fn templates() -> &'static [(char, Cloud)] {
    static T: OnceLock<Vec<(char, Cloud)>> = OnceLock::new();
    T.get_or_init(|| LETTERS.iter().filter_map(|(c, d)| Some((*c, cloud(&strokes_of(d))?))).collect())
}

fn strokes_of(d: &str) -> Vec<Vec<Point>> {
    let point = |p: &str| p.split_once(',').and_then(|(x, y)| Some(Point::new(x.parse().ok()?, y.parse().ok()?)));
    d.split(';').map(|s| s.split_whitespace().filter_map(point).collect()).collect()
}

/// The letter a few strokes look like.
fn letter(strokes: &[Vec<Point>]) -> Option<char> {
    let c = cloud(strokes)?;
    let score = |t: &Cloud| (0..N).step_by(5).map(|i| distance(&c, t, i).min(distance(t, &c, i))).fold(f64::INFINITY, f64::min);
    templates().iter().map(|(ch, t)| (*ch, score(t))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

fn bounds(s: &[Point]) -> Rect {
    let first = s.first().copied().unwrap_or(Point::ZERO);
    s.iter().fold(Rect::from_points(first, first), |r, p| r.union_pt(*p))
}

/// The text written by some strokes, in page coordinates (y up).
pub fn read(strokes: &[Vec<Point>]) -> String {
    let mut all: Vec<(Rect, &Vec<Point>)> = strokes.iter().filter(|s| s.len() > 1).take(400).map(|s| (bounds(s), s)).collect();
    // Nothing, or only dots: no letter to read.
    if all.iter().all(|x| x.0.width().max(x.0.height()) < 1e-6) {
        return String::new();
    }
    let mut heights: Vec<f64> = all.iter().map(|x| x.0.height()).collect();
    heights.sort_by(f64::total_cmp);
    // Bars are flat, so the letters' height is near the tallest strokes.
    let tall = heights.get(heights.len() * 3 / 4).copied().unwrap_or(1.0).max(1e-6);
    all.sort_by(|a, b| b.0.center().y.total_cmp(&a.0.center().y));
    let mut lines: Vec<(Rect, Vec<(Rect, &Vec<Point>)>)> = Vec::new();
    for (r, s) in all {
        match lines.last_mut().filter(|l| r.center().y > l.0.y0 - tall * 0.15) {
            Some(l) => {
                l.0 = l.0.union(r);
                l.1.push((r, s));
            }
            None => lines.push((r, vec![(r, s)])),
        }
    }
    let mut out = Vec::new();
    for (_, mut line) in lines {
        line.sort_by(|a, b| a.0.x0.total_cmp(&b.0.x0));
        let mut letters: Vec<(Rect, Vec<Vec<Point>>)> = Vec::new();
        for (r, s) in line {
            // Strokes that overlap or touch belong to the same letter.
            match letters.last_mut().filter(|l| r.x0 < l.0.x1 + tall * 0.08) {
                Some(l) => {
                    l.0 = l.0.union(r);
                    l.1.push(s.clone());
                }
                None => letters.push((r, vec![s.clone()])),
            }
        }
        let mut text = String::new();
        let mut end = f64::INFINITY;
        for (r, s) in &letters {
            if r.x0 - end > tall * 0.55 {
                text.push(' ');
            }
            end = r.x1;
            if r.height() < tall * 0.25 {
                text.push(if r.width() > tall * 0.2 { '-' } else { '.' });
            } else if let Some(c) = letter(s) {
                text.push(c);
            }
        }
        out.push(zeros(&text));
    }
    out.join("\n")
}

/// An O among digits is a zero, and a lone bar is a one.
fn zeros(t: &str) -> String {
    let word = |w: &str| {
        if w.chars().any(|c| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || matches!(c, 'O' | 'I' | '.' | '-')) {
            w.replace('O', "0").replace('I', "1")
        } else {
            w.to_string()
        }
    };
    t.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes a text letter by letter, a little uneven like a hand does.
    fn write(text: &str) -> Vec<Vec<Point>> {
        let mut out = Vec::new();
        let mut x = 0.0;
        for (i, c) in text.chars().enumerate() {
            let Some((_, d)) = LETTERS.iter().find(|l| l.0 == if c == '0' { 'O' } else { c }) else {
                x += 0.8;
                continue;
            };
            let k = 1.0 + 0.06 * (i as f64).sin();
            let mut wide: f64 = 0.0;
            for s in strokes_of(d) {
                wide = wide.max(s.iter().map(|p| p.x).fold(0.0, f64::max));
                let bend = |p: &Point| Point::new(x + p.x * k + 0.03 * (p.y * 5.0 + i as f64).sin(), p.y * k + 0.025 * (p.x * 7.0).cos());
                out.push(s.iter().map(bend).collect());
            }
            x += wide * k + 0.22;
        }
        out
    }

    #[test]
    fn reads_capitals_and_digits() {
        for t in ["HOLA", "RED 25", "BUZON", "FLUJO", "CHIP 4 X 763", "MAPA 1980"] {
            assert_eq!(read(&write(t)), t);
        }
        assert_eq!(read(&[]), "");
        assert_eq!(read(&[vec![Point::ZERO, Point::ZERO]]).len(), 0);
    }
}
