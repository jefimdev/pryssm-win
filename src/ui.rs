//! O painel. A previa usa o mesmo shader da camada; o que muda na camada vale na hora.
use crate::{tema, apply::{self, Paths, Res}, config::*, dados, desenho::{self, View}, gpu::{self, Offscreen}, idioma::{self, tr, with}, motor};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Slider, Stroke, TextureHandle, TextureOptions, Ui};
use std::{ops::RangeInclusive, sync::{Arc, Mutex}, time::{Duration, Instant}};

#[path = "ui_galeria.rs"]
mod vitrine;
#[path = "ui_apps.rs"]
mod fixos;
#[path = "ui_semana.rs"]
mod recap;
#[path = "ui_poupar.rs"]
mod thrift;
#[path = "painel.rs"]
mod painel;
#[path = "guia.rs"]
mod guia;
#[path = "novidades.rs"]
pub mod novidades;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page { Help, Week, Swap, Osd, Play, Wall, Home, Themes, Rules, Zones, Shots, NewBar, Hub, Menu, Pieces, Bar, Active, Others, TermLayer, Apps, Terminal, TermProfiles, Profiles }
/// Todas as paginas, para os testes.
#[cfg(test)]
const PAGES: [(Page, &str); 23] = [(Page::Home, "Início"), (Page::Themes, "Temas"), (Page::Rules, "Perfis por app"), (Page::NewBar, "Barra nova"), (Page::Hub, "Central de widgets"), (Page::Menu, "Menu Iniciar"), (Page::Pieces, "Widgets"), (Page::Play, "Música"), (Page::Week, "Cartão da semana"), (Page::Osd, "Avisos na tela"), (Page::Swap, "Alt + Tab"), (Page::Wall, "Fundo vivo"), (Page::Zones, "Organizar janelas"), (Page::Shots, "Captura de tela"), (Page::Bar, "Barra do WinRust"), (Page::Active, "Janela ativa"), (Page::Others, "Outras janelas"),
    (Page::TermLayer, "Janela do terminal"), (Page::Apps, "Por aplicativo"), (Page::Terminal, "Dentro do terminal"), (Page::TermProfiles, "Perfis do terminal"), (Page::Profiles, "Meus perfis"), (Page::Help, "Ajuda e atualizações")];

/// A pagina de ajuda: as atualizacoes e o relato.
struct Help { /** da para baixar atualizacoes; da para enviar relatos */ can: (bool, bool), installed: bool, draft: crate::relato::Draft, /** o texto montado, que a pessoa ainda pode mudar */ text: Option<String>, sent: bool,
    status: crate::atualiza::Status, broke: bool, looked: Option<Instant>, /** o que corre em outra linha, e como terminou */ busy: Option<&'static str>, end: Arc<Mutex<Option<(Task, Res<()>)>>> }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Task { Look, Install, Send }
impl Default for Help {
    fn default() -> Self { Help { can: (crate::atualiza::able(), crate::relato::able()), installed: false, draft: Default::default(), text: None, sent: false, status: Default::default(), broke: false, looked: None, busy: None, end: Default::default() } }
}
struct App {
    /** o que e so do painel novo */ fresh: painel::Fresh, /** o painel ja vestiu a janela */ worn: bool,
    help: Help,
    /** as abas da pagina de temas */ shelf: vitrine::Shelf,
    /** os monitores, e o escolhido na pagina da barra; vazio: todos */ mons: Vec<(isize, String, bool)>, screen: String, /** a regra aberta */ rule: usize, /** o monitor, a area escolhida e onde comecou a desenhar outra */ zone: (String, Option<usize>, Option<egui::Pos2>),
    paths: Paths, /** o tema tambem muda as cores do terminal */ term_too: bool, cfg: Config, saved: Config, /** a data do arquivo de ajustes que esta aqui, e quando olhou */ seen: (Option<std::time::SystemTime>, Instant), page: Page, live: bool, changed: Instant, note: (bool, String), name: String,
    wall: Option<crate::fundo::Preview>, art: Option<Option<Offscreen>>, tex: Option<TextureHandle>, inside: Option<TextureHandle>, sample: (dados::Info, Vec<desenho::App>), tray: Vec<crate::bandeja::Icon>, start: (Vec<crate::menu::Entry>, State), piece: usize, city: Option<String>, t0: Instant, shells: Vec<(String, String)>, apps: Vec<String>, app: usize, shell: usize, clip: Option<Style>, /** a barra de antes de voltar ao padrao */ undo: Option<(Bar, Peek)>, undo_menu: Option<Menu>, undo_hub: Option<Hub>, /** as pecas, a trava, a grade e os lugares */ undo_pieces: Option<(Vec<Piece>, bool, u32, std::collections::BTreeMap<u32, (i32, i32)>)>, /** a pagina que outro atalho pediu */ asked: Arc<Mutex<Option<(Page, &'static str)>>>,
}

impl App {
    fn new(paths: Paths, cfg: Config) -> App {
        App { fresh: Default::default(), worn: false, shelf: vitrine::Shelf::new(), help: Help { installed: crate::atualiza::installed(&paths), ..Default::default() }, mons: mesa_screens(), screen: String::new(), rule: 0, zone: Default::default(), term_too: false, shells: paths.term_profiles(), apps: motor::open_apps(), saved: cfg.clone(), cfg, seen: (stamp(&paths), Instant::now()), paths, page: Page::Home, live: false, changed: Instant::now(), note: (true, String::new()),
            name: String::new(), wall: None, art: None, tex: None, inside: None, sample: desenho::sample(), tray: crate::bandeja::sample(), start: crate::menu::sample(), piece: 0, city: None, t0: Instant::now(), app: 0, shell: 0, clip: None, undo: None, undo_menu: None, undo_hub: None, undo_pieces: None, asked: Default::default() }
    }
}

/// A data do arquivo de ajustes.
fn stamp(p: &Paths) -> Option<std::time::SystemTime> { std::fs::metadata(p.config_file()).ok()?.modified().ok() }
fn page_of(name: &str) -> Option<Page> { match name { "barra" | "apps" => Some(Page::NewBar), "menu" => Some(Page::Menu), "widgets" => Some(Page::Pieces), "central" => Some(Page::Hub), "temas" => Some(Page::Themes), "janelas" => Some(Page::Zones), "captura" => Some(Page::Shots), "musica" => Some(Page::Play), "fundo" => Some(Page::Wall), "semana" => Some(Page::Week), "ajuda" | "novidades" => Some(Page::Help), _ => None } }
pub fn run(page: &str) -> Res<()> {
    let paths = Paths::find()?;
    let Some(turn) = crate::unica::take(&paths, page)? else { return Ok(()) };
    let first = !paths.config_file().exists();
    let cfg = paths.load_config()?;
    let (size, least, tight) = fits(crate::mesa::room());
    let mut opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(crate::casa::NAME).with_inner_size(size).with_min_inner_size(least).with_transparent(true)
            .with_icon(egui::IconData { rgba: crate::icone::draw(64), width: 64, height: 64 }),
        ..Default::default()
    };
    if let Some(at) = tight { opt.viewport = opt.viewport.with_position(at); }
    eframe::run_native(crate::casa::NAME, crate::casa::window(opt), Box::new(|cc| {
        // O painel cobre a janela toda; no Windows 10, este vidro so faria a janela arrastar com atraso.
        if !crate::casa::ten() { let _ = window_vibrancy::apply_acrylic(cc, Some((16, 14, 24, 150))); }
        look(&cc.egui_ctx);
        crate::pulso::demo();
        let mut a = App::new(paths, cfg);
        a.page = page_of(page).unwrap_or(Page::Home);
        if page == "apps" { a.fresh.tab = 5; }
        if first { a.fresh.tour = Some(guia::Tour::new(&a.cfg, true)); novidades::mark(&a.paths); }
        else if page == "novidades" || novidades::due(&a.paths) { a.fresh.news = Some(novidades::Look::new(&a.paths)); }
        let (asked, ctx) = (a.asked.clone(), cc.egui_ctx.clone());
        turn.listen(move |n| { if let Some(p) = page_of(n) { *asked.lock().unwrap() = Some((p, n)); } ctx.request_repaint(); });
        Ok(Box::new(a))
    })).map_err(|e| e.to_string())
}

/// O tamanho do painel, o menor que ele aceita e, se a tela e pequena para o de sempre, onde ele fica. `room`: a area livre, a 100%.
fn fits(room: crate::desenho::Area) -> ([f32; 2], [f32; 2], Option<[f32; 2]>) {
    // A moldura e a faixa do titulo ficam por fora.
    const EDGE: (f32, f32) = (16.0, 40.0);
    let (w, h) = ((room.w - EDGE.0).max(480.0), (room.h - EDGE.1).max(400.0));
    let size = [w.min(980.0), h.min(740.0)];
    let at = [room.x + ((room.w - EDGE.0 - size[0]) / 2.0).max(0.0), room.y + ((room.h - EDGE.1 - size[1]) / 2.0).max(0.0)];
    (size, [w.min(800.0), h.min(640.0)], (w < 980.0 || h < 740.0).then_some(at))
}
/// A cor do painel e sempre esta: nenhum tema mexe nele, para continuar facil de ler.
const OWN: Rgb = [104, 88, 236];
pub fn look(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    painel::fonts(ctx);
    ctx.all_styles_mut(|s| {
        *s = egui::Style { visuals: egui::Visuals::dark(), ..Default::default() };
        let v = &mut s.visuals;
        v.override_text_color = Some(Color32::from_rgb(240, 238, 248));
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] { w.corner_radius = CornerRadius::same(8); }
        // Textos de apoio mais claros, e as caixas de marcar com contorno.
        v.widgets.noninteractive.weak_bg_fill = Color32::from_rgb(120, 116, 142);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(38));
        v.widgets.inactive.weak_bg_fill = Color32::from_white_alpha(22);
        v.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(12, 10, 20, 190);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] { w.fg_stroke = Stroke::new(2.5_f32, Color32::WHITE); }
        v.widgets.hovered.weak_bg_fill = Color32::from_white_alpha(40);
        v.window_fill = Color32::from_rgb(30, 27, 42);
        v.extreme_bg_color = Color32::from_black_alpha(110);
        v.selection.bg_fill = col(OWN);
        v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        s.spacing.item_spacing = egui::vec2(10.0, 9.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.slider_width = 200.0;
    });
}

fn col(c: Rgb) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }
fn fade(c: Rgb, pct: u8) -> Color32 { Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (pct.min(100) as u32 * 255 / 100) as u8) }
/// Os campos de escrever, com folga em volta do texto.
fn line(t: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> { roomy(egui::TextEdit::singleline(t)) }
fn lines(t: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> { roomy(egui::TextEdit::multiline(t)) }
fn roomy(e: egui::TextEdit<'_>) -> egui::TextEdit<'_> { e.margin(Margin::symmetric(9, 5)) }
/// O fundo de um botao que nao esta escolhido.
fn dull() -> Color32 { crate::pincel::CARD }
/// Um ajuste de ligar.
fn tick(ui: &mut Ui, v: &mut bool, t: impl Into<egui::WidgetText>) -> egui::Response { painel::tick(ui, v, t.into()) }
fn pct(ui: &mut Ui, v: &mut u8, t: &str) { let r = ui.add(Slider::new(v, 0..=100).suffix("%").text(t)); painel::mark(ui, r.rect, t); }
fn part(ui: &mut Ui, v: &mut f32, t: &str) {
    let r = ui.add(Slider::new(v, 0.0..=1.0).text(t).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)).custom_parser(|s| s.trim().trim_end_matches('%').replace(',', ".").parse::<f64>().ok().map(|v| v / 100.0)));
    painel::mark(ui, r.rect, t);
}
fn num(ui: &mut Ui, v: &mut f32, r: RangeInclusive<f32>, unit: &str, t: &str) { let r = ui.add(Slider::new(v, r).suffix(unit).max_decimals(1).text(t)); painel::mark(ui, r.rect, t); }
/// Seletor de cor com o codigo para digitar ou colar.
fn color(ui: &mut Ui, v: &mut Rgb, t: &str) {
    let r = ui.horizontal(|ui| {
        ui.color_edit_button_srgb(v);
        let id = ui.id().with(("hex", t));
        let mut s = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| hex(*v));
        let r = ui.add(line(&mut s).desired_width(62.0).font(FontId::monospace(13.0)));
        if r.changed() { if let Some(c) = parse_hex(&s) { *v = c; } }
        if r.has_focus() { ui.data_mut(|d| d.insert_temp(id, s)); } else { ui.data_mut(|d| d.remove::<String>(id)); }
        ui.label(t);
    });
    painel::mark(ui, r.response.rect, t);
}
fn maybe_color(ui: &mut Ui, v: &mut Option<Rgb>, start: Rgb, t: &str) {
    let mut on = v.is_some();
    if tick(ui, &mut on, with("{} própria", t)).changed() { *v = on.then_some(start); }
    if let Some(c) = v { color(ui, c, t); }
}
fn text_choice(ui: &mut Ui, v: &mut String, t: &str, names: &[(&str, &str)]) {
    let now = names.iter().find(|n| n.0 == v).map_or("?", |n| n.1);
    egui::ComboBox::from_label(t).width(190.0).selected_text(now).show_ui(ui, |ui| for (k, n) in names { ui.selectable_value(v, k.to_string(), *n); });
}
fn pick(ui: &mut Ui, v: &mut u8, t: &str, names: &[&str]) {
    let now = names.get(*v as usize).copied().unwrap_or(names[0]);
    let r = egui::ComboBox::from_label(t).width(200.0).selected_text(tr(now)).show_ui(ui, |ui| for (i, n) in names.iter().enumerate() { ui.selectable_value(v, i as u8, tr(n)); });
    painel::mark(ui, r.response.rect, t);
}
fn section(ui: &mut Ui, t: &str, open: bool, f: impl FnOnce(&mut Ui)) { painel::section(ui, t, open || cfg!(test), f); }

/// Voltar ao padrao e desfazer. Textos: o botao, o que ele faz, por que esta apagado, o que o desfazer faz e o aviso.
/// `Some(true)`: voltar; `Some(false)`: desfazer.
fn reset_row(ui: &mut Ui, changed: bool, undo: bool, [act, hint, same, back, done]: [&str; 5]) -> Option<bool> {
    let button = |t| egui::Button::new(t).min_size(egui::vec2(0.0, 34.0));
    let mut out = None;
    ui.horizontal(|ui| {
        if ui.add_enabled(changed, button(act)).on_hover_text(hint).on_disabled_hover_text(same).clicked() { out = Some(true); }
        if undo {
            if ui.add(button(tr("Desfazer"))).on_hover_text(back).clicked() { out = Some(false); }
            ui.label(done);
        }
    });
    out
}

/// Todos os ajustes de um visual.
fn style_ui(ui: &mut Ui, s: &mut Style, clip: &mut Option<Style>) {
    ui.horizontal_wrapped(|ui| {
        for (n, d) in PRESETS { if ui.button(tr(n)).on_hover_text(tr(d)).clicked() { *s = preset(n).unwrap(); } }
        ui.separator();
        if ui.button(tr("Copiar visual")).clicked() { *clip = Some(s.clone()); }
        if let Some(c) = clip { if ui.button(tr("Colar visual")).clicked() { *s = c.clone(); } }
    });
    section(ui, tr("Cores"), true, |ui| {
        egui::Grid::new("cores").num_columns(2).show(ui, |ui| {
            for (i, c) in s.colors.iter_mut().enumerate() { color(ui, c, &with("Cor {}", &(i + 1).to_string())); if i % 2 == 1 { ui.end_row(); } }
        });
        if ui.button(tr("Inverter ordem")).clicked() { s.colors.reverse(); }
    });
    section(ui, tr("Borda viva"), true, |ui| {
        num(ui, &mut s.border, 0.0..=16.0, " px", tr("Espessura"));
        part(ui, &mut s.border_opacity, tr("Opacidade"));
        egui::ComboBox::from_label(tr("Movimento")).width(190.0).selected_text(tr(MODES[s.mode as usize % MODES.len()]))
            .show_ui(ui, |ui| for (i, n) in MODES.iter().enumerate() { ui.selectable_value(&mut s.mode, i as u8, tr(n)); });
        num(ui, &mut s.speed, 0.0..=5.0, "x", tr("Velocidade"));
        ui.add(Slider::new(&mut s.repeat, 1..=8).text(tr("Repetições das cores")));
    });
    section(ui, tr("Forma"), false, |ui| {
        let mut auto = s.radius < 0.0;
        if tick(ui, &mut auto, tr("Cantos iguais aos da janela")).changed() { s.radius = if auto { -1.0 } else { 12.0 }; }
        if !auto { num(ui, &mut s.radius, 0.0..=60.0, " px", tr("Raio dos cantos")); }
        num(ui, &mut s.shape, 2.0..=8.0, "", tr("Suavidade do canto (2 = arco)"));
        num(ui, &mut s.offset, -20.0..=20.0, " px", tr("Distância da janela"));
        num(ui, &mut s.liquid, 0.0..=8.0, " px", tr("Borda líquida"));
        ui.add(Slider::new(&mut s.waves, 1..=30).text(tr("Ondas da borda líquida")));
    });
    section(ui, tr("Brilho"), false, |ui| {
        part(ui, &mut s.glow, tr("Brilho em volta"));
        num(ui, &mut s.glow_size, 2.0..=90.0, " px", tr("Alcance em volta"));
        part(ui, &mut s.inner, tr("Brilho por dentro"));
        num(ui, &mut s.inner_size, 2.0..=120.0, " px", tr("Alcance por dentro"));
        part(ui, &mut s.breathe, tr("Respiração"));
    });
    section(ui, tr("Vidro"), false, |ui| {
        part(ui, &mut s.bevel, tr("Relevo lapidado"));
        part(ui, &mut s.prism, tr("Prisma (arco-íris)"));
        part(ui, &mut s.sheen, tr("Reflexo que passa"));
        num(ui, &mut s.sheen_width, 5.0..=400.0, " px", tr("Largura do reflexo"));
        num(ui, &mut s.sheen_angle, -90.0..=90.0, "°", tr("Ângulo do reflexo"));
        num(ui, &mut s.sheen_every, 0.5..=30.0, " s", tr("Tempo entre reflexos"));
        part(ui, &mut s.tint, tr("Tinta sobre a janela"));
        color(ui, &mut s.tint_color, tr("Cor da tinta"));
        part(ui, &mut s.grain, tr("Granulado"));
    });
    section(ui, tr("Luz do mouse"), false, |ui| {
        part(ui, &mut s.mouse, tr("Força na borda"));
        part(ui, &mut s.mouse_inside, tr("Força por dentro"));
        num(ui, &mut s.mouse_radius, 20.0..=500.0, " px", tr("Alcance"));
        color(ui, &mut s.mouse_color, tr("Cor da luz"));
    });
    section(ui, tr("Faíscas"), false, |ui| part(ui, &mut s.sparks, tr("Quantidade de luz")));
}

