//! A ordem dos apps da barra: para onde vai o que esta na mao, e o que muda ao soltar. So decisoes; quem mexe na tela e a `mesa` (na barra) e o painel.
use crate::desenho::App;

#[derive(Clone, Copy, PartialEq, Debug, Hash)]
pub enum Act { /** so muda de lugar */ Move, Pin, Unpin, /** solto fora da barra sem estar fixado: volta */ Back, /** em cima de outro app: os dois viram um grupo */ Join }
/// O lugar em que o app cairia agora, contado sem ele, e o que aconteceria.
#[derive(Clone, Copy, PartialEq, Debug, Hash)]
pub struct Aim { pub slot: usize, pub act: Act }

fn same(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }

/// A casa sob o mouse, entre as `n` da barra.
pub fn slot(x: f32, from: f32, cell: f32, n: usize) -> usize { (((x - from) / cell.max(1.0)).floor().max(0.0) as usize).min(n.saturating_sub(1)) }
/// Os fixados ficam sempre antes dos que so estao abertos. Um fixado nunca se solta so por mudar de lugar: para isso, sai da barra.
pub fn aim(apps: &[App], held: usize, slot: usize, out: bool) -> Aim {
    let pins = apps.iter().enumerate().filter(|(i, a)| *i != held && a.pinned).count();
    let last = apps.len().saturating_sub(1);
    match (apps.get(held).is_some_and(|a| a.pinned), out) {
        (true, true) => Aim { slot: pins, act: Act::Unpin },
        (true, false) => Aim { slot: slot.min(pins), act: Act::Move },
        (false, true) => Aim { slot: held.min(last), act: Act::Back },
        (false, false) => Aim { slot: slot.min(last), act: if slot < pins { Act::Pin } else { Act::Move } },
    }
}
/// Onde cada app fica, em casas, enquanto um esta na mao: os outros abrem espaco, ou se juntam no meio quando ele esta fora.
pub fn seats(n: usize, held: usize, a: Aim) -> Vec<f32> {
    let gone = matches!(a.act, Act::Unpin | Act::Back);
    (0..n).map(|i| {
        if i == held { return a.slot as f32; }
        let j = i - (i > held) as usize;
        if gone { j as f32 + 0.5 } else { (j + (j >= a.slot) as usize) as f32 }
    }).collect()
}
/// O quanto da casa, no meio dela, conta como em cima do app.
const SIDE: f32 = 0.28;
/// Com os grupos ligados, os outros so abrem espaco depois de o mouse passar do meio deles: senao fugiriam de quem quer juntar.
/// `x`: o mouse, em casas. Devolve o app que esta ali parado, e se o mouse esta no meio dele. None: vale a conta de sempre.
pub fn over(n: usize, held: usize, was: Aim, x: f32) -> Option<(usize, bool)> {
    if matches!(was.act, Act::Unpin | Act::Back) || x < 0.0 || x >= n as f32 { return None; }
    let (c, f) = (x.floor(), x.fract());
    let i = seats(n, held, was).iter().position(|s| *s == c).filter(|i| *i != held)?;
    let past = if c > was.slot as f32 { f > 1.0 - SIDE } else { f < SIDE };
    (!past).then_some((i, (SIDE..=1.0 - SIDE).contains(&f)))
}
/// Soltou: arruma os apps da barra e a lista dos fixados. Devolve se os fixados mudaram.
pub fn settle(apps: &mut Vec<App>, pins: &mut Vec<String>, held: usize, a: Aim) -> bool {
    if held >= apps.len() || a.act == Act::Back { return false; }
    let mut x = apps.remove(held);
    match a.act { Act::Pin => x.pinned = true, Act::Unpin => x.pinned = false, _ => {} }
    if x.pinned || x.windows > 0 { apps.insert(a.slot.min(apps.len()), x); }
    // O texto de cada fixado continua como estava no arquivo.
    let new: Vec<String> = apps.iter().filter(|a| a.pinned).map(|a| pins.iter().find(|p| same(p, &a.target)).unwrap_or(&a.target).clone()).collect();
    if new == *pins { return false; }
    *pins = new;
    true
}

pub fn pinned(pins: &[String], target: &str) -> bool { pins.iter().any(|p| same(p, target)) }
/// Fixa no lugar `to`, contado sem ele. Ja fixado, so muda de lugar.
pub fn pin(pins: &mut Vec<String>, target: &str, to: usize) {
    let t = pins.iter().find(|p| same(p, target)).cloned().unwrap_or_else(|| target.into());
    unpin(pins, target);
    pins.insert(to.min(pins.len()), t);
}
pub fn unpin(pins: &mut Vec<String>, target: &str) { pins.retain(|p| !same(p, target)); }

