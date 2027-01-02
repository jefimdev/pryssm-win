//! A aba Apps da pagina da barra: os apps fixados, em ordem, e os abertos que ainda nao estao fixados.
use super::*;
use crate::{atalhos::{self, Kind}, config::{Group, Own}, grupos, menu, ordem, pincel as px};
use eframe::egui::{CursorIcon, Id};
use std::{collections::HashMap, time::SystemTime};

/// O que se descobre em outra linha: perguntar ao Windows pelos programas pode demorar.
#[derive(Default)]
struct Look { /** abertos e sem fixar */ open: Vec<String>, /** fixados que estao abertos */ used: Vec<String>, names: HashMap<String, String>, /** o app escolhido na lista, ja com o caminho certo */ picked: Option<String>, busy: bool }
#[derive(Default)]
pub struct Desk { pins: Vec<String>, groups: Vec<Group>, links: std::collections::BTreeMap<String, Vec<Own>>, /** o app cujos atalhos aparecem, e o novo atalho */ of: String, new: Own, seen: Option<Option<SystemTime>>, look: Arc<Mutex<Look>>, asked: Option<Instant>, /** o que esta na mao: se vem dos fixados, e qual */ drag: Option<(bool, String)>, find: String, icons: HashMap<String, Option<TextureHandle>> }

/// O que fazer com a lista dos fixados.
enum Do { Pin(String, usize), Unpin(String) }

impl Desk {
    /// Os fixados soltos e os de dentro dos grupos.
    fn known(&self) -> Vec<String> { self.pins.iter().filter(|p| grupos::id_of(p).is_none()).chain(self.groups.iter().flat_map(|g| &g.apps)).cloned().collect() }
    /// Os fixados do arquivo, e os abertos uma vez por segundo.
    fn step(&mut self, paths: &Paths, ctx: &egui::Context) {
        let now = std::fs::metadata(paths.state_file()).ok().and_then(|m| m.modified().ok());
        if self.seen != Some(now) { let mut s = paths.load_state(); grupos::tidy(&mut s); self.groups = std::mem::take(&mut s.groups); (self.pins, self.links, self.seen, self.asked) = (s.pins, s.links, Some(now), None); }
        ctx.request_repaint_after(Duration::from_millis(500));
        // Nos testes, a lista vem pronta.
        if cfg!(test) || self.asked.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) { return; }
        { let mut l = self.look.lock().unwrap(); if l.busy { return; } l.busy = true; }
        self.asked = Some(Instant::now());
        let (look, pins, ctx) = (self.look.clone(), self.known(), ctx.clone());
        std::thread::spawn(move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
            let known = look.lock().unwrap().names.clone();
            let all = crate::mesa::open_targets();
            // Como na barra: o programa fixado vem antes; sem ele, a janela e do primeiro atalho fixado que o abre.
            let homes: Vec<(String, crate::fixados::Home)> = pins.iter().filter_map(|p| Some((p.clone(), crate::fixados::Home::of(p)?))).collect();
            let owner = |t: &String| if ordem::pinned(&pins, t) { None } else { homes.iter().find(|h| h.1.owns(t)).map(|h| h.0.clone()) };
            let (used, open): (Vec<String>, Vec<String>) = all.into_iter().map(|t| owner(&t).unwrap_or(t)).partition(|t| ordem::pinned(&pins, t));
            let new: Vec<(String, String)> = pins.iter().chain(&open).filter(|t| !known.contains_key(*t)).map(|t| (t.clone(), menu::title(t))).collect();
            let mut l = look.lock().unwrap();
            l.names.extend(new);
            let fresh = l.open != open || l.used != used;
            (l.open, l.used, l.busy) = (open, used, false);
            if fresh { ctx.request_repaint(); }
        });
    }
    fn icon(&mut self, ctx: &egui::Context, t: &str) -> Option<TextureHandle> {
        if cfg!(test) { return None; }
        if let Some(i) = self.icons.get(t) { return i.clone(); }
        let Some(f) = crate::figuras::get(t) else { ctx.request_repaint_after(Duration::from_millis(100)); return None };
        let tex = f.map(|(w, h, v)| {
            let px = v.chunks_exact(4).map(|p| Color32::from_rgba_premultiplied(p[2], p[1], p[0], p[3])).collect();
            ctx.load_texture(format!("app {t}"), egui::ColorImage { size: [w as usize, h as usize], pixels: px }, TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR })
        });
        self.icons.insert(t.into(), tex.clone());
        tex
    }
    #[cfg(test)]
    pub fn fill(&mut self, open: &[&str]) { self.look.lock().unwrap().open = open.iter().map(|t| t.to_string()).collect(); }
}

