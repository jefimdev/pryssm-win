//! A pagina do cartao da semana: ligar a contagem, escolher o que aparece, ver como fica e salvar a imagem.
use super::*;
use crate::{cartaz::{self, Icon, Poster}, semana::{self, Book}};
use std::{path::PathBuf, time::SystemTime};

type Draft = Arc<Mutex<Option<(Poster, Vec<u8>)>>>;
#[derive(Default)]
pub struct Week { book: Book, /** a data do arquivo, e quando olhou */ seen: Option<(Option<SystemTime>, Instant)>, /** quantas semanas para tras */ back: u8, /** o cartao de agora, e os pontos dele quando ja ficou pronto */ made: Option<(Poster, Arc<Vec<u8>>)>, tex: Option<TextureHandle>, draft: Draft, busy: bool,
    /** os icones que ja chegaram */ icons: std::collections::HashMap<String, Option<Icon>>, /** apagar pede um segundo clique */ sure: Option<Instant>, /** o que esta sendo salvo, e como terminou */ saving: Arc<Mutex<Option<Res<PathBuf>>>>, wait: bool }

/// Imagens, na pasta do programa.
fn folder() -> PathBuf { let f = crate::recorte::folder(""); f.parent().map_or(f.clone(), |p| p.join(crate::casa::NAME)) }
fn picture(px: &[u8]) -> egui::ColorImage { egui::ColorImage::from_rgba_unmultiplied([cartaz::W, cartaz::H], px) }
/// Salva sem gravar por cima de nada.
fn keep(px: &[u8], dir: &std::path::Path, color: u8) -> Res<PathBuf> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = tr(cartaz::COLORS[(color as usize).min(3)].0).to_lowercase();
    let f = crate::recorte::fresh(dir, dados::now(), &format!("{}-{name}", tr("minha-semana")), "png");
    crate::recorte::png(&f, &picture(px)).map(|_| f).map_err(|e| e.to_string())
}

impl App {
    pub(super) fn week(&mut self, ui: &mut Ui) {
        let today = semana::today(dados::now());
        let v = &mut self.fresh.week;
        if v.seen.is_none_or(|s| s.1.elapsed() > Duration::from_secs(1)) {
            let now = semana::stamp(&self.paths);
            if v.seen.is_none_or(|s| s.0 != now) { v.book = semana::load(&self.paths); }
            v.seen = Some((now, Instant::now()));
        }
        if let Some(r) = v.saving.lock().unwrap().take() { v.wait = false; self.note = match r { Ok(f) => { crate::busca::show(&f); (true, tr("Imagem salva em Imagens").into()) } Err(e) => (false, e) }; }

        tick(ui, &mut self.cfg.week.on, tr("Contar as músicas e o tempo dos apps"));
        ui.weak(tr("Tudo é contado e guardado só neste PC. Nada é enviado, e só ficam as últimas cinco semanas."));
        ui.weak(tr("Música no navegador só conta quando ele informa o disco. Os apps de música contam sempre."));
        let from = semana::monday(today) - 7 * v.back as i64;
        let real = semana::poster(&v.book, from, &self.cfg.week);
        let fake = real.is_none();
        let day = if fake { None } else { Some(semana::total(&v.book, from, &self.cfg.week.hide)) };
        let mut p = real.unwrap_or_else(|| { let w = crate::semana::Week { hide: Vec::new(), ..self.cfg.week.clone() }; let mut p = semana::poster(&semana::sample(from), from, &w).unwrap(); p.tag = tr("Dados de exemplo").into(); p });
        // Os icones chegam aos poucos; ate la, a primeira letra do nome.
        if let Some(d) = day.as_ref().filter(|_| !cfg!(test)) {
            for (a, (_, u)) in p.apps.1.iter_mut().zip(semana::ranked(d)) {
                if !v.icons.contains_key(&u.target) {
                    match crate::figuras::get(&u.target) {
                        Some(f) => { v.icons.insert(u.target.clone(), f.map(|(w, h, px)| Icon { w: w as usize, h: h as usize, px: px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect() })); }
                        None => ui.ctx().request_repaint_after(Duration::from_millis(100)),
                    }
                }
                a.3 = v.icons.get(&u.target).cloned().flatten();
            }
        }
        // O desenho leva um ou dois segundos: fica em outra linha, um de cada vez.
        if let Some((d, px)) = v.draft.lock().unwrap().take() {
            v.tex = Some(ui.ctx().load_texture("semana", picture(&px), TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR }));
            (v.made, v.busy) = (Some((d, Arc::new(px))), false);
        }
        let ready = v.made.as_ref().is_some_and(|m| m.0 == p);
        if !ready && !v.busy && !cfg!(test) {
            v.busy = true;
            let (out, p, ctx) = (v.draft.clone(), p.clone(), ui.ctx().clone());
            std::thread::spawn(move || { let px = cartaz::draw(&p); *out.lock().unwrap() = Some((p, px)); ctx.request_repaint(); });
        }

