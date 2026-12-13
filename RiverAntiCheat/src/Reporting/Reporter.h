// River AntiCheat - Reporting/Reporter.h
// Leva os achados pra fora. Em vez de o anticheat falar direto com o Discord (o que exporia o
// webhook no PC do jogador), ele manda um POST autenticado pro site do River, e o site e quem
// escreve o log bonito em Components V2. Assim o webhook fica guardado no servidor, nao no cliente.
#pragma once

#include "Core/Event.h"
#include <string>

namespace river {

class Reporter {
public:
    // siteUrl: base do site (ex.: https://jogueriver.pro). token: a sessao do launcher, que o site
    // usa pra saber de qual jogador e o anticheat. Sem os dois, o Reporter fica quieto (so loga local).
    void Configurar(const std::string& siteUrl, const std::string& token, const std::string& sessionId);

    void Iniciado();                    // avisa o site que o anticheat subiu (vira log "Anticheat iniciado")
    void Deteccao(const Event& e);      // manda um achado (vira log "Deteccao do anticheat")
    void Encerrado();                   // avisa que fechou de forma limpa

private:
    void Enviar(const std::string& tipo, const std::string& titulo, const std::string& detalhe, const std::string& severidade);
    std::string m_siteHost;             // so o host, ex.: jogueriver.pro
    std::string m_token;
    std::string m_sessionId;
    std::string m_pcNome;               // nome do computador
    std::string m_pcUsuario;            // usuario do Windows
    bool m_ligado = false;
};

}  // namespace river
