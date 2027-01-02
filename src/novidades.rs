//! O que ha de novo: depois de cada atualizacao, um aviso acima da barra e uma pagina no painel, uma vez so.
//! Toda versao publicada precisa das suas linhas em `ITEMS`, com o passo a passo, e em `FIXED`, com as correcoes; os testes cobram.
//! Uma funcao nova: inclua o item no comeco da lista, os textos em `idioma::TABLE` e, se valer, um desenho em `Pic`.
use super::*;
use crate::{atualiza::{newer, VERSION}, pincel as px};
use eframe::egui::{CursorIcon, Id, Key, Painter, Pos2, Shape, StrokeKind, ViewportCommand};
use serde::{Deserialize, Serialize};

/// O desenho de cada novidade.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pic { Card, Drag, Wave, Spot, Week, Quick, Voice, Group, Focus, Copies, Save }
struct Item { version: &'static str, pic: Pic, glyph: &'static str, tint: (u32, u32), name: &'static str, about: &'static str, steps: &'static [&'static str], /** a pagina do ajuste, e a aba da barra */ page: Page, tab: u8 }
/// As mais novas primeiro.
const ITEMS: &[Item] = &[
    Item { version: "0.18.5", pic: Pic::Quick, glyph: "ajuste", tint: (0x5CB4FF, 0x2670EA), name: "Ajustes rápidos", about: "Tema, fundo vivo, widgets, foco, lugar e tamanho da barra, sem abrir o painel.", page: Page::NewBar, tab: 0,
        steps: &["Clique com o botão direito em uma parte vazia da barra.", "Troque o tema ou ligue o que quiser. Vale na hora.", "Escolha os botões e a ordem deles em Barra nova, Itens."] },
    Item { version: "0.18.5", pic: Pic::Voice, glyph: "volume", tint: (0xFF86D2, 0xB046E6), name: "Som de cada app", about: "Abaixe só a música, ou só o jogo, direto na barra.", page: Page::NewBar, tab: 5,
        steps: &["Passe o mouse no ícone de um app que esteja tocando.", "Gire a roda: só o som dele muda.", "No resto da barra, a roda muda o volume do PC."] },
    Item { version: "0.18.5", pic: Pic::Group, glyph: "central", tint: (0x9A86FF, 0x6A49E8), name: "Grupos de apps", about: "Vários apps em um ícone só, com o nome que você der.", page: Page::NewBar, tab: 5,
        steps: &["Segure um app em cima de outro até aparecer Juntar, e solte.", "Clique no grupo para ver os apps ou abrir todos.", "Para tirar um app, puxe ele para fora do cartão. O botão direito muda o nome ou desfaz."] },
    Item { version: "0.18.5", pic: Pic::Focus, glyph: "relogio", tint: (0x55DFA4, 0x169C6E), name: "Foco na barra", about: "O tempo que falta aparece na barra, e os avisos esperam você terminar.", page: Page::Hub, tab: 0,
        steps: &["Comece pelo Modo foco, na central ou nos ajustes rápidos.", "Com a barra recolhida, passe o mouse para pausar, somar 5 minutos ou parar.", "Para ter pausas sozinhas, ligue Alternar foco e pausa sozinho."] },
    Item { version: "0.18.5", pic: Pic::Copies, glyph: "linha", tint: (0xFFBE62, 0xF07E2A), name: "Cópias mais organizadas", about: "Filtros por tipo, cópias que ficam ao reiniciar e um botão para desfazer.", page: Page::Hub, tab: 0,
        steps: &["Ligue o histórico em Central de widgets, Área de transferência.", "Abra com Windows + Alt + V e escolha Textos, Links ou Imagens.", "Apagou sem querer? Clique em Desfazer, na barra, em até 5 segundos."] },
    Item { version: "0.18.5", pic: Pic::Card, glyph: "app", tint: (0x5CB4FF, 0x2670EA), name: "Botão direito nos apps", about: "As janelas abertas e os atalhos de cada app, em um cartão de vidro.", page: Page::NewBar, tab: 5,
        steps: &["Clique com o botão direito em um app da barra.", "Escolha uma janela, ou feche no X.", "WhatsApp, Discord, Spotify e outros mostram também as funções deles."] },
    Item { version: "0.18.5", pic: Pic::Drag, glyph: "pega", tint: (0x55DFA4, 0x169C6E), name: "Arrastar os apps da barra", about: "Coloque os apps na ordem que quiser, direto na barra.", page: Page::NewBar, tab: 5,
        steps: &["Segure um app da barra e leve para o lado.", "Solte um app aberto entre os fixados para fixar.", "Puxe um fixado para fora da barra para desafixar. Esc cancela."] },
    Item { version: "0.18.5", pic: Pic::Wave, glyph: "som", tint: (0x9A86FF, 0x6A49E8), name: "Barra que reage ao som", about: "Recolhida, a barra acompanha o som e mostra a música nova, o volume e o download pronto.", page: Page::NewBar, tab: 0,
        steps: &["Deixe uma janela maximizada: a barra vira uma cápsula.", "Toque uma música, e a cápsula se mexe com ela.", "Escolha onda, barrinhas ou pulso em Barra nova, Itens."] },
    Item { version: "0.18.5", pic: Pic::Spot, glyph: "fundo", tint: (0xFFBE62, 0xF07E2A), name: "Seu texto no fundo vivo", about: "O nome em destaque no palco da música pode ser o que você escrever.", page: Page::Wall, tab: 0,
        steps: &["Ligue o fundo vivo e escolha o palco da música.", "Em Mostrar em destaque, escolha o seu texto.", "Escreva o que quiser. Ele aparece na hora."] },
    Item { version: "0.18.5", pic: Pic::Week, glyph: "perfil", tint: (0xC58BFF, 0x8A3FE8), name: "Cartão da semana", about: "As suas músicas e os seus apps da semana, em uma imagem para postar.", page: Page::Week, tab: 0,
        steps: &["Abra Cartão da semana e ligue a contagem.", "Use o PC normalmente. Tudo fica guardado só nele.", "Escolha a cor e clique em Salvar imagem."] },
    Item { version: "0.18.5", pic: Pic::Save, glyph: "chip", tint: (0xFF7A86, 0xE33A5C), name: "Modo jogo e bateria", about: "Com um jogo aberto, ou fora da tomada, o fundo vivo e os efeitos param sozinhos. Depois, tudo volta.", page: Page::Home, tab: 0,
        steps: &["No Início, abra Modo jogo e bateria e ligue o que quiser.", "Escolha o que parar e a carga em que a economia começa.", "Um jogo não foi reconhecido? Inclua em Contar também como jogo."] },
];
/// O que foi corrigido. `true`: so no mod do WinRust.
const FIXED: &[(&str, bool, &str)] = &[
    ("0.18.5", false, "Os apps fixados no Windows entram sozinhos em uma barra vazia."),
    ("0.18.5", false, "Ligar e desligar o Wi-Fi ou o Bluetooth não fecha mais a barra."),
    ("0.18.5", true, "Com um programa de administrador na frente, a tecla Windows abre o menu novo."),
];

