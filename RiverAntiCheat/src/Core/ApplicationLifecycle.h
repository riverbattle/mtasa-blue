// River AntiCheat - Core/ApplicationLifecycle.h
// Cuida do inicio e, principalmente, da parada limpa. Captura Ctrl+C / fechamento para encerrar direito.
#pragma once

#include <atomic>

namespace river {

class ApplicationLifecycle {
public:
    // Instala os tratadores de sinal/console. Depois disso, ShouldRun() vira false quando pedirem para sair.
    static void Install();

    // true enquanto o anticheat deve continuar rodando.
    static bool ShouldRun();

    // Pede a parada (usado pelos tratadores e por quem quiser encerrar).
    static void RequestStop();

private:
    static std::atomic<bool> s_running;
};

}  // namespace river
