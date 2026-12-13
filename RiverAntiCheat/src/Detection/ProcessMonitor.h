// River AntiCheat - Detection/ProcessMonitor.h
// Primeiro modulo de deteccao de verdade. Varre os processos e as janelas abertas do Windows
// atras de ferramentas conhecidas de trapaca (Cheat Engine, injetores, debuggers, scanners de
// memoria). Quando acha, publica um evento que o Reporter manda pro site. Nao mata nada e nao
// toca em nenhum outro programa: so observa e avisa, que e o escopo user-mode desta fase.
#pragma once

#include "Core/IModule.h"
#include <string>
#include <vector>
#include <cstdint>
#include <unordered_set>

namespace river {

class ProcessMonitor : public IModule {
public:
    std::string Name() const override { return "ProcessMonitor"; }
    Status Start(const ModuleContext& ctx) override;
    void Tick() override;
    void Stop() override;

private:
    void Varrer();                                  // uma passada completa (processos + janelas)
    void Acusar(const std::string& oque, const std::string& onde, const std::string& evidencia);

    EventDispatcher* m_dispatcher = nullptr;
    std::string m_sessionId;
    std::int64_t m_ultimaVarreduraMs = 0;
    int m_intervaloMs = 5000;                       // varre a cada 5s, leve o bastante pra nao pesar
    std::unordered_set<std::string> m_jaAcusados;   // nao repete o mesmo achado a cada varredura
};

}  // namespace river
