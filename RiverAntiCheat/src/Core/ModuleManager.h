// River AntiCheat - Core/ModuleManager.h
// Carrega, liga, pulsa e para os modulos. Isola a falha de um para nao derrubar os outros.
#pragma once

#include "Core/IModule.h"
#include <memory>
#include <vector>
#include <string>

namespace river {

class ModuleManager {
public:
    // Registra um modulo (antes de iniciar). O manager passa a ser dono dele.
    void Register(std::unique_ptr<IModule> module);

    // Liga todos os modulos registrados. Um que falhe e desligado e registrado, os outros seguem.
    void StartAll(const ModuleContext& ctx);

    // Pulsa todos os modulos ligados. Uma excecao de um e contida e vira log, nao derruba o laco.
    void TickAll();

    // Para todos, na ordem inversa.
    void StopAll();

    size_t AtivosCount() const { return m_ativos.size(); }

private:
    std::vector<std::unique_ptr<IModule>> m_modules;  // todos registrados
    std::vector<IModule*> m_ativos;                   // os que ligaram com sucesso
};

}  // namespace river
