// Chaves dos resources protegidos (formato RIVP, AES-256-GCM) para o jogo.
//
// Por que assim: a chave nao pode ficar no jogo (o codigo e publico) nem em arquivo no disco. O site so
// entrega as chaves ativas para launcher logado, com conta ativa e PC sem banimento. O launcher deixa as
// chaves numa memoria compartilhada da sessao do Windows ("Local\RiverChaves"); o jogo le na hora de
// abrir cada script e nao guarda nada. Sair da conta, sessao derrubada ou fechar o launcher apaga tudo.
// Formato: "RIVK"(4) QUANTIDADE(4, little-endian) e, para cada chave, ID(8) + CHAVE(32).
//
// Limite honesto: outro programa rodando no mesmo usuario do Windows consegue abrir essa memoria,
// do mesmo jeito que consegue ler a memoria do jogo. A protecao e contra copia do cache e adulteracao.

use serde_json::Value;
use std::time::{Duration, Instant};

const TAMANHO: usize = 4096;
const MAXIMO: usize = 64;

#[derive(Default)]
pub struct Chaves {
    mapa: usize,
    ultima: Option<Instant>,
}

fn hex(s: &str, n: usize) -> Option<Vec<u8>> {
    if s.len() != n * 2 {
        return None;
    }
    (0..n).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect()
}

impl Chaves {
    pub fn precisa_buscar(&self) -> bool {
        self.ultima.map(|t| t.elapsed() > Duration::from_secs(300)).unwrap_or(true)
    }

    pub fn publicar(&mut self, lista: Vec<Value>) {
        let mut buf = Vec::with_capacity(TAMANHO);
        buf.extend_from_slice(b"RIVK");
        buf.extend_from_slice(&[0, 0, 0, 0]);
        let mut n = 0u32;
        for c in lista.iter().take(MAXIMO) {
            let (Some(id), Some(chave)) = (
                c.get("id").and_then(|v| v.as_str()).and_then(|v| hex(v, 8)),
                c.get("chave").and_then(|v| v.as_str()).and_then(|v| hex(v, 32)),
            ) else {
                continue;
            };
            buf.extend_from_slice(&id);
            buf.extend_from_slice(&chave);
            n += 1;
        }
        buf[4..8].copy_from_slice(&n.to_le_bytes());
        self.escrever(&buf);
        buf.iter_mut().for_each(|b| *b = 0);
        self.ultima = Some(Instant::now());
    }

    pub fn limpar(&mut self) {
        if self.mapa != 0 {
            self.escrever(&[]);
        }
        self.ultima = None;
    }

    #[cfg(windows)]
    fn escrever(&mut self, dados: &[u8]) {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_WRITE, PAGE_READWRITE};
        unsafe {
            if self.mapa == 0 {
                let nome: Vec<u16> = "Local\\RiverChaves".encode_utf16().chain(std::iter::once(0)).collect();
                let h = CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, TAMANHO as u32, nome.as_ptr());
                if h.is_null() {
                    return;
                }
                // o handle fica aberto enquanto o launcher viver: e o que mantem a memoria existindo
                self.mapa = h as usize;
            }
            let vista = MapViewOfFile(self.mapa as _, FILE_MAP_WRITE, 0, 0, TAMANHO);
            if vista.Value.is_null() {
                return;
            }
            let destino = std::slice::from_raw_parts_mut(vista.Value as *mut u8, TAMANHO);
            destino.iter_mut().for_each(|b| *b = 0);
            let n = dados.len().min(TAMANHO);
            destino[..n].copy_from_slice(&dados[..n]);
            UnmapViewOfFile(vista);
        }
    }

    #[cfg(not(windows))]
    fn escrever(&mut self, _dados: &[u8]) {}
}
