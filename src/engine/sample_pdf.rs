use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Bookmark, Document, Object, Stream, StringFormat};

use crate::model::BlankPageStyle;

/// Escapes and encodes text to Windows-1252 (WinAnsi) bytes for Type1 PDF Helvetica streams.
pub fn encode_winansi(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for ch in s.chars() {
        let b = match ch {
            ' '..='~' => ch as u8,
            '\u{20AC}' => 0x80, // €
            '\u{201A}' => 0x82,
            '\u{201E}' => 0x84,
            '\u{2026}' => 0x85, // …
            '\u{2020}' => 0x86,
            '\u{2021}' => 0x87,
            '\u{2030}' => 0x89,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            '\u{2022}' => 0x95, // •
            '\u{2013}' => 0x96, // –
            '\u{2014}' => 0x97, // —
            '\u{2122}' => 0x99,
            '\u{00A0}'..='\u{00FF}' => ch as u8, // Covers äöüßÄÖÜéèà£°±×÷µ§ etc.
            '\n' | '\r' => b' ',
            '\t' => b' ',
            _ => b'?',
        };
        out.push(b);
    }
    out
}

fn op_text(font: &str, size: f32, x: f32, y: f32, text: &str) -> Vec<Operation> {
    vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![font.into(), size.into()]),
        Operation::new("Td", vec![x.into(), y.into()]),
        Operation::new(
            "Tj",
            vec![Object::String(encode_winansi(text), StringFormat::Literal)],
        ),
        Operation::new("ET", vec![]),
    ]
}

fn op_color_rg(r: f32, g: f32, b: f32) -> Operation {
    Operation::new("rg", vec![r.into(), g.into(), b.into()])
}

fn op_stroke_rg(r: f32, g: f32, b: f32) -> Operation {
    Operation::new("RG", vec![r.into(), g.into(), b.into()])
}

fn op_rect_fill(x: f32, y: f32, w: f32, h: f32) -> Vec<Operation> {
    vec![
        Operation::new("re", vec![x.into(), y.into(), w.into(), h.into()]),
        Operation::new("f", vec![]),
    ]
}

fn op_rect_stroke(x: f32, y: f32, w: f32, h: f32) -> Vec<Operation> {
    vec![
        Operation::new("re", vec![x.into(), y.into(), w.into(), h.into()]),
        Operation::new("S", vec![]),
    ]
}

fn op_line(x1: f32, y1: f32, x2: f32, y2: f32) -> Vec<Operation> {
    vec![
        Operation::new("m", vec![x1.into(), y1.into()]),
        Operation::new("l", vec![x2.into(), y2.into()]),
        Operation::new("S", vec![]),
    ]
}

fn op_circle_fill(cx: f32, cy: f32, r: f32) -> Vec<Operation> {
    let k = 0.552_284_8 * r;
    vec![
        Operation::new("m", vec![(cx + r).into(), cy.into()]),
        Operation::new(
            "c",
            vec![
                (cx + r).into(),
                (cy + k).into(),
                (cx + k).into(),
                (cy + r).into(),
                cx.into(),
                (cy + r).into(),
            ],
        ),
        Operation::new(
            "c",
            vec![
                (cx - k).into(),
                (cy + r).into(),
                (cx - r).into(),
                (cy + k).into(),
                (cx - r).into(),
                cy.into(),
            ],
        ),
        Operation::new(
            "c",
            vec![
                (cx - r).into(),
                (cy - k).into(),
                (cx - k).into(),
                (cy - r).into(),
                cx.into(),
                (cy - r).into(),
            ],
        ),
        Operation::new(
            "c",
            vec![
                (cx + k).into(),
                (cy - r).into(),
                (cx + r).into(),
                (cy - k).into(),
                (cx + r).into(),
                cy.into(),
            ],
        ),
        Operation::new("f", vec![]),
    ]
}

