//! O cartao do botao direito em um app da barra: o nome, as janelas abertas e o que da para fazer com ele.
use crate::{atalhos::{self, Kind, Task}, campo::Field, config::{Cards, Own, Skin}, desenho::{area, App, Area, Hit, Hits, Pen, Side, Type, View}, idioma::{tr, with}, previa::Win};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Do { Open, /** fixa ou desafixa */ Pin, Left, Right, /** fecha todas as janelas */ Close, /** um atalho do app ou da pessoa */ Link(usize), /** para quem e a mensagem: 0 escolhe no proprio app, e depois vem os contatos */ Who(usize), /** abre a conversa com o texto */ Send, /** cadastrar outro, no painel */ Add, Prev, Play, Next }
/// O que um atalho abre.
#[derive(Clone, PartialEq, Debug)]
pub enum Go { Task(Task), Url(String) }
#[derive(Clone, PartialEq, Debug, Hash)]
pub struct Card { pub app: App, /** o nome que a pessoa conhece */ pub name: String, pub wins: Vec<Win>, /** a janela em uso */ pub front: isize, /** o lugar entre os fixados, e quantos sao */ pub at: Option<(usize, usize)>, /** a primeira janela que aparece, com a lista rolada */ pub from: usize,
    pub kind: Kind, pub flags: Cards, /** o que o app oferece */ pub tasks: Vec<Task>, pub own: Vec<Own>, /** para quem e a mensagem, como em `Do::Who` */ pub who: usize, /** o tocador esta com uma musica: tocando ou em pausa */ pub play: Option<bool>, /** esta em um grupo da barra */ pub grouped: bool }