fn skin_ui(ui: &mut Ui, k: &mut Skin, clip: &mut Option<Style>) {
    ui.horizontal_wrapped(|ui| for (n, d) in PRESETS { if ui.button(tr(n)).on_hover_text(tr(d)).clicked() { k.preset(n); } });
    section(ui, tr("Fundo de vidro"), true, |ui| {
        part(ui, &mut k.blur, tr("Desfoque do que está atrás"));
        part(ui, &mut k.bg_opacity, tr("Opacidade do fundo"));
        color(ui, &mut k.bg, tr("Cor do fundo"));
        num(ui, &mut k.radius, 0.0..=60.0, " px", tr("Raio dos cantos"));
    });
    section(ui, tr("Texto e destaque"), true, |ui| {
        color(ui, &mut k.fg, tr("Cor do texto"));
        color(ui, &mut k.accent, tr("Cor de destaque"));
        ui.horizontal(|ui| { ui.add(line(&mut k.font).desired_width(200.0)); ui.label(tr("Fonte instalada")); });
    });
    section(ui, tr("Efeitos em volta (borda, brilho, reflexo, mouse, faíscas)"), false, |ui| style_ui(ui, &mut k.style, clip));
}
/// O cartao de um tema: um pedaco de vidro com as cores dele.
fn card(ui: &mut Ui, name: &str, bg: Rgb, fg: Rgb, accent: Rgb, colors: &[Rgb; 4]) -> egui::Response {
    painel::theme(ui, name, &tema::Paint { style: Style { colors: *colors, ..Default::default() }, bg, fg, accent, opacity: 0.6 })
}
fn mesa_screens() -> Vec<(isize, String, bool)> { crate::mesa::screens() }
/// A janela do Windows para escolher (ou dar nome a) um arquivo.
fn ask_file(save: bool, kind: &str, mask: &str, name: &str) -> Option<String> {
    use windows::{core::{w, PCWSTR, PWSTR}, Win32::UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow}};
    let filter: Vec<u16> = format!("{kind}\0{mask}\0\0").encode_utf16().collect();
    let mut buf = [0u16; 1024];
    for (a, b) in buf.iter_mut().zip(name.encode_utf16().take(200)) { *a = b; }
    unsafe {
        let mut o = OPENFILENAMEW { lStructSize: size_of::<OPENFILENAMEW>() as u32, hwndOwner: GetActiveWindow(), lpstrFilter: PCWSTR(filter.as_ptr()), lpstrFile: PWSTR(buf.as_mut_ptr()), nMaxFile: buf.len() as u32,
            Flags: OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST }, lpstrDefExt: w!("glasstotal"), ..Default::default() };
        let ok = if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) };
        ok.as_bool().then(|| String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)]))
    }
}
/// Uma das tres areas da barra: tirar, mudar a ordem e incluir modulos.

