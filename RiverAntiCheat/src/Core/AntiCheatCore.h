// River AntiCheat - Core/AntiCheatCore.h
// O orquestrador. Nao detecta nada; liga tudo e roda o laco principal. A decisao seria no backend.
#pragma once

#include "Configuration/Config.h"
#include "Core/EventDispatcher.h"
#include "Core/ModuleManager.h"
#include "Reporting/Reporter.h"
#include <string>

namespace river {

class AntiCheatCore {
public:
    // Inicia: carrega config, abre log, prepara a sessao e registra os modulos.
    // (Na Fase 2 ainda nao ha modulos de deteccao; eles entram nas fases seguintes, cada um registrado aqui.)
    Status Init(const std::string& configPath);

    // Roda o laco principal ate pedirem parada. Pulsa os modulos e manda o batimento (heartbeat).
    void Run();

    // Encerra limpo.
    void Shutdown();

private:
    void OnEvent(const Event& e);          // o Core escuta tudo para registrar (o BehaviorAnalysis virá depois)
    std::string NovaSessao() const;        // gera um id de sessao

    Config m_config;
    EventDispatcher m_dispatcher;
    ModuleManager m_modules;
    Reporter m_reporter;
    std::string m_sessionId;
    int m_tickMs = 1000;        // intervalo do laco
    int m_heartbeatMs = 15000;  // intervalo do batimento
    bool m_iniciado = false;
};

}  // namespace river
