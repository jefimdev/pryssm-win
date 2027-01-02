#![cfg_attr(not(test), windows_subsystem = "windows")]
mod busca;
mod cartaz;
mod semana;
mod capsula;
mod cartao;
mod atalhos;
mod conta;
mod clipe;
mod casa;
mod apply;
mod atualiza;
mod bandeja;
mod campo;
mod brilho;
mod foco;
mod som;
mod conexoes;
mod copias;
mod galeria;
mod tema;
mod poupar;
mod regras;
mod rapido;
mod relato;
mod teclas;
mod areas;
mod letra;
mod avisos;
mod baixados;
mod recorte;
mod pulso;
mod fotos;
mod central;
mod config;
mod dados;
mod desenho;
mod figuras;
mod fixados;
mod gpu;
mod grupos;
mod guarda;
mod icone;
mod idioma;
mod install;
mod menu;
mod mesa;
mod motor;
mod previa;
mod sinal;
mod silencio;
mod troca;
mod musica;
mod onda;
mod ordem;
mod leitura;
mod gravar;
mod fundo;
mod palco;
mod pincel;
mod ui;
mod unica;

use idioma::{en, english, tr, with};
use windows::{core::HSTRING, Win32::{System::Console::{AttachConsole, ATTACH_PARENT_PROCESS}, UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR}}};

const HELP: &str = "glass-total                    abre o painel (--painel barra, menu ou widgets: direto na página)
glass-total --ligar            liga a camada viva
glass-total --desligar         desliga a camada viva
glass-total --estilo NOME      Aurora, Neon Liquido, Prisma, Cometa, Brasa, Gelo Vivo, Esmeralda ou Discreto
glass-total --barra ligar      liga a barra nova (ou desligar)
glass-total --widgets ligar    liga os widgets (ou desligar)
glass-total --recortar         captura a tela (--recortar texto: copia o texto; --recortar gravar: grava, ou para)
glass-total --perfil NOME      carrega um perfil salvo no painel
glass-total --restaurar        desliga tudo e volta o terminal e o WinRust ao original
glass-total --instalar         adiciona o mod ao WinRust
glass-total --desinstalar      restaura e remove o mod";
const HELP_EN: &str = "glass-total                    opens the panel (--painel barra, menu or widgets: straight to that page)
glass-total --ligar            turns the living layer on
glass-total --desligar         turns the living layer off
glass-total --estilo NAME      Aurora, Liquid Neon, Prism, Comet, Ember, Living Ice, Emerald or Subtle
glass-total --barra on         turns the new bar on (or off)
glass-total --widgets on       turns the widgets on (or off)
glass-total --recortar         takes a screenshot (--recortar texto: copies text; --recortar gravar: records, or stops)
glass-total --perfil NAME      loads a profile saved in the panel
glass-total --restaurar        turns everything off and puts the terminal and WinRust back as they were
glass-total --instalar         adds the mod to WinRust
glass-total --desinstalar      restores and removes the mod";
fn help() -> String {
    let h = if en() { HELP_EN } else { HELP };
    if !casa::SOLO { return h.into(); }
    h.replace("glass-total ", "glass-total-app ").replace("o WinRust ao original", "a barra do Windows ao original").replace("and WinRust back", "and the Windows taskbar back").replace("adiciona o mod ao WinRust", "instala o app").replace("adds the mod to WinRust", "installs the app").replace("o mod", "o app").replace("the mod", "the app")
}
/// O estilo pelo nome em portugues ou em ingles.
fn style_name(n: &str) -> &str { config::PRESETS.iter().map(|p| p.0).find(|p| english(p).eq_ignore_ascii_case(n)).unwrap_or(n) }

