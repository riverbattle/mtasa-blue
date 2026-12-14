// WebView2: o componente da Microsoft que desenha a tela do launcher. O Windows 11 ja vem com ele, mas
// Windows 10 sem atualizacao (ou com o Edge removido) nao tem, e sem ele o launcher nem abre (aparecia o
// erro em ingles "Could not find the WebView2 Runtime"). Aqui o launcher confere antes de abrir a tela e,
// se faltar, instala sozinho com o instalador oficial da Microsoft que vai embutido no proprio launcher.

#[cfg(windows)]
const INSTALADOR: &[u8] = include_bytes!("../MicrosoftEdgeWebview2Setup.exe");

// Pergunta direto ao carregador do WebView2 (o mesmo teste que a tela faz ao abrir), em vez de so olhar o
// registro: o registro pode dizer que existe quando o componente esta quebrado, ou instalado so para outro
// usuario do Windows (o launcher roda como administrador, as vezes com outra conta).
#[cfg(windows)]
fn instalado() -> bool {
    use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    let mut versao = windows_core::PWSTR::null();
    let ok = unsafe { GetAvailableCoreWebView2BrowserVersionString(windows_core::PCWSTR::null(), &mut versao) }.is_ok();
    let tem = ok && !versao.is_null() && unsafe { !versao.to_string().unwrap_or_default().is_empty() };
    if !versao.is_null() {
        unsafe { windows_sys::Win32::System::Com::CoTaskMemFree(versao.0 as *const core::ffi::c_void) };
    }
    tem
}

#[cfg(windows)]
fn mensagem(texto: &str, erro: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND};
    let t: Vec<u16> = texto.encode_utf16().chain(std::iter::once(0)).collect();
    let c: Vec<u16> = "River Launcher".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | MB_SETFOREGROUND | if erro { MB_ICONERROR } else { MB_ICONINFORMATION });
    }
}

// Devolve false quando nao deu para instalar (o launcher fecha, com a explicacao na tela)
#[cfg(windows)]
pub fn garantir() -> bool {
    use std::os::windows::process::CommandExt;
    if instalado() {
        return true;
    }
    mensagem(
        "Falta no seu Windows um componente da Microsoft que o River Launcher usa (WebView2).\n\nClique em OK e espere: ele vai ser instalado agora, sozinho. Leva cerca de 1 minuto e precisa de internet.",
        false,
    );
    let arquivo = std::env::temp_dir().join("RiverWebView2Setup.exe");
    if INSTALADOR.len() > 100_000 && std::fs::write(&arquivo, INSTALADOR).is_ok() {
        // 1a tentativa: instalacao oficial da Microsoft sem janelas (o launcher ja roda como administrador)
        let _ = std::process::Command::new(&arquivo).args(["/silent", "/install"]).creation_flags(0x0800_0000).status();
        // 2a tentativa, se nao pegou: o mesmo instalador com a janela de progresso da Microsoft
        if !instalado() {
            let _ = std::process::Command::new(&arquivo).arg("/install").status();
        }
        let _ = std::fs::remove_file(&arquivo);
    }
    if instalado() {
        return true;
    }
    mensagem(
        "Não consegui instalar o componente WebView2 da Microsoft.\n\nConfira a internet e abra o River Launcher de novo. Se continuar, baixe e instale pelo site da Microsoft:\nhttps://go.microsoft.com/fwlink/p/?LinkId=2124703",
        true,
    );
    false
}

#[cfg(not(windows))]
pub fn garantir() -> bool {
    true
}