        ui.add_space(6.0);
        let high = 520.0;
        let wide = high * cartaz::W as f32 / cartaz::H as f32;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(wide);
                let (r, _) = ui.allocate_exact_size(egui::vec2(wide, high), Sense::hover());
                ui.painter().rect_filled(r, 14.0, dull());
                match &v.tex {
                    Some(t) => { ui.painter().add(egui::epaint::RectShape::filled(r, 14.0, if ready { Color32::WHITE } else { Color32::from_gray(150) }).with_texture(t.id(), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)))); }
                    None => { ui.painter().text(r.center(), Align2::CENTER_CENTER, tr("Desenhando…"), crate::pincel::font(13.0), crate::pincel::SOFT); }
                }
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| for (n, t) in [(0, tr("Esta semana")), (1, tr("Semana passada"))] { ui.selectable_value(&mut v.back, n, t); });
                if fake { ui.weak(tr(if self.cfg.week.on { "Ainda não há nada contado nesta semana. O desenho ao lado é um exemplo." } else { "O desenho ao lado é um exemplo. Ligue a contagem para ver a sua semana." })); }
                let w = &mut self.cfg.week;
                ui.horizontal(|ui| { ui.add(line(&mut w.title).hint_text(vitrine::hint(tr("Minha semana"))).char_limit(18).desired_width(170.0)); ui.label(tr("Título")); });
                ui.horizontal_wrapped(|ui| for (i, (n, c)) in cartaz::COLORS.iter().zip([0x9A5CF6u32, 0x2F8FE8, 0xE8345A, 0x1FA565]).enumerate() {
                    let on = w.color == i as u8;
                    let c = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
                    if ui.add(egui::Button::new(RichText::new(tr(n.0)).color(Color32::WHITE)).fill(if on { c } else { c.gamma_multiply(0.35) }).stroke(Stroke::new(1.5_f32, if on { Color32::WHITE } else { Color32::TRANSPARENT }))).clicked() { w.color = i as u8; }
                });
                tick(ui, &mut w.kind, tr("Meu perfil da semana"));
                tick(ui, &mut w.songs, tr("Mais ouvidas"));
                tick(ui, &mut w.apps, tr("Apps mais usados"));
                tick(ui, &mut w.time, tr("Tempo no PC"));
                let r = ui.add(Slider::new(&mut w.shine, 0..=200).suffix("%").text(tr("Granulado brilhante")));
                painel::mark(ui, r.rect, tr("Granulado brilhante"));
                ui.add_space(4.0);
                // So da para salvar o que e da pessoa, e com o desenho em dia.
                let can = ready && !fake && !v.wait;
                ui.add_enabled_ui(can, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let one = ui.add(egui::Button::new(RichText::new(tr("Salvar imagem")).color(Color32::WHITE)).fill(col(OWN))).clicked();
                        let all = ui.button(tr("Salvar as 4 cores")).clicked();
                        if let (true, Some((p, px))) = (one || all, v.made.clone()) {
                            v.wait = true;
                            let (out, ctx, lang) = (v.saving.clone(), ui.ctx().clone(), self.cfg.lang);
                            std::thread::spawn(move || {
                                idioma::set(lang);
                                let dir = folder();
                                let mut r = keep(&px, &dir, p.color);
                                if all { for c in (0..cartaz::COLORS.len() as u8).filter(|c| *c != p.color) { if r.is_ok() { r = keep(&cartaz::draw(&Poster { color: c, ..p.clone() }), &dir, c); } } }
                                *out.lock().unwrap() = Some(r);
                                ctx.request_repaint();
                            });
                        }
                    });
                    if ui.button(tr("Copiar imagem")).clicked() { if let Some((_, px)) = &v.made { self.note = if crate::recorte::to_clipboard(&picture(px)) { (true, tr("Imagem copiada").into()) } else { (false, tr("Não consegui copiar").into()) }; } }
                });
                ui.weak(tr(if v.wait { "Salvando…" } else { "1080 x 1920, pronta para o story e o TikTok." }));
            });
        });
        let (mut drop, mut back) = (None, None);
        section(ui, tr("Apps que ficam de fora"), false, |ui| {
            ui.weak(tr("Clique em um app para escondê-lo: ele sai do cartão, e o nome dele não é mais guardado."));
            ui.horizontal_wrapped(|ui| if let Some(d) = &day { for (k, u) in semana::ranked(d).into_iter().take(14) { if ui.button(if u.name.is_empty() { k } else { &u.name }).clicked() { drop = Some(k.clone()); } } });
            if !self.cfg.week.hide.is_empty() {
                ui.label(tr("Escondidos, clique para voltar a contar:"));
                ui.horizontal_wrapped(|ui| for k in &self.cfg.week.hide { if ui.button(k).clicked() { back = Some(k.clone()); } });
            }
        });
        if let Some(k) = back { self.cfg.week.hide.retain(|h| *h != k); }
        if let Some(k) = drop {
            // O aviso vai antes: o motor para de contar o app, e so entao ele sai do que ja foi guardado.
            if !self.cfg.week.hide.contains(&k) { self.cfg.week.hide.push(k.clone()); }
            if let Err(e) = semana::forget(&self.paths, &k) { self.note = (false, e); }
            self.fresh.week.seen = None;
        }
        let sure = self.fresh.week.sure.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        let b = egui::Button::new(tr(if sure { "Clique de novo para apagar" } else { "Apagar tudo o que foi contado" }));
        if !ui.add(if sure { b.fill(Color32::from_rgb(122, 34, 52)) } else { b }).clicked() { return; }
        if !sure { self.fresh.week.sure = Some(Instant::now()); return; }
        (self.fresh.week.sure, self.fresh.week.seen) = (None, None);
        let r = semana::erase(&self.paths);
        self.done(r, tr("Tudo o que foi contado foi apagado"));
    }
}
