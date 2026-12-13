// River AntiCheat - Core/IModule.h
// Interface pequena que todo modulo de deteccao implementa. O ModuleManager so conhece isto.
#pragma once

#include "Common/Result.h"
#include "Core/EventDispatcher.h"
#include <string>

namespace river {

// Contexto entregue ao modulo no inicio: por onde ele publica eventos e de onde le a sessao.
struct ModuleContext {
    EventDispatcher* dispatcher = nullptr;
    std::string sessionId;
};

class IModule {
public:
    virtual ~IModule() = default;

    // Nome curto e unico (ex.: "ProcessMonitor").
    virtual std::string Name() const = 0;

    // Liga o modulo. Recebe o contexto. Devolve erro se nao conseguir iniciar.
    virtual Status Start(const ModuleContext& ctx) = 0;

    // Chamado periodicamente pelo laco principal. Deve ser rapido e nao bloquear.
    virtual void Tick() = 0;

    // Desliga limpo.
    virtual void Stop() = 0;
};

}  // namespace river