/// Generates a single-page A4/custom PDF with the selected study paper pattern.
pub fn create_blank_page_pdf(width_pt: f32, height_pt: f32, style: BlankPageStyle) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let mut ops = Vec::new();
    // Clean white page background.
    ops.push(op_color_rg(1.0, 1.0, 1.0));
    ops.extend(op_rect_fill(0.0, 0.0, width_pt, height_pt));

    match style {
        BlankPageStyle::Blank => {}
        BlankPageStyle::Lined => {
            // Left margin rule in subtle rose.
            ops.push(Operation::new("w", vec![0.6.into()]));
            ops.push(op_stroke_rg(0.93, 0.72, 0.74));
            ops.extend(op_line(58.0, 36.0, 58.0, height_pt - 36.0));
            // Horizontal rules every 24 pt (~8.5 mm).
            ops.push(Operation::new("w", vec![0.5.into()]));
            ops.push(op_stroke_rg(0.84, 0.87, 0.91));
            let mut y = height_pt - 72.0;
            while y >= 48.0 {
                ops.extend(op_line(36.0, y, width_pt - 36.0, y));
                y -= 24.0;
            }
        }
        BlankPageStyle::Grid => {
            // 5mm engineering/math grid (~14.17 pt).
            let step = 14.1732_f32;
            ops.push(Operation::new("w", vec![0.4.into()]));
            ops.push(op_stroke_rg(0.85, 0.88, 0.92));
            let mut x = 36.0;
            while x <= width_pt - 36.0 + 0.5 {
                ops.extend(op_line(x, 36.0, x, height_pt - 36.0));
                x += step;
            }
            let mut y = 36.0;
            while y <= height_pt - 36.0 + 0.5 {
                ops.extend(op_line(36.0, y, width_pt - 36.0, y));
                y += step;
            }
        }
        BlankPageStyle::Dotted => {
            let step = 16.0_f32;
            ops.push(op_color_rg(0.72, 0.75, 0.80));
            let mut y = height_pt - 42.0;
            while y >= 40.0 {
                let mut x = 40.0;
                while x <= width_pt - 40.0 {
                    ops.extend(op_circle_fill(x, y, 0.9));
                    x += step;
                }
                y -= step;
            }
        }
    }

    let content_bytes = Content { operations: ops }.encode().unwrap_or_default();
    let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "MediaBox" => vec![0.into(), 0.into(), width_pt.into(), height_pt.into()],
    });
    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page_id.into()],
        "Count" => 1,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();

    let mut out = Vec::new();
    let _ = doc.save_to(&mut out);
    out
}

