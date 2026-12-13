// River AntiCheat - Core/ModuleManager.cpp
#include "Core/ModuleManager.h"
#include "Logging/Logger.h"
#include <exception>

namespace river {

void ModuleManager::Register(std::unique_ptr<IModule> module) {
    if (module) m_modules.push_back(std::move(module));
}

void ModuleManager::StartAll(const ModuleContext& ctx) {
    m_ativos.clear();
    for (auto& m : m_modules) {
        try {
            Status s = m->Start(ctx);
            if (s.ok()) {
                m_ativos.push_back(m.get());
                Logger::Instance().Info(LogCategory::Core, "Modulo ligado: " + m->Name());
            } else {
                Logger::Instance().Error(LogCategory::Core, "Modulo falhou ao ligar: " + m->Name() + " (" + s.message() + ")");
            }
        } catch (const std::exception& e) {
            Logger::Instance().Error(LogCategory::Core, "Modulo lancou excecao ao ligar: " + m->Name() + " (" + e.what() + ")");
        } catch (...) {
            Logger::Instance().Error(LogCategory::Core, "Modulo lancou excecao desconhecida ao ligar: " + m->Name());
        }
    }
}

void ModuleManager::TickAll() {
    for (auto* m : m_ativos) {
        try {
            m->Tick();
        } catch (const std::exception& e) {
            Logger::Instance().Error(LogCategory::Core, "Excecao no Tick de " + m->Name() + ": " + e.what());
        } catch (...) {
            Logger::Instance().Error(LogCategory::Core, "Excecao desconhecida no Tick de " + m->Name());
        }
    }
}

void ModuleManager::StopAll() {
    for (auto it = m_ativos.rbegin(); it != m_ativos.rend(); ++it) {
        try {
            (*it)->Stop();
            Logger::Instance().Info(LogCategory::Core, "Modulo parado: " + (*it)->Name());
        } catch (...) {
            Logger::Instance().Error(LogCategory::Core, "Excecao ao parar modulo");
        }
    }
    m_ativos.clear();
}

}  // namespace river