fn cli(args: &[String]) -> apply::Res<String> {
    let p = apply::Paths::find()?;
    let _ = p.load_config(); // o idioma; o erro de um arquivo ruim aparece em quem precisar dele
    let name = args[1..].join(" ");
    let layer = |change: &dyn Fn(&mut config::Config) -> apply::Res<()>| -> apply::Res<()> {
        let mut done = Ok(());
        let c = p.edit(|c| { done = change(c); done.is_ok() })?;
        done?;
        if c.alive() { motor::start(&p)? } else { motor::stop(&p) }
        Ok(())
    };
    match args[0].as_str() {
        "--motor" => { if casa::SOLO && name == "login" { casa::mark(&p, "app aberto no login"); casa::wait_shell(); casa::mark(&p, "Explorer pronto"); } if atualiza::at_start(&p, &name) { return Ok(String::new()); } if !motor::taken(&p, "Fundo") { clipe::rescue(&p); } motor::run(&p).map(|_| String::new()) }
        "--gravar" => gravar::run(&p, &args[1..]).map(|_| String::new()),
        "--fundo" => fundo::run(&p).map(|_| String::new()),
        "--recortar" => recorte::run(&p, &name).map(|_| String::new()),
        "--ligar" => layer(&|c| { c.layer.on = true; Ok(()) }).map(|_| tr("Camada ligada").into()),
        "--desligar" => layer(&|c| { c.layer.on = false; Ok(()) }).map(|_| tr("Camada desligada").into()),
        "--estilo" => layer(&|c| { c.layer.on = true; if config::preset_all(style_name(&name), &mut c.layer) { Ok(()) } else { Err(with("estilo desconhecido: {}", &name)) } }).map(|_| with("Estilo: {}", &name)),
        "--perfil" => {
            let c = config::Config { lang: p.load_config()?.lang, update: p.load_config()?.update, week: p.load_config()?.week, save: p.load_config()?.save, ..p.load_profile(&name)? };
            apply::apply(&p, &c)?;
            if c.alive() { motor::start(&p)? } else { motor::stop(&p) }
            Ok(with("Perfil: {}", &name))
        }
        "--barra" | "--widgets" => {
            let on = match name.as_str() { "ligar" | "on" => true, "desligar" | "off" => false, _ => return Err(with("use {} ligar ou desligar", &args[0])) };
            let bar = args[0] == "--barra";
            layer(&|c| { if bar { c.desk.bar.on = on } else { c.desk.pieces_on = on } Ok(()) })?;
            Ok(format!("{}: {name}", &args[0][2..]))
        }
        "--restaurar" => {
            layer(&|c| { c.layer.on = false; c.desk.bar.on = false; c.desk.pieces_on = false; c.desk.zones.on = false; c.desk.wall.on = false; c.week.on = false; Ok(()) })?;
            p.hide_original(false)?; if p.has_backup() { apply::restore(&p)?; } Ok(tr("Restaurado").into()) }
        "--trocar" => atualiza::swap(&p, &name).map(|_| String::new()),
        "--confere" => atualiza::confirm(&p, &name).map(|_| String::new()),
        "--vigia" => casa::watch(&p, &name).map(|_| String::new()),
        "--instalar" => install::install(&p),
        "--desinstalar" => install::uninstall(&p),
        "--ajuda" | "--help" => Ok(help()),
        o => Err(format!("{}\n\n{}", with("opção desconhecida: {}", o), help())),
    }
}

fn fail(e: &str) { unsafe { MessageBoxW(None, &HSTRING::from(e), &HSTRING::from(casa::NAME), MB_ICONERROR); } }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() && casa::SOLO { match casa::first() { Ok(true) => return, Ok(false) => {} Err(e) => return fail(&e) } }
    if args.is_empty() || args[0] == "--painel" {
        if let Err(e) = ui::run(args.get(1).map_or("", |s| s)) { fail(&e); }
        return;
    }
    if args[0] == "--novidades" { let _ = ui::novidades::notice(); return; }
    if args[0] == "--figuras" { return figuras::serve(); }
    // O motor nao se prende ao terminal: fecharia junto com ele.
    let console = !["--motor", "--recortar", "--gravar", "--fundo", "--vigia", "--trocar", "--confere"].contains(&args[0].as_str()) && unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_ok();
    match cli(&args) {
        Ok(m) => if !m.is_empty() {
            println!("{m}");
            // Tirado pela lista de apps do Windows: sem console, o resultado vai em uma janela.
            if casa::SOLO && !console { casa::say(&m); }
        },
        Err(e) => {
            // A troca de versao conta o que houve no painel, e a conferencia, para quem a chamou.
            // Uma janela aqui prenderia o motor novo aberto, e a volta para a versao anterior esperaria por ele.
            if ["--trocar", "--confere"].contains(&args[0].as_str()) || args[0] == "--motor" && args.get(1).is_some_and(|a| a == "novo") { std::process::exit(1); }
            // Chamado pela busca do WinRust nao ha console: mostra uma janela.
            if console { eprintln!("{}", with("Erro: {}", &e)) } else { fail(&e) }
            std::process::exit(1);
        }
    }
}