/// Generates a rich 3-page sample university lecture PDF ("CS 201 — Shortest Paths in Graphs")
/// with searchable text, definitions, theorems, a drawn graph diagram, and outline bookmarks.
pub fn generate_sample_lecture_pdf() -> Vec<u8> {
    let w = 595.28_f32; // A4 width
    let h = 841.89_f32; // A4 height

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let f_regular = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let f_bold = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
        "Encoding" => "WinAnsiEncoding",
    });
    let f_mono = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Courier",
        "Encoding" => "WinAnsiEncoding",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => f_regular,
            "F2" => f_bold,
            "F3" => f_mono,
        },
    });

    // Helper for consistent slide/handout header & footer
    let add_chrome = |ops: &mut Vec<Operation>, page_num: usize| {
        ops.push(op_color_rg(0.985, 0.985, 0.98));
        ops.extend(op_rect_fill(0.0, 0.0, w, h));
        // Top accent bar
        ops.push(op_color_rg(0.145, 0.388, 0.922));
        ops.extend(op_rect_fill(0.0, h - 6.0, w, 6.0));
        // Header label
        ops.push(op_color_rg(0.42, 0.45, 0.50));
        ops.extend(op_text("F1", 8.5, 56.0, h - 38.0, "CS 201  |  Algorithms & Data Structures  |  Lecture 07"));
        // Subtle divider
        ops.push(Operation::new("w", vec![0.6.into()]));
        ops.push(op_stroke_rg(0.87, 0.88, 0.90));
        ops.extend(op_line(56.0, h - 46.0, w - 56.0, h - 46.0));
        // Footer
        ops.extend(op_line(56.0, 48.0, w - 56.0, 48.0));
        ops.push(op_color_rg(0.48, 0.51, 0.56));
        ops.extend(op_text("F1", 8.5, 56.0, 32.0, "Sample Lecture Notes — OpenPDFEditor"));
        ops.extend(op_text("F1", 8.5, w - 102.0, 32.0, &format!("Page {} of 3", page_num)));
    };

    // ----- PAGE 1: Concepts & Definitions -----
    let mut p1 = Vec::new();
    add_chrome(&mut p1, 1);

    p1.push(op_color_rg(0.145, 0.388, 0.922));
    p1.extend(op_text("F2", 10.0, 56.0, h - 88.0, "LECTURE 07  —  GRAPH ALGORITHMS"));

    p1.push(op_color_rg(0.07, 0.09, 0.13));
    p1.extend(op_text("F2", 26.0, 56.0, h - 122.0, "Shortest Paths in Weighted Graphs"));

    p1.push(op_color_rg(0.32, 0.36, 0.42));
    p1.extend(op_text("F1", 11.5, 56.0, h - 148.0, "Try selecting any sentence below to highlight, underline, or attach a study note."));

    // Callout Definition Box
    p1.push(op_color_rg(0.93, 0.955, 0.995));
    p1.extend(op_rect_fill(56.0, h - 266.0, w - 112.0, 96.0));
    p1.push(op_color_rg(0.145, 0.388, 0.922));
    p1.extend(op_rect_fill(56.0, h - 266.0, 4.0, 96.0));
    p1.push(op_color_rg(0.11, 0.25, 0.62));
    p1.extend(op_text("F2", 11.5, 74.0, h - 194.0, "Definition 7.1 (Shortest-Path Weight)"));
    p1.push(op_color_rg(0.14, 0.17, 0.22));
    let def_lines = [
        "Given a weighted directed graph G = (V, E) with edge-weight function w: E -> R,",
        "the weight of a path p = (v0, v1, ..., vk) is the sum of the weights of its",
        "constituent edges. The shortest-path weight d(u, v) is the minimum weight over",
        "all directed paths from u to v, or infinity if v is unreachable from u.",
    ];
    for (i, line) in def_lines.iter().enumerate() {
        p1.extend(op_text("F1", 10.5, 74.0, h - 214.0 - (i as f32) * 15.0, line));
    }

    // Section 1
    p1.push(op_color_rg(0.07, 0.09, 0.13));
    p1.extend(op_text("F2", 15.0, 56.0, h - 308.0, "1. Optimal Substructure"));
    p1.push(op_color_rg(0.18, 0.21, 0.26));
    let s1 = [
        "A fundamental property exploited by all single-source shortest-path algorithms is",
        "optimal substructure: every subpath of a shortest path is itself a shortest path.",
        "This holds because if a strictly shorter detour existed between two intermediate",
        "vertices, splicing that detour into the original path would reduce its total weight.",
    ];
    for (i, line) in s1.iter().enumerate() {
        p1.extend(op_text("F1", 10.8, 56.0, h - 332.0 - (i as f32) * 16.5, line));
    }

    // Section 2
    p1.push(op_color_rg(0.07, 0.09, 0.13));
    p1.extend(op_text("F2", 15.0, 56.0, h - 424.0, "2. Edge Relaxation"));
    p1.push(op_color_rg(0.18, 0.21, 0.26));
    p1.extend(op_text(
        "F1",
        10.8,
        56.0,
        h - 448.0,
        "For each vertex v in V, we maintain an upper-bound estimate dist[v] and predecessor",
    ));
    p1.extend(op_text(
        "F1",
        10.8,
        56.0,
        h - 464.5,
        "prev[v]. Relaxing an edge (u, v) tests whether going through u improves dist[v]:",
    ));

    // Code block
    p1.push(op_color_rg(0.94, 0.945, 0.955));
    p1.extend(op_rect_fill(56.0, h - 548.0, w - 112.0, 68.0));
    p1.push(Operation::new("w", vec![0.6.into()]));
    p1.push(op_stroke_rg(0.82, 0.84, 0.88));
    p1.extend(op_rect_stroke(56.0, h - 548.0, w - 112.0, 68.0));
    p1.push(op_color_rg(0.12, 0.15, 0.20));
    p1.extend(op_text("F3", 10.0, 72.0, h - 500.0, "RELAX(u, v, w):"));
    p1.extend(op_text("F3", 10.0, 72.0, h - 517.0, "  if dist[v] > dist[u] + w(u, v):"));
    p1.extend(op_text("F3", 10.0, 72.0, h - 534.0, "      dist[v] = dist[u] + w(u, v);  prev[v] = u"));

    // Key Takeaways bullet points
    p1.push(op_color_rg(0.07, 0.09, 0.13));
    p1.extend(op_text("F2", 15.0, 56.0, h - 588.0, "Key Properties to Remember for the Exam"));
    let bullets = [
        "Triangle inequality: for every edge (u, v), d(s, v) <= d(s, u) + w(u, v).",
        "Negative-weight edges break greedy assumptions in Dijkstra's algorithm.",
        "Negative-weight cycles mean shortest paths are undefined (minus infinity).",
        "Bellman-Ford detects reachable negative cycles in O(|V| * |E|) time.",
    ];
    for (i, b) in bullets.iter().enumerate() {
        let yy = h - 614.0 - (i as f32) * 20.0;
        p1.push(op_color_rg(0.145, 0.388, 0.922));
        p1.extend(op_circle_fill(63.0, yy + 3.2, 2.2));
        p1.push(op_color_rg(0.18, 0.21, 0.26));
        p1.extend(op_text("F1", 10.6, 74.0, yy, b));
    }

    // German/Unicode study check line
    p1.push(op_color_rg(0.42, 0.45, 0.50));
    p1.extend(op_text(
        "F1",
        9.5,
        56.0,
        h - 728.0,
        "Hinweis (Übung): Beweise das Korrektheitskriterium für nicht-negative Kantengewichte (ä, ö, ü, ß, €).",
    ));

    // ----- PAGE 2: Dijkstra's Algorithm + Worked Graph Diagram -----
    let mut p2 = Vec::new();
    add_chrome(&mut p2, 2);

    p2.push(op_color_rg(0.07, 0.09, 0.13));
    p2.extend(op_text("F2", 20.0, 56.0, h - 88.0, "3. Dijkstra's Algorithm"));
    p2.push(op_color_rg(0.18, 0.21, 0.26));
    let s2 = [
        "Dijkstra's algorithm solves the single-source shortest-paths problem for graphs",
        "with non-negative edge weights w(u, v) >= 0. It maintains a set S of settled",
        "vertices whose final shortest-path weights have already been determined, and",
        "repeatedly extracts the unsettled vertex u with minimum distance estimate.",
    ];
    for (i, line) in s2.iter().enumerate() {
        p2.extend(op_text("F1", 10.8, 56.0, h - 116.0 - (i as f32) * 16.5, line));
    }

    // Pseudocode box
    p2.push(op_color_rg(0.94, 0.945, 0.955));
    p2.extend(op_rect_fill(56.0, h - 322.0, w - 112.0, 128.0));
    p2.push(Operation::new("w", vec![0.6.into()]));
    p2.push(op_stroke_rg(0.82, 0.84, 0.88));
    p2.extend(op_rect_stroke(56.0, h - 322.0, w - 112.0, 128.0));
    let pseudo = [
        "DIJKSTRA(G, w, s):",
        "  for each v in V: dist[v] = INF; prev[v] = NIL",
        "  dist[s] = 0;  Q = min-priority-queue(V, key = dist)",
        "  while Q is not empty:",
        "      u = EXTRACT-MIN(Q)",
        "      for each edge (u, v) in Adj[u]:",
        "          RELAX(u, v, w)",
    ];
    p2.push(op_color_rg(0.12, 0.15, 0.20));
    for (i, line) in pseudo.iter().enumerate() {
        p2.extend(op_text("F3", 9.6, 70.0, h - 212.0 - (i as f32) * 15.5, line));
    }

    // Worked Example Graph Diagram
    p2.push(op_color_rg(0.07, 0.09, 0.13));
    p2.extend(op_text("F2", 14.5, 56.0, h - 360.0, "Worked Example — Annotate the Relaxations with the Pen Tool"));
    p2.push(op_color_rg(1.0, 1.0, 1.0));
    p2.extend(op_rect_fill(56.0, h - 595.0, w - 112.0, 215.0));
    p2.push(Operation::new("w", vec![0.8.into()]));
    p2.push(op_stroke_rg(0.82, 0.84, 0.88));
    p2.extend(op_rect_stroke(56.0, h - 595.0, w - 112.0, 215.0));

    // Nodes: S, A, B, C, T
    let nodes: [(&str, f32, f32); 5] = [
        ("S", 120.0, h - 488.0),
        ("A", 250.0, h - 430.0),
        ("B", 250.0, h - 546.0),
        ("C", 390.0, h - 430.0),
        ("T", 470.0, h - 488.0),
    ];
    let edges: [(usize, usize, &str, f32, f32); 7] = [
        (0, 1, "4", 176.0, h - 448.0),
        (0, 2, "2", 176.0, h - 528.0),
        (2, 1, "1", 256.0, h - 488.0),
        (1, 3, "5", 316.0, h - 422.0),
        (2, 3, "8", 326.0, h - 476.0),
        (2, 4, "10", 360.0, h - 528.0),
        (3, 4, "2", 436.0, h - 450.0),
    ];
    p2.push(Operation::new("w", vec![1.4.into()]));
    p2.push(op_stroke_rg(0.35, 0.41, 0.50));
    for &(u, v, label, lx, ly) in &edges {
        let (_, x1, y1) = nodes[u];
        let (_, x2, y2) = nodes[v];
        p2.extend(op_line(x1, y1, x2, y2));
        p2.push(op_color_rg(0.145, 0.388, 0.922));
        p2.extend(op_text("F2", 10.5, lx, ly, label));
    }
    for &(name, x, y) in &nodes {
        p2.push(op_color_rg(0.145, 0.388, 0.922));
        p2.extend(op_circle_fill(x, y, 18.0));
        p2.push(op_color_rg(1.0, 1.0, 1.0));
        p2.extend(op_text("F2", 12.0, x - 4.0, y - 4.0, name));
    }
    p2.push(op_color_rg(0.40, 0.44, 0.50));
    p2.extend(op_text("F1", 9.5, 72.0, h - 580.0, "Exercise: Trace dist[] from S to T. Expected shortest path: S -> B -> A -> C -> T (weight 10)."));

    // Theorem box
    p2.push(op_color_rg(0.995, 0.97, 0.91));
    p2.extend(op_rect_fill(56.0, h - 708.0, w - 112.0, 88.0));
    p2.push(op_color_rg(0.85, 0.58, 0.08));
    p2.extend(op_rect_fill(56.0, h - 708.0, 4.0, 88.0));
    p2.push(op_color_rg(0.55, 0.35, 0.03));
    p2.extend(op_text("F2", 11.2, 74.0, h - 644.0, "Theorem 7.2 (Correctness of Dijkstra)"));
    p2.push(op_color_rg(0.20, 0.19, 0.15));
    p2.extend(op_text("F1", 10.2, 74.0, h - 664.0, "If all edge weights are non-negative, then upon termination every vertex u satisfies"));
    p2.extend(op_text("F1", 10.2, 74.0, h - 680.0, "dist[u] = d(s, u). Try underlining this invariant with the Underline tool [U]."));

    // ----- PAGE 3: Complexity Comparison & Exercises -----
    let mut p3 = Vec::new();
    add_chrome(&mut p3, 3);

    p3.push(op_color_rg(0.07, 0.09, 0.13));
    p3.extend(op_text("F2", 20.0, 56.0, h - 88.0, "4. Running-Time Comparison"));

    // Simple crisp comparison table
    let tx = 56.0;
    let tw = w - 112.0;
    let rows = [
        ("Algorithm", "Edge Weights", "Time Complexity"),
        ("BFS", "Unweighted (w = 1)", "O(|V| + |E|)"),
        ("Dijkstra (Binary Heap)", "Non-negative (w >= 0)", "O((|V| + |E|) log |V|)"),
        ("Dijkstra (Fibonacci Heap)", "Non-negative (w >= 0)", "O(|E| + |V| log |V|)"),
        ("Bellman-Ford", "Arbitrary (no neg. cycle)", "O(|V| * |E|)"),
        ("DAG Shortest Paths", "Arbitrary (acyclic)", "O(|V| + |E|)"),
    ];
    for (r_idx, &(c1, c2, c3)) in rows.iter().enumerate() {
        let ry = h - 148.0 - (r_idx as f32) * 30.0;
        if r_idx == 0 {
            p3.push(op_color_rg(0.14, 0.17, 0.22));
            p3.extend(op_rect_fill(tx, ry, tw, 30.0));
            p3.push(op_color_rg(1.0, 1.0, 1.0));
        } else {
            if r_idx % 2 == 0 {
                p3.push(op_color_rg(0.945, 0.95, 0.965));
                p3.extend(op_rect_fill(tx, ry, tw, 30.0));
            } else {
                p3.push(op_color_rg(1.0, 1.0, 1.0));
                p3.extend(op_rect_fill(tx, ry, tw, 30.0));
            }
            p3.push(op_color_rg(0.15, 0.18, 0.23));
        }
        let font = if r_idx == 0 { "F2" } else { "F1" };
        p3.extend(op_text(font, 10.0, tx + 12.0, ry + 10.5, c1));
        p3.extend(op_text(font, 10.0, tx + 190.0, ry + 10.5, c2));
        p3.extend(op_text(if r_idx == 0 { "F2" } else { "F3" }, 9.5, tx + 335.0, ry + 10.5, c3));
        p3.push(Operation::new("w", vec![0.5.into()]));
        p3.push(op_stroke_rg(0.84, 0.86, 0.90));
        p3.extend(op_rect_stroke(tx, ry, tw, 30.0));
    }

    p3.push(op_color_rg(0.07, 0.09, 0.13));
    p3.extend(op_text("F2", 15.0, 56.0, h - 352.0, "5. Practice Questions (Self-Test)"));
    let qs = [
        ("Q1.", "Why does Dijkstra fail if the graph contains a negative-weight edge from an"),
        ("", "unsettled vertex back to a vertex already in the settled set S?"),
        ("Q2.", "Give an example where running BFS on a weighted graph yields a suboptimal path."),
        ("Q3.", "How can you insert a lined or grid scratch page right after this slide to write"),
        ("", "your proof? Open the Pages tab on the left and click + Note Page."),
    ];
    p3.push(op_color_rg(0.18, 0.21, 0.26));
    for (i, &(label, text)) in qs.iter().enumerate() {
        let yy = h - 380.0 - (i as f32) * 19.0;
        if !label.is_empty() {
            p3.push(op_color_rg(0.145, 0.388, 0.922));
            p3.extend(op_text("F2", 10.5, 56.0, yy, label));
            p3.push(op_color_rg(0.18, 0.21, 0.26));
        }
        p3.extend(op_text("F1", 10.5, 82.0, yy, text));
    }

    // Dotted scratch area at the bottom of page 3
    p3.push(op_color_rg(0.45, 0.48, 0.54));
    p3.extend(op_text("F2", 9.5, 56.0, h - 512.0, "SCRATCHPAD — TRY THE PEN [P] OR NOTE [N] TOOL HERE"));
    p3.push(op_color_rg(1.0, 1.0, 1.0));
    p3.extend(op_rect_fill(56.0, 96.0, w - 112.0, h - 618.0));
    p3.push(Operation::new("w", vec![0.7.into()]));
    p3.push(op_stroke_rg(0.82, 0.84, 0.88));
    p3.extend(op_rect_stroke(56.0, 96.0, w - 112.0, h - 618.0));
    p3.push(op_color_rg(0.76, 0.79, 0.84));
    let mut dy = h - 538.0;
    while dy >= 112.0 {
        let mut dx = 72.0;
        while dx <= w - 72.0 {
            p3.extend(op_circle_fill(dx, dy, 0.85));
            dx += 16.0;
        }
        dy -= 16.0;
    }

    // Build page objects
    let mut page_ids = Vec::new();
    for ops in [p1, p2, p3] {
        let bytes = Content { operations: ops }.encode().unwrap_or_default();
        let cid = doc.add_object(Stream::new(dictionary! {}, bytes));
        let pid = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Resources" => resources_id,
            "Contents" => cid,
            "MediaBox" => vec![0.into(), 0.into(), w.into(), h.into()],
        });
        page_ids.push(pid);
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_ids.iter().copied().map(Into::into).collect::<Vec<Object>>(),
            "Count" => page_ids.len() as i64,
        }),
    );

    // Add outline bookmarks so the Outline tab is immediately populated!
    let b1 = doc.add_bookmark(
        Bookmark::new(
            "1. Optimal Substructure & Relaxation".into(),
            [0.0, 0.0, 0.0],
            0,
            page_ids[0],
        ),
        None,
    );
    let _ = doc.add_bookmark(
        Bookmark::new("Definition 7.1".into(), [0.0, 0.0, 0.0], 0, page_ids[0]),
        Some(b1),
    );
    doc.add_bookmark(
        Bookmark::new(
            "2. Dijkstra's Algorithm & Example".into(),
            [0.0, 0.0, 0.0],
            0,
            page_ids[1],
        ),
        None,
    );
    doc.add_bookmark(
        Bookmark::new(
            "3. Complexity & Practice Questions".into(),
            [0.0, 0.0, 0.0],
            0,
            page_ids[2],
        ),
        None,
    );

    if let Some(outline_id) = doc.build_outline() {
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "Outlines" => outline_id,
        });
        doc.trailer.set("Root", catalog_id);
    } else {
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
    }

    doc.compress();
    let mut out = Vec::new();
    let _ = doc.save_to(&mut out);
    out
}