/// A versao mais nova cujas novidades a pessoa ja viu, e a de que dispensou o aviso.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Seen { page: String, notice: String }
fn file(p: &Paths) -> std::path::PathBuf { p.data.join("novidades.json") }
fn seen(p: &Paths) -> Seen { std::fs::read(file(p)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn save(p: &Paths, s: &Seen) { if let Ok(b) = serde_json::to_vec(s) { let _ = apply::atomic_bytes(&file(p), &b); } }
fn top() -> &'static str { ITEMS.iter().map(|i| i.version).chain([VERSION]).reduce(|a, b| if newer(b, a) { b } else { a }).unwrap() }
/// Quem nunca viu nenhuma vem de antes da 0.18.5. Quem pulou versoes ve as de todas elas.
fn after(v: &str) -> Vec<&'static Item> { ITEMS.iter().filter(|i| v.is_empty() || newer(i.version, v)).collect() }
fn latest() -> Vec<&'static Item> { ITEMS.iter().filter(|i| i.version == ITEMS[0].version).collect() }
/// As que o painel mostra ao abrir. Sem ajustes gravados, a instalacao e nova: nada e novidade.
pub fn due(p: &Paths) -> bool { p.config_file().exists() && !after(&seen(p).page).is_empty() }
fn call(p: &Paths) -> bool { let s = seen(p); p.config_file().exists() && !after(&s.page).is_empty() && !after(&s.notice).is_empty() }
/// Vistas: nem a pagina nem o aviso voltam ate a proxima versao.
pub fn mark(p: &Paths) { save(p, &Seen { page: top().into(), notice: top().into() }); }
/// So o aviso foi dispensado; a pagina ainda aparece quando o painel abrir.
fn later(p: &Paths) { save(p, &Seen { notice: top().into(), ..seen(p) }); }

/// A pagina aberta.
pub struct Look { items: Vec<&'static Item>, at: usize, /** ja anotada como vista */ noted: bool }
impl Look {
    /// As que faltam ver; sem nenhuma, as da ultima versao.
    pub fn new(p: &Paths) -> Look { let v = after(&seen(p).page); Look { items: if v.is_empty() { latest() } else { v }, at: 0, noted: false } }
    fn fixes(&self) -> Vec<&'static str> { FIXED.iter().filter(|f| !(f.1 && crate::casa::SOLO) && self.items.iter().any(|i| i.version == f.0)).map(|f| f.2).collect() }
}
impl App {
    pub fn whats_new(&mut self, ctx: &egui::Context) {
        let Some(mut l) = self.fresh.news.take() else { return };
        if !l.noted { l.noted = true; mark(&self.paths); }
        let (mut close, mut go) = (ctx.input(|i| i.key_pressed(Key::Escape)), None);
        egui::CentralPanel::default().frame(Frame::new().fill(px::BG)).show(ctx, |ui| (close, go) = { let r = self.news_ui(ui, &mut l); (close || r.0, r.1) });
        if let Some((Page::Home, _)) = go { self.seek(ctx, (Page::Home, 0, "Modo jogo e bateria", "Modo jogo: poupar com um jogo aberto")); }
        else if let Some((p, tab)) = go { self.page = p; if p == Page::NewBar { self.fresh.tab = tab; } }
        if !close && go.is_none() { self.fresh.news = Some(l); }
    }
    /// Fechar, e a pagina para onde ir.
    fn news_ui(&mut self, ui: &mut Ui, l: &mut Look) -> (bool, Option<(Page, u8)>) {
        let (full, q, t) = (ui.max_rect(), painel::paint(&self.cfg), self.t0.elapsed().as_secs_f32());
        let (n, fixes) = (l.items.len(), l.fixes());
        let side = Rect::from_min_size(full.min, egui::vec2(276.0, full.height()));
        ui.painter().rect_filled(side, 0.0, Color32::from_rgb(23, 20, 36));
        ui.painter().line_segment([side.right_top(), side.right_bottom()], Stroke::new(1.0_f32, px::LINE));
        ui.painter().text(side.min + egui::vec2(26.0, 38.0), Align2::LEFT_CENTER, tr("O que há de novo"), px::bold(22.0), px::INK);
        ui.painter().text(side.min + egui::vec2(26.0, 64.0), Align2::LEFT_CENTER, with("Versão {}", l.items[0].version), px::font(13.0), px::SOFT);
        // A lista, com o numero da versao quando ha mais de uma.
        let many = l.items.iter().any(|i| i.version != l.items[0].version);
        let mut list = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(side.min + egui::vec2(14.0, 88.0), side.max - egui::vec2(14.0, 14.0))));
        egui::ScrollArea::vertical().id_salt("novidades").show(&mut list, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let row = |ui: &mut Ui, i: usize, on: bool, glyph: &str, tint: (u32, u32), name: &str| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(248.0, 40.0), Sense::hover());
                let resp = ui.interact(r, Id::new(("novidade", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let p = ui.painter();
                if on { p.rect_filled(r, 13.0, px::mix(px::CARD, px::OWN, 0.34)); p.rect_stroke(r, 13.0, Stroke::new(1.0_f32, px::OWN), StrokeKind::Inside); }
                else if resp.hovered() || resp.has_focus() { p.rect_filled(r, 13.0, px::CARD); }
                px::tile(p, glyph, tint, Rect::from_center_size(r.left_center() + egui::vec2(27.0, 0.0), egui::vec2(30.0, 30.0)));
                px::cut(p, r.left_center() + egui::vec2(53.0, 0.0), name, if on { px::bold(14.0) } else { px::font(14.0) }, px::INK, 186.0);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name));
                resp.clicked()
            };
            for (i, x) in l.items.iter().enumerate() {
                if many && (i == 0 || l.items[i - 1].version != x.version) { ui.label(RichText::new(with("Versão {}", x.version)).font(px::bold(12.0)).color(px::SOFT)); }
                if row(ui, i, l.at == i, x.glyph, x.tint, tr(x.name)) { l.at = i; }
            }
            if !fixes.is_empty() && row(ui, n, l.at == n, "certo", (0x9AA6C8, 0x5D6890), tr("Também corrigido")) { l.at = n; }
        });

        let body = Rect::from_min_max(egui::pos2(side.right() + 28.0, full.top() + 26.0), full.max - egui::vec2(28.0, 22.0));
        let pages = n + usize::from(!fixes.is_empty());
        let foot = Rect::from_min_max(egui::pos2(body.left(), body.bottom() - 40.0), body.max);
        let mut go = None;
        // Um texto em varias linhas; devolve onde termina.
        let write = |ui: &Ui, x: f32, y: f32, s: &str, f: FontId, c: Color32| { let g = ui.painter().layout(s.into(), f, c, body.right() - x); let h = g.size().y; ui.painter().galley(egui::pos2(x, y), g, c); y + h };
        let steps = |ui: &Ui, mut y: f32, all: &[&str], number: bool| for (i, s) in all.iter().enumerate() {
            let c = egui::pos2(body.left() + 13.0, y + 10.0);
            ui.painter().circle_filled(c, 13.0, px::OWN);
            if number { ui.painter().text(c, Align2::CENTER_CENTER, i + 1, px::bold(13.0), Color32::WHITE); } else { px::glyph(ui.painter(), "certo", Rect::from_center_size(c, egui::vec2(13.0, 13.0)), Color32::WHITE); }
            y = write(ui, body.left() + 40.0, y, tr(s), px::font(15.0), px::INK).max(y + 20.0) + 15.0;
        };
        if let Some(x) = l.items.get(l.at) {
            let hero = Rect::from_min_size(body.min, egui::vec2(body.width(), (body.height() - 330.0).clamp(190.0, 400.0)));
            picture(ui, hero, x.pic, &q, t);
            let mut y = write(ui, body.left(), hero.bottom() + 20.0, tr(x.name), px::bold(23.0), px::INK) + 4.0;
            y = write(ui, body.left(), y, tr(x.about), px::font(14.0), px::SOFT) + 18.0;
            steps(ui, y, x.steps, true);
            if px::button(ui, foot.with_max_x(foot.left() + 170.0), tr("Abrir este ajuste"), false).clicked() { go = Some((x.page, x.tab)); }
        } else {
            let y = write(ui, body.left(), body.top() + 6.0, tr("Também corrigido"), px::bold(23.0), px::INK) + 22.0;
            steps(ui, y, &fixes, false);
        }
        let last = l.at + 1 >= pages;
        let mut close = false;
        if px::button(ui, foot.with_min_x(foot.right() - 140.0), tr(if last { "Concluir" } else { "Próxima" }), true).clicked() { if last { close = true; } else { l.at += 1; } }
        if !last && px::button(ui, Rect::from_min_max(egui::pos2(foot.right() - 262.0, foot.top()), egui::pos2(foot.right() - 152.0, foot.bottom())), tr("Fechar"), false).clicked() { close = true; }
        (close, go)
    }
}

