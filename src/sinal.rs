//! Os avisos de volume, brilho e musica: um cartao de vidro que aparece quando algo muda e some sozinho.
use crate::{config::{Osd, Skin}, dados::Info, foco::{self, Shown}, desenho::{area, Hit, Hits, Pen, Side, Tab, Type}, idioma::tr};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug, Hash)]
pub enum Show { Volume, /** o volume so do tocador */ Player, /** o brilho deste monitor */ Light(isize), Music, /** um download terminou */ File, /** o som so deste app, em cima do icone dele */ App, /** o tempo do foco, enquanto corre; de 0 a 10, o quanto se abriu com o mouse */ Focus(u8), /** o foco acabou, ou virou pausa */ Phase, /** o que acabou de sair, com o botao de desfazer */ Undo }
impl Show {
    /// Por quantos segundos fica na tela.
    pub fn secs(self, o: &Osd) -> f32 { match self { Show::Music => o.secs * 2.0, Show::File => o.secs * 3.0, Show::App => o.secs.max(1.2), Show::Phase | Show::Undo => 5.0, Show::Focus(_) => 1.0, _ => o.secs } }
}
/// O que os avisos da barra mostram alem da leitura do PC.
#[derive(Clone, Copy, Default)]
pub struct More<'a> { pub focus: Option<Shown>, /** o titulo e a linha de baixo */ pub say: (&'a str, &'a str), /** quanto do tempo de desfazer ainda resta */ pub left: f32, pub cursor: Option<(f32, f32)> }
/// O aviso na tela: o que, em que monitor, desde quando e quando o ultimo valor chegou.
#[derive(Clone, Copy, Debug)]
pub struct Sign { pub what: Show, pub mon: isize, pub born: Instant, pub last: Instant, /** sai da capsula, com a barra recolhida */ pub pill: bool, /** o meio do que ele explica, na tela: fica junto da barra, ali */ pub x: Option<i32> }
const IN: f32 = 0.16;
const OUT: f32 = 0.22;
/// Da capsula, o caminho e maior: o desenho do som se abre e vira a borda do aviso, e depois se desfaz.
const COME: f32 = 0.75;
const GO: f32 = 0.6;
/// O maior aviso da capsula.
pub const PILL: (f32, f32) = (340.0, 64.0);
fn soft(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Chega com um impulso: passa um pouco do ponto e volta.
fn swing(t: f32) -> f32 { let t = t.clamp(0.0, 1.0) - 1.0; 1.0 + 2.2 * t.powi(3) + 1.2 * t * t }
impl Sign {
    /// O quanto ja apareceu, de 0 a 1; `None`: acabou.
    pub fn fade(&self, secs: f32, now: Instant) -> Option<f32> {
        let (a, b) = ((now - self.born).as_secs_f32(), (now - self.last).as_secs_f32());
        let (come, go) = if self.pill { (COME, GO) } else { (IN, OUT) };
        let left = secs.max(if self.pill { 1.0 } else { 0.4 }) + go - b;
        (left > 0.0).then(|| (a / come).min(left / go).clamp(0.0, 1.0))
    }
    /// O aviso que sai da capsula: o quanto ele cresceu e o quanto se ve do que esta nele.
    pub fn birth(&self, secs: f32, now: Instant) -> Option<(f32, f32)> {
        let (a, b) = ((now - self.born).as_secs_f32(), (now - self.last).as_secs_f32());
        let gone = b - secs.max(1.0);
        if gone >= GO { return None; }
        Some(if gone > 0.0 { (1.0 - soft(gone / GO), 1.0 - soft(gone / 0.2)) } else { (swing(a / 0.7), soft((a - 0.45) / 0.3)) })
    }
    /// Quando ele teria nascido para estar agora do tamanho em que esta: o que chega na saida faz a volta dali.
    pub fn again(&self, secs: f32, now: Instant) -> Instant {
        let (now_at, out) = (self.birth(secs, now).map_or(0.0, |b| b.0), (now - self.last).as_secs_f32() > secs.max(1.0));
        if !out { return self.born; }
        let n = (0..=70).find(|n| swing(*n as f32 / 70.0) >= now_at).unwrap_or(70);
        now.checked_sub(std::time::Duration::from_millis(n * 10)).unwrap_or(now)
    }
}

/// O que se sabia antes, para notar o que mudou.
#[derive(Default)]
pub struct Watch { volume: Option<(u32, bool)>, player: Option<(u64, u32, bool)>, lights: Vec<(isize, u32)>, song: String, file: u64, /** a roda nos apps: a conta, o programa e quando */ app: Option<(u64, u64, Instant)>, from: Option<Instant> }
fn pct(v: f32) -> u32 { (v * 100.0).round() as u32 }
impl Watch {
    /// Devolve o que mudou desde a ultima vez. A primeira leitura so serve de ponto de partida.
    pub fn look(&mut self, i: &Info, o: &Osd, now: Instant) -> Option<Show> {
        if i.ver == 0 { return None; }
        let start = *self.from.get_or_insert(now);
        let mut out = None;
        if let Some(m) = &i.music {
            let song = format!("{}\n{}", m.title, m.artist);
            // Em pausa, a troca espera a musica tocar.
            if m.playing && song != self.song { if !self.song.is_empty() && o.music { out = Some(Show::Music); } self.song = song; }
            else if self.song.is_empty() { self.song = song; }
        }
        let file = i.file.as_ref().map_or(0, |f| f.n);
        if file != self.file { if o.files && o.pill { out = Some(Show::File); } self.file = file; }
        let lights: Vec<(isize, u32)> = i.lights.iter().map(|l| (l.mon, pct(l.value))).collect();
        if o.light { if let Some(l) = lights.iter().find(|l| self.lights.iter().any(|x| x.0 == l.0 && x.1 != l.1)) { out = Some(Show::Light(l.0)); } }
        self.lights = lights;
        let voice = i.music.as_ref().and_then(|m| m.voice.as_ref()).map(|v| (v.id, pct(v.volume), v.mute));
        let turned = i.turned.as_ref().map(|t| (t.n, t.voice.id));
        let app = turned.is_some_and(|t| self.app.is_none_or(|a| a.0 != t.0));
        if app { self.app = turned.map(|t| (t.0, t.1, now)); }
        // O tocador mudou porque a roda girou no icone dele: um aviso so.
        let mine = self.app.zip(voice).is_some_and(|(a, v)| a.1 == v.0 && now.saturating_duration_since(a.2) < Duration::from_secs(2));
        if o.volume && !mine && voice.zip(self.player).is_some_and(|(a, b)| a.0 == b.0 && a != b) { out = Some(Show::Player); }
        if voice.is_some() { self.player = voice; }
        let vol = Some((pct(i.volume), i.mute));
        if o.volume && self.volume.is_some() && self.volume != vol { out = Some(Show::Volume); }
        self.volume = vol;
        if app { return Some(Show::App); }
        // Ao ligar, o brilho guardado volta e o som se acerta: isso nao e a pessoa mexendo.
        out.filter(|_| now - start > Duration::from_secs(3))
    }
}

pub fn size(w: Show, tall: bool, pill: bool) -> (f32, f32) { match w { Show::App => (292.0, 64.0), Show::Focus(n) => { let t = soft(n as f32 / 10.0); (184.0 + 110.0 * t, 30.0 + 28.0 * t) } Show::Phase => (290.0, 58.0), Show::Undo => (320.0, 50.0), Show::Music if pill => (300.0, 60.0), Show::File if pill => PILL, Show::Music => (330.0, 86.0), Show::File => (340.0, 72.0), _ if tall => (62.0, 226.0), _ => (290.0, 58.0) } }
/// O canto do cartao dentro de `room` (x, y, largura, altura, em pixels).
pub fn spot(place: u8, room: (i32, i32, i32, i32), size: (i32, i32), gap: i32) -> (i32, i32) {
    let (x, y, w, h) = room;
    let (l, c, r) = (x + gap, x + (w - size.0) / 2, x + w - size.0 - gap);
    let (t, m, b) = (y + gap, y + (h - size.1) / 2, y + h - size.1 - gap);
    match place { 1 => (c, t), 2 => (l, t), 3 => (r, t), 4 => (l, b), 5 => (r, b), 6 => (c, m), _ => (c, b) }
}

/// `pill`: o aviso que sai da capsula, redondo e mais baixo.
pub fn draw(p: &mut Pen, o: &Osd, k: &Skin, w: Show, i: &Info, pill: bool, m: &More) -> Hits {
    let round = pill || matches!(w, Show::Undo | Show::Phase);
    let (wide, high) = size(w, o.tall, pill);
    let all = area(0.0, 0.0, wide, high);
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    p.glass(all, &Skin { radius: if round { high } else { k.radius }.min(high / 2.0).min(wide / 2.0), bg_opacity: k.bg_opacity.max(if o.same { 0.7 } else { 0.0 }), ..k.clone() });
    if w == Show::Music {
        let Some(m) = &i.music else { return Vec::new() };
        let accent = m.colors.filter(|_| i.play.color).map_or(k.accent, |c| c.1);
        if pill {
            p.art(m, area(13.0, 10.0, 40.0, 40.0), 10.0, k);
            p.text(&m.title, area(66.0, 9.0, wide - 126.0, 23.0), &ty(14.5, true, 1.0), Side::Left);
            p.text(&m.artist, area(66.0, 31.0, wide - 126.0, 19.0), &ty(12.5, false, 0.75), Side::Left);
            let b = crate::pulso::bands();
            for i in 0..5 { let h = 4.0 + 18.0 * b[i + 1].clamp(0.0, 1.0); p.fill(area(wide - 51.0 + i as f32 * 7.0, high / 2.0 - h / 2.0, 4.0, h), 2.0, accent, 0.95); }
            return vec![(all, Hit::Detail(Tab::Music))];
        }
        p.art(m, area(12.0, 12.0, 62.0, 62.0), 12.0, k);
        let x = 88.0;
        p.text(if m.playing { tr("Tocando agora") } else { tr("Em pausa") }, area(x, 10.0, wide - x - 16.0, 18.0), &Type { color: Skin { accent, ..k.clone() }.accent_ink(), ..ty(11.5, true, 1.0) }, Side::Left);
        p.text(&m.title, area(x, 27.0, wide - x - 16.0, 24.0), &ty(15.0, true, 1.0), Side::Left);
        p.text(&m.artist, area(x, 50.0, wide - x - 16.0, 20.0), &ty(12.5, false, 0.75), Side::Left);
        return vec![(all, Hit::Detail(Tab::Music))];
    }
    if w == Show::File {
        let Some(f) = &i.file else { return Vec::new() };
        let open = tr("Abrir");
        let b = area(wide - 30.0 - p.width(open, &k.font, 13.0, true) - 14.0, high / 2.0 - 15.0, p.width(open, &k.font, 13.0, true) + 28.0, 30.0);
        p.symbol("\u{E896}", area(14.0, 0.0, 40.0, high), 21.0, k.fg, 0.95);
        p.text(tr("Download pronto"), area(64.0, high / 2.0 - 21.0, b.x - 74.0, 22.0), &ty(14.5, true, 1.0), Side::Left);
        p.text(&format!("{} · {}", crate::baixados::size(f.size), f.name), area(64.0, high / 2.0 + 1.0, b.x - 74.0, 19.0), &ty(12.5, false, 0.75), Side::Left);
        p.fill(b, 15.0, k.fg, 0.12);
        p.text(open, b, &ty(13.0, true, 1.0), Side::Center);
        return vec![(b, Hit::File(true)), (all, Hit::File(false))];
    }
    let over = |r: crate::desenho::Area| m.cursor.is_some_and(|c| r.has(c));
    match w {
        Show::App => {
            let Some(t) = &i.turned else { return Vec::new() };
            let (v, off) = (t.voice.volume, t.voice.mute || t.voice.volume <= 0.0);
            p.icon(&t.target, &t.voice.name, area(16.0, 14.0, 36.0, 36.0), k.accent);
            p.text(&t.voice.name, area(64.0, 11.0, wide - 64.0 - 70.0, 22.0), &ty(14.0, true, 1.0), Side::Left);
            let r = area(64.0, 40.0, wide - 64.0 - 70.0, 6.0);
            p.fill(r, 3.0, k.fg, 0.18);
            p.fill(area(r.x, r.y, r.w * v, r.h), 3.0, k.accent, if off { 0.0 } else { 1.0 });
            p.text(&if off { tr("Mudo").to_string() } else { format!("{:.0}", v * 100.0) }, area(wide - 62.0, 0.0, 46.0, high), &ty(if off { 13.0 } else { 18.0 }, !off, if off { 0.7 } else { 1.0 }), Side::Right);
            return vec![(all, Hit::Detail(Tab::Volume))];
        }
        Show::Focus(n) => {
            let Some(f) = m.focus else { return Vec::new() };
            let (t, rest) = (soft(n as f32 / 10.0), tr(if f.paused { "Pausado" } else if f.rest { "Pausa" } else { "Foco" }));
            let a = (1.0 - t * 2.5).clamp(0.0, 1.0);
            if a > 0.0 {
                // Na pausa, a xicara e o verde: de longe ja se ve que nao e foco.
                let tone = if f.rest { foco::CALM } else { k.accent };
                p.symbol(if f.rest { "\u{EC32}" } else { "\u{E916}" }, area(12.0, 0.0, 20.0, high), 13.0, tone, a);
                let r = area(38.0, high / 2.0 - 2.5, wide - 38.0 - 76.0, 5.0);
                p.fill(r, 2.5, k.fg, 0.2 * a);
                p.fill(area(r.x, r.y, r.w * f.part, r.h), 2.5, tone, if f.paused { 0.45 } else { 1.0 } * a);
                p.text(&f.clock(), area(wide - 72.0, 0.0, 56.0, high), &ty(13.0, true, a), Side::Right);
            }
            let a = ((t - 0.4) / 0.6).clamp(0.0, 1.0);
            if a <= 0.0 { return Vec::new(); }
            p.symbol(if f.rest { "\u{EC32}" } else { "\u{E916}" }, area(14.0, 0.0, 34.0, high), 19.0, if f.rest { foco::CALM } else { k.accent }, a);
            p.text(&f.clock(), area(52.0, high / 2.0 - 23.0, 80.0, 26.0), &ty(18.0, true, a), Side::Left);
            p.text(rest, area(52.0, high / 2.0 + 2.0, 80.0, 18.0), &ty(12.0, false, 0.75 * a), Side::Left);
            return [(foco::Do::Pause, if f.paused { "\u{E768}" } else { "\u{E769}" }, 36.0), (foco::Do::More, "+5", 44.0), (foco::Do::Stop, "\u{E71A}", 36.0)].into_iter().scan(wide - 14.0 - 132.0, |x, (d, s, w)| {
                let r = area(*x, high / 2.0 - 17.0, w, 34.0);
                *x += w + 8.0;
                p.fill(r, 11.0, k.fg, if over(r) { 0.26 } else { 0.12 } * a);
                if s == "+5" { p.text(s, r, &ty(13.0, true, a), Side::Center); } else { p.symbol(s, r, 14.0, k.fg, a); }
                Some((r, Hit::Focus(d)))
            }).collect();
        }
        Show::Phase => {
            p.symbol(if m.focus.is_some_and(|f| !f.done) { "\u{E916}" } else { "\u{E73E}" }, area(18.0, 0.0, 34.0, high), 20.0, if m.focus.is_some_and(|f| f.rest || f.done) { foco::CALM } else { k.accent }, 1.0);
            p.text(m.say.0, area(64.0, high / 2.0 - 21.0, wide - 84.0, 22.0), &ty(14.5, true, 1.0), Side::Left);
            p.text(m.say.1, area(64.0, high / 2.0 + 1.0, wide - 84.0, 19.0), &ty(12.5, false, 0.75), Side::Left);
            return vec![(all, Hit::Detail(Tab::Focus))];
        }
        Show::Undo => {
            let say = tr("Desfazer");
            let b = p.width(say, &k.font, 13.0, true) + 28.0;
            let b = area(wide - 11.0 - b, high / 2.0 - 15.0, b, 30.0);
            p.text(m.say.0, area(22.0, 0.0, b.x - 32.0, high - 3.0), &ty(13.5, true, 1.0), Side::Left);
            p.fill(area(24.0, high - 8.0, (b.x - 40.0) * m.left.clamp(0.0, 1.0), 2.5), 1.25, k.accent, 0.9);
            p.fill(b, 15.0, k.accent, if over(b) { 1.0 } else { 0.8 });
            p.text(say, b, &ty(13.0, true, 1.0), Side::Center);
            return vec![(b, Hit::Undo)];
        }
        _ => {}
    }
    let voice = i.music.as_ref().and_then(|m| m.voice.as_ref());
    let (icon, v, off) = match w {
        Show::Light(m) => ("\u{E706}", i.light(m).map_or(0.0, |l| l.value), false),
        Show::Player => ("\u{E8D6}", voice.map_or(0.0, |v| v.volume), voice.is_some_and(|v| v.mute)),
        _ => (if i.mute || i.volume <= 0.0 { "\u{E74F}" } else if i.volume < 0.34 { "\u{E993}" } else if i.volume < 0.67 { "\u{E994}" } else { "\u{E995}" }, i.volume, i.mute),
    };
    let text = if off { tr("Mudo").to_string() } else { format!("{:.0}%", v * 100.0) };
    let a = if off { 0.35 } else { 1.0 };
    if o.tall {
        p.text(&text, area(0.0, 12.0, wide, 20.0), &ty(12.5, true, 0.95), Side::Center);
        let r = area(wide / 2.0 - 5.0, 40.0, 10.0, high - 92.0);
        p.fill(r, 5.0, k.fg, 0.18);
        p.fill(area(r.x, r.y + r.h * (1.0 - v), r.w, r.h * v), 5.0, k.accent, a);
        p.symbol(icon, area(0.0, high - 46.0, wide, 34.0), 20.0, k.fg, 0.95);
    } else {
        p.symbol(icon, area(14.0, 0.0, 34.0, high), 20.0, k.fg, 0.95);
        let r = area(58.0, high / 2.0 - 4.0, wide - 58.0 - 66.0, 8.0);
        p.fill(r, 4.0, k.fg, 0.18);
        p.fill(area(r.x, r.y, r.w * v, r.h), 4.0, k.accent, a);
        p.text(&text, area(wide - 62.0, 0.0, 46.0, high), &ty(14.0, true, 0.95), Side::Right);
    }
    vec![(all, Hit::Detail(match w { Show::Light(_) => Tab::Light, Show::Player => Tab::Music, _ => Tab::Volume }))]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{brilho::Light, dados::Music};
    #[test]
    fn so_avisa_o_que_mudou() {
        let (mut w, o, t) = (Watch::default(), Osd::default(), Instant::now());
        let later = t + Duration::from_secs(5);
        let mut i = Info { volume: 0.4, ..Default::default() };
        assert_eq!(w.look(&i, &o, t), None, "ainda sem leitura");
        i.ver = 1;
        assert_eq!(w.look(&i, &o, t), None);
        i.volume = 0.5;
        assert_eq!(w.look(&i, &o, t + Duration::from_secs(1)), None, "logo ao ligar, nao");
        assert_eq!(w.look(&i, &o, later), None);
        i.volume = 0.52;
        assert_eq!((w.look(&i, &o, later), w.look(&i, &o, later)), (Some(Show::Volume), None));
        i.mute = true;
        assert_eq!(w.look(&i, &o, later), Some(Show::Volume));
        i.lights = vec![Light { mon: 7, value: 0.5, soft: false }];
        assert_eq!(w.look(&i, &o, later), None, "um monitor que chega nao e mudanca");
        i.lights[0].value = 0.6;
        assert_eq!(w.look(&i, &o, later), Some(Show::Light(7)));
        let song = |t: &str, playing| Some(Music { title: t.into(), playing, ..Default::default() });
        i.music = song("a", true);
        assert_eq!(w.look(&i, &o, later), None, "a primeira musica ja estava la");
        i.music = song("b", false);
        assert_eq!(w.look(&i, &o, later), None);
        i.music = song("b", true);
        assert_eq!((w.look(&i, &o, later), w.look(&i, &o, later)), (Some(Show::Music), None));
        i.file = Some(std::sync::Arc::new(crate::baixados::File { n: 1, ..Default::default() }));
        assert_eq!((w.look(&i, &o, later), w.look(&i, &o, later)), (Some(Show::File), None));
        i.file = Some(std::sync::Arc::new(crate::baixados::File { n: 2, ..Default::default() }));
        assert_eq!(w.look(&i, &Osd { files: false, ..o.clone() }, later), None);
        i.volume = 0.9;
        assert_eq!(w.look(&i, &Osd { volume: false, ..o.clone() }, later), None);
        // A roda no icone do tocador: aparece so o aviso do app.
        use crate::{dados::Turned, som::Voice};
        let voice = |volume| Voice { id: 9, volume, ..Default::default() };
        i.music.as_mut().unwrap().voice = Some(voice(0.5));
        w.look(&i, &o, later);
        i.turned = Some(std::sync::Arc::new(Turned { n: 1, target: "a".into(), voice: voice(0.55) }));
        assert_eq!((w.look(&i, &o, later), w.look(&i, &o, later)), (Some(Show::App), None));
        i.music.as_mut().unwrap().voice = Some(voice(0.55));
        assert_eq!(w.look(&i, &o, later), None);
        i.music.as_mut().unwrap().voice = Some(voice(0.7));
        assert_eq!(w.look(&i, &o, later + Duration::from_secs(3)), Some(Show::Player));
    }
    #[test]
    fn o_da_capsula_cresce_e_volta_sem_salto() {
        let t = Instant::now();
        let s = Sign { what: Show::Music, mon: 0, born: t, last: t, pill: true, x: None };
        let at = |ms| s.birth(2.0, t + Duration::from_millis(ms));
        assert!(at(0).is_some_and(|b| b.0.abs() < 0.001 && b.1 == 0.0) && at(750) == Some((1.0, 1.0)) && at(2000) == Some((1.0, 1.0)) && at(2610).is_none());
        assert!((1..2600u64).all(|n| { let (a, b) = (at(n - 1).unwrap(), at(n).unwrap()); (a.0 - b.0).abs() < 0.02 && (a.1 - b.1).abs() < 0.02 && b.0 < 1.06 && b.0 > -0.001 }));
        // Um volume mexido na saida volta a crescer dali.
        let now = t + Duration::from_millis(2300);
        let back = Sign { born: s.again(2.0, now), last: now, ..s };
        assert!((back.birth(2.0, now).unwrap().0 - at(2300).unwrap().0).abs() < 0.06);
        assert_eq!(s.again(2.0, t + Duration::from_millis(900)), t);
        for w in [Show::Music, Show::File, Show::Volume, Show::Player, Show::Focus(0), Show::Focus(10), Show::Phase, Show::Undo] { let s = size(w, false, true); assert!(s.0 <= PILL.0 && s.1 <= PILL.1); }
    }
    #[test]
    fn aparece_fica_e_some() {
        let t = Instant::now();
        let s = Sign { what: Show::Volume, mon: 0, born: t, last: t + Duration::from_secs(1), pill: false, x: None };
        let at = |ms| s.fade(2.0, t + Duration::from_millis(ms));
        assert!(at(0) == Some(0.0) && at(1500) == Some(1.0) && at(2900) == Some(1.0) && at(3150).is_some_and(|v| v < 0.6) && at(3300).is_none());
        let r = (100, 50, 1000, 800);
        assert_eq!((spot(0, r, (200, 60), 20), spot(3, r, (200, 60), 20), spot(6, r, (200, 60), 20)), ((500, 770), (880, 70), (500, 420)));
    }
}
