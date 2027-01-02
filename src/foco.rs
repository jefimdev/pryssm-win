//! O modo foco: um cronometro, as pausas entre um foco e outro, e a barra discreta enquanto ele corre.
use crate::config::*;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Start(u32), Pause, More, Stop, /** liga e desliga as pausas */ Cycle }
/// As cores durante a pausa.
pub fn calm(k: &Skin) -> Skin { let mut k = k.clone(); k.accent = CALM; k.style.colors = [[52, 190, 160], CALM, [150, 236, 176], CALM]; k }
/// O que mudou agora: comecou a pausa, voltou ao foco, ou acabou de vez.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Turn { Rest, Work, End }
/// A cor da pausa.
pub const CALM: Rgb = [84, 214, 150];
/// O que o desenho mostra.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Shown { /** segundos que faltam */ pub left: u32, /** de 0 a 1, o quanto falta */ pub part: f32, pub paused: bool, pub done: bool, /** na pausa entre dois focos */ pub rest: bool }
impl Shown { pub fn clock(&self) -> String { if self.left >= 3600 { format!("{}:{:02}:{:02}", self.left / 3600, self.left / 60 % 60, self.left % 60) } else { format!("{:02}:{:02}", self.left / 60, self.left % 60) } } }

pub struct Clock { total: Duration, /** ja passou, sem contar o trecho em curso */ spent: Duration, since: Option<Instant>, pub done: bool, /** com pausas: quanto dura o foco, quanto dura a pausa e quantas vezes */ plan: Option<(Duration, Duration, u32)>, pub round: u32, pub rest: bool, /** o que ja foi de foco, nos periodos completos */ worked: Duration }
impl Clock {
    pub fn new(minutes: u32, now: Instant) -> Clock { Clock { total: Duration::from_secs(minutes.clamp(1, 600) as u64 * 60), spent: Duration::ZERO, since: Some(now), done: false, plan: None, round: 1, rest: false, worked: Duration::ZERO } }
    /// Foco e pausa se alternam; depois do ultimo foco, acaba.
    pub fn cycle(mut self, pause: u32, rounds: u32) -> Clock { self.plan = Some((self.total, Duration::from_secs(pause.clamp(1, 60) as u64 * 60), rounds.max(1))); self }
    pub fn rounds(&self) -> u32 { self.plan.map_or(1, |p| p.2) }
    /// Os minutos de foco dos periodos que terminaram.
    pub fn minutes(&self) -> u32 { (self.worked.as_secs() / 60) as u32 }
    fn spent(&self, now: Instant) -> Duration { self.spent + self.since.map_or(Duration::ZERO, |s| now.saturating_duration_since(s)) }
    pub fn pause(&mut self, now: Instant) { match self.since { Some(_) => { self.spent = self.spent(now); self.since = None; } None => self.since = Some(now) } }
    pub fn more(&mut self) { self.total += Duration::from_secs(300); }
    /// Uma vez so, na hora em que um periodo acaba: o que vem agora.
    pub fn tick(&mut self, now: Instant) -> Option<Turn> {
        if self.done || self.spent(now) < self.total { return None; }
        if !self.rest { self.worked += self.total; }
        let Some((work, pause, _)) = self.plan.filter(|p| self.rest || self.round < p.2) else { self.done = true; return Some(Turn::End) };
        self.round += self.rest as u32;
        self.rest = !self.rest;
        (self.total, self.spent, self.since) = (if self.rest { pause } else { work }, Duration::ZERO, Some(now));
        Some(if self.rest { Turn::Rest } else { Turn::Work })
    }
    pub fn shown(&self, now: Instant) -> Shown {
        let left = self.total.saturating_sub(self.spent(now));
        Shown { left: left.as_secs_f32().ceil() as u32, part: left.as_secs_f32() / self.total.as_secs_f32(), paused: self.since.is_none(), done: self.done, rest: self.rest }
    }
}
/// A barra durante o foco: so o essencial, sem brilho nem movimento em volta.
pub fn quiet(d: &Desk) -> Desk {
    let mut d = d.clone();
    let stay = |m: &Module| matches!(m, Module::Inicio | Module::Apps | Module::Relogio | Module::Foco | Module::Central);
    for b in d.bars_mut() {
        for l in [&mut b.left, &mut b.center, &mut b.right] { l.retain(stay); }
        if ![&b.left, &b.center, &b.right].iter().any(|l| l.contains(&Module::Foco)) { b.right.insert(0, Module::Foco); }
        let s = &mut b.skin.style;
        (s.mode, s.glow, s.breathe, s.sparks, s.sheen, s.border_opacity) = (0, 0.0, 0.0, 0.0, 0.0, s.border_opacity * 0.35);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn o_tempo_para_na_pausa_e_acaba_uma_vez() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let mut c = Clock::new(1, t);
        assert_eq!((c.shown(s(0)).clock().as_str(), c.shown(s(15)).left), ("01:00", 45));
        c.pause(s(20));
        assert_eq!((c.shown(s(500)).left, c.shown(s(500)).paused, c.tick(s(500))), (40, true, None));
        c.pause(s(500));
        assert_eq!((c.tick(s(539)), c.tick(s(540)), c.tick(s(541)), c.shown(s(541)).left), (None, Some(Turn::End), None, 0));
        let mut c = Clock::new(90, t);
        c.more();
        assert_eq!(c.shown(s(0)).clock(), "1:35:00");
    }
    #[test]
    fn foco_e_pausa_se_alternam() {
        let t = Instant::now();
        let s = |n: u64| t + Duration::from_secs(n * 60);
        let mut c = Clock::new(25, t).cycle(5, 2);
        assert_eq!((c.tick(s(24)), c.tick(s(25)), c.rest, c.shown(s(27)).left), (None, Some(Turn::Rest), true, 180));
        assert_eq!((c.tick(s(30)), c.rest, c.round, c.minutes()), (Some(Turn::Work), false, 2, 25));
        assert_eq!((c.tick(s(55)), c.done, c.minutes(), c.tick(s(56))), (Some(Turn::End), true, 50, None), "acaba no ultimo foco, sem pausa");
        assert_eq!((Clock::new(25, t).tick(s(25)), Clock::new(25, t).cycle(5, 1).tick(s(25))), (Some(Turn::End), Some(Turn::End)));
    }
    #[test]
    fn a_barra_fica_so_com_o_essencial() {
        let d = quiet(&Desk::default());
        assert_eq!((&d.bar.left, &d.bar.center, &d.bar.right), (&vec![Module::Inicio], &vec![Module::Apps], &vec![Module::Foco, Module::Relogio]));
    }
}