const APPS: [(&str, (u32, u32)); 4] = [("menu", (0xFFD35A, 0xF0A024)), ("globo", (0x4AA3FF, 0x2563EB)), ("aviso", (0x8B7BFF, 0x5B3FD6)), ("musica", (0xFF7A86, 0xE33A5C))];
/// Uma barra com apps; devolve o meio de cada um.
fn bar(p: &Painter, r: Rect, q: &tema::Paint, t: f32, lift: Option<(usize, egui::Vec2)>) -> Vec<Pos2> {
    glass(p, r, 17.0, q, t);
    let at: Vec<Pos2> = (0..APPS.len()).map(|i| egui::pos2(r.center().x + (i as f32 - 1.5) * 48.0, r.center().y)).collect();
    for (i, (g, c)) in APPS.iter().enumerate() {
        if lift.is_some_and(|l| l.0 == i) { p.rect_stroke(Rect::from_center_size(at[i], egui::vec2(36.0, 36.0)), 11.0, Stroke::new(1.5_f32, px::a(px::k(q.fg), 0.4)), StrokeKind::Inside); continue; }
        px::tile(p, g, *c, Rect::from_center_size(at[i], egui::vec2(36.0, 36.0)));
    }
    if let Some((i, by)) = lift { px::tile(p, APPS[i].0, APPS[i].1, Rect::from_center_size(at[i] + by, egui::vec2(41.0, 41.0))); }
    at
}
fn glass(p: &Painter, r: Rect, round: f32, q: &tema::Paint, t: f32) { p.rect_filled(r, round, px::a(px::k(q.bg), 0.94)); px::alive(p, r, round, &q.style.colors, t, 1.8, 15.0, 1.0); }
fn mouse(p: &Painter, c: Pos2) {
    let v: Vec<Pos2> = [(0.0, 0.0), (0.0, 20.0), (5.0, 15.4), (13.6, 14.6)].map(|(x, y)| c + egui::vec2(x, y)).to_vec();
    p.add(Shape::convex_polygon(vec![v[0], v[2], v[1]], Color32::WHITE, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![v[0], v[3], v[2]], Color32::WHITE, Stroke::NONE));
    p.add(Shape::closed_line(v, Stroke::new(1.2_f32, Color32::from_rgb(20, 18, 30))));
}
fn picture(ui: &Ui, r: Rect, pic: Pic, q: &tema::Paint, t: f32) {
    let p = &ui.painter_at(r);
    px::wall(p, r, q, t, 1.0);
    let (ink, soft) = (px::k(q.fg), px::a(px::k(q.fg), 0.6));
    let low = Rect::from_min_max(egui::pos2(r.left() + 34.0, r.bottom() - 72.0), egui::pos2(r.right() - 34.0, r.bottom() - 18.0));
    let (c, k) = (r.center(), r.height() / 260.0);
    match pic {
        Pic::Card => {
            let at = bar(p, low, q, t, None);
            let b = Rect::from_min_max(egui::pos2(at[1].x - 100.0, r.top() + 12.0), egui::pos2(at[1].x + 110.0, low.top() - 12.0));
            glass(p, b, 15.0, q, t);
            let h = (b.height() - 14.0) / 4.0;
            let y = |i: usize| b.top() + 7.0 + h * (i as f32 + 0.5);
            px::tile(p, APPS[1].0, APPS[1].1, Rect::from_center_size(egui::pos2(b.left() + 25.0, y(0)), egui::vec2(24.0, 24.0)));
            px::cut(p, egui::pos2(b.left() + 46.0, y(0)), tr("Navegador"), px::bold(13.0), ink, 150.0);
            p.rect_filled(Rect::from_center_size(egui::pos2(b.center().x, y(1)), egui::vec2(b.width() - 14.0, h - 2.0)), 8.0, px::a(ink, 0.14));
            for (i, s) in [(1, "Receitas de bolo"), (2, "Previsão do tempo")] { px::cut(p, egui::pos2(b.left() + 16.0, y(i)), tr(s), px::font(12.5), ink, 155.0); px::glyph(p, "x", Rect::from_center_size(egui::pos2(b.right() - 20.0, y(i)), egui::vec2(12.0, 12.0)), soft); }
            px::glyph(p, "mais", Rect::from_center_size(egui::pos2(b.left() + 22.0, y(3)), egui::vec2(12.0, 12.0)), ink);
            px::cut(p, egui::pos2(b.left() + 36.0, y(3)), tr("Abrir nova janela"), px::font(12.5), ink, 165.0);
            mouse(p, at[1] + egui::vec2(4.0, 4.0));
        }
        Pic::Drag => {
            let x = 48.0 * (0.5 - 0.5 * (t * 1.4).cos());
            let at = bar(p, low, q, t, Some((1, egui::vec2(x, -34.0))));
            mouse(p, at[1] + egui::vec2(x + 6.0, -28.0));
            let y = low.top() - 62.0;
            let st = Stroke::new(2.5_f32, ink);
            p.line_segment([egui::pos2(at[1].x - 20.0, y), egui::pos2(at[2].x + 20.0, y)], st);
            for (x, d) in [(at[1].x - 20.0, 7.0), (at[2].x + 20.0, -7.0)] { for s in [-6.0, 6.0] { p.line_segment([egui::pos2(x, y), egui::pos2(x + d, y + s)], st); } }
        }
        Pic::Wave => {
            let w = Rect::from_min_max(r.min + egui::vec2(50.0, 20.0), egui::pos2(r.right() - 50.0, r.bottom() - 92.0));
            p.rect_filled(w, 12.0, px::a(px::k(q.bg), 0.75));
            for (i, l) in [0.5, 0.7, 0.4].into_iter().enumerate() { p.rect_filled(Rect::from_min_size(w.min + egui::vec2(20.0, 22.0 + i as f32 * 20.0), egui::vec2(w.width() * l, 7.0)), 3.5, px::a(ink, 0.2)); }
            let b = Rect::from_center_size(egui::pos2(c.x, r.bottom() - 44.0), egui::vec2(250.0, 46.0));
            glass(p, b, 23.0, q, t);
            for n in 0..3 {
                let v: Vec<Pos2> = (0..=70).map(|i| { let u = i as f32 / 70.0; let e = (u * std::f32::consts::PI).sin(); egui::pos2(b.left() + 22.0 + u * 206.0, b.center().y + e * 14.0 * (1.0 - n as f32 * 0.3) * (u * (15.0 + n as f32 * 4.0) + t * (4.0 - n as f32)).sin()) }).collect();
                p.add(Shape::line(v, Stroke::new(2.4_f32 - n as f32 * 0.6, px::k(q.style.colors[n]))));
            }
        }
        Pic::Spot => {
            let s = tr("SEU TEXTO");
            let f = px::bold((58.0 * k).min(r.width() / 8.0));
            px::halo(p, c, egui::vec2(r.width() * 0.45, r.height() * 0.4), px::a(px::k(q.accent), 0.5));
            for i in (1..6).rev() { p.text(c + egui::vec2(i as f32, i as f32 * 1.2), Align2::CENTER_CENTER, s, f.clone(), px::mix(px::k(q.accent), Color32::BLACK, 0.15 + i as f32 * 0.09)); }
            p.text(c, Align2::CENTER_CENTER, s, f, Color32::WHITE);
            let ring: Vec<Pos2> = (0..=90).map(|i| { let g = i as f32 / 90.0 * std::f32::consts::TAU; c + egui::vec2(g.cos() * r.width() * 0.43, g.sin() * 52.0 * k + g.cos() * 16.0) }).collect();
            p.add(Shape::line(ring, Stroke::new(1.5_f32, px::a(Color32::WHITE, 0.45))));
            let g = t * 0.7;
            p.circle_filled(c + egui::vec2(g.cos() * r.width() * 0.43, g.sin() * 52.0 * k + g.cos() * 16.0), 5.0, Color32::WHITE);
        }
        Pic::Quick => {
            glass(p, low, 17.0, q, t);
            let b = Rect::from_center_size(egui::pos2(c.x, (r.top() + low.top()) / 2.0), egui::vec2(230.0, low.top() - r.top() - 24.0));
            glass(p, b, 15.0, q, t);
            let h = (b.height() - 12.0) / 4.0;
            let y = |i: usize| b.top() + 6.0 + h * (i as f32 + 0.5);
            for (i, x) in [[0x9A, 0x86, 0xFF], [0x5C, 0xB4, 0xFF], [0x55, 0xDF, 0xA4], [0xFF, 0xBE, 0x62], [0xFF, 0x86, 0xD2]].into_iter().enumerate() { let o = egui::pos2(b.left() + 27.0 + i as f32 * 44.0, y(0)); p.circle_filled(o, (h * 0.34).min(12.0), px::k(x)); if i == 0 { p.circle_stroke(o, (h * 0.34).min(12.0) + 3.0, Stroke::new(1.5_f32, ink)); } }
            for (i, s) in ["Fundo vivo", "Widgets", "Modo foco"].into_iter().enumerate() {
                px::cut(p, egui::pos2(b.left() + 16.0, y(i + 1)), tr(s), px::font(12.5), ink, 150.0);
                let (on, s) = (i < 2, Rect::from_center_size(egui::pos2(b.right() - 32.0, y(i + 1)), egui::vec2(30.0, 16.0)));
                p.rect_filled(s, 8.0, if on { px::k(q.accent) } else { px::a(ink, 0.2) });
                p.circle_filled(egui::pos2(if on { s.right() - 8.0 } else { s.left() + 8.0 }, s.center().y), 6.0, Color32::WHITE);
            }
            mouse(p, egui::pos2(c.x + 40.0, low.center().y));
        }
        Pic::Voice => {
            let at = bar(p, low, q, t, None);
            let v = 0.55 + 0.35 * (t * 1.2).sin();
            let b = Rect::from_center_size(egui::pos2(at[3].x, low.top() - 42.0), egui::vec2(210.0, 48.0));
            glass(p, b, 15.0, q, t);
            px::tile(p, APPS[3].0, APPS[3].1, Rect::from_center_size(egui::pos2(b.left() + 26.0, b.center().y), egui::vec2(26.0, 26.0)));
            let l = Rect::from_min_size(egui::pos2(b.left() + 50.0, b.center().y - 3.0), egui::vec2(106.0, 6.0));
            p.rect_filled(l, 3.0, px::a(ink, 0.2));
            p.rect_filled(l.with_max_x(l.left() + l.width() * v), 3.0, px::k(q.accent));
            p.text(egui::pos2(b.right() - 14.0, b.center().y), Align2::RIGHT_CENTER, format!("{:.0}%", v * 100.0), px::bold(13.0), ink);
            mouse(p, at[3] + egui::vec2(4.0, 4.0));
        }
        Pic::Group => {
            glass(p, low, 17.0, q, t);
            let mini = |o: Pos2, s: f32| {
                p.rect_filled(Rect::from_center_size(o, egui::vec2(s, s)), s * 0.27, px::a(Color32::WHITE, 0.22));
                for (i, (g, x)) in APPS.iter().enumerate() { px::tile(p, g, *x, Rect::from_center_size(o + egui::vec2((i % 2) as f32 - 0.5, (i / 2) as f32 - 0.5) * s * 0.46, egui::vec2(s, s) * 0.38)); }
            };
            mini(low.center(), 42.0);
            let b = Rect::from_center_size(egui::pos2(c.x, (r.top() + low.top()) / 2.0), egui::vec2(250.0, low.top() - r.top() - 24.0));
            glass(p, b, 15.0, q, t);
            px::cut(p, egui::pos2(b.left() + 18.0, b.top() + 22.0), tr("Grupo"), px::bold(14.0), ink, 120.0);
            p.text(egui::pos2(b.right() - 18.0, b.top() + 22.0), Align2::RIGHT_CENTER, with("{} apps", "4"), px::font(12.0), soft);
            for (i, (g, x)) in APPS.iter().enumerate() { px::tile(p, g, *x, Rect::from_center_size(egui::pos2(c.x + (i as f32 - 1.5) * 54.0, b.center().y + 14.0), egui::vec2(38.0, 38.0))); }
            mouse(p, low.center() + egui::vec2(6.0, 6.0));
        }
        Pic::Focus => {
            let left = 1.0 - (t * 0.06).fract();
            let b = Rect::from_center_size(egui::pos2(c.x, r.bottom() - 52.0), egui::vec2(240.0, 50.0));
            glass(p, b, 25.0, q, t);
            px::glyph(p, "relogio", Rect::from_center_size(egui::pos2(b.left() + 30.0, b.center().y - 2.0), egui::vec2(18.0, 18.0)), ink);
            let s = (left * 1500.0) as u32;
            p.text(b.center() - egui::vec2(0.0, 3.0), Align2::CENTER_CENTER, format!("{:02}:{:02}", s / 60, s % 60), px::bold(19.0), ink);
            p.rect_filled(Rect::from_min_size(egui::pos2(b.left() + 30.0, b.bottom() - 9.0), egui::vec2(180.0 * left, 3.0)), 1.5, px::k(q.accent));
            let o = egui::pos2(c.x, (r.top() + b.top()) / 2.0);
            let big = (b.top() - r.top()) * 0.36;
            p.circle_stroke(o, big, Stroke::new(7.0_f32, px::a(ink, 0.16)));
            let ring: Vec<Pos2> = (0..=80).map(|i| { let g = i as f32 / 80.0 * left * std::f32::consts::TAU; o + egui::vec2(g.sin(), -g.cos()) * big }).collect();
            p.add(Shape::line(ring, Stroke::new(7.0_f32, px::k(q.accent))));
            p.text(o, Align2::CENTER_CENTER, tr("Modo foco"), px::bold(15.0), ink);
        }
        Pic::Copies => {
            let b = Rect::from_center_size(c, egui::vec2(300.0, r.height() - 28.0));
            glass(p, b, 16.0, q, t);
            let now = (t * 0.6) as usize % 4;
            for (i, s) in ["Tudo", "Textos", "Links", "Imagens"].into_iter().enumerate() {
                let f = Rect::from_min_size(egui::pos2(b.left() + 12.0 + i as f32 * 70.0, b.top() + 12.0), egui::vec2(66.0, 24.0));
                p.rect_filled(f, 12.0, if i == now { px::k(q.accent) } else { px::a(ink, 0.12) });
                p.text(f.center(), Align2::CENTER_CENTER, tr(s), px::font(12.0), if i == now { Color32::WHITE } else { ink });
            }
            let h = (b.height() - 52.0) / 3.0;
            for i in 0..3 {
                let l = Rect::from_min_size(egui::pos2(b.left() + 12.0, b.top() + 44.0 + i as f32 * h), egui::vec2(276.0, h - 6.0));
                p.rect_filled(l, 10.0, px::a(ink, 0.08));
                px::glyph(p, ["linha", "globo", "fundo"][i], Rect::from_center_size(egui::pos2(l.left() + 22.0, l.center().y), egui::vec2(16.0, 16.0)), soft);
                p.rect_filled(Rect::from_min_size(egui::pos2(l.left() + 44.0, l.center().y - 3.0), egui::vec2([170.0, 130.0, 95.0][i], 6.0)), 3.0, px::a(ink, 0.5));
            }
        }
        Pic::Save => {
            // Dois monitores: o jogo em um; no outro, tudo parado. Por isso nada aqui anda com o tempo, so o jogo.
            let (w, h) = (((r.width() - 90.0) / 2.0).min(300.0), (r.height() - 104.0).min(190.0));
            let at = |side: f32| Rect::from_center_size(egui::pos2(c.x + side * (w / 2.0 + 12.0), r.top() + 24.0 + h / 2.0), egui::vec2(w, h));
            let (play, idle) = (at(-1.0), at(1.0));
            for s in [play, idle] { p.rect_filled(s, 12.0, px::a(px::k(q.bg), 0.85)); p.rect_stroke(s, 12.0, Stroke::new(1.5_f32, px::a(ink, 0.35)), StrokeKind::Inside); }
            // Um controle de jogo.
            let (g, u) = (play.center() + egui::vec2(0.0, 2.0 * (t * 2.0).sin()), h / 150.0);
            let on = px::k(q.accent);
            p.rect_filled(Rect::from_center_size(g, egui::vec2(104.0, 52.0) * u), 26.0 * u, on);
            for s in [-1.0, 1.0] { p.circle_filled(g + egui::vec2(s * 36.0, 16.0) * u, 19.0 * u, on); }
            let cross = Stroke::new(6.0 * u, Color32::WHITE);
            p.line_segment([g + egui::vec2(-40.0, -4.0) * u, g + egui::vec2(-20.0, -4.0) * u], cross);
            p.line_segment([g + egui::vec2(-30.0, -14.0) * u, g + egui::vec2(-30.0, 6.0) * u], cross);
            for (x, y) in [(30.0, -13.0), (30.0, 5.0), (21.0, -4.0), (39.0, -4.0)] { p.circle_filled(g + egui::vec2(x, y) * u, 4.2 * u, Color32::WHITE); }
            for s in [-1.0, 1.0] { p.rect_filled(Rect::from_center_size(idle.center() + egui::vec2(s * 11.0, 0.0) * u, egui::vec2(11.0, 46.0) * u), 4.0 * u, ink); }
            // A bateria, embaixo.
            let b = Rect::from_center_size(egui::pos2(c.x, r.bottom() - 40.0), egui::vec2(74.0, 32.0));
            p.rect_filled(b, 9.0, px::a(px::k(q.bg), 0.9));
            p.rect_stroke(b, 9.0, Stroke::new(2.0_f32, ink), StrokeKind::Inside);
            p.rect_filled(Rect::from_center_size(b.right_center() + egui::vec2(5.0, 0.0), egui::vec2(5.0, 13.0)), 2.0, ink);
            p.rect_filled(Rect::from_min_size(b.min + egui::vec2(6.0, 6.0), egui::vec2(27.0, 20.0)), 5.0, on);
        }
        Pic::Week => {
            let b = Rect::from_center_size(c, egui::vec2(r.height() * 0.56, r.height() - 24.0));
            glass(p, b, 14.0, q, t);
            let (x, w, u) = (b.left() + 14.0, b.width() - 28.0, b.height() / 236.0);
            px::cut(p, egui::pos2(x, b.top() + 22.0 * u), tr("Minha semana"), px::bold(14.0), ink, w);
            for i in 0..3 {
                let y = b.top() + (54.0 + i as f32 * 30.0) * u;
                px::tile(p, "musica", APPS[i + 1].1, Rect::from_center_size(egui::pos2(x + 11.0, y), egui::vec2(22.0, 22.0) * u.min(1.0)));
                p.rect_filled(Rect::from_min_size(egui::pos2(x + 30.0, y - 6.0), egui::vec2((w - 30.0) * (0.95 - i as f32 * 0.18), 5.0)), 2.5, px::a(ink, 0.75));
                p.rect_filled(Rect::from_min_size(egui::pos2(x + 30.0, y + 3.0), egui::vec2((w - 30.0) * 0.45, 4.0)), 2.0, px::a(ink, 0.35));
            }
            for (i, h) in [0.45, 0.7, 0.35, 0.9, 0.6, 1.0, 0.5].into_iter().enumerate() {
                let (bw, hh) = (w / 7.0, 62.0 * u * h);
                p.rect_filled(Rect::from_min_size(egui::pos2(x + i as f32 * bw + 2.0, b.bottom() - 14.0 - hh), egui::vec2(bw - 4.0, hh)), 3.0, px::mix(px::k(q.style.colors[0]), px::k(q.style.colors[2]), i as f32 / 6.0));
            }
        }
    }
    px::corners(ui.painter(), r, 18.0, px::BG);
    ui.painter().rect_stroke(r, 18.0, Stroke::new(1.0_f32, Color32::from_white_alpha(50)), StrokeKind::Inside);
}

