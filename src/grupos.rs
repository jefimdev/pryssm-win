//! Os grupos da barra: varios apps em um icone so. As contas em cima do estado e o desenho da pastinha; quem grava e a `mesa`.
use crate::{campo::Field, config::{Group, Skin, State}, desenho::{self, area, App, Area, Hit, Hits, Pen, Side, Type, View}, idioma::{tr, with}, ordem};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { /** muda o nome, ou termina de mudar */ Edit, /** abre os que estao fechados */ Open, /** os apps voltam para a barra */ Undo }

/// O lugar do grupo entre os fixados.
pub fn token(id: u32) -> String { format!("grupo:{id}") }
pub fn id_of(pin: &str) -> Option<u32> { pin.strip_prefix("grupo:")?.parse().ok() }
fn same(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }
/// O grupo em que este app esta.
pub fn of(all: &[Group], target: &str) -> Option<u32> { all.iter().find(|g| ordem::pinned(&g.apps, target)).map(|g| g.id) }
pub fn name(g: &Group) -> &str { if g.name.trim().is_empty() { tr("Grupo") } else { g.name.trim() } }
/// Os fixados de verdade: os soltos e os de dentro dos grupos.
pub fn apps(s: &State) -> Vec<String> { s.pins.iter().filter(|p| id_of(p).is_none()).chain(s.groups.iter().flat_map(|g| &g.apps)).cloned().collect() }

/// Junta `held` com `onto`, que pode ser um app ou ja um grupo.
pub fn join(s: &mut State, held: &str, onto: &str) -> bool {
    if same(held, onto) || id_of(held).is_some() || held.is_empty() || onto.is_empty() { return false; }
    ordem::unpin(&mut s.pins, held);
    if let Some(id) = id_of(onto) {
        let Some(g) = s.groups.iter_mut().find(|g| g.id == id) else { return false };
        if !ordem::pinned(&g.apps, held) { g.apps.push(held.into()); }
        return true;
    }
    let id = s.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
    match s.pins.iter_mut().find(|p| same(p, onto)) { Some(p) => *p = token(id), None => s.pins.push(token(id)) }
    s.groups.push(Group { id, name: String::new(), apps: vec![onto.into(), held.into()] });
    true
}
/// Tira um app do grupo: ele fica fixado logo depois. Com um app so, o grupo se desfaz.
pub fn leave(s: &mut State, id: u32, target: &str) -> bool {
    let Some(g) = s.groups.iter_mut().find(|g| g.id == id) else { return false };
    let Some(i) = g.apps.iter().position(|a| same(a, target)) else { return false };
    let app = g.apps.remove(i);
    let at = s.pins.iter().position(|p| *p == token(id)).map_or(s.pins.len(), |p| p + 1);
    s.pins.insert(at, app);
    if s.groups.iter().any(|g| g.id == id && g.apps.len() < 2) { undo(s, id); }
    true
}
/// Os apps do grupo voltam para a barra, no lugar dele.
pub fn undo(s: &mut State, id: u32) -> bool {
    let Some(i) = s.groups.iter().position(|g| g.id == id) else { return false };
    let g = s.groups.remove(i);
    let at = s.pins.iter().position(|p| *p == token(id)).unwrap_or(s.pins.len());
    if at < s.pins.len() { s.pins.remove(at); }
    for (n, a) in g.apps.into_iter().filter(|a| !a.is_empty()).enumerate() { s.pins.insert((at + n).min(s.pins.len()), a); }
    true
}
/// Acerta o que um arquivo mexido, ou um grupo desafixado, deixou solto.
pub fn tidy(s: &mut State) {
    let pins = s.pins.clone();
    s.groups.retain(|g| pins.contains(&token(g.id)));
    let mut seen: Vec<String> = pins.iter().filter(|p| id_of(p).is_none()).map(|p| p.to_lowercase()).collect();
    for g in &mut s.groups { g.apps.retain(|a| { let l = a.to_lowercase(); let new = !l.is_empty() && !seen.contains(&l); if new { seen.push(l); } new }); }
    for id in s.groups.iter().filter(|g| g.apps.len() < 2).map(|g| g.id).collect::<Vec<_>>() { undo(s, id); }
    let (groups, mut had) = (&s.groups, Vec::new());
    s.pins.retain(|p| id_of(p).is_none_or(|id| groups.iter().any(|g| g.id == id) && !had.contains(&id) && { had.push(id); true }));
}

const CELL: (f32, f32) = (116.0, 88.0);
const PAD: f32 = 14.0;
fn cols(n: usize) -> usize { match n { 0..=9 => 3, 10..=16 => 4, _ => 5 } }
fn head(edit: bool) -> f32 { if edit { 72.0 } else { 52.0 } }
pub fn size(n: usize, edit: bool) -> (f32, f32) { let c = cols(n); (c as f32 * CELL.0 + 2.0 * PAD, head(edit) + n.div_ceil(c).max(1) as f32 * CELL.1 + 54.0) }
/// O texto do nome anda para o lado quando nao cabe.
pub fn follow(p: &Pen, k: &Skin, f: &mut Field, n: usize) { crate::copias::follow_in(p, k, f, size(n, true).0); }