impl App {
    /// Empresta a barra do monitor escolhido para a pagina editar; de novo, devolve. O que vale para todos os monitores continua comum.
    fn lend(&mut self) {
        if self.page != Page::NewBar { return; }
        let d = &mut self.cfg.desk;
        let Some(s) = d.screens.iter_mut().find(|s| s.name == self.screen && s.own && s.on) else { return };
        let b = &d.bar;
        (s.bar.on, s.bar.all_monitors, s.bar.hide_original, s.bar.reserve, s.bar.pill, s.bar.wave, s.bar.drag, s.bar.card) = (b.on, b.all_monitors, b.hide_original, b.reserve, b.pill, b.wave, b.drag, b.card);
        std::mem::swap(&mut d.bar, &mut s.bar);
    }
    /// Qual monitor a pagina da barra edita.
    fn screens(&mut self, ui: &mut Ui) {
        if self.mons.len() < 2 && self.cfg.desk.screens.is_empty() { return; }
        ui.horizontal_wrapped(|ui| {
            let was = self.screen.clone();
            ui.selectable_value(&mut self.screen, String::new(), tr("Todos os monitores"));
            for (n, m) in self.mons.iter().enumerate() { let t = with("Monitor {}", &(n + 1).to_string()); ui.selectable_value(&mut self.screen, m.1.clone(), if m.2 { format!("{t} ({})", tr("principal")) } else { t }); }
            if ui.button("⟳").on_hover_text(tr("Procurar monitores de novo")).clicked() { self.mons = mesa_screens(); }
            // O desfazer era da outra barra.
            if was != self.screen { self.undo = None; }
        });
        if self.screen.is_empty() { return; }
        let d = &mut self.cfg.desk;
        let at = d.screens.iter().position(|s| s.name == self.screen);
        let first = self.mons.iter().any(|m| m.1 == self.screen && m.2);
        let mut s = at.map_or_else(|| Screen { name: self.screen.clone(), on: d.bar.all_monitors || first, own: false, bar: d.bar.clone() }, |i| d.screens[i].clone());
        let was = s.clone();
        ui.horizontal(|ui| {
            tick(ui, &mut s.on, tr("Mostrar a barra neste monitor"));
            // Comeca igual a de todos, para mudar so o que quiser.
            if ui.add_enabled_ui(s.on, |ui| tick(ui, &mut s.own, tr("Uma barra só dele"))).inner.changed() && s.own && at.is_none() { s.bar = d.bar.clone(); }
        });
        if !s.on { ui.weak(tr("Este monitor fica sem barra.")); } else if !s.own { ui.weak(tr("Aqui a barra é a mesma de todos: o que você mudar abaixo vale para todos os monitores.")); }
        if s != was { match at { Some(i) => d.screens[i] = s, None => d.screens.push(s) } }
    }
    /// O que muda com cada programa.
    fn rules(&mut self, ui: &mut Ui) {
        ui.label(tr("Enquanto um programa estiver em uso, o tema, a barra e os efeitos mudam sozinhos. Ao sair dele, tudo volta."));
        let mut add = None;
        ui.horizontal(|ui| {
            ui.add(line(&mut self.name).hint_text(tr("nome.exe")).desired_width(160.0));
            if ui.button(tr("Adicionar")).clicked() && !self.name.trim().is_empty() { add = Some(self.name.trim().to_string()); }
            egui::ComboBox::from_id_salt("abertos nas regras").width(190.0).selected_text(tr("Escolher entre os abertos")).show_ui(ui, |ui| for a in &self.apps { if ui.selectable_label(false, a).clicked() { add = Some(a.clone()); } });
            if ui.button(tr("Atualizar lista")).clicked() { self.apps = motor::open_apps(); }
        });
        let v = &mut self.cfg.rules;
        if let Some(exe) = add {
            self.rule = v.iter().position(|r| r.exe.eq_ignore_ascii_case(&exe)).unwrap_or_else(|| { v.push(crate::regras::Rule { exe, ..Default::default() }); v.len() - 1 });
            self.name.clear();
        }
        ui.horizontal_wrapped(|ui| for (i, r) in v.iter().enumerate() { ui.selectable_value(&mut self.rule, i, &r.exe); });
        if v.is_empty() { ui.weak(tr("Nenhum perfil ainda. Exemplo: um jogo com a barra escondida e o tema Vulcão.")); }
        let Some(r) = v.get_mut(self.rule) else { return };
        ui.separator();
        let mut gone = false;
        ui.horizontal(|ui| { tick(ui, &mut r.on, RichText::new(with("Usar com {}", &r.exe)).strong()); gone = ui.button(tr("Excluir perfil")).clicked(); });
        ui.add_enabled_ui(r.on, |ui| {
            let list = tema::list(&self.paths);
            let now = if r.theme.is_empty() { tr("O de sempre") } else { tr(&r.theme) }.to_string();
            egui::ComboBox::from_label(tr("Tema")).width(190.0).selected_text(now).show_ui(ui, |ui| {
                ui.selectable_value(&mut r.theme, String::new(), tr("O de sempre"));
                for n in tema::READY.iter().map(|r| r.0).chain(list.iter().map(String::as_str)) { ui.selectable_value(&mut r.theme, n.into(), tr(n)); }
            });
            egui::ComboBox::from_label(tr("Barra nova")).width(190.0).selected_text(tr(crate::regras::BARS[r.bar as usize % 3])).show_ui(ui, |ui| for (i, n) in crate::regras::BARS.iter().enumerate() { ui.selectable_value(&mut r.bar, i as u8, tr(n)); });
            tick(ui, &mut r.still, tr("Desligar a camada viva nas janelas"));
            tick(ui, &mut r.bare, tr("Esconder os widgets"));
            tick(ui, &mut r.shown, tr("Valer também quando ele só está aberto na tela"));
        });
        if gone { v.remove(self.rule); self.rule = self.rule.saturating_sub(1); }
    }
    fn new_bar(&mut self, ui: &mut Ui) {
        // Cada aba mostra uma parte.
        let tab = self.fresh.tab;
        let show = |n: u8| tab == n;
        if tab == 0 { return self.bar_items(ui); }
        if tab == 5 { return self.bar_apps(ui); }
        let b = &mut self.cfg.desk.bar;
        if show(1) {
        section(ui, tr("Lugar"), true, |ui| {
            ui.horizontal(|ui| { ui.radio_value(&mut b.top, true, tr("Em cima")); ui.radio_value(&mut b.top, false, tr("Embaixo")); });
            tick(ui, &mut b.hide_original, tr("Recolher a barra do WinRust")).on_hover_text(tr("Ela não aparece nem ao encostar o mouse na beirada, e volta ao normal quando você desliga a barra nova"));
            tick(ui, &mut b.reserve, tr("Janelas não ficam embaixo da barra"));
            let mut fit = b.width == 0;
            if tick(ui, &mut fit, tr("Do tamanho do conteúdo")).changed() { b.width = if fit { 0 } else { 100 }; }
            if !fit { ui.add(Slider::new(&mut b.width, 30..=100).suffix("%").text(tr("Largura mínima"))).on_hover_text(tr("A barra cresce quando o conteúdo não cabe")); }
            num(ui, &mut b.height, 28.0..=96.0, " px", tr("Altura"));
            num(ui, &mut b.gap, 0.0..=40.0, " px", tr("Distância da beirada"));
            num(ui, &mut b.padding, 0.0..=60.0, " px", tr("Margem interna"));
            num(ui, &mut b.spacing, 2.0..=40.0, " px", tr("Espaço entre módulos"));
        });
        section(ui, tr("Apps e texto"), false, |ui| {
            num(ui, &mut b.icon, 14.0..=72.0, " px", tr("Tamanho dos ícones"));
            num(ui, &mut b.zoom, 1.0..=2.0, "x", tr("Crescer perto do mouse"));
            num(ui, &mut b.tray_icon, 12.0..=40.0, " px", tr("Ícones da bandeja"));
            tick(ui, &mut b.tray_open, tr("Ícones da bandeja sempre à mostra na barra")).on_hover_text(tr("Shift + botão direito guarda um ícone atrás da seta ou o traz de volta."));
            egui::ComboBox::from_label(tr("Marca do app aberto")).width(150.0).selected_text(tr(MARKERS[b.marker as usize % MARKERS.len()])).show_ui(ui, |ui| for (i, n) in MARKERS.iter().enumerate() { ui.selectable_value(&mut b.marker, i as u8, tr(n)); });
            num(ui, &mut b.font_size, 8.0..=28.0, " px", tr("Tamanho do texto"));
            tick(ui, &mut b.bold, tr("Texto em negrito"));
            tick(ui, &mut b.seconds, tr("Segundos no relógio"));
            tick(ui, &mut b.h12, tr("Relógio de 12 horas"));
            tick(ui, &mut b.graphs, tr("Gráficos de CPU, GPU e memória"));
        });
        }
        let k = &mut self.cfg.desk.peek;
        if show(3) { section(ui, tr("Prévia das janelas"), false, |ui| {
            tick(ui, &mut k.on, tr("Mostrar as janelas do app ao passar o mouse"));
            ui.label(tr("Clique na miniatura para trazer a janela. O botão do meio ou o X fecham."));
            ui.add(Slider::new(&mut k.delay, 0..=1500).suffix(" ms").text(tr("Espera para abrir")));
            num(ui, &mut k.width, 120.0..=480.0, " px", tr("Largura da miniatura"));
            tick(ui, &mut k.title, tr("Ícone e título"));
            tick(ui, &mut k.close, tr("Botão de fechar"));
            num(ui, &mut k.font_size, 9.0..=20.0, " px", tr("Tamanho do título"));
            tick(ui, &mut k.same, tr("Usar o mesmo vidro da barra"));
            if !k.same { ui.push_id("previa", |ui| skin_ui(ui, &mut k.skin, &mut self.clip)); }
        }); }
        if show(2) { skin_ui(ui, &mut self.cfg.desk.bar.skin, &mut self.clip); }
    }
    /// Volta a barra e as previas ao que vem no app, sem ligar nem desligar; da para desfazer.
    fn bar_reset(&mut self, ui: &mut Ui) {
        let d = &mut self.cfg.desk;
        let new = (Bar { on: d.bar.on, ..Default::default() }, Peek::default());
        let words = [tr("Voltar a barra ao padrão"), tr("Módulos, lugar, tamanho, vidro e prévias voltam a ser como vieram no app"), tr("A barra já está no padrão do app"), tr("Traz de volta a barra que você tinha montado"), tr("A barra voltou ao padrão.")];
        match reset_row(ui, d.bar != new.0 || d.peek != new.1, self.undo.is_some(), words) {
            Some(true) => self.undo = Some((std::mem::replace(&mut d.bar, new.0), std::mem::replace(&mut d.peek, new.1))),
            Some(false) => if let Some((bar, peek)) = self.undo.take() { (d.bar, d.peek) = (Bar { on: d.bar.on, ..bar }, peek); },
            None => {}
        }
    }
    /// O menu Iniciar de fabrica. Os apps fixados e os mais usados nao mudam.
    fn menu_reset(&mut self, ui: &mut Ui) {
        let m = &mut self.cfg.desk.menu;
        let new = Menu { on: m.on, ..Default::default() };
        let words = [tr("Voltar o menu ao padrão"), tr("Conteúdo, tamanho, vidro e a tecla Windows voltam a ser como vieram no app. Os apps fixados continuam"), tr("O menu já está no padrão do app"), tr("Traz de volta o menu que você tinha montado"), tr("O menu voltou ao padrão.")];
        match reset_row(ui, *m != new, self.undo_menu.is_some(), words) {
            Some(true) => self.undo_menu = Some(std::mem::replace(m, new)),
            Some(false) => if let Some(old) = self.undo_menu.take() { *m = Menu { on: m.on, ..old }; },
            None => {}
        }
    }
    /// Os widgets de fabrica, no lugar inicial. As notas escritas ficam como estao: o texto e da pessoa.
    fn pieces_reset(&mut self, ui: &mut Ui) {
        let base = Desk::default();
        let notes: Vec<Piece> = self.cfg.desk.pieces.iter().filter(|p| p.kind == Kind::Notas && !p.text.trim().is_empty()).cloned().collect();
        let mut ids = (1..).filter(|i| notes.iter().all(|n| n.id != *i));
        let mut new: Vec<Piece> = base.pieces.into_iter().map(|p| Piece { id: ids.next().unwrap_or(0), ..p }).collect();
        new.extend(notes.iter().cloned());
        let d = &self.cfg.desk;
        let moved = |s: &State| s.pos.keys().any(|k| new.iter().any(|p| p.id == *k) && notes.iter().all(|n| n.id != *k));
        let changed = d.pieces != new || (d.locked, d.snap) != (base.locked, base.snap) || moved(&self.paths.load_state());
        let words = [tr("Voltar os widgets ao padrão"), tr("Voltam os três widgets do começo, no lugar inicial. Suas notas escritas e a cidade continuam"), tr("Os widgets já estão no padrão do app"), tr("Traz de volta os widgets que você tinha montado"), tr("Os widgets voltaram ao padrão.")];
        let Some(reset) = reset_row(ui, changed, self.undo_pieces.is_some(), words) else { return };
        // As posicoes primeiro: se nao der para gravar, nada muda.
        let mut s = self.paths.load_state();
        let pos = s.pos.clone();
        if reset { s.pos.retain(|k, _| notes.iter().any(|n| n.id == *k)); } else if let Some(u) = &self.undo_pieces { s.pos = u.3.clone(); }
        if let Err(e) = self.paths.save_state(&s) { self.note = (false, e); return; }
        let d = &mut self.cfg.desk;
        if reset {
            self.undo_pieces = Some((std::mem::replace(&mut d.pieces, new), d.locked, d.snap, pos));
            (d.locked, d.snap) = (base.locked, base.snap);
        } else if let Some(u) = self.undo_pieces.take() { (d.pieces, d.locked, d.snap) = (u.0, u.1, u.2); }
        self.piece = 0;
    }
    /// A central: como ver os widgets da barra, e o que vai dentro dela.
    /// Veste um tema, guardando o visual de antes.
    fn wear(&mut self, f: impl FnOnce(&Paths, &mut Config) -> Res<()>, ok: &str) {
        let mut c = self.cfg.clone();
        let r = f(&self.paths, &mut c).and_then(|_| tema::keep(&self.paths, &self.cfg));
        if r.is_ok() {
            if !self.term_too { c.terminal = self.cfg.terminal.clone(); }
            self.cfg = c;
            if self.term_too { self.apply(); if !self.note.0 { return; } }
        }
        self.done(r, ok);
    }
    fn import(&mut self, f: &std::path::Path) {
        self.shelf.tab = 1;
        match tema::import(&self.paths, f) { Ok(n) => self.note = (true, with("Tema {} recebido: clique nele para usar", &n)), Err(e) => self.note = (false, e) }
    }
    fn themes(&mut self, ui: &mut Ui) {
        ui.label(tr("Um clique troca as cores e os efeitos da barra, do menu, da central, dos widgets e das bordas. Lugares, tamanhos e módulos ficam como estão."));
        let tab = self.shelf.tab;
        let mut pick: Option<String> = None;
        if tab == 0 { ui.horizontal_wrapped(|ui| for (n, d) in tema::READY {
            let p = tema::ready(n).unwrap();
            if card(ui, tr(n), p.bg, p.fg, p.accent, &p.style.colors).on_hover_text(tr(d)).clicked() { pick = Some(n.into()); }
        }); }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(tema::can_undo(&self.paths), egui::Button::new(tr("Voltar ao visual anterior"))).clicked() {
                let mut c = self.cfg.clone();
                let r = tema::undo(&self.paths, &mut c);
                if r.is_ok() { if !self.term_too { c.terminal = self.cfg.terminal.clone(); } self.cfg = c; if self.term_too { self.apply(); } }
                self.done(r, tr("Visual anterior de volta"));
            }
            if tab == 0 && ui.button(tr("Cores de uma imagem…")).on_hover_text(tr("Monta um tema com as cores principais de uma foto ou papel de parede")).clicked() {
                if let Some(f) = ask_file(false, tr("Imagens"), "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp", "") { self.wear(|_, c| { tema::of_image(&f)?.on(c); Ok(()) }, tr("Tema feito com as cores da imagem")); }
            }
            tick(ui, &mut self.term_too, tr("Trocar também as cores do terminal"));
        });
        if tab == 2 { return self.gallery(ui); }
        ui.separator();
        let list = tema::list(&self.paths);
        if tab == 1 {
        ui.horizontal(|ui| {
            ui.add(line(&mut self.name).hint_text(vitrine::hint(tr("Nome do tema"))).margin(Margin::symmetric(10, 6)).desired_width(190.0));
            if ui.button(tr("Salvar o visual de agora")).clicked() { let r = tema::save(&self.paths, &self.name, &tema::Theme::of(&self.cfg)); self.done(r, tr("Tema salvo")); }
            if ui.button(tr("Receber um arquivo…")).on_hover_text(tr("Ou solte o arquivo .glasstotal nesta janela")).clicked() { if let Some(f) = ask_file(false, tr("Tema do Glass Total"), "*.glasstotal", "") { self.import(f.as_ref()); } }
        });
        if list.is_empty() { ui.weak(tr("Nenhum tema salvo ainda.")); }
        for n in &list {
            ui.horizontal(|ui| {
                if ui.button(tr("Usar")).clicked() { pick = Some(n.clone()); }
                if ui.button(tr("Mandar…")).on_hover_text(tr("Grava um arquivo para mandar a alguém. Leva só o visual: nada da sua cidade, notas ou apps")).clicked() {
                    if let Some(f) = ask_file(true, tr("Tema do Glass Total"), "*.glasstotal", n) { let r = tema::load(&self.paths, n).and_then(|t| tema::write(f.as_ref(), &t)); self.done(r, tr("Arquivo do tema gravado")); }
                }
                if ui.button(tr("Excluir")).clicked() { let r = tema::delete(&self.paths, n); self.done(r, tr("Tema excluído")); }
                ui.label(n);
            });
        }
        }
        if let Some(n) = pick { self.wear(|p, c| tema::wear(p, &n, c), &with("Tema {} em uso", tr(&n))); }
        if tab != 0 { return; }
        let a = &mut self.cfg.auto;
        let was = (a.on, a.day.clone(), a.night.clone(), a.from, a.to);
        tick(ui, &mut a.on, RichText::new(tr("Trocar sozinho de dia e de noite")).strong());
        ui.add_enabled_ui(a.on, |ui| for (label, name, at) in [(tr("De dia"), &mut a.day, &mut a.from), (tr("De noite"), &mut a.night, &mut a.to)] {
            ui.horizontal(|ui| {
                ui.add_sized([70.0, 20.0], egui::Label::new(label));
                egui::ComboBox::from_id_salt(label).width(150.0).selected_text(tr(name).to_string()).show_ui(ui, |ui| for n in tema::READY.iter().map(|r| r.0).chain(list.iter().map(String::as_str)) { ui.selectable_value(name, n.into(), tr(n)); });
                ui.add(Slider::new(at, 0..=1425).step_by(15.0).custom_formatter(|v, _| format!("{:02}:{:02}", v as u32 / 60, v as u32 % 60)).text(tr("a partir de")));
            });
        });
        // Mudou a escolha: vale ja, sem esperar a virada.
        if was != (a.on, a.day.clone(), a.night.clone(), a.from, a.to) { a.now = None; }
        ui.weak(tr("Se você mudar algo à mão, a mudança fica até a próxima virada. O terminal não troca sozinho."));
    }
    /// Os ajustes rapidos da barra e o botao de desfazer.
    fn handy_ui(&mut self, ui: &mut Ui) {
        let h = &mut self.cfg.desk.handy;
        tick(ui, &mut h.undo, tr("Mostrar o botão Desfazer")).on_hover_text(tr("Aparece por 5 segundos ao desafixar um app, desfazer um grupo ou apagar uma cópia."));
        tick(ui, &mut h.quick, tr("Ajustes rápidos no botão direito da barra")).on_hover_text(tr("Clique com o botão direito em uma parte vazia da barra. Desligado, abre este painel."));
        if !h.quick { return; }
        ui.label(tr("O que aparece nos ajustes rápidos"));
        let (mut act, count) = (None, h.items.len());
        for (i, q) in h.items.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ui.add_enabled(i > 0, egui::Button::new("⏶")).on_hover_text(tr("Antes")).clicked() { act = Some((i, 0)); }
                if ui.add_enabled(i + 1 < count, egui::Button::new("⏷")).on_hover_text(tr("Depois")).clicked() { act = Some((i, 1)); }
                if ui.button("✖").on_hover_text(tr("Tirar")).clicked() { act = Some((i, 2)); }
                ui.label(QUICKS.iter().find(|x| x.0 == *q).map_or("", |x| tr(x.1)));
            });
        }
        match act { Some((i, 0)) => h.items.swap(i, i - 1), Some((i, 1)) => h.items.swap(i, i + 1), Some((i, _)) => { h.items.remove(i); } None => {} }
        let left: Vec<_> = QUICKS.iter().filter(|q| !h.items.contains(&q.0)).collect();
        if !left.is_empty() { egui::ComboBox::from_id_salt("rapido").width(200.0).selected_text(tr("Incluir")).show_ui(ui, |ui| for q in left { if ui.selectable_label(false, tr(q.1)).clicked() { h.items.push(q.0); } }); }
    }
    fn hub(&mut self, ui: &mut Ui) {
        let d = &mut self.cfg.desk;
        ui.label(tr("Um ícone na barra abre todos os widgets juntos, em blocos de vidro."));
        ui.strong(tr("Como você prefere?"));
        let now = d.way();
        for (w, name, hint) in [(Way::Hub, tr("Tudo na central"), tr("A barra fica limpa: só o ícone da central e o relógio")), (Way::Apart, tr("Separados na barra"), tr("Cada item na barra, como antes. Sem o ícone da central")), (Way::Both, tr("Os dois"), tr("Os itens continuam na barra, e o ícone da central também"))] {
            let on = now == w;
            let b = egui::Button::new(RichText::new(name).strong()).min_size(egui::vec2(170.0, 34.0)).fill(if on { fade(OWN, 90) } else { dull() }).stroke(Stroke::new(1.5_f32, if on { col(OWN) } else { Color32::from_white_alpha(60) }));
            ui.horizontal(|ui| { if ui.add(b).clicked() { d.set_way(w); } ui.label(hint); });
        }
        if !d.bar.on { ui.weak(tr("O ícone aparece quando a barra nova estiver ligada.")); }
        // De fabrica, sem mexer no que esta guardado da barra.
        let h = &mut d.hub;
        let new = Hub { before: h.before.clone(), ..Default::default() };
        let words = [tr("Voltar a central ao padrão"), tr("Blocos, tamanho e vidro voltam a ser como vieram no app. A barra não muda"), tr("A central já está no padrão do app"), tr("Traz de volta a central que você tinha montado"), tr("A central voltou ao padrão.")];
        match reset_row(ui, *h != new, self.undo_hub.is_some(), words) {
            Some(true) => self.undo_hub = Some(std::mem::replace(h, new)),
            Some(false) => if let Some(old) = self.undo_hub.take() { *h = Hub { before: h.before.clone(), ..old }; },
            None => {}
        }
        ui.label(tr("Na própria central, o botão pequeno embaixo reorganiza os blocos, e o botão direito muda o tamanho. Volume e brilho abrem os detalhes com dois cliques."));
        section(ui, tr("Blocos"), true, |ui| {
            let mut act = None;
            let count = h.tiles.len();
            for (i, t) in h.tiles.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ui.add_enabled(i > 0, egui::Button::new("⏶")).on_hover_text(tr("Antes")).clicked() { act = Some((i, 0)); }
                    if ui.add_enabled(i + 1 < count, egui::Button::new("⏷")).on_hover_text(tr("Depois")).clicked() { act = Some((i, 1)); }
                    if ui.button("✖").on_hover_text(tr("Tirar")).clicked() { act = Some((i, 2)); }
                    egui::ComboBox::from_id_salt(("tamanho", i)).width(100.0).selected_text(tr(SIZES[t.size as usize % 4])).show_ui(ui, |ui| for (n, s) in SIZES.iter().enumerate() { ui.selectable_value(&mut t.size, n as u8, tr(s)); });
                    ui.label(BLOCKS.iter().find(|b| b.0 == t.what).map_or("", |b| tr(b.1)));
                });
            }
            match act { Some((i, 0)) => h.tiles.swap(i, i - 1), Some((i, 1)) => h.tiles.swap(i, i + 1), Some((i, _)) => { h.tiles.remove(i); } None => {} }
            let left: Vec<_> = BLOCKS.iter().filter(|b| h.tiles.iter().all(|t| t.what != b.0)).collect();
            if !left.is_empty() { egui::ComboBox::from_id_salt("bloco").width(200.0).selected_text(tr("Incluir")).show_ui(ui, |ui| for b in left { if ui.selectable_label(false, tr(b.1)).clicked() { h.tiles.push(Tile { what: b.0, size: 0 }); } }); }
        });
        section(ui, tr("Tamanho"), true, |ui| {
            ui.add(Slider::new(&mut h.cols, 3..=6).text(tr("Colunas")));
            num(ui, &mut h.cell, 56.0..=140.0, " px", tr("Tamanho dos blocos"));
            num(ui, &mut h.gap, 0.0..=30.0, " px", tr("Espaço entre os blocos"));
            num(ui, &mut h.round, 0.0..=70.0, " px", tr("Cantos dos blocos"));
            ui.add(Slider::new(&mut h.tint, 0.0..=0.5).max_decimals(2).text(tr("Destaque dos blocos")));
            tick(ui, &mut h.free, tr("Arrastar os blocos sem apertar o botão de reorganizar"));
            tick(ui, &mut h.motion, tr("Abrir e mudar de lugar com movimento"));
            tick(ui, &mut h.same, tr("Usar o mesmo vidro da barra"));
        });
        let f = &mut d.focus;
        section(ui, tr("Modo foco"), true, |ui| {
            ui.label(tr("Um cronômetro na central ou na barra. Para tê-lo na barra, inclua Modo foco nos módulos."));
            ui.add(Slider::new(&mut f.minutes, 1..=180).suffix(" min").text(tr("Duração")));
            tick(ui, &mut f.quiet, tr("Barra discreta enquanto o tempo corre"));
            tick(ui, &mut f.sound, tr("Tocar um som no fim"));
            tick(ui, &mut f.pill, tr("Mostrar o tempo na barra recolhida")).on_hover_text(tr("Com o mouse em cima, aparecem os botões de pausar, somar 5 minutos e parar."));
            tick(ui, &mut f.mute, tr("Guardar os avisos até o foco acabar")).on_hover_text(tr("Liga também o Não incomodar do Windows, e volta ao que estava no fim."));
            tick(ui, &mut f.cycle, tr("Alternar foco e pausa sozinho"));
            ui.add_enabled_ui(f.cycle, |ui| {
                ui.add(Slider::new(&mut f.pause, 1..=60).suffix(" min").text(tr("Duração da pausa")));
                ui.add(Slider::new(&mut f.rounds, 1..=12).text(tr("Quantas vezes focar")));
            });
        });
        let c = &mut d.clips;
        section(ui, tr("Área de transferência"), true, |ui| {
            ui.label(tr("Guarda os últimos textos e imagens copiados, só neste PC. O que fica depois de reiniciar é cifrado para o seu usuário. O que os gerenciadores de senha marcam como privado fica de fora."));
            tick(ui, &mut c.on, RichText::new(tr("Ligar o histórico")).strong());
            ui.add_enabled_ui(c.on, |ui| {
                ui.add(Slider::new(&mut c.max, 5..=100).text(tr("Quantos guardar, fora os fixados")));
                tick(ui, &mut c.images, tr("Guardar imagens também"));
                tick(ui, &mut c.keep, tr("Guardar também ao reiniciar")).on_hover_text(tr("Desligado, só o que você fixar continua depois de reiniciar."));
                let r = ui.add(Slider::new(&mut c.days, 0..=90).custom_formatter(|v, _| match v as u32 { 0 => tr("nunca").into(), 1 => tr("1 dia").into(), n => with("{} dias", &n.to_string()) }).text(tr("Apagar depois de")));
                painel::mark(ui, r.rect, tr("Apagar depois de"));
                r.on_hover_text(tr("Vale para as cópias que você não fixou."));
                tick(ui, &mut c.paste, tr("Colar direto ao escolher"));
                tick(ui, &mut c.key, tr("Abrir com Windows + Alt + V"));
            });
        });
        let n = &mut d.notices;
        section(ui, tr("Notificações"), true, |ui| {
            ui.label(tr("Mostra os avisos dos programas em um cartão. Eles são lidos do Windows, ficam só na memória e não saem deste PC."));
            tick(ui, &mut n.on, RichText::new(tr("Ligar as notificações")).strong());
            ui.add_enabled_ui(n.on, |ui| tick(ui, &mut n.key, tr("Abrir com Windows + Alt + N")));
        });
        if !h.same { ui.push_id("central", |ui| skin_ui(ui, &mut h.skin, &mut self.clip)); }
    }
    fn start_menu(&mut self, ui: &mut Ui) {
        self.menu_reset(ui);
        let m = &mut self.cfg.desk.menu;
        ui.label(tr("Digite para buscar, use as setas e Enter para abrir. O botão direito em um app fixa ou tira do menu. O menu precisa da barra nova ligada."));
        tick(ui, &mut m.key, tr("A tecla Windows também abre este menu")).on_hover_text(tr("Atalhos como Windows + E continuam iguais. Em tela cheia, a tecla só continua com o WinRust se a barra dele não estiver recolhida"));
        section(ui, tr("Conteúdo"), true, |ui| {
            tick(ui, &mut m.frequent, tr("Mais usados"));
            tick(ui, &mut m.all, tr("Todos os apps"));
            tick(ui, &mut m.name, tr("Nome da conta"));
            tick(ui, &mut m.settings, tr("Botão de configurações"));
            tick(ui, &mut m.power, tr("Bloquear, suspender, sair, reiniciar e desligar"));
        });
        section(ui, tr("O que a busca acha"), true, |ui| {
            pick(ui, &mut m.look, tr("Resultados"), &LOOKS);
            tick(ui, &mut m.apps, "Apps");
            tick(ui, &mut m.sums, tr("Contas")).on_hover_text(tr("Digite 15% de 200 ou 1.250 x 3. Enter copia o resultado."));
            tick(ui, &mut m.commands, tr("Comandos")).on_hover_text(tr("Digite desligar, lixeira ou captura. Comece com > para rodar um comando do Windows, como > ipconfig. O que desliga ou pode apagar pede confirmação."));
            tick(ui, &mut m.files, tr("Arquivos")).on_hover_text(tr("Procura pelo nome em Área de Trabalho, Documentos, Downloads, Imagens, Músicas e Vídeos. Os nomes ficam só na memória deste PC. O botão direito em um arquivo abre a pasta dele."));
            ui.add_enabled_ui(m.files, |ui| {
                ui.add(Slider::new(&mut m.files_max, 1..=30).text(tr("Quantos arquivos mostrar")));
                tick(ui, &mut m.tidy, tr("Pular arquivos gerados por projetos")).on_hover_text(tr("Fica de fora o que as ferramentas de programação criam, como as pastas target e node_modules. O seu código continua aparecendo."));
                let mut gone = None;
                for (n, f) in m.folders.iter_mut().enumerate() { ui.horizontal(|ui| { ui.add(line(f).hint_text(r"D:\Projetos").desired_width(320.0)); if ui.button(tr("Tirar")).clicked() { gone = Some(n); } }); }
                if let Some(n) = gone { m.folders.remove(n); }
                if ui.button(tr("Procurar em mais uma pasta")).clicked() { m.folders.push(String::new()); }
            });
        });
        section(ui, tr("Tamanho"), true, |ui| {
            num(ui, &mut m.width, 380.0..=1200.0, " px", tr("Largura"));
            num(ui, &mut m.height, 360.0..=1100.0, " px", tr("Altura"));
            ui.add(Slider::new(&mut m.cols, 3..=10).text(tr("Colunas")));
            num(ui, &mut m.icon, 24.0..=80.0, " px", tr("Ícones"));
            num(ui, &mut m.font_size, 10.0..=22.0, " px", tr("Tamanho do texto"));
        });
        skin_ui(ui, &mut m.skin, &mut self.clip);
    }
    fn lyrics_ui(&mut self, ui: &mut Ui) {
        tick(ui, &mut self.cfg.desk.lyrics, RichText::new(tr("Buscar a letra da música na internet")).strong());
        ui.weak(tr("Ligado, o nome da música e do artista são enviados ao serviço gratuito LRCLIB. Desligado, nada é enviado."));
    }
    fn swap(&mut self, ui: &mut Ui) {
        let s = &mut self.cfg.desk.swap;
        section(ui, tr("Como aparece"), true, |ui| {
            pick(ui, &mut s.look, tr("Disposição"), &SWAPS);
            if s.look < 2 { num(ui, &mut s.width, 140.0..=480.0, " px", tr("Largura de cada janela")); }
            num(ui, &mut s.font_size, 10.0..=20.0, " px", tr("Tamanho do texto"));
            ui.add(Slider::new(&mut s.delay, 0..=600).suffix(" ms").text(tr("Espera para aparecer"))).on_hover_text(tr("Solto antes disso, ele troca de janela sem mostrar nada."));
        });
        section(ui, tr("Janelas"), true, |ui| {
            tick(ui, &mut s.here, tr("Só as do monitor em uso"));
            tick(ui, &mut s.mouse, tr("Abrir no monitor do mouse"));
            tick(ui, &mut s.full, tr("Usar também com jogos e vídeos em tela cheia"));
        });
        ui.weak(tr("Tab ou setas escolhem, Delete fecha a janela, Esc cancela. O mouse também vale: clique traz, botão do meio fecha."));
        ui.weak(tr("Com um programa de administrador na frente, o Windows não entrega as teclas ao mod, e aparece o Alt + Tab comum."));
        tick(ui, &mut s.same, tr("Mesmo visual da barra"));
        if !s.same { skin_ui(ui, &mut s.skin, &mut self.clip); }
    }
    fn osd(&mut self, ui: &mut Ui) {
        let o = &mut self.cfg.desk.osd;
        section(ui, tr("O que avisa"), true, |ui| {
            tick(ui, &mut o.volume, tr("Volume do PC e do tocador"));
            tick(ui, &mut o.light, tr("Brilho da tela"));
            tick(ui, &mut o.music, tr("Música nova"));
            tick(ui, &mut o.pill, tr("Com a barra recolhida, mostrar na cápsula"));
            if o.pill { tick(ui, &mut o.files, tr("Download pronto, com a barra recolhida")); }
            tick(ui, &mut o.full, tr("Mostrar por cima de jogos e vídeos em tela cheia"));
        });
        section(ui, tr("Lugar e tamanho"), true, |ui| {
            pick(ui, &mut o.place, tr("Lugar na tela"), &PLACES);
            tick(ui, &mut o.tall, tr("Régua em pé"));
            ui.add(Slider::new(&mut o.scale, 0.6..=2.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)).custom_parser(|s| s.trim().trim_end_matches('%').parse::<f64>().ok().map(|v| v / 100.0)).text(tr("Tamanho")));
            num(ui, &mut o.secs, 0.5..=6.0, " s", tr("Tempo na tela"));
        });
        ui.weak(tr("A roda do mouse em cima do aviso muda o valor, e um clique abre os detalhes."));
        tick(ui, &mut o.same, tr("Mesmo visual da barra"));
        if !o.same { skin_ui(ui, &mut o.skin, &mut self.clip); }
    }
    fn play(&mut self, ui: &mut Ui) {
        let m = &mut self.cfg.desk.play;
        ui.label(tr("Clique na música da barra para abrir o cartão: arraste o andamento, mude o volume só do tocador e clique na capa para abrir o programa."));
        section(ui, tr("Na barra"), true, |ui| {
            pick(ui, &mut m.look, tr("Mostrar"), &PLAYS);
            if m.look == 0 { num(ui, &mut m.wide, 80.0..=420.0, " px", tr("Maior largura do nome")); }
            tick(ui, &mut m.line, tr("Linha do andamento"));
            tick(ui, &mut m.wheel, tr("A roda do mouse muda o volume do tocador"));
            let mut hide = m.hide > 0;
            if tick(ui, &mut hide, tr("Sumir quando a música fica parada")).changed() { m.hide = if hide { 30 } else { 0 }; }
            if m.hide > 0 { ui.add(Slider::new(&mut m.hide, 5..=600).suffix(" s").text(tr("Depois de"))); }
        });
        section(ui, tr("Cores da capa"), true, |ui| {
            tick(ui, &mut m.color, tr("Usar a cor da capa na música"));
            tick(ui, &mut m.all, tr("Usar as cores da capa na barra, no menu e nos widgets enquanto toca"));
        });
        section(ui, tr("Tocador"), true, |ui| {
            ui.horizontal(|ui| { ui.add(line(&mut m.first).desired_width(180.0)); ui.label(tr("Tocador preferido")); });
            ui.weak(tr("Se dois tocarem ao mesmo tempo, vale este. Vazio: o que o Windows escolher."));
            tick(ui, &mut m.keys, tr("Atalhos: Windows + Alt + P toca e pausa, Windows + Alt + Page Up e Page Down mudam o volume do tocador"));
        });
        section(ui, tr("Letra da música"), true, |ui| self.lyrics_ui(ui));
    }
    fn wall(&mut self, ui: &mut Ui) {
        let w = &mut self.cfg.desk.wall;
        ui.horizontal(|ui| for (i, n) in STYLES.iter().enumerate() {
            let on = w.stage == (i == 1);
            let b = egui::Button::new(RichText::new(tr(n)).size(16.0).strong().color(if on { Color32::WHITE } else { ui.visuals().text_color() }));
            if ui.add(if on { b.fill(col(OWN)) } else { b }.min_size(egui::vec2(190.0, 40.0))).clicked() { w.stage = i == 1; }
        });
        ui.weak(tr("Cada estilo guarda os próprios ajustes: troque quando quiser, sem perder nada."));
        section(ui, tr("Videoclipe"), true, |ui| {
            tick(ui, &mut w.clip, tr("Mostrar o videoclipe do Spotify"));
            if w.clip {
                ui.add(Slider::new(&mut w.clip_dim, 0..=100).text(tr("Escurecer")));
                ui.add(Slider::new(&mut w.clip_tint, 0..=100).text(tr("Cor da capa no vídeo")));
                ui.add(Slider::new(&mut w.clip_smoke, 0..=100).text(tr("Fumaça nas bordas")));
                ui.add(Slider::new(&mut w.clip_zoom, 0..=40).suffix("%").text(tr("Aproximar clipes protegidos")));
            }
            ui.weak(tr("O clipe inteiro, ao vivo e no tempo da música, quando ela tem vídeo. O Spotify precisa estar aberto; pode ser minimizado. Sem clipe, fica o desenho."));
            ui.weak(tr("Se o clipe tem faixas pretas, ele é aproximado sozinho para preencher a tela. Alguns clipes são protegidos e não dá para medir as faixas: se elas aparecerem, use Aproximar clipes protegidos (25% serve para a maioria)."));
            ui.weak(tr("Para a imagem ficar nítida, o miniplayer do Spotify abre na beira da tela e volta ao normal quando você desliga. Nada é gravado nem enviado."));
        });
        section(ui, tr("Desenho"), true, |ui| {
            pick(ui, if w.stage { &mut w.sky } else { &mut w.look }, tr("Desenho"), &WALLS);
            ui.add(Slider::new(&mut w.speed, 0.0..=3.0).max_decimals(2).text(tr("Velocidade")));
            ui.add(Slider::new(&mut w.strength, 0.2..=1.6).max_decimals(2).text(tr("Intensidade")));
            tick(ui, &mut w.music, tr("Mexer com a música"));
        });
        section(ui, tr("Cores"), true, |ui| {
            tick(ui, &mut w.cover, tr("Cores da capa enquanto toca"));
            tick(ui, &mut w.own, tr("Cores próprias, e não as do tema"));
            if w.own { for (i, c) in w.colors.iter_mut().enumerate() { color(ui, c, &with("Cor {}", &(i + 1).to_string())); } color(ui, &mut w.bg, tr("Cor do fundo")); }
        });
        if w.stage {
            section(ui, tr("Palco da música"), true, |ui| {
                pick(ui, &mut w.words, tr("Mostrar em destaque"), &WORDS);
                if w.words > 0 {
                    ui.horizontal(|ui| { ui.add(line(&mut w.title).char_limit(60).desired_width(260.0)); ui.label(tr("Texto grande")); });
                    ui.horizontal(|ui| { ui.add(line(&mut w.band).char_limit(80).desired_width(260.0)); ui.label(tr("Texto da faixa")); });
                    ui.weak(tr("A música continua no cartão. Com o texto da faixa vazio, ela mostra o artista e a música."));
                }
                pick(ui, &mut w.letters, tr("Letras do nome"), &LETTERS);
                pick(ui, &mut w.face, tr("Fonte do nome"), &FACES);
                tick(ui, &mut w.ring, tr("Artista e álbum girando em volta"));
                tick(ui, &mut w.orbs, tr("Esferas"));
                tick(ui, &mut w.card, tr("Cartão com os botões"));
                tick(ui, &mut w.clock, tr("Relógio e data"));
                ui.add(Slider::new(&mut w.scale, 0.5..=1.3).max_decimals(2).text(tr("Tamanho")));
                ui.weak(tr("O cartão usa o vidro, a borda, as cores e a fonte da sua barra. Os botões funcionam direto na área de trabalho."));
            });
        } else {
            section(ui, tr("Tocador no fundo"), true, |ui| {
                tick(ui, &mut w.player, tr("Mostrar a capa, o nome e o andamento"));
                if w.player || w.look == 5 {
                    pick(ui, &mut w.spot, tr("Lugar na tela"), &PLACES);
                    ui.add(Slider::new(&mut w.size, 0.6..=2.5).max_decimals(2).text(tr("Tamanho")));
                }
            });
        }
        section(ui, tr("Economia"), true, |ui| {
            ui.add(Slider::new(&mut w.fps, 10..=60).text(tr("Quadros por segundo")));
            tick(ui, &mut w.saver, tr("Parar na bateria"));
            ui.weak(tr("Ele para sozinho em cada monitor coberto por uma janela, um jogo ou um vídeo em tela cheia."));
        });
    }
    fn shots(&mut self, ui: &mut Ui) {
        let s = &mut self.cfg.desk.shots;
        ui.label(tr("Congela a tela onde está o mouse. Arraste para escolher a parte ou clique em uma janela, marque por cima e copie ou salve."));
        if ui.add(egui::Button::new(RichText::new(tr("Capturar agora")).size(16.0).strong().color(Color32::WHITE)).fill(col(OWN)).min_size(egui::vec2(190.0, 40.0))).clicked() { crate::mesa::shoot(); }
        ui.horizontal(|ui| {
            if ui.button(tr("Copiar texto da tela")).clicked() { crate::mesa::spawn(&["--recortar", "texto"]); }
            if ui.button(tr("Gravar a tela")).clicked() { crate::mesa::spawn(&["--recortar", "gravar"]); }
        });
        tick(ui, &mut s.key, tr("Capturar com Windows + Alt + S"));
        tick(ui, &mut s.text, tr("Copiar texto com Windows + Alt + O"));
        ui.weak(tr("O atalho vale com a barra nova, os widgets, as áreas ou a camada ligados."));
        ui.horizontal(|ui| {
            ui.add(line(&mut s.folder).hint_text(crate::recorte::folder("").to_string_lossy()).desired_width(360.0));
            ui.label(tr("Pasta das capturas"));
        });
        ui.weak(tr("O que você copia da captura entra na área de transferência, e no histórico se ele estiver ligado. Para ter um botão, inclua Captura de tela na barra ou na central."));
        ui.weak(tr("O texto da imagem é lido pelo próprio Windows, neste PC. Nada é enviado."));
        let r = &mut self.cfg.desk.rec;
        section(ui, tr("Gravar a tela"), true, |ui| {
            tick(ui, &mut r.key, tr("Gravar com Windows + Alt + F; o mesmo atalho para e salva"));
            tick(ui, &mut r.count, tr("Contar 3, 2, 1 antes"));
            tick(ui, &mut r.cursor, tr("Mostrar o mouse"));
            tick(ui, &mut r.sound, tr("Vídeo com o som do PC"));
            ui.add(Slider::new(&mut r.fps, 10..=60).text(tr("Vídeo: quadros por segundo")));
            ui.add(Slider::new(&mut r.gif, 5..=20).text(tr("GIF: quadros por segundo")));
            ui.add(Slider::new(&mut r.gif_wide, 240..=1600).suffix(" px").text(tr("GIF: maior largura")));
            ui.weak(tr("O microfone não é gravado. Os arquivos ficam na pasta das capturas."));
        });
    }
    fn zones(&mut self, ui: &mut Ui) {
        use crate::areas::{self, Map, HOLD, READY};
        let z = &mut self.cfg.desk.zones;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_label(tr("Mostrar as áreas ao arrastar")).width(170.0).selected_text(tr(HOLD[z.hold as usize % 3])).show_ui(ui, |ui| for (i, n) in HOLD.iter().enumerate() { ui.selectable_value(&mut z.hold, i as u8, tr(n)); });
        });
        tick(ui, &mut z.keys, tr("Windows + Alt + 1 a 9 leva a janela em uso para a área"));
        num(ui, &mut z.gap, 0.0..=40.0, " px", tr("Espaço entre as janelas"));
        let (mon, pick, from) = &mut self.zone;
        ui.horizontal_wrapped(|ui| {
            let was = mon.clone();
            ui.selectable_value(mon, String::new(), tr("Todos os monitores"));
            for (n, m) in self.mons.iter().enumerate() { let t = with("Monitor {}", &(n + 1).to_string()); ui.selectable_value(mon, m.1.clone(), if m.2 { format!("{t} ({})", tr("principal")) } else { t }); }
            if was != *mon { (*pick, *from) = (None, None); }
        });
        let own = z.maps.iter().position(|m| m.mon == *mon);
        if own.is_none() { ui.weak(tr("Este monitor usa as áreas de todos. Ao desenhar ou escolher aqui, ele ganha as dele.")); }
        let old = z.parts(mon).to_vec();
        let (mut parts, mut back) = (old.clone(), false);
        ui.horizontal_wrapped(|ui| {
            for (n, v) in READY { if ui.button(tr(n)).clicked() { parts = v.to_vec(); *pick = None; } }
            if ui.button(tr("Limpar")).clicked() { parts.clear(); *pick = None; }
            if pick.is_some_and(|i| i < parts.len()) && ui.button(tr("Excluir a área escolhida")).clicked() { parts.remove(pick.take().unwrap()); }
            if !mon.is_empty() && own.is_some() && ui.button(tr("Voltar às de todos")).clicked() { back = true; }
        });
        if back { z.maps.retain(|m| m.mon != *mon); *pick = None; return; }
        let shape = crate::mesa::shape(self.mons.iter().find(|m| if mon.is_empty() { m.2 } else { m.1 == *mon }).map_or(0, |m| m.0));
        let size = if shape > 1.0 { egui::vec2(480.0, 480.0 / shape) } else { egui::vec2(300.0 * shape, 300.0) };
        let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect_filled(r, 8.0, Color32::from_rgb(34, 31, 48));
        // Uma grade de 24 por 24: as bordas de areas vizinhas se encontram.
        let snap = |q: egui::Pos2| egui::pos2((((q.x - r.left()) / r.width()).clamp(0.0, 1.0) * 24.0).round() / 24.0, (((q.y - r.top()) / r.height()).clamp(0.0, 1.0) * 24.0).round() / 24.0);
        let put = |x: &areas::Part| Rect::from_min_size(r.min + egui::vec2(x[0] * r.width(), x[1] * r.height()), egui::vec2(x[2] * r.width(), x[3] * r.height())).shrink(2.0);
        for (n, x) in parts.iter().enumerate() {
            let on = *pick == Some(n);
            p.rect_filled(put(x), 6.0, fade(OWN, if on { 75 } else { 38 }));
            p.rect_stroke(put(x), 6.0, Stroke::new(if on { 2.0_f32 } else { 1.0 }, if on { Color32::WHITE } else { col(OWN) }), egui::StrokeKind::Inside);
            p.text(put(x).center(), Align2::CENTER_CENTER, (n + 1).to_string(), FontId::proportional(18.0), Color32::WHITE);
        }
        let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or(r.min);
        if resp.drag_started() { *from = Some(snap(ui.input(|i| i.pointer.press_origin()).unwrap_or(at))); }
        if let Some(f) = *from {
            let n = Rect::from_two_pos(f, snap(at));
            let x = [n.min.x, n.min.y, n.width(), n.height()];
            p.rect_filled(put(&x), 6.0, Color32::from_white_alpha(70));
            if resp.drag_stopped() { if x[2] > 0.06 && x[3] > 0.06 && parts.len() < 24 { parts.push(x); *pick = Some(parts.len() - 1); } *from = None; }
        }
        if resp.clicked() { *pick = parts.iter().enumerate().filter(|x| put(x.1).contains(at)).min_by(|a, b| (a.1[2] * a.1[3]).total_cmp(&(b.1[2] * b.1[3]))).map(|x| x.0); }
        ui.weak(tr("Arraste no desenho para criar uma área; clique em uma para escolher. Elas podem se cobrir: vale a menor sob o mouse."));
        if parts != old { match z.maps.iter_mut().find(|m| m.mon == *mon) { Some(m) => m.parts = parts, None => z.maps.push(Map { mon: mon.clone(), parts }) } }
        ui.separator();
        ui.strong(tr("Arranjos de janelas"));
        ui.label(tr("Guarda onde cada janela está agora, para voltar tudo com um clique. Também na barra, com o módulo Arranjos de janelas."));
        ui.horizontal(|ui| {
            ui.add(line(&mut self.name).hint_text(tr("Nome do arranjo")).desired_width(200.0));
            if ui.button(tr("Guardar como está agora")).clicked() && !self.name.trim().is_empty() {
                let (name, seats) = (self.name.trim().to_string(), areas::take());
                match z.sets.iter_mut().find(|s| s.name.eq_ignore_ascii_case(&name)) { Some(s) => s.seats = seats, None => z.sets.push(areas::Set { name, seats }) }
                self.name.clear();
            }
        });
        tick(ui, &mut z.open, tr("Ao usar, abrir os programas que estiverem fechados"));
        let mut gone = None;
        for (n, s) in z.sets.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.button(tr("Usar")).clicked() { areas::restore(s, z.open); }
                if ui.button(tr("Excluir")).clicked() { gone = Some(n); }
                ui.label(&s.name);
                ui.weak(if s.seats.len() == 1 { tr("1 janela").to_string() } else { with("{} janelas", &s.seats.len().to_string()) });
            });
        }
        if let Some(n) = gone { z.sets.remove(n); }
    }
    fn city_ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let mut t = self.city.clone().unwrap_or_else(|| self.cfg.desk.city.clone());
            let r = ui.add(line(&mut t).hint_text(tr("Nome da cidade")).desired_width(200.0));
            if r.has_focus() { self.city = Some(t.clone()); }
            // So ao terminar: cada nome vira uma consulta.
            if r.lost_focus() { self.cfg.desk.city = t.trim().into(); self.city = None; }
            ui.label(tr("Cidade do clima"));
        });
        ui.weak(tr("O nome da cidade é enviado ao serviço gratuito Open-Meteo. Sem cidade, nada é enviado."));
    }
    fn pieces(&mut self, ui: &mut Ui) {
        self.pieces_reset(ui);
        ui.horizontal(|ui| {
            tick(ui, &mut self.cfg.desk.locked, tr("Travar no lugar"));
            ui.add(Slider::new(&mut self.cfg.desk.snap, 1..=80).suffix(" px").text(tr("Grade ao arrastar")));
        });
        let mut add = None;
        ui.horizontal_wrapped(|ui| {
            for (i, p) in self.cfg.desk.pieces.iter().enumerate() { ui.push_id(i, |ui| ui.selectable_value(&mut self.piece, i, p.kind.label())); }
            egui::ComboBox::from_id_salt("novo widget").width(150.0).selected_text(tr("Incluir widget")).show_ui(ui, |ui| for (k, n) in KINDS { if ui.selectable_label(false, tr(n)).clicked() { add = Some(k); } });
        });
        let d = &mut self.cfg.desk;
        if let Some(kind) = add {
            let id = d.pieces.iter().map(|p| p.id).max().unwrap_or(0) + 1;
            let skin = d.pieces.get(self.piece).map_or(Piece::default().skin, |p| p.skin.clone());
            let when = [dados::now().year + 1, 1, 1, 0, 0];
            d.pieces.push(Piece { id, kind, skin, when, ..Default::default() });
            self.piece = d.pieces.len() - 1;
        }
        let Some(p) = d.pieces.get_mut(self.piece) else { ui.weak(tr("Inclua um widget para começar.")); return };
        ui.separator();
        let (mut gone, mut home, mut all) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            tick(ui, &mut p.on, tr("Mostrar este"));
            home = ui.button(tr("Voltar ao lugar inicial")).clicked();
            all = ui.button(tr("Usar este vidro em todos")).clicked();
            gone = ui.button(tr("Excluir")).clicked();
        });
        let (id, kind) = (p.id, p.kind);
        section(ui, tr("Tamanho e conteúdo"), true, |ui| {
            num(ui, &mut p.scale, 0.4..=3.0, "x", tr("Tamanho"));
            num(ui, &mut p.wide, 0.6..=2.5, "x", tr("Largura"));
            num(ui, &mut p.tall, 0.6..=2.5, "x", tr("Altura"));
            if matches!(kind, Kind::Relogio | Kind::Ponteiros) { tick(ui, &mut p.seconds, tr("Mostrar segundos")); }
            if kind == Kind::Tarefas {
                num(ui, &mut p.text_size, 9.0..=30.0, " px", tr("Tamanho do texto"));
                ui.add(lines(&mut p.text).hint_text(tr("Uma tarefa por linha")).desired_rows(6).desired_width(420.0));
                ui.weak(tr("No widget, clique em uma tarefa para marcar como feita."));
            }
            if kind == Kind::Contagem {
                ui.add(line(&mut p.text).hint_text(tr("O que vai acontecer")).desired_width(240.0));
                ui.horizontal(|ui| {
                    let last = dados::month_days(p.when[0], p.when[1]);
                    for (n, (v, r, t)) in p.when.iter_mut().zip([(2000..=2200, "Ano"), (1..=12, "Mês"), (1..=last, "Dia"), (0..=23, "Hora"), (0..=59, "Minuto")]).map(|(v, r)| (v, r.0, r.1)).enumerate() { let _ = n; ui.label(tr(t)); ui.add(egui::DragValue::new(v).range(r).speed(0.1)); }
                });
            }
            if kind == Kind::Fotos {
                ui.horizontal(|ui| {
                    if ui.button(tr("Escolher a pasta…")).on_hover_text(tr("Escolha qualquer foto da pasta: todas as que estiverem nela entram")).clicked() {
                        if let Some(d) = ask_file(false, tr("Imagens"), "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp", "").and_then(|f| Some(std::path::Path::new(&f).parent()?.to_string_lossy().into_owned())) { p.folder = d; }
                    }
                    ui.label(if p.folder.is_empty() { tr("Nenhuma pasta escolhida") } else { &p.folder });
                });
                ui.add(Slider::new(&mut p.every, 5..=3600).logarithmic(true).suffix(" s").text(tr("Trocar a cada")));
                ui.weak(tr("Um clique no widget passa para a próxima foto."));
            }
            if kind == Kind::Letra { num(ui, &mut p.text_size, 9.0..=30.0, " px", tr("Tamanho do texto")); }
            if kind == Kind::Notas {
                num(ui, &mut p.text_size, 9.0..=40.0, " px", tr("Tamanho do texto"));
                ui.add(lines(&mut p.text).hint_text(tr("Escreva aqui")).desired_rows(6).desired_width(420.0));
            }
        });
        skin_ui(ui, &mut p.skin, &mut self.clip);
        if all { let s = d.pieces[self.piece].skin.clone(); for p in &mut d.pieces { p.skin = s.clone(); } }
        if gone { d.pieces.remove(self.piece); self.piece = self.piece.saturating_sub(1); }
        if home || gone { let mut s = self.paths.load_state(); s.pos.remove(&id); let r = self.paths.save_state(&s); if r.is_err() { self.done(r, ""); } }
        if kind == Kind::Clima { self.city_ui(ui); }
        if kind == Kind::Letra { self.lyrics_ui(ui); }
    }
    /// Ha algo que a pessoa vai querer saber: uma versao nova ou um erro anotado.
    fn news(&mut self, ui: &mut Ui) {
        if let Some(f) = self.help.status.found.as_ref().filter(|f| crate::atualiza::newer(&f.version, crate::atualiza::VERSION)) {
            ui.horizontal(|ui| { ui.strong(with("A versão {} está pronta", &f.version)); if ui.button(tr("Ver")).clicked() { self.page = Page::Help; } });
        }
        if self.help.broke {
            ui.horizontal(|ui| {
                ui.strong(tr("O Glass Total teve um erro há pouco."));
                if ui.button(tr("Relatar")).clicked() { self.page = Page::Help; }
                if ui.button(tr("Dispensar")).clicked() { crate::relato::seen(&self.paths); self.help.broke = false; }
            });
        }
    }
    fn run_task(&mut self, ui: &Ui, t: Task, say: &'static str, f: impl FnOnce(&Paths) -> Res<()> + Send + 'static) {
        self.help.busy = Some(say);
        let (p, end, ctx) = (self.paths.clone(), self.help.end.clone(), ui.ctx().clone());
        std::thread::spawn(move || { let r = f(&p); *end.lock().unwrap() = Some((t, r)); ctx.request_repaint(); });
    }
    /// O que mudou no disco, e o fim do que corria em outra linha.
    fn help_step(&mut self, ctx: &egui::Context) {
        let end = self.help.end.lock().unwrap().take();
        if self.help.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) || end.is_some() {
            self.help.looked = Some(Instant::now());
            (self.help.status, self.help.broke) = (crate::atualiza::status(&self.paths), crate::relato::fresh(&self.paths));
        }
        let Some((t, r)) = end else { return };
        self.help.busy = None;
        match (t, &r) {
            (Task::Install, Ok(())) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            (Task::Look, Ok(())) if self.help.status.found.is_some() => self.note.1.clear(),
            (Task::Look, _) => self.done(r, tr("Você já tem a versão mais nova")),
            (Task::Send, _) => { if r.is_ok() { crate::relato::seen(&self.paths); self.help.sent = true; } self.done(r, tr("Relato enviado. Obrigado!")); }
            (Task::Install, _) => self.done(r, ""),
        }
    }
    fn help(&mut self, ui: &mut Ui) {
        ui.heading(tr("Atualizações"));
        ui.label(with("Versão instalada: {}", crate::atualiza::VERSION));
        let s = self.help.status.clone();
        if let Some(l) = &s.last {
            if l.why.is_empty() { ui.label(with("Atualizado a partir da versão {}", &l.from)); }
            else { ui.label(format!("{} {}", with("A versão {} não funcionou aqui, e a anterior voltou com os seus ajustes.", &l.version), l.why)); }
        }
        let b = ui.button(tr("O que há de novo"));
        painel::mark(ui, b.rect, tr("O que há de novo"));
        if b.clicked() { self.fresh.news = Some(novidades::Look::new(&self.paths)); }
        if !self.help.can.0 { ui.weak(tr("Esta versão ainda não tem de onde baixar atualizações.")); }
        else if !self.help.installed { ui.weak(tr("Esta cópia não está instalada. Instale o Glass Total para receber as atualizações.")); }
        ui.add_enabled_ui(self.help.can.0 && self.help.installed, |ui| {
            pick(ui, &mut self.cfg.update.mode, tr("Quando sair uma versão nova"), &UPDATES);
            ui.weak(tr(match self.cfg.update.mode { 0 => "A troca acontece quando você entra no Windows, ou com o PC parado há 10 minutos.", 1 => "O Windows mostra um aviso, e você instala por aqui.", _ => "Nada é procurado na internet. Você ainda pode procurar por aqui." }));
            ui.weak(tr("Seus ajustes ficam como estão. Se a versão nova não funcionar, a atual volta sozinha."));
            let new = s.found.as_ref().filter(|f| crate::atualiza::newer(&f.version, crate::atualiza::VERSION));
            if let Some(f) = new { ui.strong(with("A versão {} está pronta", &f.version)); if !f.text().is_empty() { ui.label(f.text()); } }
            ui.add_enabled_ui(self.help.busy.is_none(), |ui| ui.horizontal(|ui| {
                if new.is_some() && ui.button(RichText::new(tr("Instalar agora")).strong()).on_hover_text(tr("O painel fecha e abre de novo, e a barra pisca por alguns segundos")).clicked() {
                    self.save_layer();
                    self.run_task(ui, Task::Install, "Baixando e conferindo…", |p| { crate::atualiza::download(p)?; crate::atualiza::go(p, true) });
                }
                if ui.button(tr("Procurar agora")).clicked() { self.run_task(ui, Task::Look, "Procurando…", |p| crate::atualiza::check(p).map(|_| ())); }
            }));
        });
        ui.separator();
        ui.heading(tr("Relatar um problema"));
        ui.weak(tr("Nada é enviado sozinho. Você lê o texto inteiro antes, e pode mudar ou apagar o que quiser."));
        let mut back = false;
        if let Some(t) = &mut self.help.text {
            ui.strong(tr("O relato é exatamente este texto:"));
            egui::ScrollArea::vertical().id_salt("relato").max_height(260.0).show(ui, |ui| ui.add(lines(t).desired_width(f32::INFINITY).desired_rows(10).char_limit(crate::relato::MAX)));
            let t = t.clone();
            ui.horizontal(|ui| {
                if self.help.can.1 && ui.add_enabled(self.help.busy.is_none() && !self.help.sent, egui::Button::new(RichText::new(tr("Enviar")).strong())).clicked() { let t = t.clone(); self.run_task(ui, Task::Send, "Enviando…", move |_| crate::relato::send(&t)); }
                if ui.button(tr("Copiar o texto")).clicked() { ui.ctx().copy_text(t.clone()); self.note = (true, tr("Texto copiado").into()); }
                if ui.button(tr("Salvar em um arquivo…")).clicked() { if let Some(f) = ask_file(true, tr("Texto"), "*.txt", "glass-total-relato.txt") { let r = apply::atomic_bytes(std::path::Path::new(&f), t.as_bytes()); if r.is_ok() { crate::relato::seen(&self.paths); } self.done(r, tr("Relato salvo")); } }
                back = ui.button(tr("Voltar")).clicked();
            });
            if !self.help.can.1 { ui.weak(tr("O envio direto ainda não está ligado nesta versão. Copie o texto ou salve em um arquivo para mandar a quem faz o programa.")); }
        } else {
            let d = &mut self.help.draft;
            ui.add(lines(&mut d.what).hint_text(RichText::new(tr("O que aconteceu? O que você estava fazendo?")).color(Color32::from_rgb(150, 146, 170))).desired_width(f32::INFINITY).desired_rows(4).char_limit(8000));
            ui.horizontal(|ui| { ui.add(line(&mut d.contact).hint_text(RichText::new(tr("E-mail ou outro contato")).color(Color32::from_rgb(150, 146, 170))).desired_width(260.0).char_limit(200)); ui.label(tr("Só se você quiser resposta")); });
            tick(ui, &mut d.pc, tr("Incluir a versão do Windows, a placa de vídeo e o tamanho dos monitores"));
            tick(ui, &mut d.setup, tr("Incluir quais recursos estão ligados"));
            tick(ui, &mut d.log, tr("Incluir os erros que o programa anotou"));
            ui.weak(tr("Ficam de fora o seu nome, a cidade, as notas, os apps e as músicas."));
            if ui.add_enabled(!d.what.trim().is_empty(), egui::Button::new(RichText::new(tr("Revisar o relato")).strong())).clicked() { self.help.text = Some(crate::relato::text(&self.paths, &self.cfg, &self.help.draft)); self.help.sent = false; }
        }
        if back { if self.help.sent { self.help.draft = Default::default(); } self.help.text = None; }
        if let Some(b) = self.help.busy { ui.horizontal(|ui| { ui.spinner(); ui.label(tr(b)); }); }
    }
    fn done(&mut self, r: Res<()>, ok: &str) { self.note = match r { Ok(()) => (true, ok.into()), Err(e) => (false, e) }; }
    /// Os ajustes mudaram fora daqui (um bloco arrastado na central): acompanha, para nao gravar por cima com os antigos.
    fn follow(&mut self) {
        if self.seen.1.elapsed() < Duration::from_millis(400) { return; }
        let now = stamp(&self.paths);
        if now == self.seen.0 { self.seen.1 = Instant::now(); return; }
        // Sem o arquivo nao ha o que acompanhar: o padrao de fabrica nao pode entrar no lugar dos ajustes.
        if self.paths.config_file().is_file() { if let Ok(c) = self.paths.load_config() { self.take(c); } }
        self.seen = (now, Instant::now());
    }
    /// O que veio de fora entra; o que ainda nao foi gravado aqui fica.
    fn take(&mut self, disk: Config) {
        let was = self.cfg.lang;
        self.cfg = crate::config::merge(&self.saved, &self.cfg, &disk);
        self.saved = disk;
        // Ler do disco troca o idioma dos textos para o de la; na guia, vale o que esta sendo escolhido nela.
        if let Some(g) = &self.fresh.tour { idioma::set(g.lang); } else if self.cfg.lang != was { self.spoke(); } else { idioma::set(was); }
    }
    /// So a camada: o que esta sendo mexido no terminal espera o "Aplicar".
    fn save_layer(&mut self) {
        let on = |c: &Config| (c.layer.on, c.desk.bar.on, c.desk.pieces_on, c.desk.zones.on, c.desk.wall.on, c.week.on);
        let turned = on(&self.cfg) != on(&self.saved);
        let spoke = self.cfg.lang != self.saved.lang;
        // Outro processo pode ter gravado ha um instante: primeiro junta o que e de la.
        let turn = self.paths.turn();
        if self.paths.config_file().is_file() && stamp(&self.paths) != self.seen.0 { if let Ok(c) = self.paths.load_config() { self.take(c); } }
        self.saved = Config { terminal: self.saved.terminal.clone(), ..self.cfg.clone() };
        let mut r = self.paths.save_config(&self.saved);
        drop(turn);
        self.seen = (stamp(&self.paths), Instant::now());
        if spoke && r.is_ok() { r = crate::install::sync(&self.paths); }
        if turned && r.is_ok() { if self.cfg.alive() { r = motor::start(&self.paths) } else { motor::stop(&self.paths) } }
        match r { Err(e) => self.note = (false, e), Ok(()) if turned => self.note = (true, tr("Pronto").into()), _ => {} }
    }
    fn apply(&mut self) {
        self.save_layer();
        self.saved = self.cfg.clone(); // tambem no erro: o modo ao vivo nao insiste sozinho
        let r = apply::apply(&self.paths, &self.cfg);
        self.done(r, tr("Terminal atualizado"));
    }
    fn restore(&mut self) {
        self.live = false;
        (self.cfg.layer.on, self.cfg.desk.bar.on, self.cfg.desk.pieces_on, self.cfg.desk.zones.on, self.cfg.desk.wall.on, self.cfg.week.on) = (false, false, false, false, false, false);
        self.save_layer();
        let r = self.paths.hide_original(false).and_then(|_| if self.paths.has_backup() { apply::restore(&self.paths) } else { Ok(()) });
        self.done(r, tr("Tudo voltou ao original"));
    }
    fn style(&self) -> &Style {
        let l = &self.cfg.layer;
        match self.page {
            Page::Active => &l.active.style, Page::Others => &l.others.style,
            Page::TermLayer | Page::Terminal | Page::TermProfiles => &l.terminal.style,
            Page::Apps => l.apps.get(self.app).map_or(&l.active.style, |a| &a.style),
            _ => &l.bar.style,
        }
    }

    fn preview(&mut self, ui: &mut Ui) {
        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), match self.page { Page::Hub => 330.0, Page::Themes => 240.0, Page::Wall => 330.0, Page::Play => 230.0, Page::Swap => 250.0, _ => 180.0 }), Sense::hover());
        let p = ui.painter_at(r);
        painel::backdrop(ui, r, &self.cfg, self.t0.elapsed().as_secs_f32());
        if self.page == Page::Wall { return self.preview_wall(ui, r); }
        if matches!(self.page, Page::Swap | Page::Osd | Page::Play | Page::NewBar | Page::Hub | Page::Themes | Page::Menu | Page::Pieces) { return self.preview_desk(ui, r, resp); }
        let bar = matches!(self.page, Page::Home | Page::Bar | Page::Profiles);
        let term = matches!(self.page, Page::TermLayer | Page::Terminal | Page::TermProfiles);
        let body = Rect::from_center_size(r.center(), if bar { egui::vec2((r.width() * 0.75).min(560.0), 44.0) } else { egui::vec2((r.width() * 0.62).min(460.0), 116.0) });
        let auto = if bar { 13.0 } else { 8.0 };
        let s = self.style().clone();
        let round = if s.radius < 0.0 { auto } else { s.radius }.min(body.height() / 2.0);
        if bar {
            p.rect_filled(body, round, Color32::from_rgba_unmultiplied(14, 14, 24, 170));
            for i in 0..8 { p.rect_filled(Rect::from_center_size(egui::pos2(body.left() + 30.0 + i as f32 * 36.0, body.center().y), egui::vec2(22.0, 22.0)), 6.0, Color32::from_white_alpha(if i == 0 { 210 } else { 90 })); }
            p.text(egui::pos2(body.right() - 18.0, body.center().y), Align2::RIGHT_CENTER, "12:34", FontId::proportional(14.0), Color32::WHITE);
        } else if term {
            let t = &self.cfg.terminal;
            let over = self.shells.get(self.shell).filter(|_| self.page == Page::TermProfiles).and_then(|s| t.profiles.get(&s.0)).filter(|c| c.on);
            let (bg, fg, cur, op) = over.map_or((t.bg, t.fg, t.cursor, t.opacity), |c| (c.bg, c.fg, c.cursor, c.opacity));
            p.rect_filled(body, round, fade(bg, op.max(8)));
            p.rect_filled(body.with_max_y(body.top() + 24.0), CornerRadius { nw: round as u8, ne: round as u8, sw: 0, se: 0 }, fade(bg, t.tab_opacity));
            let at = body.min + egui::vec2(16.0, 34.0);
            let f = FontId::monospace(12.0);
            p.text(at, Align2::LEFT_TOP, "PS C:\\> git status", f.clone(), col(fg));
            p.text(at + egui::vec2(0.0, 19.0), Align2::LEFT_TOP, tr("novo:  vidro.rs"), f.clone(), col(t.ansi[2]));
            p.text(at + egui::vec2(0.0, 38.0), Align2::LEFT_TOP, tr("erro:  nenhum"), f, col(t.ansi[1]));
            p.rect_filled(Rect::from_min_size(at + egui::vec2(0.0, 57.0), egui::vec2(2.0, 13.0)), 0.0, col(cur));
        } else {
            p.rect_filled(body, round, Color32::from_rgb(30, 31, 42));
            p.circle_filled(body.min + egui::vec2(18.0, 16.0), 5.0, Color32::from_white_alpha(120));
            for (i, w) in [0.6, 0.85, 0.4].into_iter().enumerate() {
                p.rect_filled(Rect::from_min_size(body.min + egui::vec2(18.0, 38.0 + i as f32 * 20.0), egui::vec2(body.width() * w * 0.9, 8.0)), 4.0, Color32::from_white_alpha(45));
            }
        }
        let k = ui.ctx().pixels_per_point();
        if self.wait(ui) { return; }
        let Some(art) = self.art.get_or_insert_with(|| Offscreen::new().ok()) else { p.text(r.center_bottom(), Align2::CENTER_BOTTOM, tr("Prévia indisponível nesta placa de vídeo"), FontId::proportional(12.0), Color32::WHITE); return };
        let (w, h) = ((r.width() * k) as u32, (r.height() * k) as u32);
        let b = body.translate(-r.min.to_vec2());
        let cur = resp.hover_pos().map(|c| ((c.x - r.left()) * k, (c.y - r.top()) * k));
        let v = gpu::params(&s, [b.left() * k, b.top() * k, b.width() * k, b.height() * k], auto, k, self.t0.elapsed().as_secs_f32(), cur, 1.0);
        if let Ok(rgba) = art.render(w.max(1), h.max(1), &v) {
            let img = egui::ColorImage::from_rgba_premultiplied([w.max(1) as usize, h.max(1) as usize], &rgba);
            match &mut self.tex { Some(t) => t.set(img, TextureOptions::LINEAR), None => self.tex = Some(ui.ctx().load_texture("camada", img, TextureOptions::LINEAR)) }
            if let Some(t) = &self.tex { p.image(t.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE); }
        }
    }

    /// Preparar a placa de video leva 0,2 s: a janela aparece primeiro, e a previa entra logo depois.
    fn wait(&self, ui: &Ui) -> bool {
        let early = self.art.is_none() && ui.ctx().cumulative_pass_nr() < 3;
        if early { ui.ctx().request_repaint(); }
        early
    }
    /// A barra nova e os widgets, com o desenho de verdade e dados de exemplo.
    fn preview_desk(&mut self, ui: &mut Ui, r: Rect, resp: egui::Response) {
        if self.wait(ui) { return; }
        let Some(art) = self.art.get_or_insert_with(|| Offscreen::new().ok()) else { return };
        let (d, ppp, p) = (&self.cfg.desk, ui.ctx().pixels_per_point(), ui.painter_at(r));
        let mut v = View { info: &self.sample.0, now: dados::now(), apps: &self.sample.1, title: tr("Título da janela"), cursor: None, tray: &self.tray, more: None, mon: 0, focus: None, plan: (false, 5), rise: 1.0, hold: None };
        let bar = self.page == Page::NewBar;
        let start = self.page == Page::Menu;
        let hub = matches!(self.page, Page::Hub | Page::Themes);
        // O que o Alt + Tab, os avisos e o cartao da musica mostrariam agora.
        let list = (self.page == Page::Swap).then(|| {
            let all: Vec<crate::troca::One> = self.sample.1.iter().take(5).enumerate().map(|(i, a)| crate::troca::One { win: crate::previa::Win { h: -1 - i as isize, title: a.name.clone(), min: false }, app: a.target.clone(), name: a.name.clone() }).collect();
            let sel = self.t0.elapsed().as_secs() as usize % all.len().max(1);
            let (cards, size) = crate::troca::layout(&d.swap, &vec![1.6; all.len()], sel, (1500.0, 900.0));
            (crate::troca::Trade { all, sel, mon: 0, born: self.t0, shown: true, cards, thumbs: Default::default(), mouse: None }, size)
        });
        let sign = (self.page == Page::Osd).then(|| {
            use crate::sinal::Show;
            let v: Vec<Show> = [(d.osd.volume, Show::Volume), (d.osd.light, Show::Light(v.info.lights.first().map_or(0, |l| l.mon))), (d.osd.music, Show::Music)].into_iter().filter(|x| x.0).map(|x| x.1).collect();
            v.get(self.t0.elapsed().as_secs() as usize / 2 % v.len().max(1)).copied().unwrap_or(Show::Volume)
        });
        let play = self.page == Page::Play;
        if play || sign.is_some() { v.info = &self.sample.0; }
        let (skin, size) = if let Some((_, s)) = &list { (if d.swap.same { &d.bar.skin } else { &d.swap.skin }, *s) } else if let Some(w) = sign { (if d.osd.same { &d.bar.skin } else { &d.osd.skin }, crate::sinal::size(w, d.osd.tall, false)) } else if play { (&d.bar.skin, crate::musica::size(v.info)) } else if hub { (d.hub_skin(), desenho::fly_size(desenho::Tab::Hub, false, &d.hub, v.info)) } else if start { (&d.menu.skin, (d.menu.width, d.menu.height)) } else if bar {
            let Ok(pen) = art.pen() else { return };
            let need = desenho::bar_width(pen, &d.bar, &v);
            (&d.bar.skin, (need, d.bar.height))
        } else { let Some(x) = d.pieces.get(self.piece) else { return }; (&x.skin, x.size()) };
        let k = ((r.width() - 50.0) / size.0).min((r.height() - 40.0) / size.1).min(1.4);
        let body = Rect::from_center_size(r.center(), egui::vec2(size.0 * k, size.1 * k));
        v.cursor = resp.hover_pos().filter(|c| body.contains(*c)).map(|c| ((c.x - body.left()) / k, (c.y - body.top()) / k));
        let (w, h) = (((body.width() * ppp) as u32).max(1), ((body.height() * ppp) as u32).max(1));
        let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let put = |ctx: &egui::Context, slot: &mut Option<TextureHandle>, name: &str, size: (u32, u32), at: Rect, rgba: &[u8]| {
            let img = egui::ColorImage::from_rgba_premultiplied([size.0 as usize, size.1 as usize], rgba);
            match slot { Some(t) => t.set(img, TextureOptions::LINEAR), None => *slot = Some(ctx.load_texture(name, img, TextureOptions::LINEAR)) }
            p.image(slot.as_ref().unwrap().id(), at, whole, Color32::WHITE);
        };
        let piece = d.pieces.get(self.piece);
        if let Ok(rgba) = art.content(w, h, k * ppp, |pen| { if let Some((t, s)) = &list { crate::troca::draw(pen, &d.swap, skin, *s, t, v.cursor); } else if let Some(w) = sign { crate::sinal::draw(pen, &d.osd, skin, w, v.info, false, &Default::default()); } else if play { crate::musica::card(pen, skin, &v, None); } else if hub { crate::central::draw(pen, &d.hub, &Skin { radius: skin.radius.max(if d.hub.same { 28.0 } else { 0.0 }), ..skin.clone() }, &v, d.bar.h12, None, &crate::central::places(&d.hub, v.info).0, None, false); } else if start { desenho::menu(pen, &d.menu, size, &desenho::MenuView { grip: false, mark: 0..0, shift: 0.0, all: Some(&self.start.0), state: &self.start.1, query: "", found: &Default::default(), only: Default::default(), sure: None, sel: usize::MAX, scroll: 0.0, armed: None, caret: false, user: tr("Sua conta"), cursor: v.cursor }); } else if bar { desenho::bar(pen, &d.bar, size.0, &v); } else if let Some(x) = piece { desenho::piece(pen, x, &v); } }) { put(ui.ctx(), &mut self.inside, "conteudo", (w, h), body, &rgba); }
        let (w, h) = (((r.width() * ppp) as u32).max(1), ((r.height() * ppp) as u32).max(1));
        let b = body.translate(-r.min.to_vec2());
        let cur = resp.hover_pos().map(|c| ((c.x - r.left()) * ppp, (c.y - r.top()) * ppp));
        let o = gpu::params(&skin.overlay(), [b.left() * ppp, b.top() * ppp, b.width() * ppp, b.height() * ppp], 0.0, k * ppp, self.t0.elapsed().as_secs_f32(), cur, 1.0);
        if let Ok(rgba) = art.render(w, h, &o) { put(ui.ctx(), &mut self.tex, "camada", (w, h), r, &rgba); }
    }

    fn preview_wall(&mut self, ui: &mut Ui, r: Rect) {
        if self.wall.is_none() { self.wall = crate::fundo::Preview::new().ok(); }
        let b = crate::pulso::bands();
        let size = (((r.width() * ui.ctx().pixels_per_point()) as u32).max(8), ((r.height() * ui.ctx().pixels_per_point()) as u32).max(8));
        let s = if self.cfg.desk.wall.music { [b[0] * 0.6, b[3] * 0.5, b[6] * 0.5] } else { [0.0; 3] };
        let Some(v) = self.wall.as_mut().and_then(|w| w.render(&self.cfg, size, self.t0.elapsed().as_secs_f32(), s).ok()) else { return };
        let img = egui::ColorImage::from_rgba_premultiplied([size.0 as usize, size.1 as usize], &v);
        match &mut self.tex { Some(t) => t.set(img, TextureOptions::LINEAR), None => self.tex = Some(ui.ctx().load_texture("fundo", img, TextureOptions::LINEAR)) }
        ui.painter_at(r).image(self.tex.as_ref().unwrap().id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
    }

    fn slot(ui: &mut Ui, s: &mut Slot, clip: &mut Option<Style>, t: &str) {
        tick(ui, &mut s.on, t);
        ui.add_enabled_ui(s.on, |ui| style_ui(ui, &mut s.style, clip));
    }

    /// O que fica no fim do Inicio. 0: os estilos; 1: pulsar com o som; 2: o desempenho; 3: o modo jogo e a bateria.
    fn extras(&mut self, ui: &mut Ui, which: u8) {
        if which == 3 { return self.saving(ui); }
        let l = &mut self.cfg.layer;
        match which {
            0 => {
                for (n, d) in PRESETS {
                    ui.horizontal(|ui| {
                        if ui.add_sized([130.0, 30.0], egui::Button::new(RichText::new(tr(n)).strong())).clicked() {
                            preset_all(n, l);
                            self.cfg.desk.bar.skin.preset(n);
                            self.cfg.desk.menu.skin.preset(n);
                            self.cfg.desk.peek.skin.preset(n);
                            self.cfg.desk.hub.skin.preset(n);
                            for p in &mut self.cfg.desk.pieces { p.skin.preset(n); }
                        }
                        for k in preset(n).unwrap().colors {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 8.0, col(k));
                        }
                        ui.label(tr(d));
                    });
                }
            }
            1 => {
                let s = &mut l.pulse;
                tick(ui, &mut s.on, RichText::new(tr("Pulsar com o som do PC")).strong());
                ui.add_enabled_ui(s.on, |ui| {
                    part(ui, &mut s.strength, tr("Força da batida"));
                    tick(ui, &mut s.own, tr("Na barra, nos cartões e nos widgets"));
                    tick(ui, &mut s.windows, tr("Nas janelas"));
                });
                ui.weak(tr("O som só é medido na hora: nada é gravado nem enviado. Para ver as ondas, inclua Ondas do som nos módulos da barra."));
            }
            _ => {
                ui.add(Slider::new(&mut l.fps, 15..=165).suffix(tr(" qps")).text(tr("Quadros por segundo")));
                tick(ui, &mut l.pause_fullscreen, tr("Pausar no monitor com jogo ou vídeo em tela cheia"));
                tick(ui, &mut l.maximized, tr("Mostrar também em janelas maximizadas"));
                tick(ui, &mut l.rest, tr("Gastar menos com o PC parado")).on_hover_text(tr("Depois de 1 minuto sem mouse nem teclado, os efeitos passam a 15 quadros por segundo. Ao mexer, voltam na hora."));
            }
        }
    }

    fn page(&mut self, ui: &mut Ui) {
        let l = &mut self.cfg.layer;
        match self.page {
            Page::NewBar => {
                self.new_bar(ui);
                let b = &self.cfg.desk.bar;
                let has = |m: Module| [&b.left, &b.center, &b.right].iter().any(|l| l.contains(&m));
                let (sky, verse) = (has(Module::Clima), has(Module::Letra));
                let here = self.fresh.tab == 0;
                if sky && here { self.city_ui(ui); }
                if verse && here { self.lyrics_ui(ui); }
            }
            Page::Hub => {
                self.hub(ui);
                if self.cfg.desk.hub.tiles.iter().any(|t| t.what == Block::Clima) { self.city_ui(ui); }
            }
            Page::Help => self.help(ui),
            Page::Themes => self.themes(ui),
            Page::Rules => self.rules(ui),
            Page::Zones => self.zones(ui),
            Page::Shots => self.shots(ui),
            Page::Swap => self.swap(ui),
            Page::Osd => self.osd(ui),
            Page::Play => self.play(ui),
            Page::Week => self.week(ui),
            Page::Wall => self.wall(ui),
            Page::Menu => self.start_menu(ui),
            Page::Pieces => self.pieces(ui),
            Page::Home => {
                for part in 0..4 { ui.separator(); self.extras(ui, part); }
            }
            Page::Bar => Self::slot(ui, &mut l.bar, &mut self.clip, tr("Mostrar na barra do WinRust")),
            Page::Active => Self::slot(ui, &mut l.active, &mut self.clip, tr("Mostrar na janela em uso")),
            Page::Others => Self::slot(ui, &mut l.others, &mut self.clip, tr("Mostrar nas janelas que não estão em uso")),
            Page::TermLayer => Self::slot(ui, &mut l.terminal, &mut self.clip, tr("Visual próprio para a janela do Windows Terminal")),
            Page::Apps => {
                ui.label(tr("Dê a um aplicativo um visual só dele, ou desligue a camada nele."));
                ui.horizontal(|ui| {
                    ui.add(line(&mut self.name).hint_text(tr("nome.exe")).desired_width(160.0));
                    let mut add = (ui.button(tr("Adicionar")).clicked() && !self.name.trim().is_empty()).then(|| self.name.trim().to_string());
                    egui::ComboBox::from_id_salt("abertos").width(190.0).selected_text(tr("Escolher entre os abertos")).show_ui(ui, |ui| {
                        for a in &self.apps { if ui.selectable_label(false, a).clicked() { add = Some(a.clone()); } }
                    });
                    if ui.button(tr("Atualizar lista")).clicked() { self.apps = motor::open_apps(); }
                    if let Some(exe) = add {
                        self.app = l.apps.iter().position(|a| a.exe.eq_ignore_ascii_case(&exe)).unwrap_or_else(|| {
                            l.apps.push(AppRule { exe, on: true, style: l.active.style.clone() });
                            l.apps.len() - 1
                        });
                        self.name.clear();
                    }
                });
                ui.horizontal_wrapped(|ui| for (i, a) in l.apps.iter().enumerate() { ui.selectable_value(&mut self.app, i, &a.exe); });
                let mut gone = false;
                if let Some(a) = l.apps.get_mut(self.app) {
                    ui.separator();
                    ui.horizontal(|ui| { tick(ui, &mut a.on, with("Mostrar em {}", &a.exe)); gone = ui.button(tr("Excluir regra")).clicked(); });
                    ui.add_enabled_ui(a.on, |ui| style_ui(ui, &mut a.style, &mut self.clip));
                }
                if gone { l.apps.remove(self.app); self.app = self.app.saturating_sub(1); }
            }
            Page::Terminal => self.terminal(ui),
            Page::TermProfiles => self.term_profiles(ui),
            Page::Profiles => {
                ui.label(tr("Um perfil guarda a camada e o terminal juntos."));
                ui.horizontal(|ui| {
                    ui.add(line(&mut self.name).hint_text(tr("Nome do perfil")).desired_width(220.0));
                    if ui.button(tr("Salvar visual atual")).clicked() { let r = self.paths.save_profile(&self.name, &self.cfg); self.done(r, tr("Perfil salvo")); }
                });
                let list = self.paths.profiles();
                if list.is_empty() { ui.weak(tr("Nenhum perfil salvo ainda.")); }
                for n in list {
                    ui.horizontal(|ui| {
                        if ui.button(tr("Carregar")).clicked() {
                            match self.paths.load_profile(&n) { Ok(v) => { self.cfg = Config { lang: self.cfg.lang, update: self.cfg.update, week: self.cfg.week.clone(), save: self.cfg.save.clone(), ..v }; self.apply(); } Err(e) => self.note = (false, e) }
                        }
                        if ui.button(tr("Excluir")).clicked() { let r = self.paths.delete_profile(&n); self.done(r, tr("Perfil excluído")); }
                        ui.label(&n);
                    });
                }
            }
        }
    }

    fn terminal(&mut self, ui: &mut Ui) {
        let t = &mut self.cfg.terminal;
        if !t.enabled { ui.weak(tr("Ligue a chave no alto da página para ver os ajustes.")); }
        if self.paths.terminals.is_empty() { ui.colored_label(Color32::from_rgb(255, 209, 102), tr("Não encontrei a configuração do Windows Terminal.")); }
        if !t.enabled { return; }
        section(ui, tr("Vidro"), true, |ui| {
            pct(ui, &mut t.opacity, tr("Opacidade do fundo"));
            pct(ui, &mut t.tab_opacity, tr("Opacidade das abas"));
            tick(ui, &mut t.blur, tr("Desfoque acrílico"));
            tick(ui, &mut t.mica, tr("Mica na janela (no lugar do acrílico nas abas)"));
            tick(ui, &mut t.unfocused, tr("Opacidade diferente sem foco"));
            if t.unfocused { pct(ui, &mut t.unfocused_opacity, tr("Opacidade sem foco")); }
        });
        section(ui, tr("Texto e cursor"), true, |ui| {
            ui.horizontal(|ui| { ui.add(line(&mut t.font).desired_width(190.0)); ui.label(tr("Fonte instalada")); });
            ui.add(Slider::new(&mut t.font_size, 6..=32).text(tr("Tamanho")));
            text_choice(ui, &mut t.weight, tr("Peso"), &[("light", tr("Leve")), ("normal", "Normal"), ("medium", tr("Médio")), ("semi-bold", tr("Seminegrito")), ("bold", tr("Negrito"))]);
            num(ui, &mut t.line_height, 0.8..=2.0, "", tr("Altura da linha"));
            text_choice(ui, &mut t.antialias, tr("Suavização"), &[("grayscale", tr("Tons de cinza")), ("cleartype", "ClearType"), ("aliased", tr("Sem suavização"))]);
            text_choice(ui, &mut t.intense, tr("Texto intenso"), &[("bright", tr("Cor clara")), ("bold", tr("Negrito")), ("all", tr("Os dois")), ("none", tr("Igual ao normal"))]);
            text_choice(ui, &mut t.cursor_shape, "Cursor", &[("bar", tr("Barra")), ("filledBox", tr("Bloco")), ("emptyBox", tr("Bloco vazio")), ("underscore", tr("Sublinhado")), ("doubleUnderscore", tr("Sublinhado duplo")), ("vintage", tr("Clássico"))]);
            tick(ui, &mut t.contrast, tr("Corrigir cores difíceis de ler"));
            tick(ui, &mut t.retro, tr("Efeito retrô (CRT)"));
        });
        section(ui, tr("Janela e abas"), false, |ui| {
            ui.add(Slider::new(&mut t.padding, 0..=60).suffix(" px").text(tr("Margem interna")));
            tick(ui, &mut t.scrollbar, tr("Barra de rolagem"));
            tick(ui, &mut t.always_tabs, tr("Mostrar abas mesmo com uma só"));
            text_choice(ui, &mut t.tab_width, tr("Largura das abas"), &[("equal", tr("Iguais")), ("titleLength", tr("Do título")), ("compact", tr("Compactas"))]);
            text_choice(ui, &mut t.launch, tr("Ao abrir"), &[("default", "Normal"), ("maximized", tr("Maximizado")), ("focus", tr("Modo foco")), ("maximizedFocus", tr("Foco maximizado")), ("fullscreen", tr("Tela cheia"))]);
            ui.add(Slider::new(&mut t.cols, 40..=300).text(tr("Colunas ao abrir")));
            ui.add(Slider::new(&mut t.rows, 10..=100).text(tr("Linhas ao abrir")));
            text_choice(ui, &mut t.bell, tr("Aviso sonoro"), &[("audible", tr("Som")), ("window", tr("Piscar a janela")), ("taskbar", tr("Piscar na barra")), ("all", tr("Todos")), ("none", tr("Nenhum"))]);
            maybe_color(ui, &mut t.frame, t.cursor, tr("Cor da moldura"));
        });
        section(ui, tr("Imagem de fundo"), false, |ui| {
            ui.horizontal(|ui| {
                ui.add(line(&mut t.image).hint_text(tr("Arraste uma imagem para cá")).desired_width(320.0));
                if ui.button(tr("Remover")).clicked() { t.image.clear(); }
            });
            pct(ui, &mut t.image_opacity, tr("Opacidade da imagem"));
            text_choice(ui, &mut t.image_fit, tr("Ajuste"), &[("uniformToFill", tr("Preencher")), ("uniform", tr("Caber inteira")), ("fill", tr("Esticar")), ("none", tr("Tamanho original"))]);
            text_choice(ui, &mut t.image_align, tr("Posição"), &[("center", tr("Centro")), ("top", tr("Em cima")), ("bottom", tr("Embaixo")), ("left", tr("Esquerda")), ("right", tr("Direita")),
                ("topLeft", tr("Canto superior esquerdo")), ("topRight", tr("Canto superior direito")), ("bottomLeft", tr("Canto inferior esquerdo")), ("bottomRight", tr("Canto inferior direito"))]);
        });
        section(ui, tr("Cores"), false, |ui| {
            color(ui, &mut t.bg, tr("Fundo"));
            color(ui, &mut t.fg, tr("Texto"));
            color(ui, &mut t.cursor, "Cursor");
            maybe_color(ui, &mut t.selection, t.cursor, tr("Cor da seleção"));
            egui::Grid::new("ansi").num_columns(2).show(ui, |ui| for (i, n) in ANSI_LABELS.iter().enumerate() {
                color(ui, &mut t.ansi[i], tr(n));
                color(ui, &mut t.ansi[i + 8], &with("{} claro", tr(n)));
                ui.end_row();
            });
        });
    }

    fn term_profiles(&mut self, ui: &mut Ui) {
        ui.label(tr("Dê a cada perfil do terminal um visual só dele. O que não estiver aqui segue \"Dentro do terminal\"."));
        ui.horizontal_wrapped(|ui| for (i, s) in self.shells.iter().enumerate() { ui.selectable_value(&mut self.shell, i, &s.1); });
        let Some((id, name)) = self.shells.get(self.shell).cloned() else { ui.weak(tr("Nenhum perfil encontrado.")); return };
        let base = TermProfile::of(&self.cfg.terminal);
        let fit = self.cfg.terminal.profiles.get(&id).cloned().unwrap_or(base);
        let mut c = fit.clone();
        ui.separator();
        tick(ui, &mut c.on, with("Visual próprio para {}", &name));
        ui.add_enabled_ui(c.on, |ui| {
            color(ui, &mut c.bg, tr("Fundo"));
            color(ui, &mut c.fg, tr("Texto"));
            color(ui, &mut c.cursor, tr("Cursor e seleção"));
            maybe_color(ui, &mut c.tab, c.cursor, tr("Cor da aba"));
            pct(ui, &mut c.opacity, tr("Opacidade"));
            tick(ui, &mut c.blur, tr("Desfoque acrílico"));
            ui.add(Slider::new(&mut c.font_size, 6..=32).text(tr("Tamanho do texto")));
            text_choice(ui, &mut c.cursor_shape, tr("Formato do cursor"), &[("bar", tr("Barra")), ("filledBox", tr("Bloco")), ("emptyBox", tr("Bloco vazio")), ("underscore", tr("Sublinhado")), ("doubleUnderscore", tr("Sublinhado duplo")), ("vintage", tr("Clássico"))]);
            tick(ui, &mut c.retro, tr("Efeito retrô (CRT)"));
            ui.horizontal(|ui| { ui.add(line(&mut c.image).hint_text(tr("Caminho da imagem, ou arraste")).desired_width(320.0)); if ui.button(tr("Remover")).clicked() { c.image.clear(); } });
            pct(ui, &mut c.image_opacity, tr("Opacidade da imagem"));
        });
        if c != fit { self.cfg.terminal.profiles.insert(id, c); }
    }

    /// O idioma mudou: os textos de exemplo tambem.
    fn spoke(&mut self) { idioma::set(self.cfg.lang); self.sample = desenho::sample(); self.start = crate::menu::sample(); self.note.1.clear(); }
    /// De quanto em quanto tempo redesenhar: solto enquanto ha alguem mexendo, devagar com o painel parado.
    fn pace(&mut self, ctx: &egui::Context) -> Duration {
        let (now, used) = ctx.input(|i| (i.time, !i.raw.events.is_empty() || i.pointer.any_down()));
        if used { self.fresh.used = now; }
        Duration::from_millis(if now - self.fresh.used < REST { 33 } else { 125 })
    }
    fn frame(&mut self, ctx: &egui::Context) {
        let before = self.cfg.clone();
        if let Some((p, name)) = self.asked.lock().unwrap().take() { if p != self.page { self.page = p; self.name.clear(); } if name == "apps" { self.fresh.tab = 5; } if name == "novidades" && self.fresh.news.is_none() { self.fresh.news = Some(novidades::Look::new(&self.paths)); } }
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            if f.extension().is_some_and(|x| x.eq_ignore_ascii_case(tema::EXT)) { self.page = Page::Themes; self.import(&f); return ctx.request_repaint(); }
            let f = f.to_string_lossy().into_owned();
            let own = self.shells.get(self.shell).filter(|_| self.page == Page::TermProfiles).and_then(|s| self.cfg.terminal.profiles.get_mut(&s.0)).filter(|c| c.on);
            match own { Some(c) => c.image = f, None => { self.cfg.terminal.image = f; self.page = Page::Terminal; } }
        }
        if !self.worn {
            look(ctx);
            painel::dress(ctx);
            titlebar();
            self.worn = true;
        }
        // Nada e gravado enquanto a primeira abertura nao termina.
        let pace = self.pace(ctx);
        if self.fresh.tour.is_some() { self.guide(ctx); return ctx.request_repaint_after(pace); }
        if self.fresh.news.is_some() { self.whats_new(ctx); return ctx.request_repaint_after(pace); }
        self.panel(ctx);
        self.follow();
        self.help_step(ctx);
        // Espera a pausa no movimento do controle antes de gravar.
        if self.cfg != before { self.changed = Instant::now(); }
        let calm = self.changed.elapsed() > Duration::from_millis(150);
        if (self.cfg.layer != self.saved.layer || self.cfg.desk != self.saved.desk || self.cfg.lang != self.saved.lang || self.cfg.auto != self.saved.auto || self.cfg.rules != self.saved.rules || self.cfg.update != self.saved.update || self.cfg.week != self.saved.week || self.cfg.save != self.saved.save) && calm { self.save_layer(); }
        if self.live && self.cfg.terminal != self.saved.terminal && calm { self.apply(); }
        if self.cfg != self.saved { ctx.request_repaint_after(Duration::from_millis(33)); } else if ctx.input(|i| i.focused) { ctx.request_repaint_after(pace); }
    }
}

