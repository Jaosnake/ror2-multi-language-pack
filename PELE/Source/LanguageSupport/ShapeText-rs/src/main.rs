//! ShapeText do P.E.L.E em Rust, mesmo protocolo `--worker` do renderizador WPF.
//! Pedido: id\tlang\twidth\theight\tsize\twrap\talign\t#RRGGBBAA\tbase64(markup)
//! Resposta: id\t<base64 PNG> ou id\t-
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use icu_segmenter::options::LineBreakOptions;
use icu_segmenter::{LineSegmenter, LineSegmenterBorrowed};
use rustybuzz::{Direction, Face, UnicodeBuffer};
use std::io::{BufRead, Write};
use tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform,
};
use unicode_bidi::{BidiInfo, Level};

const NAMES: [&str; 10] = [
    "color", "b", "i", "u", "s", "nobr", "size", "link", "mark", "mspace",
];
/// Inclinação usada para simular itálico (as fontes não têm itálico próprio).
const ITALIC_SKEW: f32 = 0.2;
/// Largura máxima de linha sem quebra pedida, igual ao `MaxTextWidth = 2040` do WPF.
const NOWRAP_WIDTH: f32 = 2040.0;
/// Limite de etiquetas por texto.
const MAX_SPANS: usize = 2000;

#[derive(Clone, Debug, PartialEq)]
struct Span {
    name: String,
    value: String,
    start: usize,
    end: usize,
}

struct Ctx {
    ar: Face<'static>,
    hi: Face<'static>,
    th: Face<'static>,
    seg: LineSegmenterBorrowed<'static>,
}

fn load(dir: &std::path::Path, f: &str) -> Option<Face<'static>> {
    let data: &'static [u8] = Box::leak(std::fs::read(dir.join(f)).ok()?.into_boxed_slice());
    Face::from_slice(data, 0)
}

fn main() {
    let dir = std::env::args()
        .nth(2)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|e| e.parent().map(|p| p.join("fonts")))
                .unwrap_or_else(|| "fonts".into())
        });
    let (Some(ar), Some(hi), Some(th)) = (
        load(&dir, "ar.ttf"),
        load(&dir, "hi.ttf"),
        load(&dir, "th.ttf"),
    ) else {
        eprintln!("ShapeText: fontes ausentes ou inválidas em renderer/fonts");
        std::process::exit(1);
    };
    let ctx = Ctx {
        ar,
        hi,
        th,
        seg: LineSegmenter::new_auto(LineBreakOptions::default()),
    };
    // Pânicos viram "-" e o processo continua; não poluir o stderr a cada um.
    std::panic::set_hook(Box::new(|_| {}));
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut buf = Vec::new();
    let mut input = stdin.lock();
    loop {
        buf.clear();
        match input.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        // Linha com bytes inválidos não pode encerrar o processo.
        let line = String::from_utf8_lossy(&buf);
        let cols: Vec<&str> = line.trim_end_matches(['\r', '\n']).split('\t').collect();
        let id = cols.first().copied().unwrap_or("");
        let png = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(&ctx, &cols)))
            .ok()
            .flatten();
        let ok = match png {
            Some(p) => writeln!(out, "{}\t{}", id, B64.encode(p)),
            None => writeln!(out, "{}\t-", id),
        };
        if ok.and_then(|_| out.flush()).is_err() {
            break;
        }
    }
}

fn handle(c: &Ctx, cols: &[&str]) -> Option<Vec<u8>> {
    if cols.len() < 9 {
        return None;
    }
    let markup = String::from_utf8(B64.decode(cols[8]).ok()?).ok()?;
    let face = match cols[1] {
        "ar" => &c.ar,
        "hi" => &c.hi,
        "th" => &c.th,
        _ => return None,
    };
    let req = Req {
        lang: cols[1],
        width: cols[2].parse().ok()?,
        max_h: cols[3].parse().ok()?,
        size: cols[4].parse().ok()?,
        wrap: cols[5] == "1",
        align: cols[6].parse().ok()?,
        color: cols[7],
    };
    render(face, &c.seg, &req, &markup)
}

// ---------- etiquetas (mesmas regras do regex do WPF) ----------