pub const WIDE: f32 = 290.0;
/// Com mais janelas do que isto, a lista rola.
pub const MOST: usize = 8;
/// Atalhos demais fariam o cartao passar da tela.
const LINKS: usize = 9;
/// Os contatos ficam em grade, com o botao de incluir no fim.
const COLS: usize = 3;
const FACES: usize = COLS * 3 - 2;
const PAD: f32 = 8.0;
const HEAD: f32 = 52.0;
const ROW: f32 = 36.0;
const GAP: f32 = 13.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Line { Head, Music, Cap(&'static str), Faces, Field, Link(usize), Add, Window(usize), Rule, Act(Do), /** as duas setas */ Move }
impl Card {
    /// Linha por linha, e a altura total.
    fn lines(&self) -> (Vec<(Area, Line)>, f32) {
        let mut all = vec![Line::Head];
        if self.play.is_some() { all.push(Line::Music); }
        let (quick, links) = (self.quick(), self.links().len());
        // Uma janela so, em um app com funcoes: o clique no icone ja leva ate ela.
        if self.wins.len() > 1 || !quick && links == 0 && self.play.is_none() { all.extend((self.from..self.wins.len()).take(MOST).map(Line::Window)); }
        if quick { all.extend([Line::Cap("Mensagem rápida"), Line::Faces, Line::Field]); }
        if links > 0 { all.push(Line::Cap("Atalhos")); all.extend((0..links).map(Line::Link)); }
        if self.flags.own && self.kind == Kind::Discord { all.push(Line::Add); }
        all.push(Line::Rule);
        // Estes abrem uma janela so.
        if self.wins.is_empty() || self.kind == Kind::Other { all.push(Line::Act(Do::Open)); }
        all.push(Line::Act(Do::Pin));
        // Com um fixado so, nao ha para onde mover.
        if self.at.is_some_and(|a| a.1 > 1) { all.push(Line::Move); }
        if !self.wins.is_empty() { all.extend([Line::Rule, Line::Act(Do::Close)]); }
        let mut y = PAD;
        let v = all.into_iter().map(|l| { let h = match l { Line::Head => HEAD, Line::Rule => GAP, Line::Cap(_) => 24.0, Line::Field => 48.0, Line::Faces => (self.own.len().min(FACES) + 2).div_ceil(COLS) as f32 * 34.0 + 4.0, Line::Music => 42.0, _ => ROW }; y += h; (area(PAD, y - h, WIDE - 2.0 * PAD, h), l) }).collect();
        (v, y + PAD)
    }
    /// Da para escrever uma mensagem daqui.
    pub fn quick(&self) -> bool { self.kind == Kind::WhatsApp && self.flags.own }
    /// Os atalhos, na ordem: os do nosso lado, os da pessoa e os do app.
    pub fn links(&self) -> Vec<(String, Go)> {
        let mut v = Vec::new();
        if self.flags.own && self.kind == Kind::Discord { v.push((tr("Mensagens diretas").to_string(), Go::Url(atalhos::DIRECT.into()))); }
        if self.flags.own && self.kind != Kind::WhatsApp { v.extend(self.own.iter().filter_map(|o| Some((o.name.clone(), Go::Url(atalhos::address(self.kind, &o.to)?))))); }
        if self.flags.tasks { v.extend(self.tasks.iter().map(|t| (t.title.clone(), Go::Task(t.clone())))); }
        v.truncate(LINKS);
        v
    }
    /// O link da conversa escolhida, com o texto.
    pub fn message(&self, text: &str) -> Option<String> { atalhos::chat(self.who.checked_sub(1).and_then(|i| self.own.get(i)).map(|o| o.to.as_str()), text) }
    pub fn size(&self) -> (f32, f32) { (WIDE, self.lines().1) }
    pub fn scroll(&mut self, by: i32) { self.from = (self.from as i32 + by).clamp(0, self.wins.len().saturating_sub(MOST) as i32) as usize; }
}

/// Onde se escreve: a caixa, o texto e o botao.
fn field(r: Area) -> (Area, Area, Area) { let b = area(r.x + 4.0, r.y + 4.0, r.w - 8.0, 38.0); (b, area(b.x + 12.0, b.y, b.w - 58.0, b.h), area(b.x + b.w - 36.0, b.y + 4.0, 32.0, 30.0)) }
const INK: f32 = 13.0;
fn reach(p: &Pen, k: &Skin, s: &str) -> f32 { p.width(s, &k.font, INK, false) }
/// O texto comprido anda para o lado, para o cursor continuar a vista.
pub fn follow(p: &Pen, k: &Skin, f: &mut Field) {
    let (x, total) = (reach(p, k, f.part(0..f.caret)), reach(p, k, &f.text));
    f.follow(x, total, field(area(PAD, 0.0, WIDE - 2.0 * PAD, 0.0)).1.w);
}
/// A letra mais perto de `x`, um ponto do cartao.
pub fn letter(p: &Pen, k: &Skin, f: &Field, x: f32) -> usize {
    let x = x - field(area(PAD, 0.0, WIDE - 2.0 * PAD, 0.0)).1.x + f.shift;
    (0..=f.len()).min_by(|a, b| { let d = |n: usize| (reach(p, k, f.part(0..n)) - x).abs(); d(*a).total_cmp(&d(*b)) }).unwrap_or(0)
}
/// `caret`: None sem o teclado; Some(false) quando o cursor pisca apagado.
pub fn draw(p: &mut Pen, c: &Card, k: &Skin, v: &View, text: &Field, caret: Option<bool>) -> Hits {
    let links = c.links();
    let (lines, tall) = c.lines();
    let over = |r: Area| v.cursor.is_some_and(|q| r.has(q));
    let ty = |size: f32, bold: bool, color, alpha: f32| Type { font: &k.font, size, bold, color, alpha };
    // Vermelho que se le no vidro claro e no escuro.
    let red = if k.fg.iter().map(|x| *x as u32).sum::<u32>() > 380 { [255, 143, 160] } else { [176, 24, 40] };
    p.glass_over(area(0.0, 0.0, WIDE, tall), k);
    let mut hits = Vec::new();
    for (r, l) in lines {
        match l {
            Line::Head => {
                p.app_icon(&c.app, area(r.x + 8.0, r.y + 7.0, 32.0, 32.0), k.accent);
                let text = area(r.x + 52.0, r.y + 4.0, r.w - 60.0, 20.0);
                p.text(&c.name, text, &ty(14.0, true, k.fg, 1.0), Side::Left);
                let say = match c.wins.len() { 0 => tr("Nenhuma janela aberta").into(), 1 => tr("1 janela aberta").into(), n => with("{} janelas abertas", &n.to_string()) };
                p.text(&say, area(text.x, r.y + 23.0, text.w, 18.0), &ty(12.0, false, k.fg, 0.65), Side::Left);
            }
            Line::Window(n) => {
                let w = &c.wins[n];
                if over(r) { p.fill(r, 10.0, k.fg, 0.14); }
                if w.h == c.front { p.fill(area(r.x + 3.0, r.y + 10.0, 3.0, r.h - 20.0), 1.5, k.accent, 1.0); }
                let x = area(r.x + r.w - 32.0, r.y + 5.0, 26.0, r.h - 10.0);
                if over(x) { p.fill(x, 7.0, [196, 43, 28], 1.0); }
                p.symbol("\u{E8BB}", x, 9.0, if over(x) { [255; 3] } else { k.fg }, if over(r) { 1.0 } else { 0.6 });
                let name = if w.title.trim().is_empty() { &c.name } else { &w.title };
                p.text(name, area(r.x + 12.0, r.y, x.x - r.x - 16.0, r.h), &ty(13.0, false, k.fg, if w.min { 0.65 } else { 1.0 }), Side::Left);
                // O X vem antes: ele fica por cima da linha.
                hits.extend([(x, Hit::Shut(w.h)), (r, Hit::Window(w.h))]);
            }
            Line::Cap(t) => p.text(tr(t), area(r.x + 12.0, r.y, r.w - 24.0, r.h), &ty(11.5, false, k.fg, 0.6), Side::Left),
            Line::Music => for (i, (what, icon)) in [(Do::Prev, "\u{E892}"), (Do::Play, if c.play == Some(true) { "\u{E769}" } else { "\u{E768}" }), (Do::Next, "\u{E893}")].into_iter().enumerate() {
                let w = (r.w - 24.0) / 3.0;
                let b = area(r.x + 4.0 + i as f32 * (w + 8.0), r.y + 2.0, w, 34.0);
                p.fill(b, 10.0, k.fg, if over(b) { 0.24 } else { 0.1 });
                p.symbol(icon, b, 14.0, k.fg, 1.0);
                hits.push((b, Hit::Card(what)));
            },
            Line::Faces => {
                // O primeiro escolhe no app, o ultimo cadastra.
                let n = c.own.len().min(FACES) + 1;
                let w = (r.w - 8.0 - 6.0 * (COLS - 1) as f32) / COLS as f32;
                for i in 0..=n {
                    let b = area(r.x + 4.0 + (i % COLS) as f32 * (w + 6.0), r.y + 2.0 + (i / COLS) as f32 * 34.0, if i == n { 36.0 } else { w }, 28.0);
                    let on = i == c.who;
                    if on { p.fill(b, 14.0, k.accent, 0.45); }
                    p.fill(b, 14.0, k.fg, if over(b) { 0.2 } else if on { 0.06 } else { 0.1 });
                    if i < n { p.text(if i == 0 { tr("Escolher lá") } else { &c.own[i - 1].name }, area(b.x + 8.0, b.y, b.w - 16.0, b.h), &ty(12.5, on, k.fg, 1.0), Side::Center); }
                    else { p.symbol("\u{E710}", b, 11.0, k.fg, 0.9); }
                    hits.push((b, Hit::Card(if i < n { Do::Who(i) } else { Do::Add })));
                }
            }
            Line::Field => {
                let (b, t, go) = field(r);
                p.fill(b, 11.0, k.fg, if over(b) || caret.is_some() { 0.15 } else { 0.09 });
                if caret.is_some() { p.fill(area(b.x + 11.0, b.y + b.h - 2.0, b.w - 22.0, 2.0), 1.0, k.accent, 0.9); }
                if text.text.is_empty() { p.text(tr("Escreva a mensagem"), t, &ty(INK, false, k.fg, 0.5), Side::Left); }
                p.clip(area(t.x - 1.0, t.y, t.w + 3.0, t.h), true);
                let m = text.marked();
                let (x, y) = (t.x - text.shift + reach(p, k, text.part(0..m.start)), t.x - text.shift + reach(p, k, text.part(0..m.end)));
                if y > x { p.fill(area(x, t.y + 9.0, y - x, 20.0), 3.0, k.accent, 0.5); }
                if !text.text.is_empty() { p.text(&text.text, area(t.x - text.shift, t.y, reach(p, k, &text.text) + 8.0, t.h), &ty(INK, false, k.fg, 1.0), Side::Left); }
                if caret == Some(true) { p.fill(area(t.x - text.shift + reach(p, k, text.part(0..text.caret)), t.y + 10.0, 1.5, 18.0), 0.0, k.accent, 1.0); }
                p.clip(t, false);
                p.fill(go, 9.0, k.accent, if over(go) { 1.0 } else { 0.75 });
                p.symbol("\u{E724}", go, 13.0, if k.accent.iter().map(|x| *x as u32).sum::<u32>() > 480 { [20, 18, 30] } else { [255; 3] }, 1.0);
                hits.extend([(go, Hit::Card(Do::Send)), (b, Hit::Search)]);
            }
            Line::Link(n) => {
                if over(r) { p.fill(r, 10.0, k.fg, 0.14); }
                p.symbol(if matches!(&links[n].1, Go::Url(u) if u == atalhos::DIRECT) { "\u{E8BD}" } else { "\u{E8A7}" }, area(r.x + 8.0, r.y, 24.0, r.h), 14.0, k.fg, 0.9);
                p.text(&links[n].0, area(r.x + 42.0, r.y, r.w - 50.0, r.h), &ty(13.0, false, k.fg, 1.0), Side::Left);
                hits.push((r, Hit::Card(Do::Link(n))));
            }
            Line::Add => {
                if over(r) { p.fill(r, 10.0, k.fg, 0.14); }
                p.symbol("\u{E710}", area(r.x + 8.0, r.y, 24.0, r.h), 14.0, k.fg, 0.6);
                p.text(tr("Adicionar canal ou conversa"), area(r.x + 42.0, r.y, r.w - 50.0, r.h), &ty(13.0, false, k.fg, 0.65), Side::Left);
                hits.push((r, Hit::Card(Do::Add)));
            }
            Line::Rule => p.fill(area(r.x + 10.0, r.y + r.h / 2.0, r.w - 20.0, 1.0), 0.0, k.fg, 0.14),
            Line::Move => {
                p.symbol("\u{E8AB}", area(r.x + 8.0, r.y, 24.0, r.h), 14.0, k.fg, 0.9);
                p.text(tr("Mover"), area(r.x + 42.0, r.y, r.w - 130.0, r.h), &ty(13.0, false, k.fg, 1.0), Side::Left);
                let (at, all) = c.at.unwrap_or_default();
                for (i, (what, icon, ok)) in [(Do::Left, "\u{E76B}", at > 0), (Do::Right, "\u{E76C}", at + 1 < all)].into_iter().enumerate() {
                    let b = area(r.x + r.w - 82.0 + i as f32 * 40.0, r.y + 4.0, 34.0, r.h - 8.0);
                    p.fill(b, 8.0, k.fg, if !ok { 0.04 } else if over(b) { 0.24 } else { 0.1 });
                    p.symbol(icon, b, 11.0, k.fg, if ok { 1.0 } else { 0.3 });
                    if ok { hits.push((b, Hit::Card(what))); }
                }
            }
            Line::Act(what) => {
                let (icon, say, ink) = match what {
                    Do::Open => ("\u{E710}", if c.wins.is_empty() { tr("Abrir") } else { tr("Abrir nova janela") }, k.fg),
                    Do::Pin if c.grouped => ("\u{E77A}", tr("Tirar do grupo"), k.fg),
                    Do::Pin if c.app.pinned => ("\u{E77A}", tr("Desafixar"), k.fg),
                    Do::Pin => ("\u{E718}", tr("Fixar na barra"), k.fg),
                    _ => ("\u{E711}", if c.wins.len() > 1 { tr("Fechar todas") } else { tr("Fechar") }, red),
                };
                if over(r) { p.fill(r, 10.0, k.fg, 0.14); }
                p.symbol(icon, area(r.x + 8.0, r.y, 24.0, r.h), 14.0, ink, 0.9);
                p.text(say, area(r.x + 42.0, r.y, r.w - 50.0, r.h), &ty(13.0, false, ink, 1.0), Side::Left);
                hits.push((r, Hit::Card(what)));
            }
        }
    }
    hits
}

/// Um cartao de exemplo, com `n` janelas.
#[cfg(test)]
pub fn sample(app: App, n: usize) -> Card {
    let wins: Vec<Win> = (0..n).map(|i| Win { h: i as isize + 1, title: format!("Receitas de bolo de cenoura com cobertura {}", i + 1), min: i == 1 }).collect();
    let at = app.pinned.then_some((1, 4));
    Card { name: "Navegador".into(), app, wins, front: 1, at, from: 0, kind: Kind::Other, flags: Cards::default(), tasks: Vec::new(), own: Vec::new(), who: 0, play: None, grouped: false }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn acts(c: &Card) -> Vec<Line> { c.lines().0.into_iter().map(|l| l.1).filter(|l| !matches!(l, Line::Head | Line::Rule | Line::Window(_))).collect() }
    #[test]
    fn so_aparece_o_que_da_para_fazer() {
        let app = |pinned| App { pinned, ..Default::default() };
        assert_eq!(acts(&sample(app(false), 2)), [Line::Act(Do::Open), Line::Act(Do::Pin), Line::Act(Do::Close)], "sem fixar, nao ha ordem");
        assert_eq!(acts(&sample(app(true), 0)), [Line::Act(Do::Open), Line::Act(Do::Pin), Line::Move], "fechado, nao ha o que fechar");
        let one = Card { at: Some((0, 1)), ..sample(app(true), 0) };
        assert!(!acts(&one).contains(&Line::Move), "sozinho, nao ha para onde mover");
    }
    #[test]
    fn cada_app_mostra_as_suas_funcoes() {
        let own = |n: usize| (0..n).map(|i| Own { name: format!("Pessoa {i}"), to: format!("551191234567{i}") }).collect::<Vec<_>>();
        let has = |c: &Card, l: Line| c.lines().0.iter().any(|x| x.1 == l);
        let w = Card { kind: Kind::WhatsApp, own: own(2), who: 2, ..sample(App::default(), 1) };
        assert!(has(&w, Line::Faces) && has(&w, Line::Field) && !has(&w, Line::Window(0)) && w.links().is_empty());
        assert_eq!(w.message("oi").unwrap(), "whatsapp://send?phone=5511912345671&text=oi");
        let none = Card { own: Vec::new(), who: 0, ..w.clone() };
        assert!(has(&none, Line::Field) && none.message("oi").unwrap() == "whatsapp://send?text=oi", "sem contatos, o WhatsApp pergunta para quem");
        let off = Card { flags: Cards { own: false, ..Default::default() }, ..w };
        assert!(!has(&off, Line::Faces) && has(&off, Line::Window(0)), "desligado, o cartao de antes");
        let d = Card { kind: Kind::Discord, own: vec![Own { name: "Canal".into(), to: "https://discord.com/channels/1/2".into() }], ..sample(App::default(), 1) };
        assert_eq!(d.links().iter().map(|l| &l.1).collect::<Vec<_>>(), [&Go::Url(atalhos::DIRECT.into()), &Go::Url("discord://-/channels/1/2".into())]);
        let many = Card { tasks: (0..30).map(|i| Task { title: i.to_string(), ..Default::default() }).collect(), ..sample(App::default(), 2) };
        assert!(many.links().len() == LINKS && has(&many, Line::Window(1)));
    }
    #[test]
    fn a_lista_longa_rola_ate_a_ultima() {
        let mut c = sample(App::default(), 11);
        let seen = |c: &Card| c.lines().0.iter().filter_map(|l| if let Line::Window(n) = l.1 { Some(n) } else { None }).collect::<Vec<_>>();
        let tall = c.size().1;
        assert_eq!(seen(&c), (0..MOST).collect::<Vec<_>>());
        c.scroll(99);
        assert_eq!((seen(&c), c.size().1), ((3..11).collect(), tall), "a altura nao muda ao rolar");
        c.wins.truncate(2);
        c.scroll(0);
        assert_eq!(seen(&c), [0, 1], "fechando janelas, a lista volta ao comeco");
    }
}