/// Segundos sem mexer ate as previas andarem devagar.
const REST: f64 = 8.0;
/// A cada ajuste do Windows que muda, a biblioteca das janelas devolve a faixa clara do tema dele: esse aviso nao chega mais a ela.
unsafe fn keep_dark(h: windows::Win32::Foundation::HWND) {
    use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
    use windows::Win32::{Foundation::{HWND, LPARAM, LRESULT, WPARAM}, UI::WindowsAndMessaging::*};
    static NEXT: AtomicIsize = AtomicIsize::new(0);
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_SETTINGCHANGE { return DefWindowProcW(h, m, w, l); }
        CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(NEXT.load(Relaxed)), h, m, w, l)
    }
    if NEXT.load(Relaxed) == 0 {
        NEXT.store(GetWindowLongPtrW(h, GWLP_WNDPROC), Relaxed);
        SetWindowLongPtrW(h, GWLP_WNDPROC, proc as *const () as isize);
    }
    // O Windows 10 so pinta a faixa de novo quando a janela ganha ou perde a vez.
    let on = GetForegroundWindow() == h;
    for v in [!on, on] { DefWindowProcW(h, WM_NCACTIVATE, WPARAM(v as usize), LPARAM(0)); }
}
/// A faixa do titulo na cor do painel. O Windows 10 nao aceita a cor: nele, fica a faixa escura.
fn titlebar() {
    use windows::Win32::{Foundation::{BOOL, HWND, LPARAM}, Graphics::Dwm::*, System::Threading::GetCurrentThreadId, UI::WindowsAndMessaging::{EnumThreadWindows, GetWindowTextW}};
    unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        let mut t = [0u16; 64];
        let n = GetWindowTextW(h, &mut t).max(0) as usize;
        if String::from_utf16_lossy(&t[..n]) == crate::casa::NAME {
            if crate::casa::ten() {
                // O numero do pedido mudou na versao 2004.
                let (on, what) = (BOOL(1), if crate::casa::build() < 19041 { DWMWINDOWATTRIBUTE(19) } else { DWMWA_USE_IMMERSIVE_DARK_MODE });
                let _ = DwmSetWindowAttribute(h, what, &on as *const _ as _, 4);
                keep_dark(h);
            }
            let bgr = |c: Color32| u32::from_le_bytes([c.r(), c.g(), c.b(), 0]);
            for (what, c) in [(DWMWA_CAPTION_COLOR, crate::pincel::BG), (DWMWA_TEXT_COLOR, crate::pincel::INK)] {
                let v = bgr(c);
                let _ = DwmSetWindowAttribute(h, what, &v as *const _ as _, 4);
            }
        }
        true.into()
    }
    unsafe { let _ = EnumThreadWindows(GetCurrentThreadId(), Some(each), LPARAM(0)); }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) { self.frame(ctx); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn o_painel_cabe_em_telas_pequenas() {
        use crate::desenho::area;
        assert_eq!(fits(area(0.0, 0.0, 1920.0, 1040.0)), ([980.0, 740.0], [800.0, 640.0], None), "na tela comum, nada muda");
        let (size, least, at) = fits(area(0.0, 54.0, 1024.0, 714.0));
        let at = at.unwrap();
        assert!(size == [980.0, 674.0] && least == [800.0, 640.0] && at[1] >= 54.0 && at[1] + size[1] + 40.0 <= 768.0, "{size:?} {at:?}");
        let (size, least, _) = fits(area(0.0, 0.0, 800.0, 560.0));
        assert!(size[0] <= 784.0 && size[1] <= 520.0 && least[0] <= size[0] && least[1] <= size[1]);
    }

    #[test]
    fn nenhum_tema_mexe_no_painel() {
        let dir = std::env::temp_dir().join(format!("glass-total-cor-{}", std::process::id()));
        let paths = Paths { winrust: dir.clone(), data: dir.join("d"), terminals: vec![], sandbox: true };
        let ctx = egui::Context::default();
        look(&ctx);
        let mut a = App::new(paths, Config::default());
        a.page = Page::Hub;
        let (side, top) = (206.0, 420.0);
        for _ in 0..30 { step(&mut a, &ctx, vec![]); } // o painel novo entra aos poucos
        a.cfg.desk.hub.tiles.pop();
        let mut seen: Option<String> = None;
        for n in tema::READY.iter().map(|r| r.0) {
            tema::wear(&a.paths, n, &mut a.cfg).unwrap();
            for _ in 0..3 { step(&mut a, &ctx, vec![]); }
            let out = step(&mut a, &ctx, vec![]);
            // O menu do lado e as escolhas da pagina; a previa, que mostra o tema, fica de fora.
            let own: Vec<String> = out.shapes.iter().filter(|s| { let r = s.shape.visual_bounding_rect(); r.max.x <= side || r.min.y > top }).map(|s| match &s.shape { egui::Shape::Rect(r) => format!("{:?} {:?} {:?}", r.rect, r.fill, r.stroke), egui::Shape::Text(t) => format!("{:?} {:?} {:?}", t.pos, t.override_text_color, t.fallback_color), _ => String::new() }).collect();
            let own = own.join("\n");
            assert!(own.len() > 500);
            match &seen { None => seen = Some(own), Some(s) => for (x, y) in s.lines().zip(own.lines()) { assert_eq!(x, y, "{n}"); } }
        }
        let _ = fs::remove_dir_all(dir);
    }

    fn step(a: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(920.0, ctx.data(|d| d.get_temp(egui::Id::new("altura"))).unwrap_or(740.0f32)))), events, ..Default::default() };
        ctx.run(input, |ctx| a.frame(ctx))
    }
    /// Clica no texto, onde quer que ele esteja na tela.
    pub(super) fn click(a: &mut App, ctx: &egui::Context, text: &str) {
        let text = crate::casa::word(text, false).unwrap_or(text); // no app, alguns textos sao outros
        fn find(s: &egui::Shape, text: &str) -> Option<egui::Pos2> {
            match s {
                egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.size() / 2.0),
                egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, text)),
                _ => None,
            }
        }
        let out = step(a, ctx, vec![]);
        let pos = out.shapes.iter().find_map(|s| find(&s.shape, text)).unwrap_or_else(|| panic!("sem \"{text}\" na tela"));
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        step(a, ctx, vec![egui::Event::PointerMoved(pos)]);
        step(a, ctx, vec![button(true)]);
        step(a, ctx, vec![button(false)]);
    }

    #[test]
    fn painel_de_ponta_a_ponta() {
        const TERM: &str = r#"{"profiles":{"list":[{"guid":"{a}","name":"Git Bash"}]}}"#;
        let r = std::env::temp_dir().join(format!("glass-total-ui-{}", std::process::id()));
        let _ = fs::remove_dir_all(&r);
        fs::create_dir_all(r.join("winrust")).unwrap();
        fs::write(r.join("settings.json"), TERM).unwrap();
        let paths = Paths { winrust: r.join("winrust"), data: r.join("data"), terminals: vec![r.join("settings.json")], sandbox: true };
        let mut a = App::new(paths, Config::default());
        let ctx = egui::Context::default();
        look(&ctx);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("altura"), 4000.0f32));
        for (p, _) in PAGES { a.page = p; for _ in 0..3 { step(&mut a, &ctx, vec![]); } }
        // O relato: so da para revisar com algo escrito, e o texto aparece inteiro antes de sair.
        click(&mut a, &ctx, "Revisar o relato");
        assert!(a.help.text.is_none());
        a.help.draft.what = "A barra sumiu".into();
        click(&mut a, &ctx, "Revisar o relato");
        assert!(a.help.text.as_ref().unwrap().contains("A barra sumiu"));
        click(&mut a, &ctx, "Voltar");
        assert!(a.help.text.is_none() && a.help.draft.what == "A barra sumiu" && a.help.busy.is_none());
        let term = || fs::read_to_string(r.join("settings.json")).unwrap();
        click(&mut a, &ctx, "Barra nova");
        (a.cfg.desk.bar.height, a.cfg.desk.bar.left, a.cfg.desk.peek.same) = (60.0, vec![Module::Cpu], false);
        let mine = a.cfg.desk.clone();
        click(&mut a, &ctx, "Voltar a barra ao padrão");
        assert_eq!((&a.cfg.desk.bar, &a.cfg.desk.peek), (&Bar::default(), &Peek::default()));
        a.cfg.desk.bar.on = true;
        click(&mut a, &ctx, "Desfazer");
        assert!(a.cfg.desk.bar == Bar { on: true, ..mine.bar } && a.cfg.desk.peek == mine.peek && a.undo.is_none());
        a.cfg.desk.bar.on = false;
        step(&mut a, &ctx, vec![]);
        a.cfg.desk.peek.same = true;
        click(&mut a, &ctx, "Menu Iniciar");
        (a.cfg.desk.menu.on, a.cfg.desk.menu.width, a.cfg.desk.menu.power) = (false, 900.0, false);
        let mine = a.cfg.desk.menu.clone();
        click(&mut a, &ctx, "Voltar o menu ao padrão");
        assert_eq!(a.cfg.desk.menu, Menu { on: false, ..Default::default() });
        click(&mut a, &ctx, "Desfazer");
        assert!(a.cfg.desk.menu == mine && a.undo_menu.is_none());
        click(&mut a, &ctx, "Widgets");
        let note = Piece { id: 2, kind: Kind::Notas, text: "comprar pao".into(), scale: 2.0, ..Default::default() };
        a.cfg.desk.pieces = vec![Piece { id: 7, kind: Kind::Clima, ..Default::default() }, note.clone(), Piece { id: 8, kind: Kind::Notas, ..Default::default() }];
        (a.cfg.desk.snap, a.cfg.desk.city, a.piece) = (40, "Recife".into(), 2);
        let mine = a.cfg.desk.clone();
        let old = State { pos: [(7, (5, 6)), (2, (7, 8))].into(), pins: vec!["x".into()], ..Default::default() };
        a.paths.save_state(&old).unwrap();
        click(&mut a, &ctx, "Voltar os widgets ao padrão");
        let d = &a.cfg.desk;
        assert_eq!(d.pieces.iter().map(|p| (p.id, p.kind)).collect::<Vec<_>>(), [(1, Kind::Relogio), (3, Kind::Musica), (4, Kind::Sistema), (2, Kind::Notas)]);
        assert!(d.pieces[3] == note && d.snap == 10 && d.city == "Recife" && a.piece == 0);
        assert_eq!(a.paths.load_state(), State { pos: [(2, (7, 8))].into(), ..old.clone() });
        click(&mut a, &ctx, "Voltar os widgets ao padrão");
        assert_eq!(a.undo_pieces.as_ref().unwrap().0, mine.pieces, "apagado no padrao: nao perde o que da para desfazer");
        click(&mut a, &ctx, "Desfazer");
        assert!(a.cfg.desk == mine && a.paths.load_state() == old && a.undo_pieces.is_none());
        click(&mut a, &ctx, "Temas");
        let (was, old) = (a.cfg.clone(), a.cfg.terminal.clone());
        click(&mut a, &ctx, "Oceano");
        assert!(a.note.0 && a.cfg.desk.bar.skin.bg == tema::ready("Oceano").unwrap().bg && a.cfg.terminal == old, "{}", a.note.1);
        click(&mut a, &ctx, "Meus temas");
        a.name = "Meu mar".into();
        click(&mut a, &ctx, "Salvar o visual de agora");
        assert_eq!(tema::list(&a.paths), ["Meu mar"], "{}", a.note.1);
        click(&mut a, &ctx, "Voltar ao visual anterior");
        assert!(a.cfg == was, "volta igual");
        a.shelf.items = Box::leak(Box::new(crate::galeria::sample()));
        click(&mut a, &ctx, "Galeria");
        click(&mut a, &ctx, "Instalar e usar");
        assert!(a.note.0 && a.cfg.desk.bar.skin.bg == a.shelf.items[0].theme.bar.bg && a.cfg.terminal == old, "{}", a.note.1);
        assert_eq!(tema::list(&a.paths), [a.shelf.items[0].name.as_str(), "Meu mar"]);
        click(&mut a, &ctx, "✔ Instalado");
        assert_eq!(tema::list(&a.paths).len(), 2, "usar de novo nao faz outra copia");
        click(&mut a, &ctx, "Voltar ao visual anterior");
        click(&mut a, &ctx, "Voltar ao visual anterior");
        a.cfg = was.clone();
        // Enviar: sem apelido, explica; com ele, vai e fecha. Os testes nao usam a internet.
        let wait = |a: &mut App| for _ in 0..200 { std::thread::sleep(Duration::from_millis(5)); step(a, &ctx, vec![]); };
        click(&mut a, &ctx, "Enviar o meu tema…");
        step(&mut a, &ctx, vec![]);
        click(&mut a, &ctx, "Enviar");
        wait(&mut a);
        click(&mut a, &ctx, "Use de 2 a 34 letras no nome e de 2 a 24 no apelido, sem símbolos");
        a.shelf.fill("Meu mar", "jeff");
        click(&mut a, &ctx, "Enviar");
        wait(&mut a);
        assert_eq!(a.note, (true, "Tema enviado. Obrigado!".into()));
        // Um bloco arrastado na central, ou a virada do dia, chega ao painel aberto.
        std::thread::sleep(Duration::from_millis(170));
        step(&mut a, &ctx, vec![]);
        let mut out = a.paths.load_config().unwrap();
        out.desk.hub.tiles.truncate(2);
        a.paths.save_config(&out).unwrap();
        a.seen = (None, Instant::now() - Duration::from_secs(1));
        step(&mut a, &ctx, vec![]);
        assert_eq!(a.cfg.desk.hub.tiles.len(), 2);
        // Com uma mudanca daqui esperando, o que outro processo gravou no mesmo instante tambem fica.
        for wait in [0, 1] {
            let mut out = a.paths.load_config().unwrap();
            (out.lang, out.terminal.opacity, out.desk.notices.on, out.desk.hub.tiles) = (Lang::Pt, 21 + wait, wait == 0, out.desk.hub.tiles[..1].to_vec());
            a.paths.save_config(&out).unwrap();
            a.cfg.desk.snap = 7 + wait as u32;
            if wait == 1 { a.seen.1 = Instant::now() - Duration::from_secs(1); a.follow(); }
            a.save_layer();
            let c = a.paths.load_config().unwrap();
            assert_eq!((c.lang, c.terminal.opacity, c.desk.notices.on, c.desk.hub.tiles.len(), c.desk.snap), (Lang::Pt, 21 + wait, wait == 0, 1, 7 + wait as u32));
            assert!(a.cfg == c && a.saved == c);
        }
        click(&mut a, &ctx, "Início");
        click(&mut a, &ctx, "Brasa");
        std::thread::sleep(Duration::from_millis(170));
        step(&mut a, &ctx, vec![]);
        assert_eq!(a.paths.load_config().unwrap().layer.bar.style, preset("Brasa").unwrap(), "a camada grava sozinha");
        assert_eq!(a.paths.load_config().unwrap().desk.bar.skin.style, preset("Brasa").unwrap());
        for (i, (k, _)) in KINDS.into_iter().enumerate() {
            a.cfg.desk.pieces = vec![Piece { id: i as u32, kind: k, ..Default::default() }];
            (a.page, a.piece) = (Page::Pieces, 0);
            step(&mut a, &ctx, vec![]);
        }
        click(&mut a, &ctx, "Excluir");
        step(&mut a, &ctx, vec![]);
        assert!(a.cfg.desk.pieces.is_empty());
        a.cfg.terminal.opacity = 12;
        std::thread::sleep(Duration::from_millis(170));
        step(&mut a, &ctx, vec![]);
        assert_eq!(term(), TERM, "o terminal espera o Aplicar");
        click(&mut a, &ctx, "Aplicar no terminal");
        assert!(a.note.0, "{}", a.note.1);
        assert!(term().contains("\"opacity\": 12"));
        painel::tests::options_open(&ctx);
        step(&mut a, &ctx, vec![]);
        click(&mut a, &ctx, "Restaurar original");
        assert!(a.note.0, "{}", a.note.1);
        assert!(!term().contains(crate::casa::NAME) && !term().contains("opacity"));
    }

    pub(super) fn sandbox(n: &str) -> Paths {
        let r = std::env::temp_dir().join(format!("glass-total-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&r);
        fs::create_dir_all(r.join("winrust")).unwrap();
        fs::write(r.join("settings.json"), r#"{"profiles":{"list":[{"guid":"{a}","name":"Git Bash"}]}}"#).unwrap();
        Paths { winrust: r.join("winrust"), data: r.join("data"), terminals: vec![r.join("settings.json")], sandbox: true }
    }
    fn find(out: &egui::FullOutput, text: &str) -> Option<egui::Pos2> {
        fn at(s: &egui::Shape, text: &str) -> Option<egui::Pos2> { match s { egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.size() / 2.0), egui::Shape::Vec(v) => v.iter().find_map(|s| at(s, text)), _ => None } }
        out.shapes.iter().find_map(|s| at(&s.shape, text))
    }
    #[test]
    fn painel_novo_de_ponta_a_ponta() {
        let paths = sandbox("novo");
        let mut a = App::new(paths.clone(), Config::default());
        let ctx = egui::Context::default();
        look(&ctx);
        for _ in 0..5 { step(&mut a, &ctx, vec![]); }
        for (n, p) in [("Temas", Page::Themes), ("Menu Iniciar", Page::Menu), ("Bordas vivas", Page::Active), ("Por aplicativo", Page::Apps), ("Terminal", Page::Terminal), ("Perfis do terminal", Page::TermProfiles), ("Ajuda e atualizações", Page::Help), ("Barra nova", Page::NewBar)] { click(&mut a, &ctx, n); assert_eq!(a.page, p, "{n}"); step(&mut a, &ctx, vec![]); }
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("altura"), 1700.0f32));
        // Arrastar: o titulo da janela sai da esquerda e entra no centro, depois dos apps.
        let point = |a: &mut App, m: Module| find(&step(a, &ctx, vec![]), painel::tests::name(m)).unwrap();
        let (from, to) = (point(&mut a, Module::Titulo), point(&mut a, Module::Apps) + egui::vec2(0.0, 40.0));
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let was = a.cfg.desk.bar.clone();
        for e in [egui::Event::PointerMoved(from), button(from, true), egui::Event::PointerMoved(from + egui::vec2(20.0, 5.0)), egui::Event::PointerMoved(to)] { step(&mut a, &ctx, vec![e]); }
        assert!(find(&step(&mut a, &ctx, vec![]), "Solte aqui").is_some());
        assert_eq!(a.cfg.desk.bar, was, "so muda ao soltar");
        step(&mut a, &ctx, vec![button(to, false)]);
        step(&mut a, &ctx, vec![]);
        assert_eq!((&a.cfg.desk.bar.left, &a.cfg.desk.bar.center), (&vec![Module::Inicio, Module::Separador], &vec![Module::Apps, Module::Titulo]));
        click(&mut a, &ctx, "Voltar a barra ao padrão");
        assert_eq!(a.cfg.desk.bar, was);
        click(&mut a, &ctx, "Desfazer");
        assert_eq!(a.cfg.desk.bar.center.len(), 2);
        // A busca chega em cada ajuste da lista.
        let quiet = std::mem::replace(&mut a.paths.data, paths.data.join("busca"));
        painel::tests::reach(&mut a, &ctx, |a| { step(a, &ctx, vec![]); });
        a.paths.data = quiet;
        // A pasta trocou e voltou: o painel le de novo o que esta nela.
        (a.cfg, a.seen) = (a.paths.load_config().unwrap(), (stamp(&a.paths), Instant::now()));
        a.saved = a.cfg.clone();
        // Tema na faixa do Inicio, e a gravacao sozinha.
        click(&mut a, &ctx, "Início");
        a.cfg.terminal.opacity = 12;
        click(&mut a, &ctx, "Ver todos");
        assert_eq!(a.page, Page::Themes);
        click(&mut a, &ctx, "Oceano");
        std::thread::sleep(Duration::from_millis(170));
        step(&mut a, &ctx, vec![]);
        let kept = paths.load_config().unwrap();
        assert!(kept.desk.bar.skin.bg == tema::ready("Oceano").unwrap().bg && kept.terminal.opacity != 12, "{}", a.note.1);
        let _ = fs::remove_dir_all(paths.data.parent().unwrap());
    }
    /// A aba Apps: a ordem, fixar e desafixar gravam no estado, sem mexer no resto dele.
    #[test]
    fn organizar_os_apps_da_barra() {
        use crate::config::Own;
        let paths = sandbox("apps");
        let old = State { pos: [(7, (5, 6))].into(), pins: ["C:\\um.exe", "C:\\dois.exe", "C:\\tres.exe"].map(String::from).into(), brought: true, ..Default::default() };
        paths.save_state(&old).unwrap();
        let mut a = App::new(paths.clone(), Config::default());
        let ctx = egui::Context::default();
        look(&ctx);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("altura"), 1500.0f32));
        (a.page, a.fresh.tab) = (Page::NewBar, 5);
        a.fresh.apps.fill(&["C:\\novo.exe", "c:\\UM.exe"]);
        for _ in 0..5 { step(&mut a, &ctx, vec![]); }
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let drag = |a: &mut App, from: &str, to: &str, off: f32| {
            let at = |a: &mut App, t: &str| find(&step(a, &ctx, vec![]), t).unwrap_or_else(|| panic!("nao achei {t}"));
            let (f, t) = (at(a, from), at(a, to) + egui::vec2(0.0, off));
            for e in [egui::Event::PointerMoved(f), button(f, true), egui::Event::PointerMoved(f + egui::vec2(20.0, 5.0)), egui::Event::PointerMoved(t)] { step(a, &ctx, vec![e]); }
            step(a, &ctx, vec![]);
            step(a, &ctx, vec![button(t, false)]);
            for _ in 0..3 { step(a, &ctx, vec![]); }
            paths.load_state().pins.iter().map(|p| p.trim_start_matches("C:\\").trim_end_matches(".exe").to_string()).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(drag(&mut a, "tres", "um", 0.0), "tres um dois");
        assert_eq!(drag(&mut a, "novo", "dois", 0.0), "tres um novo dois");
        assert_eq!(drag(&mut a, "um", "Abertos agora, sem fixar", 60.0), "tres novo dois");
        click(&mut a, &ctx, "Fixar");
        step(&mut a, &ctx, vec![]);
        let now = paths.load_state();
        assert_eq!(now, State { pins: ["C:\\tres.exe", "C:\\novo.exe", "C:\\dois.exe", "c:\\UM.exe"].map(String::from).into(), ..old }, "o resto do estado fica");
        // Os atalhos da pessoa: o app com funcoes vem escolhido, e tirar um nao mexe nos outros.
        let own = |n: &str| Own { name: n.into(), to: "https://discord.com/channels/1/2".into() };
        paths.edit_state(|s| { s.pins.push("C:\\x\\Discord.exe".into()); s.links = [("discord".to_string(), vec![own("Canal")]), ("outro".to_string(), vec![own("Fica")])].into(); }).unwrap();
        let mut a = App::new(paths.clone(), Config::default());
        (a.page, a.fresh.tab) = (Page::NewBar, 5);
        for _ in 0..4 { step(&mut a, &ctx, vec![]); }
        click(&mut a, &ctx, "Tirar");
        for _ in 0..3 { step(&mut a, &ctx, vec![]); }
        assert_eq!(paths.load_state().links, [("outro".to_string(), vec![own("Fica")])].into());
        let _ = fs::remove_dir_all(paths.data.parent().unwrap());
    }
    /// A primeira abertura: nada muda antes do fim, e quem ja usa nao perde os ajustes.
    #[test]
    fn quem_usava_o_painel_antigo_nao_perde_nada() {
        let paths = sandbox("antigo");
        let mut mine = Config::default();
        (mine.desk.bar.on, mine.desk.bar.height, mine.desk.city) = (true, 60.0, "Recife".into());
        paths.save_config(&mine).unwrap();
        let old = fs::read_to_string(paths.config_file()).unwrap().replacen('{', "{\"classic\": true,", 1);
        fs::write(paths.config_file(), old).unwrap();
        assert_eq!(paths.load_config().unwrap(), mine);
        let _ = fs::remove_dir_all(paths.data.parent().unwrap());
    }
    #[test]
    fn painel_parado_descansa() {
        let mut a = App::new(sandbox("descanso"), Config::default());
        let ctx = egui::Context::default();
        let mut at = |time: f64, events| { let mut d = Duration::ZERO; let _ = ctx.run(egui::RawInput { time: Some(time), events, ..Default::default() }, |c| d = a.pace(c)); d.as_millis() };
        let moved = || vec![egui::Event::PointerMoved(egui::pos2(9.0, 9.0))];
        assert_eq!([at(1.0, moved()), at(5.0, vec![]), at(1.0 + REST, vec![]), at(20.0, moved())], [33, 33, 125, 33]);
    }
    #[test]
    fn primeira_abertura() {
        let paths = sandbox("guia");
        let ctx = egui::Context::default();
        look(&ctx);
        let start = |c: Config, first| { let mut a = App::new(paths.clone(), c.clone()); a.fresh.tour = Some(guia::Tour::new(&c, first)); a };
        let mut a = start(Config::default(), true);
        for t in ["Começar", "Oceano", "Continuar", "Embaixo, ilha", "Continuar", "Fundo vivo"] { click(&mut a, &ctx, t); std::thread::sleep(Duration::from_millis(60)); }
        assert!(a.cfg == Config::default() && !paths.config_file().exists(), "nada antes do fim");
        click(&mut a, &ctx, "Usar assim");
        let c = paths.load_config().unwrap();
        assert!(a.fresh.tour.is_none() && c == a.cfg && c.desk.bar.on && c.desk.bar.width == 0 && !c.desk.bar.top && c.desk.pieces_on && c.layer.on && c.desk.wall.on);
        assert!(c.desk.bar.skin.bg == tema::ready("Oceano").unwrap().bg && c.terminal == Terminal::default());
        // Pular so guarda o idioma: a guia nao aparece de novo e nada liga.
        fs::remove_file(paths.config_file()).unwrap();
        let mut a = start(Config::default(), true);
        click(&mut a, &ctx, "Pular e usar o padrão");
        assert!(a.fresh.tour.is_none() && !a.cfg.alive() && paths.load_config().unwrap() == Config::default());
        // De novo, com tudo ja montado: passar sem escolher nada nao muda nada.
        let mut mine = Config::default();
        (mine.desk.bar.on, mine.desk.bar.width, mine.desk.bar.top, mine.desk.bar.height, mine.desk.bar.skin.bg, mine.desk.pieces_on, mine.desk.city) = (true, 72, true, 60.0, [1, 2, 3], true, "Recife".into());
        paths.save_config(&mine).unwrap();
        let mut a = start(mine.clone(), false);
        for t in ["Começar", "Continuar", "Continuar", "Usar assim"] { click(&mut a, &ctx, t); }
        assert_eq!(a.cfg, mine);
        a.fresh.tour = Some(guia::Tour::new(&a.cfg, false));
        for t in ["Começar", "Continuar", "Embaixo, inteira", "Continuar", "Usar assim"] { click(&mut a, &ctx, t); }
        mine.desk.bar.top = false; mine.desk.bar.width = 100;
        assert_eq!(a.cfg, mine, "so o lugar da barra muda");
        a.fresh.tour = Some(guia::Tour::new(&a.cfg, false));
        click(&mut a, &ctx, "English");
        click(&mut a, &ctx, "Close without changing anything");
        assert!(a.cfg == mine && tr("Início") == "Início");
        let _ = fs::remove_dir_all(paths.data.parent().unwrap());
    }

    /// O cartao da semana: nasce desligado, esconder um app tira ele do arquivo, e apagar pede dois cliques.
    #[test]
    fn cartao_da_semana_no_painel() {
        let paths = sandbox("semana");
        let mut a = App::new(paths.clone(), Config::default());
        assert!(!a.cfg.week.on && !a.cfg.alive());
        let ctx = egui::Context::default();
        look(&ctx);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("altura"), 1600.0f32));
        a.page = Page::Week;
        for _ in 0..3 { step(&mut a, &ctx, vec![]); }
        let f = paths.data.join("semana.json");
        fs::create_dir_all(&paths.data).unwrap();
        fs::write(&f, serde_json::to_vec(&crate::semana::sample(crate::semana::monday(crate::semana::today(dados::now())))).unwrap()).unwrap();
        a.fresh.week = Default::default();
        step(&mut a, &ctx, vec![]);
        click(&mut a, &ctx, "Jogos");
        assert!(a.cfg.week.hide == ["a2"] && !fs::read_to_string(&f).unwrap().contains("Jogos"), "{}", a.note.1);
        step(&mut a, &ctx, vec![]);
        click(&mut a, &ctx, "a2");
        assert!(a.cfg.week.hide.is_empty());
        click(&mut a, &ctx, "Azul");
        assert_eq!(a.cfg.week.color, 1);
        click(&mut a, &ctx, "Apagar tudo o que foi contado");
        assert!(f.is_file());
        click(&mut a, &ctx, "Clique de novo para apagar");
        assert!(a.note.0 && !f.exists());
        // So o cartao ligado ja mantem o motor de pe, sem nada a desenhar; e um perfil nao o desliga.
        a.cfg.week.on = true;
        assert!(a.cfg.alive() && !a.cfg.shows());
        let _ = fs::remove_dir_all(paths.data.parent().unwrap());
    }
    /// Todas as paginas em ingles, com tudo aberto: nenhum texto em portugues pode sobrar.
    #[test]
    fn painel_em_ingles() {
        fn all(s: &egui::Shape, out: &mut Vec<String>) { match s { egui::Shape::Text(t) => out.push(t.galley.text().into()), egui::Shape::Vec(v) => v.iter().for_each(|s| all(s, out)), _ => {} } }
        let r = std::env::temp_dir().join(format!("glass-total-en-{}", std::process::id()));
        fs::create_dir_all(r.join("winrust")).unwrap();
        fs::write(r.join("settings.json"), r#"{"profiles":{"list":[{"guid":"{a}","name":"Git Bash"}]}}"#).unwrap();
        let mut c = Config { lang: Lang::En, ..Default::default() };
        c.terminal.enabled = true;
        c.desk.peek.same = false;
        c.desk.hub.same = false;
        (c.desk.swap.same, c.desk.osd.same, c.desk.wall.own, c.desk.wall.player, c.desk.play.hide) = (false, false, true, true, 30);
        c.layer.apps = vec![AppRule { exe: "x.exe".into(), on: true, style: Style::default() }];
        idioma::set(c.lang);
        let mut a = App::new(Paths { winrust: r.join("winrust"), data: r.join("data"), terminals: vec![r.join("settings.json")], sandbox: true }, c);
        let ctx = egui::Context::default();
        look(&ctx);
        let mut seen = std::collections::BTreeSet::new();
        a.shelf.items = Box::leak(Box::new(crate::galeria::sample()));
        a.shelf.fill("Sea", "jeff");
        (a.help.can, a.help.installed, a.help.broke, a.help.looked) = ((true, true), true, true, Some(Instant::now() + Duration::from_secs(600)));
        a.help.status.found = Some(crate::atualiza::Found { version: "99.0.0".into(), ..Default::default() });
        for (p, _) in PAGES { for piece in 0..match p { Page::Pieces => KINDS.len(), Page::Themes | Page::Help => 4, Page::NewBar => 5, _ => 1 } {
            a.fresh.tab = piece.min(4) as u8;
            if p == Page::Help {
                (a.cfg.update.mode, a.help.can.1, a.help.busy) = (piece.min(2) as u8, piece % 2 == 0, [None, Some("Baixando e conferindo…"), Some("Procurando…"), Some("Enviando…")][piece]);
                a.help.status.last = Some(crate::atualiza::Last { version: "98.0.0".into(), from: "97.0.0".into(), why: if piece == 0 { String::new() } else { tr("A versão nova não abriu direito").into() }, ..Default::default() });
                a.help.text = (piece >= 2).then(|| crate::relato::text(&a.paths, &a.cfg, &crate::relato::Draft { what: "x".into(), contact: "y".into(), ..Default::default() }));
                (a.help.can.0, a.help.installed) = (piece != 3, piece != 1);
            }
            if p == Page::Themes { a.shelf.show(piece as u8); }
            if p == Page::Pieces { a.cfg.desk.pieces = vec![Piece { kind: KINDS[piece].0, ..Default::default() }]; }
            a.page = p;
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 5000.0))), ..Default::default() };
                let out = ctx.run(input, |ctx| a.frame(ctx));
                let mut v = Vec::new();
                for s in &out.shapes { all(&s.shape, &mut v); }
                seen.extend(v);
            }
        } }
        // As opcoes do painel novo e a primeira abertura.
        for n in 0..9 {
            a.page = Page::Home;
            match n { 0 => a.cfg.desk.bar.on = !a.cfg.desk.bar.on, 1 => painel::tests::options_open(&ctx), 5..9 => { let mut t = guia::Tour::new(&a.cfg, n % 2 == 0); t.step = n - 5; a.fresh.tour = Some(t); } _ => {} }
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0))), ..Default::default() };
                let mut v = Vec::new();
                for s in &ctx.run(input, |ctx| a.frame(ctx)).shapes { all(&s.shape, &mut v); }
                seen.extend(v);
            }
        }
        assert!(seen.len() > 200, "{}", seen.len());
        for s in &seen {
            if s == "Português" || std::env::var("USERNAME").is_ok_and(|u| !u.is_empty() && s.ends_with(&u)) { continue; }
            assert!(!s.chars().any(|c| "ãõçáéíóúâêô".contains(c)), "sobrou: {s}");
            assert!(!idioma::TABLE.iter().any(|(pt, en)| pt == s && en != s && !idioma::TABLE.iter().any(|x| x.1 == s)), "sobrou: {s}");
        }
        if std::env::var_os("GLASS_TOTAL_TEXTOS").is_some() { println!("{}", seen.iter().cloned().collect::<Vec<_>>().join(" | ")); }
        fs::remove_dir_all(&r).unwrap();
    }
}