fn face(p: &egui::Painter, r: Rect, icon: Option<&TextureHandle>, name: &str) {
    match icon {
        Some(t) => { p.image(t.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE); }
        None => {
            p.rect_filled(r, r.width() * 0.28, px::a(px::OWN, 0.45));
            p.text(r.center(), Align2::CENTER_CENTER, name.chars().next().unwrap_or('?').to_uppercase().to_string(), px::bold(r.height() * 0.5), Color32::WHITE);
        }
    }
}
/// Uma linha da lista. `room`: o que fica livre a direita, para o botao.
fn row(p: &egui::Painter, r: Rect, icon: Option<&TextureHandle>, name: &str, up: bool, hover: bool, room: f32) {
    if up { p.rect_filled(r.translate(egui::vec2(0.0, 6.0)).expand(2.0), 12.0, Color32::from_black_alpha(110)); }
    p.rect_filled(r, 10.0, if up { px::mix(px::CARD, px::OWN, 0.45) } else if hover { Color32::from_rgb(40, 36, 58) } else { px::CARD });
    p.rect_stroke(r, 10.0, Stroke::new(1.0_f32, if up { px::OWN } else { px::LINE }), egui::StrokeKind::Inside);
    let at = |x: f32, s: f32| Rect::from_center_size(egui::pos2(r.left() + x, r.center().y), egui::vec2(s, s));
    px::glyph(p, "pega", at(12.0, 13.0), Color32::from_rgb(120, 115, 145));
    face(p, at(33.0, 22.0), icon, name);
    px::cut(p, egui::pos2(r.left() + 52.0, r.center().y), name, px::font(12.5), px::INK, r.width() - 60.0 - room);
}