/// `edit`: mudando o nome; com o cursor piscando, `caret`.
pub fn draw(p: &mut Pen, k: &Skin, v: &View, g: &Group, all: &[(App, String)], edit: Option<(&Field, bool)>) -> Hits {
    let (w, h) = size(all.len(), edit.is_some());
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    let over = |r: Area| v.cursor.is_some_and(|c| r.has(c));
    let mut hits = Hits::new();
    p.glass_over(area(0.0, 0.0, w, h), k);
    if let Some((f, caret)) = edit { hits.extend(desenho::text_box(p, k, w, 14.0, f, caret, tr("Nome do grupo"), "\u{E70F}", v.cursor)); } else {
        let pen = area(w - PAD - 30.0, 11.0, 30.0, 30.0);
        if over(pen) { p.fill(pen, 9.0, k.fg, 0.16); }
        p.symbol("\u{E70F}", pen, 13.0, k.fg, 0.8);
        hits.push((pen, Hit::Group(Do::Edit)));
        p.text(name(g), area(PAD + 8.0, 11.0, w - 2.0 * PAD - 110.0, 30.0), &ty(16.0, true, 1.0), Side::Left);
        p.text(&with("{} apps", &all.len().to_string()), area(w - PAD - 104.0, 11.0, 68.0, 30.0), &ty(12.5, false, 0.65), Side::Right);
    }
    let c = cols(all.len());
    for (i, (a, name)) in all.iter().enumerate() {
        let r = area(PAD + (i % c) as f32 * CELL.0, head(edit.is_some()) + (i / c) as f32 * CELL.1, CELL.0, CELL.1);
        if over(r) { p.fill(r.cut(3.0), 13.0, k.fg, 0.12); }
        p.app_icon(a, area(r.x + (r.w - 42.0) / 2.0, r.y + 9.0, 42.0, 42.0), k.accent);
        if a.windows > 0 { let wide = if a.front { 20.0 } else { 8.0 }; p.fill(area(r.x + (r.w - wide) / 2.0, r.y + 55.0, wide, 3.0), 1.5, if a.front { k.accent } else { k.fg }, if a.front { 1.0 } else { 0.6 }); }
        p.text(name, area(r.x + 5.0, r.y + 60.0, r.w - 10.0, 20.0), &ty(12.0, false, 0.95), Side::Center);
        hits.push((r, Hit::App(a.key.clone())));
    }
    let y = h - 46.0;
    let (wide, two) = ((w - 2.0 * PAD - 8.0) / 2.0, edit.is_some());
    let mut button = |r: Area, s: &str, main: bool, d: Do| {
        p.fill(r, 11.0, if main { k.accent } else { k.fg }, if main { 0.8 } else { 0.1 } + if over(r) { 0.12 } else { 0.0 });
        p.text(s, r, &ty(13.0, true, 1.0), Side::Center);
        hits.push((r, Hit::Group(d)));
    };
    if two {
        button(area(PAD, y, wide, 34.0), tr("Desfazer grupo"), false, Do::Undo);
        button(area(PAD + wide + 8.0, y, wide, 34.0), tr("Pronto"), true, Do::Edit);
    } else { button(area(PAD, y, w - 2.0 * PAD, 34.0), tr("Abrir todos"), false, Do::Open); }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(pins: &str) -> State { State { pins: pins.split(' ').map(String::from).collect(), ..Default::default() } }
    fn is(s: &State) -> (String, String) { (s.pins.join(" "), s.groups.iter().map(|g| format!("{}={}", g.id, g.apps.join("+"))).collect::<Vec<_>>().join(" ")) }
    fn ok(a: &str, b: &str) -> (String, String) { (a.into(), b.into()) }
    #[test]
    fn juntar_tirar_e_desfazer() {
        let mut s = state("a b c");
        assert!(join(&mut s, "C", "a") && is(&s) == ok("grupo:1 b", "1=a+C"));
        assert!(join(&mut s, "aberto", "grupo:1") && is(&s) == ok("grupo:1 b", "1=a+C+aberto"), "um app sem fixar tambem entra");
        assert!(!join(&mut s, "grupo:1", "b") && !join(&mut s, "b", "B"), "um grupo nao entra em outro");
        assert!(join(&mut s, "b", "solto") && is(&s) == ok("grupo:1 grupo:2", "1=a+C+aberto 2=solto+b"));
        assert_eq!((of(&s.groups, "c"), of(&s.groups, "x"), apps(&s).len()), (Some(1), None, 5));
        assert!(leave(&mut s, 1, "c") && is(&s) == ok("grupo:1 C grupo:2", "1=a+aberto 2=solto+b"));
        assert!(leave(&mut s, 1, "a") && is(&s) == ok("aberto a C grupo:2", "2=solto+b"), "com um so, o grupo se desfaz");
        assert!(undo(&mut s, 2) && !undo(&mut s, 2) && is(&s) == ok("aberto a C solto b", ""));
    }
    #[test]
    fn o_arquivo_mexido_se_acerta() {
        let g = |id, apps: &str| Group { id, name: String::new(), apps: apps.split(' ').map(String::from).collect() };
        let mut s = State { groups: vec![g(1, "a b A"), g(2, "x y"), g(3, "solto"), g(4, "b d e")], ..state("grupo:1 d grupo:3 grupo:9 grupo:4 grupo:1") };
        tidy(&mut s);
        assert_eq!(is(&s), ok("grupo:1 d solto e", "1=a+b"));
        let was = s.clone();
        tidy(&mut s);
        assert!(s == was, "o que esta certo nao muda");
    }
    #[test]
    fn a_pastinha_cresce_com_os_apps() {
        assert!(size(3, false).1 < size(4, false).1 && size(10, false).0 > size(9, false).0 && size(4, true).1 > size(4, false).1);
    }
}