/// `</?(?:color|b|...)(?:=[^>]+)?>|<pele-sprite=[A-Za-z0-9+/=]+>|<#[0-9a-fA-F]{6,8}>|<br\s*/?>`, sem diferenciar maiúsculas.
fn tag_kind(inner: &str) -> bool {
    let l = inner.to_ascii_lowercase();
    if let Some(r) = l.strip_prefix("br") {
        let r = r.trim_start_matches(char::is_whitespace);
        if r.is_empty() || r == "/" {
            return true;
        }
    }
    if let Some(h) = l.strip_prefix('#') {
        return (6..=8).contains(&h.len()) && h.chars().all(|c| c.is_ascii_hexdigit());
    }
    if let Some(v) = l.strip_prefix("pele-sprite=") {
        return !v.is_empty()
            && v.chars()
                .all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c));
    }
    let body = l.strip_prefix('/').unwrap_or(&l);
    let (name, arg) = match body.split_once('=') {
        Some((n, a)) => (n, Some(a)),
        None => (body, None),
    };
    NAMES.contains(&name) && arg.is_none_or(|a| !a.is_empty())
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || is_mark(c)
}

/// Marcas combinantes comuns (contam como `\w` no .NET).
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED
        | 0x0900..=0x0903 | 0x093A..=0x094F | 0x0951..=0x0957 | 0x0962..=0x0963
        | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E)
}

/// `</?[a-zA-Z][\w-]*(?:[=\s>])` no texto já sem as etiquetas aceitas: o WPF recusa o texto inteiro.
fn has_unsupported(stripped: &str) -> bool {
    for (i, c) in stripped.char_indices() {
        if c != '<' {
            continue;
        }
        let rest = &stripped[i + 1..];
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        let mut ch = rest.chars();
        if !ch.next().is_some_and(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        if let Some(n) = ch.find(|c| !is_word(*c))
            && (n == '=' || n == '>' || n.is_whitespace())
        {
            return true;
        }
    }
    false
}

/// Devolve o texto puro e os trechos. `\r\n`, `\r` e `\n` viram uma quebra, como no WPF.
fn parse(markup: &str) -> Option<(String, Vec<Span>)> {
    let (mut plain, mut open, mut spans) = (String::new(), Vec::<Span>::new(), Vec::new());
    let mut stripped = String::new();
    let mut i = 0;
    while i < markup.len() {
        let rest = &markup[i..];
        if rest.starts_with('<')
            && let Some(len) = rest[1..].find('>')
        {
            let inner = &rest[1..1 + len];
            if tag_kind(inner) {
                let raw = inner.trim_end_matches('/');
                let low = raw.to_ascii_lowercase();
                if low.starts_with("pele-sprite=") {
                    let v = &raw["pele-sprite=".len()..];
                    spans.push(Span {
                        name: "pele-sprite".into(),
                        value: v.into(),
                        start: plain.len(),
                        end: plain.len() + 3,
                    });
                    plain.push('\u{25a1}');
                } else if low.trim() == "br" {
                    plain.push('\n');
                } else if let Some(n) = low.strip_prefix('/') {
                    if let Some(k) = open.iter().rposition(|s| s.name == n) {
                        let mut s = open.remove(k);
                        s.end = plain.len();
                        spans.push(s);
                    }
                } else {
                    let (name, val) = if low.starts_with('#') {
                        ("color".to_string(), low.clone())
                    } else {
                        match low.split_once('=') {
                            Some((n, v)) => {
                                (n.to_string(), v.trim_matches(['"', '\'']).to_string())
                            }
                            None => (low.clone(), String::new()),
                        }
                    };
                    open.push(Span {
                        name,
                        value: val,
                        start: plain.len(),
                        end: 0,
                    });
                }
                i += len + 2;
                continue;
            }
        }
        let ch = rest.chars().next()?;
        stripped.push(ch);
        if ch == '\r' {
            plain.push('\n');
            if rest[1..].starts_with('\n') {
                stripped.push('\n');
                i += 1;
            }
        } else {
            plain.push(ch);
        }
        i += ch.len_utf8();
    }
    if has_unsupported(&stripped) {
        return None;
    }
    for mut s in open {
        s.end = plain.len();
        spans.push(s);
    }
    Some((plain, spans))
}

const NAMED: [(&str, u32); 9] = [
    ("black", 0x000000),
    ("blue", 0x0000FF),
    ("green", 0x008000),
    ("orange", 0xFFA500),
    ("purple", 0x800080),
    ("red", 0xFF0000),
    ("white", 0xFFFFFF),
    ("yellow", 0xFFFF00),
    ("lightblue", 0xADD8E6),
];

/// Cores no padrão do TextMeshPro: #RGB, #RGBA, #RRGGBB, #RRGGBBAA e nomes comuns.
fn parse_color(v: &str) -> Option<Color> {
    let v = v.trim();
    if let Some(&(_, rgb)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(v)) {
        return Some(Color::from_rgba8(
            (rgb >> 16) as u8,
            (rgb >> 8) as u8,
            rgb as u8,
            255,
        ));
    }
    let h = v.strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    let q = |i: usize| {
        u8::from_str_radix(h.get(i..i + 1)?, 16)
            .ok()
            .map(|x| x * 17)
    };
    match h.len() {
        3 => Some(Color::from_rgba8(q(0)?, q(1)?, q(2)?, 255)),
        4 => Some(Color::from_rgba8(q(0)?, q(1)?, q(2)?, q(3)?)),
        6 => Some(Color::from_rgba8(p(0)?, p(2)?, p(4)?, 255)),
        8 => Some(Color::from_rgba8(p(0)?, p(2)?, p(4)?, p(6)?)),
        _ => None,
    }
}

fn parse_factor(v: &str) -> Option<f32> {
    let f: f32 = v.strip_suffix('%')?.trim().parse().ok()?;
    (f > 0.0 && f <= 400.0).then_some(f / 100.0)
}

// ---------- estilo por caractere ----------

#[derive(Clone, Copy)]
struct Style {
    factor: f32,
    color: Option<Color>,
    bold: bool,
    italic: bool,
    /// 0 nada, 1 sublinhado, 2 riscado (no WPF a última decoração aplicada vence)
    deco: u8,
    hidden: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            factor: 1.0,
            color: None,
            bold: false,
            italic: false,
            deco: 0,
            hidden: false,
        }
    }
}

