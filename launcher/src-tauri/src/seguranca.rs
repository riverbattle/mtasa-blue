// Protecao do proprio launcher.
//
// 1) Atualizacoes assinadas: quando o GitHub tem o segredo RIVER_ASSINATURA, o build grava a chave
//    PUBLICA Ed25519 dentro do launcher (RIVER_ASSINATURA_PUB) e assina o launcher.json e o cliente.json.
//    Com a chave compilada, o launcher so instala jogo ou launcher novo com assinatura valida: trocar o
//    arquivo na Release ou no caminho da rede nao basta. A chave privada fica so no segredo do GitHub.
//    Sem o segredo (build sem chave), vale so o SHA-256 conferido no download, como antes.
// 2) Integridade: o hash do proprio .exe vai no pulso (o site compara com o publicado) e e conferido
//    contra o launcher.json da mesma versao ao abrir.

use sha2::{Digest, Sha256};
use std::sync::OnceLock;

const PUBLICA: Option<&str> = option_env!("RIVER_ASSINATURA_PUB");

pub fn manifesto_confiavel(versao: &str, url: &str, sha256: &str, tamanho: u64, assinatura: &str) -> bool {
    let Some(publica) = PUBLICA.filter(|p| p.len() == 64) else { return true };
    let de_hex = |s: &str| -> Option<Vec<u8>> {
        if s.len() % 2 != 0 {
            return None;
        }
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect()
    };
    let (Some(p), Some(a)) = (de_hex(publica), de_hex(assinatura)) else { return false };
    let (Ok(p), Ok(a)) = (<[u8; 32]>::try_from(p.as_slice()), <[u8; 64]>::try_from(a.as_slice())) else { return false };
    let Ok(chave) = ed25519_dalek::VerifyingKey::from_bytes(&p) else { return false };
    let mensagem = format!("{versao}|{url}|{}|{tamanho}", sha256.to_lowercase());
    chave.verify_strict(mensagem.as_bytes(), &ed25519_dalek::Signature::from_bytes(&a)).is_ok()
}

// SHA-256 do River Launcher.exe instalado (so do instalado em AppData; em teste devolve None)
pub fn hash_do_proprio_exe() -> Option<String> {
    static HASH: OnceLock<Option<String>> = OnceLock::new();
    HASH.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let caminho = exe.to_string_lossy().to_lowercase();
        if !caminho.contains("pro.jogueriver.launcher") {
            return None;
        }
        let dados = std::fs::read(&exe).ok()?;
        Some(Sha256::digest(&dados).iter().map(|b| format!("{b:02x}")).collect())
    })
    .clone()
}

#[cfg(test)]
mod testes {
    #[test]
    fn sem_chave_compilada_aceita() {
        if super::PUBLICA.is_none() {
            assert!(super::manifesto_confiavel("1", "u", "ab", 1, ""));
        }
    }
}
