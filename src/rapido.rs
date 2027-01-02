//! Os ajustes rapidos: o cartao do botao direito no vazio da barra. So o desenho e as contas; quem grava e a `mesa`.
use crate::{apply::Paths, config::*, desenho::{area, Area, Hit, Hits, Knob, Pen, Side, Type, View}, idioma::tr, tema};

#[derive(Clone, PartialEq, Debug)]
pub enum Do { Theme(String), /** a pagina dos temas, no painel */ Themes, Toggle(Quick), /** a barra em cima, ou embaixo */ Top(bool), Panel }
/// Um tema na fileira: o nome e as duas cores dele.
#[derive(Clone, PartialEq, Debug)]
pub struct Swatch { pub name: String, pub tones: (Rgb, Rgb) }
/// O que o cartao aberto guarda: os temas, o que esta em uso e o primeiro que aparece.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Look { pub themes: Vec<Swatch>, pub worn: Option<usize>, pub from: usize }
/// Quantos temas cabem na fileira, fora o "Todos".
const ROW: usize = 4;
const WIDE: f32 = 320.0;
const PAD: f32 = 18.0;

impl Look {
    /// Os temas salvos pela pessoa vem antes dos prontos.
    pub fn new(p: &Paths, d: &Desk) -> Look {
        let k = &d.bar.skin;
        let mut v = Look::default();
        let worn = |bg: Rgb, accent: Rgb, c: [Rgb; 4]| (bg, accent, c) == (k.bg, k.accent, k.style.colors);
        for n in tema::list(p) { if let Ok(t) = tema::load(p, &n) { let b = &t.bar; if worn(b.bg, b.accent, b.style.colors) { v.worn = v.worn.or(Some(v.themes.len())); } v.themes.push(Swatch { name: n, tones: (b.accent, b.style.colors[3]) }); } }
        for (n, _) in tema::READY { if let Some(t) = tema::ready(n) { if worn(t.bg, t.accent, t.style.colors) { v.worn = v.worn.or(Some(v.themes.len())); } v.themes.push(Swatch { name: n.into(), tones: (t.accent, t.style.colors[3]) }); } }
        // O que esta em uso ja aparece.
        v.from = v.worn.map_or(0, |w| w.saturating_sub(ROW - 1));
        v
    }
    pub fn scroll(&mut self, by: i32) { self.from = (self.from as i32 + by).clamp(0, self.themes.len().saturating_sub(ROW) as i32) as usize; }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Line { Title, Head(&'static str), Themes, Toggle(Quick), Top, Size, Rule, Panel }
fn toggles(q: Quick) -> bool { !matches!(q, Quick::Temas | Quick::Lugar | Quick::Tamanho) }
/// O que aparece e onde, na ordem que a pessoa escolheu. As chaves seguidas ficam em duas colunas.
fn lines(items: &[Quick]) -> (Vec<(Line, Area)>, f32) {
    let w = WIDE - 2.0 * PAD;
    let mut y = 14.0;
    let mut v = vec![(Line::Title, area(PAD, y, w, 30.0))];
    y += 36.0;
    let mut head = "";
    let mut col = 0;
    for (i, q) in items.iter().enumerate() {
        if items[..i].contains(q) { continue; }
        let name = match q { Quick::Temas => "Tema", Quick::Lugar | Quick::Tamanho => "Barra", _ => "Ligar e desligar" };
        if col == 1 && !toggles(*q) { (col, y) = (0, y + 46.0); }
        if name != head { if col == 1 { (col, y) = (0, y + 46.0); } head = name; v.push((Line::Head(name), area(PAD, y, w, 20.0))); y += 24.0; }
        match q {
            Quick::Temas => { v.push((Line::Themes, area(PAD, y, w, 66.0))); y += 74.0; }
            Quick::Lugar => { v.push((Line::Top, area(PAD, y, w, 38.0))); y += 46.0; }
            Quick::Tamanho => { v.push((Line::Size, area(PAD, y, w, 30.0))); y += 38.0; }
            q => { v.push((Line::Toggle(*q), area(PAD + col as f32 * (w + 8.0) / 2.0, y, (w - 8.0) / 2.0, 38.0))); if col == 1 { y += 46.0; } col = 1 - col; }
        }
    }
    if col == 1 { y += 46.0; }
    v.push((Line::Rule, area(PAD, y, w, 10.0)));
    v.push((Line::Panel, area(PAD - 8.0, y + 10.0, w + 16.0, 36.0)));
    (v, y + 56.0)
}
pub fn size(d: &Desk) -> (f32, f32) { (WIDE, lines(&d.handy.items).1) }

/// O tamanho da barra em relacao ao de fabrica, e o que a regua alcanca.
const PLAIN: f32 = 46.0;
const LOW: f32 = 0.65;
const HIGH: f32 = 2.0;
/// Da altura da barra para o ponto da regua, de 0 a 1.
pub fn at(height: f32) -> f32 { ((height / PLAIN - LOW) / (HIGH - LOW)).clamp(0.0, 1.0) }
/// A altura no ponto `v` da regua, em passos de 5%.
pub fn height(v: f32) -> f32 { (((LOW + (HIGH - LOW) * v.clamp(0.0, 1.0)) * 20.0).round() / 20.0 * PLAIN).clamp(28.0, 96.0) }
/// A barra cresce inteira: a altura, os icones e o texto.
pub fn resize(b: &mut Bar, to: f32) {
    let f = to / b.height.max(1.0);
    let half = |v: f32, low: f32, high: f32| ((v * f * 2.0).round() / 2.0).clamp(low, high);
    (b.icon, b.tray_icon, b.font_size, b.height) = (half(b.icon, 14.0, 72.0), half(b.tray_icon, 12.0, 40.0), half(b.font_size, 8.0, 28.0), to);
}
/// A barra que aparece em um monitor com este nome: a dele, ou a comum.
pub fn bar_of<'a>(d: &'a mut Desk, name: &str) -> &'a mut Bar { match d.screens.iter().position(|s| s.on && s.own && s.name == name) { Some(i) => &mut d.screens[i].bar, None => &mut d.bar } }
/// Liga ou desliga. Falso: nao e um ajuste, e quem chamou resolve.
pub fn toggle(d: &mut Desk, q: Quick) -> bool {
    match q {
        Quick::Fundo => d.wall.on = !d.wall.on,
        Quick::Widgets => d.pieces_on = !d.pieces_on,
        // Ao religar, volta o desenho que a pessoa usava.
        Quick::Som => if d.bar.wave > 0 { (d.handy.wave, d.bar.wave) = (d.bar.wave, 0); } else { d.bar.wave = d.handy.wave.max(1); },
        _ => return false,
    }
    true
}
fn lit(d: &Desk, q: Quick, v: &View) -> bool { match q { Quick::Fundo => d.wall.on, Quick::Widgets => d.pieces_on, Quick::Som => d.bar.wave > 0, Quick::Foco => v.focus.is_some_and(|f| !f.done), _ => false } }
fn icon(q: Quick) -> &'static str { match q { Quick::Fundo => "\u{E91B}", Quick::Widgets => "\u{E71D}", Quick::Som => "\u{E767}", Quick::Foco => "\u{E916}", Quick::Copias => "\u{E77F}", Quick::Captura => "\u{E722}", _ => "\u{E713}" } }

/// `level`: a regua na mao.
pub fn draw(p: &mut Pen, d: &Desk, k: &Skin, v: &View, l: &Look, level: Option<(Knob, f32)>) -> Hits {
    let (all, tall) = lines(&d.handy.items);
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    let over = |r: Area| v.cursor.is_some_and(|c| r.has(c));
    let bar = d.bar_at(v.mon);
    let mut hits = Hits::new();
    p.glass_over(area(0.0, 0.0, WIDE, tall), k);
    for (line, r) in all {
        match line {
            Line::Title => p.text(tr("Ajustes rápidos"), r, &ty(16.0, true, 1.0), Side::Left),
            Line::Head(s) => p.text(tr(s), r, &ty(12.0, false, 0.65), Side::Left),
            Line::Rule => p.fill(area(r.x, r.y, r.w, 1.0), 0.0, k.fg, 0.14),
            Line::Themes => {
                let cell = r.w / (ROW + 1) as f32;
                for n in 0..=ROW {
                    let c = area(r.x + n as f32 * cell, r.y, cell, r.h);
                    let b = area(c.x + (cell - 42.0) / 2.0, c.y + 3.0, 42.0, 42.0);
                    let name = area(c.x - 4.0, c.y + 49.0, cell + 8.0, 17.0);
                    if n == ROW {
                        p.fill(b, 12.0, k.fg, if over(c) { 0.24 } else { 0.12 });
                        p.symbol("\u{E712}", b, 15.0, k.fg, 0.9);
                        p.text(tr("Todos"), name, &ty(11.5, false, 0.85), Side::Center);
                        hits.push((c, Hit::Quick(Do::Themes)));
                        continue;
                    }
                    let Some(t) = l.themes.get(l.from + n) else { continue };
                    let on = l.worn == Some(l.from + n);
                    if on { p.fill(b.cut(-4.0), 16.0, k.fg, 0.95); p.fill(b.cut(-2.0), 14.0, k.bg, 1.0); } else if over(c) { p.fill(b.cut(-3.0), 15.0, k.fg, 0.3); }
                    p.blend(b, 12.0, t.tones, (1.0, 1.0));
                    p.text(tr(&t.name), name, &ty(11.5, on, if on { 1.0 } else { 0.85 }), Side::Center);
                    hits.push((c, Hit::Quick(Do::Theme(t.name.clone()))));
                }
            }
            Line::Toggle(q) => {
                let on = lit(d, q, v);
                p.fill(r, 11.0, if on { k.accent } else { k.fg }, if on { 0.85 } else { 0.1 } + if over(r) { 0.1 } else { 0.0 });
                p.symbol(icon(q), area(r.x + 8.0, r.y, 24.0, r.h), 15.0, k.fg, 1.0);
                // Com o foco correndo, o tempo que falta.
                let name = match v.focus { Some(f) if q == Quick::Foco && !f.done => f.clock(), _ => tr(QUICKS.iter().find(|x| x.0 == q).map_or("", |x| x.1)).into() };
                p.text(&name, area(r.x + 38.0, r.y, r.w - 44.0, r.h), &ty(13.0, on, 1.0), Side::Left);
                hits.push((r, Hit::Quick(Do::Toggle(q))));
            }
            Line::Top => {
                p.fill(r, 11.0, k.fg, 0.1);
                for (n, (top, name)) in [(false, "Embaixo"), (true, "Em cima")].into_iter().enumerate() {
                    let b = area(r.x + 3.0 + n as f32 * (r.w - 6.0) / 2.0, r.y + 3.0, (r.w - 6.0) / 2.0, r.h - 6.0);
                    let on = bar.top == top;
                    if on { p.fill(b, 9.0, k.accent, 0.85); } else if over(b) { p.fill(b, 9.0, k.fg, 0.12); }
                    p.text(tr(name), b, &ty(13.0, on, if on { 1.0 } else { 0.85 }), Side::Center);
                    hits.push((b, Hit::Quick(Do::Top(top))));
                }
            }
            Line::Size => {
                let mine = level.filter(|x| x.0 == Knob::Size).map(|x| x.1);
                let now = mine.map_or(bar.height, height);
                p.text(tr("Tamanho"), area(r.x, r.y, 70.0, r.h), &ty(13.0, false, 0.95), Side::Left);
                p.text(&format!("{:.0}%", now / PLAIN * 100.0), area(r.x + r.w - 50.0, r.y, 50.0, r.h), &ty(13.0, false, 0.95), Side::Right);
                hits.push(crate::desenho::rail(p, area(r.x + 80.0, r.y + 3.0, r.w - 142.0, 24.0), Knob::Size, at(now), false, mine.is_some(), k, v));
            }
            Line::Panel => {
                if over(r) { p.fill(r, 10.0, k.fg, 0.12); }
                p.symbol("\u{E713}", area(r.x + 6.0, r.y, 24.0, r.h), 15.0, k.fg, 0.9);
                p.text(tr("Abrir o painel"), area(r.x + 40.0, r.y, r.w - 46.0, r.h), &ty(13.5, false, 1.0), Side::Left);
                hits.push((r, Hit::Quick(Do::Panel)));
            }
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pessoa_escolhe_os_botoes() {
        use Quick::*;
        let (all, tall) = lines(&Handy::default().items);
        let spot = |l: Line| all.iter().find(|x| x.0 == l).map(|x| x.1).unwrap();
        assert!(spot(Line::Toggle(Fundo)).y == spot(Line::Toggle(Widgets)).y && spot(Line::Toggle(Som)).y > spot(Line::Toggle(Widgets)).y);
        assert!(all.iter().all(|x| x.1.x >= 0.0 && x.1.x + x.1.w <= WIDE && x.1.y + x.1.h <= tall));
        for v in [vec![], vec![Tamanho, Foco, Temas], vec![Copias, Copias], vec![Foco, Lugar, Som]] {
            let (all, tall) = lines(&v);
            assert!(matches!(all.last().unwrap().0, Line::Panel), "o painel continua a um clique");
            for (i, a) in all.iter().enumerate() { for b in &all[i + 1..] { let (a, b) = (a.1, b.1); assert!(a.y + a.h <= b.y || a.x + a.w <= b.x, "{v:?}: {a:?} {b:?}"); } }
            assert!(all.iter().all(|x| x.1.y + x.1.h <= tall));
        }
        assert_eq!(lines(&[Copias, Copias]).0.iter().filter(|x| matches!(x.0, Line::Toggle(_))).count(), 1);
    }
    #[test]
    fn o_tamanho_leva_icones_e_texto() {
        let mut b = Bar::default();
        assert_eq!(height(at(46.0)), 46.0);
        resize(&mut b, 92.0);
        assert_eq!((b.height, b.icon, b.font_size, b.tray_icon), (92.0, 52.0, 26.0, 36.0));
        resize(&mut b, 46.0);
        assert_eq!((b.height, b.icon, b.font_size, b.tray_icon), (46.0, 26.0, 13.0, 18.0), "volta ao que era");
        assert!(height(0.0) >= 28.0 && height(1.0) <= 96.0);
    }
    #[test]
    fn so_muda_a_barra_do_monitor_e_lembra_o_som() {
        let mut d = Desk::default();
        d.screens = vec![Screen { name: "B".into(), own: true, ..Default::default() }];
        bar_of(&mut d, "B").top = false;
        assert!(d.bar.top && !d.screens[0].bar.top);
        bar_of(&mut d, "A").top = false;
        assert!(!d.bar.top);
        d.bar.wave = 3;
        assert!(toggle(&mut d, Quick::Som) && d.bar.wave == 0 && toggle(&mut d, Quick::Som) && d.bar.wave == 3);
        assert!(!toggle(&mut d, Quick::Captura));
    }
}
