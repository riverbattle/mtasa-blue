// WebView2: o componente da Microsoft que desenha a tela do launcher. O Windows 11 ja vem com ele, mas
// Windows 10 sem atualizacao (ou com o Edge removido) nao tem, e sem ele o launcher nem abre (aparecia o
// erro em ingles "Could not find the WebView2 Runtime"). Aqui o launcher confere antes de abrir a tela e,
// se faltar, instala sozinho com o instalador oficial da Microsoft que vai embutido no proprio launcher.

#[cfg(windows)]
const INSTALADOR: &[u8] = include_bytes!("../MicrosoftEdgeWebview2Setup.exe");

#[cfg(windows)]
fn instalado() -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    const ID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let caminhos = [
        (HKEY_LOCAL_MACHINE, format!("SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{ID}")),
        (HKEY_LOCAL_MACHINE, format!("SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{ID}")),
        (HKEY_CURRENT_USER, format!("Software\\Microsoft\\EdgeUpdate\\Clients\\{ID}")),
    ];
    caminhos.iter().any(|(raiz, caminho)| {
        RegKey::predef(*raiz)
            .open_subkey(caminho)
            .and_then(|k| k.get_value::<String, _>("pv"))
            .map(|v| !v.is_empty() && v != "0.0.0.0")
            .unwrap_or(false)
    })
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
    let mut ok = false;
    if INSTALADOR.len() > 100_000 && std::fs::write(&arquivo, INSTALADOR).is_ok() {
        // /silent /install = instalacao oficial da Microsoft, sem janelas (o launcher ja roda como administrador)
        ok = std::process::Command::new(&arquivo).args(["/silent", "/install"]).creation_flags(0x0800_0000).status().map(|s| s.success()).unwrap_or(false);
        let _ = std::fs::remove_file(&arquivo);
    }
    if ok || instalado() {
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