/// Aplica os trechos na ordem do WPF (início crescente, fim decrescente): o último vence.
fn styles(plain: &str, spans: &[Span]) -> Vec<Style> {
    let mut st = vec![Style::default(); plain.len() + 1];
    let mut order: Vec<&Span> = spans.iter().collect();
    order.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    for s in order {
        let end = s.end.min(plain.len());
        for x in st.iter_mut().take(end).skip(s.start) {
            match s.name.as_str() {
                "color" => x.color = Some(parse_color(&s.value).unwrap_or(Color::WHITE)),
                "b" => x.bold = true,
                "i" => x.italic = true,
                "u" => x.deco = 1,
                "s" => x.deco = 2,
                "pele-sprite" => x.hidden = true,
                "size" => {
                    if let Some(f) = parse_factor(&s.value) {
                        x.factor = f
                    }
                }
                _ => {}
            }
        }
    }
    st
}

// ---------- quebras ----------

const THAI_TERMS: [&str; 6] = [
    "ความเสียหาย",
    "เสียหาย",
    "เพิ่มขึ้น",
    "เดสก์ท็อป",
    "Steamworks",
    "VOL-T",
];

fn digits_percent(s: &str) -> usize {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n > 0 && s[n..].starts_with('%') {
        n + 1
    } else {
        0
    }
}

