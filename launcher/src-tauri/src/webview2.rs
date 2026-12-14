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
fn versao_do_carregador() -> Option<String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    let mut versao = windows_core::PWSTR::null();
    let ok = unsafe { GetAvailableCoreWebView2BrowserVersionString(windows_core::PCWSTR::null(), &mut versao) }.is_ok();
    let texto = if ok && !versao.is_null() { unsafe { versao.to_string().unwrap_or_default() } } else { String::new() };
    if !versao.is_null() {
        unsafe { windows_sys::Win32::System::Com::CoTaskMemFree(versao.0 as *const core::ffi::c_void) };
    }
    Some(texto).filter(|t| !t.is_empty())
}

// O carregador pode responder uma versao que nao existe mais no disco (instalacao quebrada: o registro
// ficou, os arquivos sumiram). So conta como instalado se o msedgewebview2.exe daquela versao existir.
#[cfg(windows)]
fn instalado() -> bool {
    let Some(v) = versao_do_carregador() else { return false };
    let v = v.split_whitespace().next().unwrap_or("").to_string();
    let pastas = [std::env::var("ProgramFiles(x86)").ok(), std::env::var("ProgramFiles").ok(), std::env::var("LOCALAPPDATA").ok()];
    pastas.iter().flatten().any(|p| std::path::Path::new(p).join("Microsoft").join("EdgeWebView").join("Application").join(&v).join("msedgewebview2.exe").exists())
}

// Instalacao quebrada: apaga o registro velho que faz o instalador da Microsoft achar que ja esta tudo certo
#[cfg(windows)]
fn limpar_registro_quebrado() {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    const ID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    for (raiz, caminho) in [
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\EdgeUpdate\\Clients"),
        (HKEY_CURRENT_USER, "Software\\Microsoft\\EdgeUpdate\\Clients"),
    ] {
        if let Ok(k) = RegKey::predef(raiz).open_subkey_with_flags(caminho, winreg::enums::KEY_ALL_ACCESS) {
            let _ = k.delete_subkey_all(ID);
        }
    }
}

// Registro do que aconteceu, para diagnostico: %TEMP%\river-webview2.log
#[cfg(windows)]
fn anotar(texto: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("river-webview2.log")) {
        let _ = writeln!(f, "{texto}");
    }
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
    anotar(&format!("carregador: {:?}; instalador embutido: {} bytes", versao_do_carregador(), INSTALADOR.len()));
    if versao_do_carregador().is_some() {
        anotar("instalacao quebrada: limpando o registro antigo");
        limpar_registro_quebrado();
    }
    let arquivo = std::env::temp_dir().join("RiverWebView2Setup.exe");
    if INSTALADOR.len() > 100_000 && std::fs::write(&arquivo, INSTALADOR).is_ok() {
        // 1a tentativa: instalacao oficial da Microsoft sem janelas (o launcher ja roda como administrador)
        let r = std::process::Command::new(&arquivo).args(["/silent", "/install"]).creation_flags(0x0800_0000).status();
        anotar(&format!("instalacao silenciosa: {r:?}; agora: {}", instalado()));
        // 2a tentativa, se nao pegou: o mesmo instalador com a janela de progresso da Microsoft
        if !instalado() {
            let r = std::process::Command::new(&arquivo).arg("/install").status();
            anotar(&format!("instalacao com janela: {r:?}; agora: {}", instalado()));
        }
        let _ = std::fs::remove_file(&arquivo);
    }
    if instalado() {
        return true;
    }
    mensagem(
        "Não consegui instalar o componente WebView2 da Microsoft.\n\nConfira a internet e abra o River Launcher de novo. Se continuar, baixe e instale o instalador completo da Microsoft:\nhttps://go.microsoft.com/fwlink/?linkid=2124701",
        true,
    );
    false
}

#[cfg(not(windows))]
pub fn garantir() -> bool {
    true
}