impl App {
    pub(super) fn bar_apps(&mut self, ui: &mut Ui) {
        const ROW: f32 = 42.0;
        let d = &mut self.fresh.apps;
        d.step(&self.paths, ui.ctx());
        ui.weak(tr("Arraste para mudar a ordem, fixar ou desafixar. Vale na hora, em todos os monitores."));
        let (open, used, names, picked) = { let mut l = d.look.lock().unwrap(); (l.open.clone(), l.used.clone(), l.names.clone(), l.picked.take()) };
        let groups = d.groups.clone();
        let name = |t: &String| if let Some(g) = grupos::id_of(t).and_then(|id| groups.iter().find(|g| g.id == id)) { format!("{} ({})", grupos::name(g), with("{} apps", &g.apps.len().to_string())) } else { names.get(t).cloned().unwrap_or_else(|| t.rsplit('\\').next().unwrap_or(t).trim_end_matches(".exe").trim_end_matches(".lnk").into()) };
        let (pins, known) = (d.pins.clone(), d.known());
        // O que acabou de ser fixado some daqui antes de a outra linha olhar de novo.
        let open: Vec<String> = open.into_iter().filter(|t| !ordem::pinned(&known, t)).collect();
        let mut act = picked.map(|t| Do::Pin(t, usize::MAX));
        // O app na mao pode ter saido da lista (o painel nao e o unico que fixa).
        if d.drag.as_ref().is_some_and(|(own, t)| !if *own { &pins } else { &open }.contains(t)) { d.drag = None; }

        let gap = 12.0;
        let wide = (ui.available_width() - gap) / 2.0;
        let lines = (pins.len() + d.drag.as_ref().is_some_and(|g| !g.0) as usize).max(open.len() + 1).max(3);
        let (all, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0 + lines as f32 * ROW + 8.0), Sense::hover());
        let col = |i: usize| Rect::from_min_size(egui::pos2(all.left() + i as f32 * (wide + gap), all.top()), egui::vec2(wide, all.height()));
        let line = |i: usize, n: usize| Rect::from_min_size(egui::pos2(col(i).left() + 8.0, all.top() + 34.0 + n as f32 * ROW), egui::vec2(wide - 16.0, 36.0));
        let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or(all.min);
        let left = at.x < col(1).left() - gap / 2.0;
        // O lugar entre os fixados, contado sem o que esta na mao.
        let aim = d.drag.as_ref().filter(|_| left).map(|g| (((at.y - all.top() - 34.0) / ROW).floor().max(0.0) as usize).min(pins.len() - g.0 as usize));
        for (i, t) in ["Fixados na barra", "Abertos agora, sem fixar"].into_iter().enumerate() {
            let here = d.drag.as_ref().is_some_and(|g| if i == 0 { left } else { !left && g.0 });
            ui.painter().rect_filled(col(i), 14.0, Color32::from_rgb(23, 21, 35));
            ui.painter().rect_stroke(col(i), 14.0, Stroke::new(1.0_f32, if here { px::OWN } else { px::LINE }), egui::StrokeKind::Inside);
            ui.painter().text(col(i).min + egui::vec2(14.0, 18.0), Align2::LEFT_CENTER, tr(t), px::bold(13.0), px::INK);
        }
        let hole = |ui: &Ui, r: Rect| {
            ui.painter().rect_filled(r, 10.0, px::a(px::OWN, 0.14));
            let mut o = px::outline(r, 10.0, 6); o.push(o[0]);
            ui.painter().add(egui::Shape::dashed_line(&o, Stroke::new(1.2_f32, px::OWN), 5.0, 4.0));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tr("Solte aqui"), px::font(12.0), px::SOFT);
        };
        let mut held = false;
        for (i, list) in [&pins, &open].into_iter().enumerate() {
            let own = i == 0;
            let (mut n, mut seen) = (0, 0);
            for (j, t) in list.iter().enumerate() {
                let mine = d.drag.as_ref().is_some_and(|g| g.0 == own && g.1 == *t);
                if own && !mine && aim == Some(seen) { hole(ui, line(0, n)); n += 1; }
                let r = if mine { Rect::from_min_size(at - egui::vec2(20.0, 18.0), line(0, 0).size()) } else { line(i, n) };
                let (say, icon) = (name(t), d.icon(ui.ctx(), t));
                let resp = ui.interact(r, Id::new(("app da barra", own, t)), Sense::click_and_drag());
                if resp.drag_started() { d.drag = Some((own, t.clone())); }
                if mine {
                    held |= resp.dragged();
                    if resp.drag_stopped() { act = if let Some(a) = aim { Some(Do::Pin(t.clone(), a)) } else { own.then(|| Do::Unpin(t.clone())) }; d.drag = None; }
                    row(&ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("app na mao"))), r, icon.as_ref(), &say, true, false, 0.0);
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    continue;
                }
                let on = own && (ordem::pinned(&used, t) || grupos::id_of(t).is_some_and(|id| groups.iter().any(|g| g.id == id && g.apps.iter().any(|a| ordem::pinned(&used, a)))));
                let (off, tip) = if grupos::id_of(t).is_some() { (tr("Desfazer grupo"), &say) } else { (tr("Desafixar"), t) };
                row(ui.painter(), r, icon.as_ref(), &say, false, d.drag.is_none() && (resp.hovered() || resp.has_focus()), if own { if on { 74.0 } else { 26.0 } } else { 70.0 });
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &say));
                let resp = resp.on_hover_cursor(CursorIcon::Grab).on_hover_text(tip);
                if own {
                    if on { ui.painter().text(egui::pos2(r.right() - 30.0, r.center().y), Align2::RIGHT_CENTER, tr("aberto"), px::font(11.5), px::SOFT); }
                    // Sem arrastar: o botao direito, ou as setas com o item em foco.
                    if resp.has_focus() { ui.input(|k| for (key, to) in [(egui::Key::PageUp, j.saturating_sub(1)), (egui::Key::PageDown, j + 1)] { if k.key_pressed(key) { act = Some(Do::Pin(t.clone(), to)); } }); if ui.input(|k| k.key_pressed(egui::Key::Delete)) { act = Some(Do::Unpin(t.clone())); } }
                    resp.context_menu(|ui| {
                        if ui.add_enabled(j > 0, egui::Button::new(tr("Antes"))).clicked() { act = Some(Do::Pin(t.clone(), j - 1)); ui.close_menu(); }
                        if ui.add_enabled(j + 1 < list.len(), egui::Button::new(tr("Depois"))).clicked() { act = Some(Do::Pin(t.clone(), j + 1)); ui.close_menu(); }
                        if ui.button(off).clicked() { act = Some(Do::Unpin(t.clone())); ui.close_menu(); }
                    });
                    let x = Rect::from_center_size(egui::pos2(r.right() - 14.0, r.center().y), egui::vec2(22.0, 26.0));
                    let gone = ui.interact(x, Id::new(("desafixar", t)), Sense::click()).on_hover_text(off);
                    gone.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, off));
                    px::glyph(ui.painter(), "x", Rect::from_center_size(x.center(), egui::vec2(11.0, 11.0)), if gone.hovered() || gone.has_focus() { px::INK } else { Color32::from_rgb(130, 125, 155) });
                    if gone.clicked() { act = Some(Do::Unpin(t.clone())); }
                } else {
                    let b = Rect::from_center_size(egui::pos2(r.right() - 35.0, r.center().y), egui::vec2(56.0, 24.0));
                    // Um botao por linha, cada um com o seu numero.
                    if px::button(&mut ui.new_child(egui::UiBuilder::new().id_salt(t).max_rect(b)), b, tr("Fixar"), true).clicked() { act = Some(Do::Pin(t.clone(), usize::MAX)); }
                }
                n += 1;
                seen += 1;
            }
            if own && aim.is_some_and(|a| a >= seen) { hole(ui, line(0, n)); } else if list.is_empty() {
                let t = if own { tr("Nada fixado ainda. Arraste um app para cá.") } else { tr("Nenhum outro app aberto.") };
                px::cut(ui.painter(), egui::pos2(line(i, 0).left() + 8.0, line(i, 0).center().y), t, px::font(12.5), px::SOFT, wide - 32.0);
                n += 1;
            }
            if own { continue; }
            let r = line(1, n);
            let add = ui.interact(r, Id::new("escolher app"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            add.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("Escolher outro app")));
            let ink = if add.hovered() || add.has_focus() { Color32::WHITE } else { Color32::from_rgb(166, 152, 255) };
            px::glyph(ui.painter(), "mais", Rect::from_center_size(egui::pos2(r.left() + 33.0, r.center().y), egui::vec2(13.0, 13.0)), ink);
            ui.painter().text(egui::pos2(r.left() + 52.0, r.center().y), Align2::LEFT_CENTER, tr("Escolher outro app"), px::font(12.5), ink);
            let pop = Id::new("lista de apps");
            if add.clicked() { d.find.clear(); menu::refresh(); ui.memory_mut(|m| m.toggle_popup(pop)); }
            egui::popup_above_or_below_widget(ui, pop, &add, egui::AboveOrBelow::Below, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                ui.set_min_width(260.0);
                let edit = ui.add(line_edit(&mut d.find));
                if add.clicked() { edit.request_focus(); }
                let Some(list) = menu::apps() else { ui.weak(tr("Procurando os apps")); ui.ctx().request_repaint_after(Duration::from_millis(200)); return };
                let hits: Vec<&menu::Entry> = if d.find.trim().is_empty() { list.iter().collect() } else { menu::find(&list, &d.find, &State::default()).into_iter().map(|i| &list[i]).collect() };
                if hits.is_empty() { ui.weak(tr("Nenhum app com esse nome")); }
                egui::ScrollArea::vertical().max_height(240.0).min_scrolled_height(240.0).show_rows(ui, 24.0, hits.len(), |ui, some| for e in &hits[some] {
                    if ui.selectable_label(false, &e.name).clicked() {
                        // Achar o programa de um item pode demorar: fica para a outra linha.
                        let (look, t, ctx) = (d.look.clone(), e.target.clone(), ui.ctx().clone());
                        std::thread::spawn(move || {
                            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
                            let t = menu::real(&t);
                            look.lock().unwrap().picked = Some(t);
                            ctx.request_repaint();
                        });
                        ui.memory_mut(|m| m.close_popup());
                    }
                });
            });
        }
        // Soltou fora da janela.
        if d.drag.is_some() && !held && !ui.input(|i| i.pointer.any_down()) { d.drag = None; }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) { d.drag = None; }
        if let Some(a) = act {
            let r = self.paths.edit_state(|s| {
                grupos::tidy(s);
                match &a {
                    // Ja esta em um grupo da barra: fica nele.
                    Do::Pin(t, _) if grupos::of(&s.groups, t).is_some() => {}
                    Do::Pin(t, to) => { ordem::pin(&mut s.pins, t, *to); }
                    Do::Unpin(t) => match grupos::id_of(t) { Some(id) => { grupos::undo(s, id); } None => { ordem::unpin(&mut s.pins, t); } },
                }
            });
            match r { Ok(s) => { let d = &mut self.fresh.apps; (d.pins, d.groups, d.asked) = (s.pins, s.groups, None); } Err(e) => self.note = (false, e) }
        }
        tick(ui, &mut self.cfg.desk.bar.drag, tr("Arrastar os apps direto na barra"));
        ui.weak(tr("Segure um app na barra e arraste. Solte um app aberto entre os fixados para fixar, ou puxe um fixado para fora da barra para desafixar. Esc cancela."));
        ui.add_space(6.0);
        let h = &mut self.cfg.desk.handy;
        tick(ui, &mut h.groups, tr("Juntar apps em grupos"));
        ui.weak(tr("Segure um app em cima de outro por um instante e solte. Um clique no grupo mostra os apps; o botão direito muda o nome ou desfaz."));
        ui.add_space(6.0);
        tick(ui, &mut h.wheel, tr("Mudar o som de cada app com a roda do mouse"));
        ui.weak(tr("Gire a roda em cima do ícone de um app que esteja tocando. No resto da barra, ela continua mudando o volume do PC."));
        ui.add_space(6.0);
        tick(ui, &mut self.cfg.desk.bar.card, tr("Cartão de vidro no botão direito dos apps"));
        ui.weak(tr("Mostra as janelas abertas do app: clique em uma para ir até ela, ou no X para fechar só ela. Desligado, abre o menu comum do Windows."));
        if !self.cfg.desk.bar.card { return; }
        ui.add_space(6.0);
        let c = &mut self.cfg.desk.cards;
        tick(ui, &mut c.tasks, tr("Atalhos que o app oferece"));
        tick(ui, &mut c.play, tr("Botões de música no Spotify"));
        tick(ui, &mut c.own, tr("Meus atalhos e mensagem rápida"));
        if c.own {
            // Os que ja tem atalhos aparecem mesmo fechados e sem fixar.
            let mut apps: Vec<(String, String)> = Vec::new();
            for t in known.iter().chain(&open) { let s = atalhos::slug(t); if !apps.iter().any(|a| a.0 == s) { apps.push((s, name(t))); } }
            for s in self.fresh.apps.links.keys() { if !apps.iter().any(|a| a.0 == *s) { apps.push((s.clone(), s.clone())); } }
            self.own_links(ui, &apps);
        }
    }
    /// Os atalhos da pessoa em cada app.
    fn own_links(&mut self, ui: &mut Ui, apps: &[(String, String)]) {
        let d = &mut self.fresh.apps;
        let Some(first) = apps.iter().find(|a| atalhos::kind(&a.0) != Kind::Other).or(apps.first()) else { return };
        if !apps.iter().any(|a| a.0 == d.of) { (d.of, d.new) = (first.0.clone(), Own::default()); }
        let was = d.of.clone();
        egui::ComboBox::from_id_salt("atalhos de").selected_text(apps.iter().find(|a| a.0 == d.of).map_or("", |a| a.1.as_str())).show_ui(ui, |ui| for (s, n) in apps { ui.selectable_value(&mut d.of, s.clone(), n); });
        if was != d.of { d.new = Own::default(); }
        let kind = atalhos::kind(&d.of);
        ui.weak(tr(match kind {
            Kind::WhatsApp => "Opcional: cadastre um nome e o telefone com o código do país para ir direto à conversa. O texto chega escrito, e quem envia é você. Os contatos ficam só neste PC.",
            Kind::Discord => "Para incluir um canal ou uma conversa: no Discord, clique nele com o botão direito, copie o link e cole aqui.",
            _ => "Um link, uma pasta ou um arquivo para abrir pelo cartão deste app.",
        }));
        let mut gone = None;
        for (i, o) in d.links.get(&d.of).into_iter().flatten().enumerate() {
            ui.push_id(("atalho", i), |ui| ui.horizontal(|ui| {
                if ui.small_button(tr("Tirar")).clicked() { gone = Some(i); }
                ui.label(&o.name);
                ui.add(egui::Label::new(egui::RichText::new(&o.to).weak()).truncate());
            }));
        }
        let mut put = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut d.new.name).hint_text(tr("Nome")).desired_width(130.0).char_limit(40));
            ui.add(egui::TextEdit::singleline(&mut d.new.to).hint_text(tr(if kind == Kind::WhatsApp { "Telefone, ex.: 55 11 91234-5678" } else { "Link, pasta ou arquivo" })).desired_width(230.0).char_limit(1000));
            put = ui.add_enabled(atalhos::valid(kind, &d.new), egui::Button::new(tr("Adicionar atalho"))).clicked();
        });
        if !put && gone.is_none() { return; }
        let (of, new) = (d.of.clone(), Own { name: d.new.name.trim().into(), to: d.new.to.trim().into() });
        let r = self.paths.edit_state(|s| {
            let v = s.links.entry(of.clone()).or_default();
            if let Some(i) = gone.filter(|i| *i < v.len()) { v.remove(i); }
            if put { v.push(new); }
            if v.is_empty() { s.links.remove(&of); }
        });
        match r { Ok(s) => { let d = &mut self.fresh.apps; d.links = s.links; if put { d.new = Own::default(); } } Err(e) => self.note = (false, e) }
    }
}
fn line_edit(s: &mut String) -> egui::TextEdit<'_> { egui::TextEdit::singleline(s).hint_text(tr("Digite para buscar")).desired_width(f32::INFINITY) }