/// Posições (em bytes) onde o tailandês não pode quebrar: dentro dos termos protegidos.
fn thai_protected(text: &str) -> Vec<bool> {
    let mut prot = vec![false; text.len() + 1];
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let mut len = 0;
        if let Some(r) = rest.strip_prefix(THAI_TERMS[0]) {
            len = THAI_TERMS[0].len();
            if let Some(r2) = r.strip_prefix('\u{a0}') {
                let d = digits_percent(r2);
                if d > 0 {
                    len += 2 + d;
                }
            }
        } else if let Some(t) = THAI_TERMS[1..].iter().find(|t| rest.starts_with(**t)) {
            len = t.len();
        } else {
            len = len.max(digits_percent(rest));
        }
        if len > 0 {
            for p in prot.iter_mut().take(i + len).skip(i + 1) {
                *p = true;
            }
            i += len;
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    prot
}

/// Quebras permitidas num parágrafo (posições em bytes relativas ao parágrafo).
fn allowed_breaks(
    seg: &LineSegmenterBorrowed,
    lang: &str,
    para: &str,
    off: usize,
    spans: &[Span],
) -> Vec<usize> {
    let prot = if lang == "th" {
        thai_protected(para)
    } else {
        Vec::new()
    };
    seg.segment_str(para)
        .filter(|&b| {
            if b == 0 || b == para.len() {
                return b == para.len();
            }
            let a = off + b;
            if spans
                .iter()
                .any(|s| s.name == "nobr" && s.start < a && a < s.end)
            {
                return false;
            }
            if lang == "th" {
                let next = para[b..].chars().next();
                let prev = para[..b].chars().next_back();
                if prot[b] || next == Some('%') || next == Some('-') || prev == Some('-') {
                    return false;
                }
            }
            true
        })
        .collect()
}

// ---------- moldagem e linhas ----------

#[derive(Clone, Copy)]
struct Glyph {
    id: u16,
    /// posição de desenho (com deslocamento da marca)
    x: f32,
    y: f32,
    /// posição da caneta e avanço, para fundo, sublinhado e ícones
    pen: f32,
    adv: f32,
    cluster: usize,
    sf: f32,
}

struct Line {
    glyphs: Vec<Glyph>,
    width: f32,
    asc: f32,
    height: f32,
}

/// Molda `text` (que começa em `base` no texto puro) em pedaços de mesmo tamanho de fonte.
#[allow(clippy::too_many_arguments)]
fn shape(
    face: &Face,
    text: &str,
    rtl: bool,
    base: usize,
    st: &[Style],
    size: f32,
    out: &mut Vec<Glyph>,
    pen: &mut f32,
) {
    // Pedaços com o mesmo tamanho e a mesma escrita: cada escrita precisa do seu moldador
    // (ligação do árabe, reordenação do devanágari), mesmo no meio de palavras latinas.
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut cur = st[base].factor;
    let mut script = text.chars().map(script_of).find(|&s| s != 0).unwrap_or(0);
    for (i, c) in text.char_indices().skip(1) {
        let f = st[base + i].factor;
        let sc = script_of(c);
        if f != cur || (sc != 0 && sc != script) {
            pieces.push((start, i, cur));
            start = i;
            cur = f;
            if sc != 0 {
                script = sc;
            }
        }
    }
    pieces.push((start, text.len(), cur));
    if rtl {
        pieces.reverse();
    }
    let upem = face.units_per_em() as f32;
    for (s, e, f) in pieces {
        let sf = size * f / upem;
        let mut buf = UnicodeBuffer::new();
        buf.push_str(&text[s..e]);
        buf.guess_segment_properties();
        buf.set_direction(if rtl {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        });
        let gb = rustybuzz::shape(face, &[], buf);
        for (inf, pos) in gb.glyph_infos().iter().zip(gb.glyph_positions()) {
            let adv = pos.x_advance as f32 * sf;
            out.push(Glyph {
                id: inf.glyph_id as u16,
                x: *pen + pos.x_offset as f32 * sf,
                y: pos.y_offset as f32 * sf,
                pen: *pen,
                adv,
                cluster: base + s + inf.cluster as usize,
                sf,
            });
            *pen += adv;
        }
    }
}

/// Escrita de um caractere: 0 comum (espaço, pontuação, algarismo), 1 árabe, 2 devanágari, 3 tailandês, 4 outra.
fn script_of(c: char) -> u8 {
    match c as u32 {
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => {
            1
        }
        0x0900..=0x097F | 0xA8E0..=0xA8FF => 2,
        0x0E00..=0x0E7F => 3,
        _ if c.is_alphabetic() => 4,
        _ => 0,
    }
}

fn line_metrics(face: &Face, size: f32) -> (f32, f32) {
    let sf = size / face.units_per_em() as f32;
    let asc = face.ascender() as f32 * sf;
    let line = (face.ascender() - face.descender() + face.line_gap()) as f32 * sf;
    (asc, line)
}

/// Parágrafo moldado uma vez: quebras permitidas e larguras acumuladas no tamanho 1
/// (a largura cresce em proporção ao tamanho, então serve para todas as tentativas de encolher).
struct Para {
    off: usize,
    len: usize,
    breaks: Vec<usize>,
    unit: Vec<f32>,
}

fn prepare(
    face: &Face,
    seg: &LineSegmenterBorrowed,
    lang: &str,
    plain: &str,
    spans: &[Span],
    st: &[Style],
) -> Vec<Para> {
    let rtl = lang == "ar";
    let mut paras = Vec::new();
    let mut off = 0;
    for para in plain.split('\n') {
        let mut unit = vec![0f32; para.len() + 1];
        let mut breaks = Vec::new();
        if !para.is_empty() {
            let mut glyphs = Vec::new();
            let mut pen = 0.0;
            shape(face, para, rtl, off, st, 1.0, &mut glyphs, &mut pen);
            for g in &glyphs {
                let c = (g.cluster - off).min(para.len() - 1);
                unit[c + 1] += g.adv;
            }
            for i in 0..para.len() {
                unit[i + 1] += unit[i];
            }
            breaks = allowed_breaks(seg, lang, para, off, spans);
        }
        paras.push(Para {
            off,
            len: para.len(),
            breaks,
            unit,
        });
        off += para.len() + 1;
    }
    paras
}

/// Linha: início e fim no texto puro, largura e maior fator de tamanho.
struct Range {
    start: usize,
    end: usize,
    width: f32,
    fmax: f32,
}

fn break_lines(paras: &[Para], plain: &str, st: &[Style], size: f32, max_w: f32) -> Vec<Range> {
    let mut out = Vec::new();
    for p in paras {
        let text = &plain[p.off..p.off + p.len];
        let width =
            |s: usize, e: usize| (p.unit[s + text[s..e].trim_end().len()] - p.unit[s]) * size;
        let mut push = |s: usize, e: usize| {
            let mut fmax: f32 = 0.0;
            for (i, _) in text[s..e].char_indices() {
                fmax = fmax.max(st[p.off + s + i].factor);
            }
            if fmax == 0.0 {
                fmax = st[(p.off + s).min(st.len() - 1)].factor;
            }
            out.push(Range {
                start: p.off + s,
                end: p.off + e,
                width: width(s, e),
                fmax,
            });
        };
        let (mut start, mut last) = (0, 0);
        for &b in &p.breaks {
            if last > start && width(start, b) > max_w {
                push(start, last);
                start = last;
            }
            last = b;
        }
        push(start, p.len);
    }
    out
}

struct Out {
    ranges: Vec<Range>,
    w: f32,
    h: f32,
}

fn measure(face: &Face, paras: &[Para], plain: &str, st: &[Style], size: f32, max_w: f32) -> Out {
    let ranges = break_lines(paras, plain, st, size, max_w);
    let w = ranges.iter().fold(0f32, |a, l| a.max(l.width));
    let h = ranges
        .iter()
        .map(|l| line_metrics(face, size * l.fmax).1)
        .sum();
    Out { ranges, w, h }
}

/// Molda as linhas finais na ordem visual (bidi), só uma vez, depois de escolhido o tamanho.
fn shape_lines(
    face: &Face,
    lang: &str,
    plain: &str,
    st: &[Style],
    size: f32,
    ranges: &[Range],
) -> Vec<Line> {
    let rtl = lang == "ar";
    ranges
        .iter()
        .map(|r| {
            let text = plain[r.start..r.end].trim_end();
            let mut glyphs = Vec::new();
            let mut pen = 0.0;
            if !text.is_empty() {
                let info = BidiInfo::new(text, Some(if rtl { Level::rtl() } else { Level::ltr() }));
                let p = &info.paragraphs[0];
                let (levels, runs) = info.visual_runs(p, p.range.clone());
                for run in runs {
                    let lvl = levels[run.start];
                    shape(
                        face,
                        &text[run.clone()],
                        lvl.is_rtl(),
                        r.start + run.start,
                        st,
                        size,
                        &mut glyphs,
                        &mut pen,
                    );
                }
            }
            let (asc, height) = line_metrics(face, size * r.fmax);
            Line {
                glyphs,
                width: pen,
                asc,
                height,
            }
        })
        .collect()
}

struct PathSink {
    pb: PathBuilder,
    x: f32,
    y: f32,
    s: f32,
    skew: f32,
}
impl PathSink {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + (x + self.skew * y) * self.s, self.y - y * self.s)
    }
}
impl rustybuzz::ttf_parser::OutlineBuilder for PathSink {
    fn move_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.p(x, y);
        self.pb.move_to(a, b)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.p(x, y);
        self.pb.line_to(a, b)
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((a, b), (c, d)) = (self.p(x1, y1), self.p(x, y));
        self.pb.quad_to(a, b, c, d)
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((a, b), (c, d), (e, f)) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.pb.cubic_to(a, b, c, d, e, f)
    }
    fn close(&mut self) {
        self.pb.close()
    }
}

