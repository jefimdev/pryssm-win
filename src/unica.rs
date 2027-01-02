//! Uma janela so do painel: quem abre de novo chama a que ja existe, na pagina pedida.
use crate::{apply::{Paths, Res}, mesa, motor};
use std::time::Duration;
use windows::Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*};

/// As paginas que da para pedir de fora; a vazia so traz a janela.
pub const PAGES: [&str; 14] = ["", "barra", "menu", "widgets", "central", "temas", "janelas", "captura", "musica", "fundo", "ajuda", "apps", "novidades", "semana"];

/// A vez de ser o painel: vale enquanto existir. As alcas vao como numeros, para passar entre linhas.
pub struct Turn { lock: isize, asks: [isize; PAGES.len()] }
impl Drop for Turn { fn drop(&mut self) { for h in self.asks.iter().chain([&self.lock]) { unsafe { let _ = CloseHandle(HANDLE(*h as _)); } } } }

/// `None`: ja havia um painel, e ele foi chamado.
pub fn take(p: &Paths, page: &str) -> Res<Option<Turn>> {
    let e = |e: windows::core::Error| e.to_string();
    unsafe {
        // Os avisos antes da vez: um pedido que chega no comeco espera guardado.
        let mut asks = [0; PAGES.len()];
        for (a, n) in asks.iter_mut().zip(PAGES) { *a = CreateEventW(None, false, false, &motor::name(p, &format!("Painel-{n}"))).map_err(e)?.0 as isize; }
        let lock = CreateMutexW(None, false, &motor::name(p, "Painel")).map_err(e)?;
        let taken = GetLastError() == ERROR_ALREADY_EXISTS;
        let t = Turn { lock: lock.0 as isize, asks };
        if !taken { return Ok(Some(t)); }
        let _ = AllowSetForegroundWindow(u32::MAX);
        SetEvent(HANDLE(asks[PAGES.iter().position(|n| *n == page).unwrap_or(0)] as _)).map_err(e)?;
        Ok(None)
    }
}
impl Turn {
    /// Espera os pedidos em outra linha: `go` recebe a pagina, e a janela vem para a frente.
    pub fn listen(&self, go: impl Fn(&'static str) + Send + 'static) {
        let asks = self.asks;
        std::thread::spawn(move || unsafe {
            let h = asks.map(|a| HANDLE(a as _));
            loop {
                let n = WaitForMultipleObjects(&h, false, INFINITE).0 as usize;
                let Some(page) = PAGES.get(n) else { return };
                go(page);
                // Pedido logo na abertura: a janela pode ainda nao estar na tela.
                for _ in 0..30 {
                    if let Some(w) = own() { if IsIconic(w).as_bool() { let _ = ShowWindow(w, SW_RESTORE); } mesa::to_front(w); break; }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
    }
}
/// A janela do painel deste processo.
fn own() -> Option<HWND> {
    unsafe extern "system" fn see(h: HWND, l: LPARAM) -> BOOL {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid != GetCurrentProcessId() || !IsWindowVisible(h).as_bool() || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) || mesa::title_of(h) != crate::casa::NAME { return true.into(); }
        *(l.0 as *mut Option<HWND>) = Some(h);
        false.into()
    }
    let mut out = None;
    unsafe { let _ = EnumWindows(Some(see), LPARAM(&mut out as *mut _ as isize)); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn o_segundo_chama_o_primeiro() {
        // Uma pasta de teste usa outros nomes: nao toca no painel aberto de verdade.
        let p = Paths { winrust: Default::default(), data: Default::default(), terminals: vec![], sandbox: true };
        let first = take(&p, "").unwrap().expect("ninguem tinha a vez");
        assert!(take(&p, "menu").unwrap().is_none());
        let w = |i: usize| unsafe { WaitForSingleObject(HANDLE(first.asks[i] as _), 0) == WAIT_OBJECT_0 };
        assert!(!w(0) && !w(1) && w(2) && !w(2) && !w(3), "so a pagina pedida, uma vez");
        assert!(take(&p, "outra").unwrap().is_none() && w(0));
        drop(first);
        assert!(take(&p, "").unwrap().is_some(), "fechou, o proximo abre");
    }
}