#[cfg(test)]
mod tests {
    use super::*;
    /// Maiusculas: fixado; `*`: aberto.
    fn bar(s: &str) -> Vec<App> { s.split(' ').map(|t| { let n = t.trim_end_matches('*'); App { key: n.to_lowercase(), target: n.into(), name: n.into(), windows: t.ends_with('*') as usize, front: false, pinned: n.chars().all(char::is_uppercase), tiles: Vec::new() } }).collect() }
    fn go(s: &str, held: usize, slot: usize, out: bool) -> (String, String, bool) {
        let mut v = bar(s);
        let mut pins: Vec<String> = v.iter().filter(|a| a.pinned).map(|a| a.target.clone()).collect();
        let a = aim(&v, held, slot, out);
        let new = settle(&mut v, &mut pins, held, a);
        (v.iter().map(|a| a.key.clone()).collect::<Vec<_>>().join(" "), pins.join(" "), new)
    }
    fn is(s: &str, p: &str, new: bool) -> (String, String, bool) { (s.into(), p.into(), new) }
    #[test]
    fn mudar_a_ordem() {
        assert_eq!(go("A B C x*", 2, 0, false), is("c a b x", "C A B", true));
        assert_eq!(go("A B C x*", 0, 1, false), is("b a c x", "B A C", true));
        assert_eq!(go("A B C x*", 1, 1, false), is("a b c x", "A B C", false), "no mesmo lugar nada muda");
        assert_eq!(go("A B x* y*", 0, 3, false), is("b a x y", "B A", true), "entre os abertos, fica no fim dos fixados");
        assert_eq!(go("A B x* y*", 3, 2, false), is("a b y x", "A B", false), "os so abertos tambem trocam entre si");
    }
    #[test]
    fn fixar_e_desafixar() {
        assert_eq!(go("A B x*", 2, 1, false), is("a x b", "A x B", true));
        assert_eq!(go("A B* x*", 1, 0, true), is("a b x", "A", true), "aberto, continua na barra");
        assert_eq!(go("A B x*", 1, 0, true), is("a x", "A", true), "fechado, sai dela");
        assert_eq!(go("A B x*", 2, 0, true), is("a b x", "A B", false), "fora da barra, um app sem fixar volta");
        assert_eq!(go("x* y*", 0, 1, false), is("y x", "", false));
        assert_eq!(go("A", 0, 0, true), is("", "", true));
    }
    #[test]
    fn os_outros_abrem_espaco() {
        let v = bar("A B C x*");
        assert_eq!(seats(4, 2, aim(&v, 2, 0, false)), [1.0, 2.0, 0.0, 3.0]);
        assert_eq!(seats(4, 2, aim(&v, 2, 0, true))[..2], [0.5, 1.5]);
        assert_eq!((slot(-50.0, 100.0, 40.0, 4), slot(141.0, 100.0, 40.0, 4), slot(999.0, 100.0, 40.0, 4), slot(5.0, 0.0, 40.0, 0)), (0, 1, 3, 0));
    }
    #[test]
    fn so_foge_depois_do_meio() {
        let was = Aim { slot: 0, act: Act::Move };
        assert_eq!([0.9, 1.1, 1.5, 1.9].map(|x| over(4, 0, was, x)), [None, Some((1, false)), Some((1, true)), None]);
        // Voltando pelo outro lado, e a beirada esquerda que conta.
        let was = Aim { slot: 2, act: Act::Join };
        assert_eq!([1.9, 1.5, 1.1].map(|x| over(4, 0, was, x)), [Some((2, false)), Some((2, true)), None]);
        assert_eq!((over(4, 0, was, -1.0), over(4, 0, was, 4.0), over(4, 0, Aim { slot: 1, act: Act::Back }, 2.5)), (None, None, None));
    }
    #[test]
    fn a_lista_do_painel() {
        let mut v: Vec<String> = ["C:\\A.exe", "b"].map(String::from).into();
        pin(&mut v, "c:\\a.EXE", 9);
        assert_eq!(v, ["b", "C:\\A.exe"], "sem repetir, e com o texto de antes");
        pin(&mut v, "n", 1);
        assert!(v == ["b", "n", "C:\\A.exe"] && pinned(&v, "N"));
        unpin(&mut v, "B");
        assert_eq!(v, ["n", "C:\\A.exe"]);
    }
}