const SIZE: [f32; 2] = [392.0, 146.0];
const TITLE: &str = "Glass Total: novidades";
/// O motor chama: enquanto o aviso nao for respondido, ele aparece, mas nunca por cima de um jogo ou de um video.
pub fn watch(p: &Paths) {
    if p.sandbox || !call(p) { return; }
    let p = p.clone();
    let _ = std::thread::Builder::new().name("novidades".into()).spawn(move || {
        // Uma troca de versao ainda esta conferindo se a barra funciona.
        std::thread::sleep(Duration::from_secs(20));
        while call(&p) {
            if !busy() && !motor::taken(&p, "Painel") && !motor::taken(&p, "Novidades") { if let Ok(e) = std::env::current_exe() { if let Ok(mut c) = std::process::Command::new(e).arg("--novidades").spawn() { let _ = c.wait(); } } }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}
fn busy() -> bool { !motor::fulls(unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }).is_empty() }

/// O aviso, em uma janelinha so dele.
struct Notice { paths: Paths, count: usize, looked: Instant, ready: bool, /** ha quanto tempo o motor nao responde */ alone: Option<Instant> }
pub fn notice() -> Res<()> {
    use windows::Win32::{Foundation::{GetLastError, ERROR_ALREADY_EXISTS}, System::Threading::CreateMutexW};
    let paths = Paths::find()?;
    paths.load_config()?; // o idioma
    let _one = unsafe { CreateMutexW(None, false, &motor::name(&paths, "Novidades")) }.map_err(|e| e.to_string())?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS || !call(&paths) { return Ok(()); }
    let room = crate::mesa::room();
    let opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(tr(TITLE)).with_inner_size(SIZE).with_position([room.x + room.w - SIZE[0] - 14.0, room.y + room.h - SIZE[1] - 12.0])
            .with_decorations(false).with_transparent(true).with_resizable(false).with_always_on_top().with_taskbar(false).with_active(false),
        ..Default::default()
    };
    let count = after(&seen(&paths).page).len();
    eframe::run_native(tr(TITLE), crate::casa::window(opt), Box::new(move |cc| { look(&cc.egui_ctx); Ok(Box::new(Notice { paths, count, looked: Instant::now(), ready: false, alone: None })) })).map_err(|e| e.to_string())
}
impl eframe::App for Notice {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if !self.ready { self.ready = true; quiet(); }
        if self.looked.elapsed() > Duration::from_secs(1) {
            self.looked = Instant::now();
            if motor::running(&self.paths) { self.alone = None; } else { self.alone.get_or_insert(Instant::now()); }
            // Vista no painel, tela cheia ou motor fechado: sai. Nos dois ultimos, o motor chama de novo depois.
            if !call(&self.paths) || busy() || self.alone.is_some_and(|t| t.elapsed().as_secs() >= 3) { ctx.send_viewport_cmd(ViewportCommand::Close); }
        }
        match egui::CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| notice_ui(ui, self.count)).inner {
            Some(true) => { later(&self.paths); if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).args(["--painel", "novidades"]).spawn(); } ctx.send_viewport_cmd(ViewportCommand::Close); }
            Some(false) => { later(&self.paths); ctx.send_viewport_cmd(ViewportCommand::Close); }
            None => {}
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}
/// `Some(true)`: ver; `Some(false)`: agora nao.
fn notice_ui(ui: &mut Ui, n: usize) -> Option<bool> {
    let r = ui.max_rect().shrink(2.0);
    ui.painter().rect_filled(r, 20.0, px::BG);
    ui.painter().rect_stroke(r, 20.0, Stroke::new(1.5_f32, px::OWN), StrokeKind::Inside);
    px::logo(ui, Rect::from_min_size(r.min + egui::vec2(18.0, 16.0), egui::vec2(46.0, 46.0)));
    px::cut(ui.painter(), r.min + egui::vec2(78.0, 30.0), tr("O Glass Total foi atualizado"), px::bold(17.0), px::INK, r.width() - 94.0);
    let many = if n == 1 { tr("1 novidade").to_string() } else { with("{} novidades", &n.to_string()) };
    px::cut(ui.painter(), r.min + egui::vec2(78.0, 52.0), &format!("{} · {many}", with("Versão {}", VERSION)), px::font(13.0), px::SOFT, r.width() - 94.0);
    let y = r.bottom() - 54.0;
    let see = px::button(ui, px::boxed(r.left() + 18.0, y, 168.0, 38.0), tr("Ver novidades"), true).clicked();
    let not = px::button(ui, px::boxed(r.left() + 198.0, y, 120.0, 38.0), tr("Agora não"), false).clicked();
    if see { Some(true) } else if not { Some(false) } else { None }
}
/// A janelinha do aviso: a barra nunca a mostra, nem antes de `quiet`.
pub fn is_notice(h: windows::Win32::Foundation::HWND) -> bool { crate::mesa::title_of(h) == tr(TITLE) }
/// Fora do Alt + Tab e da barra, e sem tirar a vez da janela em uso.
fn quiet() {
    use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::*};
    unsafe {
        let Ok(h) = FindWindowW(None, &HSTRING::from(tr(TITLE))) else { return };
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        SetWindowLongW(h, GWL_EXSTYLE, (ex & !WS_EX_APPWINDOW.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toda_versao_conta_o_que_mudou() {
        // A 0.18.4 saiu antes desta pagina.
        if newer(VERSION, "0.18.4") { assert!(ITEMS.iter().any(|i| i.version == VERSION) || FIXED.iter().any(|f| f.0 == VERSION), "escreva as novidades da {VERSION} em src/novidades.rs"); }
        for w in ITEMS.windows(2) { assert!(!newer(w[1].version, w[0].version), "as mais novas primeiro"); }
        for i in ITEMS {
            assert!(!i.steps.is_empty(), "{} sem explicar como usar", i.name);
            for s in i.steps.iter().chain([&i.name, &i.about]) { assert!(idioma::TABLE.iter().any(|t| t.0 == *s), "sem traducao: {s}"); }
        }
        for f in FIXED { assert!(idioma::TABLE.iter().any(|t| t.0 == f.2), "sem traducao: {}", f.2); }
    }
    #[test]
    fn aparece_uma_vez_por_atualizacao() {
        let d = std::env::temp_dir().join(format!("glass-total-novidades-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("data")).unwrap();
        let p = Paths { winrust: d.join("w"), data: d.join("data"), terminals: vec![], sandbox: true };
        assert!(!due(&p) && !call(&p), "instalacao nova");
        p.save_config(&Config::default()).unwrap();
        assert!(due(&p) && call(&p), "quem vem de antes");
        later(&p);
        assert!(due(&p) && !call(&p), "dispensar o aviso nao esconde a pagina");
        mark(&p);
        assert!(!due(&p) && !call(&p));
        assert!(!Look::new(&p).items.is_empty(), "pela ajuda, da para ver de novo");
        save(&p, &Seen { page: "0.18.4".into(), notice: "0.18.4".into() });
        assert!(due(&p) && call(&p) && after("0.18.4").len() == ITEMS.len(), "a proxima versao avisa de novo");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_pagina_ensina_e_leva_ao_ajuste() {
        use super::super::tests::{click, sandbox};
        let paths = sandbox("novidades-pagina");
        paths.save_config(&Config::default()).unwrap();
        let ctx = egui::Context::default();
        look(&ctx);
        let mut a = App::new(paths.clone(), Config::default());
        a.fresh.news = Some(Look::new(&paths));
        for _ in 0..ITEMS.len() { click(&mut a, &ctx, "Próxima"); }
        assert!(!due(&paths), "anotada ao aparecer");
        click(&mut a, &ctx, "Concluir");
        assert!(a.fresh.news.is_none());
        a.fresh.news = Some(Look::new(&paths));
        click(&mut a, &ctx, "Arrastar os apps da barra");
        click(&mut a, &ctx, "Abrir este ajuste");
        assert!(a.fresh.news.is_none() && a.page == Page::NewBar && a.fresh.tab == 5);
        a.fresh.news = Some(Look::new(&paths));
        click(&mut a, &ctx, "Modo jogo e bateria");
        click(&mut a, &ctx, "Abrir este ajuste");
        assert!(a.fresh.news.is_none() && a.page == Page::Home);
        assert!(a.cfg == Config::default(), "nenhum ajuste muda");
        let _ = std::fs::remove_dir_all(paths.data.parent().unwrap());
    }
    #[test]
    fn nada_sobra_em_portugues_nem_sai_do_lugar() {
        fn texts(s: &Shape, out: &mut Vec<(String, Rect)>) { match s { Shape::Text(t) => out.push((t.galley.text().into(), t.visual_bounding_rect())), Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)), _ => {} } }
        let c = Config { lang: Lang::En, ..Default::default() };
        let ctx = egui::Context::default();
        look(&ctx);
        for lang in [Lang::En, Lang::Pt] {
            idioma::set(lang);
            let mut a = App::new(Paths { winrust: Default::default(), data: std::env::temp_dir().join(format!("glass-total-novidades-en-{}", std::process::id())), terminals: vec![], sandbox: true }, Config { lang, ..c.clone() });
            for at in 0..=ITEMS.len() {
                let size = egui::vec2(800.0, 640.0);
                let mut l = Look { items: latest(), at, noted: true };
                let out = ctx.run(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() }, |ctx| { egui::CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| a.news_ui(ui, &mut l)); });
                let mut v = Vec::new();
                for s in &out.shapes { texts(&s.shape, &mut v); }
                for (s, r) in &v {
                    assert!(lang == Lang::Pt || !s.chars().any(|c| "ãõçáéíóúâêô".contains(c)), "sobrou: {s}");
                    assert!(r.right() <= size.x + 1.0 && r.bottom() <= size.y + 1.0, "fora da janela: {s}");
                }
                // Na menor janela, o passo a passo nao encosta nos botoes.
                for s in l.items.get(at).map_or(&[][..], |i| i.steps) { let r = v.iter().find(|t| t.0 == tr(s)).expect(s).1; assert!(r.bottom() < size.y - 64.0, "em cima dos botoes: {s}"); }
            }
        }
        idioma::set(Lang::Auto);
    }
}