/// `(?:\r\n|\r|\n){2,}` → `\n`
fn compact_paragraphs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\r' && c != '\n' {
            out.push(c);
            continue;
        }
        let mut count = 1;
        let mut raw = String::from(c);
        if c == '\r' && it.peek() == Some(&'\n') {
            raw.push(it.next().unwrap_or('\n'));
        }
        while let Some(&n) = it.peek() {
            if n != '\r' && n != '\n' {
                break;
            }
            it.next();
            if n == '\r' && it.peek() == Some(&'\n') {
                it.next();
            }
            count += 1;
        }
        if count >= 2 {
            out.push('\n')
        } else {
            out.push_str(&raw)
        }
    }
    out
}

struct Req<'a> {
    lang: &'a str,
    width: i32,
    max_h: i32,
    size: i32,
    wrap: bool,
    align: i32,
    color: &'a str,
}

fn fill_rect(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, col: Color, t: Transform) {
    if let Some(r) = Rect::from_xywh(x, y, w.max(0.01), h.max(0.01)) {
        let mut paint = Paint::default();
        paint.set_color(col);
        paint.anti_alias = true;
        pm.fill_rect(r, &paint, t, None);
    }
}

fn render(face: &Face, seg: &LineSegmenterBorrowed, r: &Req, markup: &str) -> Option<Vec<u8>> {
    if !(16..=2048).contains(&r.width)
        || !(8..=8192).contains(&r.max_h)
        || !(8..=220).contains(&r.size)
        || markup.encode_utf16().count() > 262144
    {
        return None;
    }
    let (plain, spans) = parse(markup)?;
    // Milhares de etiquetas num texto só não existem no jogo e deixariam o desenho lento.
    if spans.len() > MAX_SPANS {
        return None;
    }
    if plain.trim().is_empty() {
        return None;
    }
    let st = styles(&plain, &spans);
    let max_w = if r.wrap {
        (r.width - 8) as f32
    } else {
        NOWRAP_WIDTH
    };
    let mut size = r.size as f32;
    let paras = prepare(face, seg, r.lang, &plain, &spans, &st);
    let mut o = measure(face, &paras, &plain, &st, size, max_w);

    // Controle pequeno: junta parágrafos vazios antes de encolher tudo.
    if r.wrap && r.max_h <= 1000 && o.h > (r.max_h - 6) as f32 {
        let compact = compact_paragraphs(markup);
        if compact != markup {
            return render(face, seg, r, &compact);
        }
    }
    // Encolhe a fonte e refaz as quebras na largura original (vale também para tailandês).
    if r.wrap {
        for _ in 0..8 {
            let fit = 1f32.min(
                ((r.width - 8) as f32 / o.w.max(1.0)).min((r.max_h - 6) as f32 / o.h.max(1.0)),
            );
            if fit >= 0.995 {
                break;
            }
            size = 4f32.max(size * fit.max(0.65));
            o = measure(face, &paras, &plain, &st, size, max_w);
            if size <= 4.0 {
                break;
            }
        }
    }
    let scale =
        1f32.min(((r.width - 8) as f32 / o.w.max(1.0)).min((r.max_h - 6) as f32 / o.h.max(1.0)));
    let canvas_w = if r.wrap {
        (r.width - 8) as f32
    } else {
        o.w.ceil().max(1.0)
    };
    let height = (o.h * scale).ceil() as u32 + 6;
    let bmp_w = (r.width as u32).min((canvas_w * scale).ceil() as u32 + 8);
    let mut pm = Pixmap::new(bmp_w.max(1), height.max(1))?;
    let base = parse_color(r.color).unwrap_or(Color::WHITE);
    let t = Transform::from_translate(4.0, 3.0).pre_scale(scale, scale);
    let marks: Vec<(usize, usize, Color)> = spans
        .iter()
        .filter(|s| s.name == "mark")
        .filter_map(|s| parse_color(&s.value).map(|c| (s.start, s.end, c)))
        .collect();
    let upem = face.units_per_em() as f32;
    let under = face.underline_metrics();
    let strike = face.strikeout_metrics();

    let mut top = 0.0;
    let lines = shape_lines(face, r.lang, &plain, &st, size, &o.ranges);
    for line in &lines {
        // Mesmo resultado visual do WPF: 0 = esquerda, 1 = centro, 2 = direita, em todos os idiomas.
        let x0 = match r.align {
            1 => (canvas_w - line.width) / 2.0,
            2 => canvas_w - line.width,
            _ => 0.0,
        };
        let y = top + line.asc;
        // 1) fundo de <mark>
        for &(s, e, col) in &marks {
            for g in line
                .glyphs
                .iter()
                .filter(|g| s <= g.cluster && g.cluster < e)
            {
                fill_rect(&mut pm, x0 + g.pen, top, g.adv, line.height, col, t);
            }
        }
        // 2) letras, decorações e ícones
        for g in &line.glyphs {
            let s = st[g.cluster.min(st.len() - 1)];
            if s.hidden {
                if let Some(sp) = spans
                    .iter()
                    .find(|p| p.name == "pele-sprite" && p.start == g.cluster)
                    && let Some(img) = B64
                        .decode(&sp.value)
                        .ok()
                        .and_then(|b| Pixmap::decode_png(&b).ok())
                {
                    let side = g.adv.min(line.height);
                    let k = side / img.width().max(img.height()) as f32;
                    let px = x0 + g.pen + (g.adv - side) / 2.0;
                    let py = top + (line.height - side) / 2.0;
                    pm.draw_pixmap(
                        0,
                        0,
                        img.as_ref(),
                        &PixmapPaint::default(),
                        t.pre_translate(px, py).pre_scale(k, k),
                        None,
                    );
                }
                continue;
            }
            let col = s.color.unwrap_or(base);
            if col.alpha() == 0.0 {
                continue;
            }
            let mut paint = Paint::default();
            paint.set_color(col);
            paint.anti_alias = true;
            if s.deco != 0 {
                let m = if s.deco == 1 { under } else { strike };
                let (pos, th) = m.map_or(
                    if s.deco == 1 {
                        (-0.1 * upem, 0.05 * upem)
                    } else {
                        (0.25 * upem, 0.05 * upem)
                    },
                    |m| (m.position as f32, m.thickness as f32),
                );
                fill_rect(
                    &mut pm,
                    x0 + g.pen,
                    y - pos * g.sf,
                    g.adv,
                    (th * g.sf).max(1.0),
                    col,
                    t,
                );
            }
            let mut sink = PathSink {
                pb: PathBuilder::new(),
                x: x0 + g.x,
                y: y - g.y,
                s: g.sf,
                skew: if s.italic { ITALIC_SKEW } else { 0.0 },
            };
            if face
                .outline_glyph(rustybuzz::ttf_parser::GlyphId(g.id), &mut sink)
                .is_none()
            {
                continue;
            }
            let Some(path) = sink.pb.finish() else {
                continue;
            };
            pm.fill_path(&path, &paint, FillRule::Winding, t, None);
            if s.bold {
                pm.stroke_path(
                    &path,
                    &paint,
                    &Stroke {
                        width: g.sf * upem * 0.04,
                        ..Stroke::default()
                    },
                    t,
                    None,
                );
            }
        }
        top += line.height;
    }
    pm.encode_png().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(m: &str) -> Vec<(String, usize, usize)> {
        parse(m)
            .unwrap()
            .1
            .into_iter()
            .map(|s| (s.name, s.start, s.end))
            .collect()
    }

    #[test]
    fn etiquetas_aceitas() {
        let (p, s) = parse("a<color=#FF0000>b</color><b>c</b><#00ff00>d<br>e<BR/>f").unwrap();
        assert_eq!(p, "abcd\ne\nf");
        assert_eq!(s.len(), 3);
        assert_eq!(names("<size=80%>x</size>"), vec![("size".into(), 0, 1)]);
        assert_eq!(
            names("<i><u><s>x"),
            vec![("i".into(), 0, 1), ("u".into(), 0, 1), ("s".into(), 0, 1)]
        );
        assert_eq!(
            parse("<mark=#FF000080>x</mark>").unwrap().1[0].value,
            "#ff000080"
        );
        let (p, s) = parse("<pele-sprite=QUJD>x").unwrap();
        assert_eq!(p, "\u{25a1}x");
        assert_eq!(s[0].value, "QUJD");
    }

    #[test]
    fn etiquetas_recusadas() {
        assert!(parse("<style=cIsDamage>x</style>").is_none());
        assert!(parse("<sprite name=x>").is_none());
        assert!(parse("<b c>x").is_none());
        assert!(parse("</align>").is_none());
        // Não são etiquetas: ficam como texto
        assert_eq!(parse("a < b").unwrap().0, "a < b");
        assert_eq!(parse("<3 x").unwrap().0, "<3 x");
        assert_eq!(parse("<b/>").unwrap().0, "<b/>");
        assert_eq!(parse("<b").unwrap().0, "<b");
    }

    #[test]
    fn quebras_cr() {
        assert_eq!(parse("a\r\nb\rc\nd").unwrap().0, "a\nb\nc\nd");
        assert_eq!(
            compact_paragraphs("a\r\n\r\nb\nc\n\n\nd\re"),
            "a\nb\nc\nd\re"
        );
    }

    #[test]
    fn cores() {
        let c = parse_color("#11223344").unwrap();
        assert_eq!(c.to_color_u8().alpha(), 0x44);
        assert_eq!(c.to_color_u8().red(), 0x11);
        assert_eq!(parse_color("#FFF").unwrap().to_color_u8().green(), 255);
        assert_eq!(parse_color("red").unwrap().to_color_u8().red(), 255);
        assert!(parse_color("#12345").is_none());
        assert!(parse_color("#GGGGGG").is_none());
    }

    #[test]
    fn tamanho_relativo() {
        assert_eq!(parse_factor("50%"), Some(0.5));
        assert_eq!(parse_factor("500%"), None);
        assert_eq!(parse_factor("20"), None);
        assert_eq!(parse_factor("0%"), None);
    }

    #[test]
    fn ordem_dos_estilos() {
        let (p, s) = parse("<u>a<s>b</s></u>").unwrap();
        let st = styles(&p, &s);
        assert_eq!(st[0].deco, 1);
        assert_eq!(st[1].deco, 2);
    }

    #[test]
    fn termos_tailandeses() {
        let t = "สร้างความเสียหาย\u{a0}200%ให้";
        let p = thai_protected(t);
        let start = t.find("ความ").unwrap();
        let end = t.find("ให้").unwrap();
        assert!((start + 1..end).all(|i| p[i]));
        assert!(!p[start] && !p[end]);
        let p = thai_protected("ab VOL-T cd 15%");
        assert!(p[4] && p[7] && !p[3] && !p[8]);
        assert!(p[13] && !p[12]);
    }

    #[test]
    fn quebra_tailandesa_respeita_termos() {
        let seg = LineSegmenter::new_auto(LineBreakOptions::default());
        let t = "สร้างความเสียหายเพิ่มขึ้น 50% ให้ศัตรู VOL-T";
        let b = allowed_breaks(&seg, "th", t, 0, &[]);
        let prot = thai_protected(t);
        assert!(b.iter().all(|&x| x == t.len() || !prot[x]));
        assert!(b.iter().all(|&x| x == t.len() || !t[x..].starts_with('%')));
        assert!(!b.is_empty());
    }

    #[test]
    fn nobr_impede_quebra() {
        let seg = LineSegmenter::new_auto(LineBreakOptions::default());
        let (p, s) = parse("एक <nobr>दो तीन</nobr> चार").unwrap();
        let b = allowed_breaks(&seg, "hi", &p, 0, &s);
        let ns = &s[0];
        assert!(b.iter().all(|&x| !(ns.start < x && x < ns.end)));
    }
}

#[cfg(test)]
mod escrita {
    use super::*;
    #[test]
    fn arabe_com_latim_mede_igual_as_linhas() {
        let data = std::fs::read("../shapetext_fix/fonts/ar.ttf").unwrap();
        let face = Face::from_slice(&data, 0).unwrap();
        let seg = LineSegmenter::new_auto(LineBreakOptions::default());
        let (p, s) = parse("False Son: الإتقان").unwrap();
        let st = styles(&p, &s);
        let paras = prepare(&face, &seg, "ar", &p, &s, &st);
        let o = measure(&face, &paras, &p, &st, 22.0, 192.0);
        assert_eq!(o.ranges.len(), 1);
    }
}
