//! A small mutation fuzzer for every reader (no `unsafe`, no external tools): seeds are valid
//! files of each format; mutations flip, insert, delete and splice bytes. Readers must return
//! `Ok` or `Err`, never panic. `cargo test` runs a short pass; `visiocraft-cli fuzz N` a long one.

/// xorshift64*: deterministic, so failures reproduce from the seed.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.max(1))
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next_u64() % n as u64) as usize }
    }
}

/// Mutates `data` a few times.
pub fn mutate(data: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut v = data.to_vec();
    let n = 1 + rng.below(8);
    const TOKENS: &[&[u8]] = &[
        b"<",
        b">",
        b"\"",
        b"&amp;",
        b"</",
        b"-->",
        b"{",
        b"}",
        b"[",
        b"]",
        b"(",
        b")",
        b"\n",
        b"%",
        b"=",
        b"\0",
        b"\xff\xfe",
        b"1e999",
        b"-1",
        b"NaN",
    ];
    for _ in 0..n {
        if v.is_empty() {
            v.push(b'<');
        }
        let at = rng.below(v.len());
        match rng.below(5) {
            0 => {
                if let Some(b) = v.get_mut(at) {
                    *b ^= 1 << rng.below(8);
                }
            }
            1 => {
                let t = TOKENS[rng.below(TOKENS.len())];
                for (i, b) in t.iter().enumerate() {
                    v.insert((at + i).min(v.len()), *b);
                }
            }
            2 => {
                let len = rng.below(16).min(v.len() - at);
                v.drain(at..at + len);
            }
            3 => {
                let from = rng.below(v.len());
                let len = rng.below(32).min(v.len() - from);
                let chunk: Vec<u8> = v[from..from + len].to_vec();
                for (i, b) in chunk.into_iter().enumerate() {
                    v.insert((at + i).min(v.len()), b);
                }
            }
            _ => v.truncate(at),
        }
    }
    v
}

/// Runs `iterations` mutations of each seed through its reader; returns how many inputs ran.
pub fn run(seeds: &[(&str, Vec<u8>)], iterations: usize, seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let mut count = 0;
    for (ext, data) in seeds {
        let name = format!("fuzz.{ext}");
        for _ in 0..iterations {
            let input = mutate(data, &mut rng);
            let _ = crate::read(&name, &input);
            count += 1;
        }
    }
    count
}

/// Seeds for every text reader (VSDX seeds come from the writer: see the engine's corpus).
pub fn text_seeds() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("mmd", b"flowchart TD\n A[Inicio] --> B{Ok?}\n B -->|Si| C([Fin])\n subgraph S\n C\n end\n".to_vec()),
        ("mmd", b"sequenceDiagram\n participant A\n A->>B: hola\n B-->>A: adios\n".to_vec()),
        ("mmd", b"classDiagram\n class A {\n +x\n }\n A <|-- B\n".to_vec()),
        ("mmd", b"erDiagram\n A ||--o{ B : tiene\n A {\n int id\n }\n".to_vec()),
        ("mmd", b"mindmap\n  root((R))\n    a\n      b\n".to_vec()),
        ("puml", b"@startuml\nclass A\nA <|-- B\nA -> C : x\n@enduml\n".to_vec()),
        ("dot", b"digraph G { rankdir=LR; a [label=\"A\", shape=box]; a -> b -> c [label=\"x\"]; subgraph cluster_1 { label=\"g\"; c; } }".to_vec()),
        ("svg", br##"<svg width="100" height="50" viewBox="0 0 100 50"><rect x="1" y="1" width="40" height="20" fill="#f00"/><path d="M1 1 C 5 5 10 10 20 1 Z"/><text x="5" y="40">t</text></svg>"##.to_vec()),
        ("drawio", br#"<mxfile><diagram name="a"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="2" value="x" style="rhombus" vertex="1" parent="1"><mxGeometry x="1" y="1" width="50" height="40" as="geometry"/></mxCell><mxCell id="3" edge="1" source="2" target="2" parent="1"><mxGeometry relative="1" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>"#.to_vec()),
        ("vdx", br#"<VisioDocument><Pages><Page ID="0"><Shapes><Shape ID="1"><XForm><PinX>1</PinX></XForm><Geom IX="0"><MoveTo IX="1"><X>0</X><Y>0</Y></MoveTo></Geom><Text>t</Text></Shape></Shapes><Connects><Connect FromSheet="1" FromCell="BeginX" ToSheet="1"/></Connects></Page></Pages></VisioDocument>"#.to_vec()),
        ("vcraft", br#"{"format":"vcraft","version":1,"document":{"meta":{},"pages":[],"masters":{},"next_id":1}}"#.to_vec()),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn readers_survive_mutations() {
        let n = super::run(&super::text_seeds(), 300, 0x5EED);
        assert!(n >= 3000);
    }
}
